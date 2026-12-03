//! Detecção de hardware, sensores e análise de compatibilidade.
//!
//! Regra geral: quando um dado não pode ser lido de forma confiável, o campo
//! fica `None` e um aviso explica a limitação. Nada é inventado.

pub mod compat;
pub mod cpu;
pub mod gpu;
pub mod lhm;
pub mod power;
pub mod sensors;
#[cfg(windows)]
mod win;

use serde::{Deserialize, Serialize};
use sysinfo::System;

pub use compat::{analyze, CoinCompat, CompatStatus};
pub use cpu::{CpuFeatures, CpuInfo};
pub use gpu::{GpuInfo, GpuLive};
pub use power::PowerInfo;
pub use sensors::{LiveSample, Sensors, TempReading};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_mb: u64,
    pub available_mb: u64,
    pub used_mb: u64,
    pub speed_mhz: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub kernel: String,
    pub arch: String,
    /// windows | linux | macos
    pub family: String,
    pub hostname: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareReport {
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub memory: MemoryInfo,
    pub os: OsInfo,
    pub power: PowerInfo,
    pub temperature: TempReading,
    pub warnings: Vec<String>,
    pub detected_at: chrono::DateTime<chrono::Utc>,
}

pub fn os_family() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn normalized_arch() -> String {
    std::env::consts::ARCH.to_string()
}

/// Análise completa do computador. Não executa mineração.
pub fn detect() -> HardwareReport {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu = cpu::detect(&sys);
    let gpus = gpu::detect();
    let memory = MemoryInfo {
        total_mb: sys.total_memory() / 1024 / 1024,
        available_mb: sys.available_memory() / 1024 / 1024,
        used_mb: sys.used_memory() / 1024 / 1024,
        speed_mhz: memory_speed(),
    };
    let os = OsInfo {
        name: System::name().unwrap_or_else(|| "desconhecido".into()),
        version: System::long_os_version().unwrap_or_default(),
        kernel: System::kernel_version().unwrap_or_default(),
        arch: normalized_arch(),
        family: os_family().into(),
        hostname: System::host_name().unwrap_or_default(),
        notes: os_notes(),
    };
    let power = power::read();
    let temperature = sensors::read_cpu_temperature();

    let mut warnings = vec![];
    if temperature.celsius.is_none() {
        warnings.push(
            "Não foi possível ler a temperatura da CPU neste computador. A proteção térmica automática não poderá agir; prefira o perfil Econômico ou Equilibrado e acompanhe o computador.".into(),
        );
        #[cfg(windows)]
        warnings.push("No Windows, a leitura de temperatura depende de sensores expostos pelo sistema. O LibreHardwareMonitor resolve: execute-o como administrador e ative Options > Remote Web Server > Run (porta 8085). Veja Ajuda > temperatura.".into());
    }
    if power.on_battery == Some(true) {
        warnings.push("O notebook está funcionando na bateria. Por padrão a mineração não inicia na bateria.".into());
    }
    if !cpu.features.aes && os.arch == "x86_64" {
        warnings.push("A CPU não informa suporte a AES: o desempenho em RandomX será muito baixo.".into());
    }

    HardwareReport { cpu, gpus, memory, os, power, temperature, warnings, detected_at: chrono::Utc::now() }
}

fn os_notes() -> Vec<String> {
    let mut v = vec!["O minerador XMRig não precisa de privilégios de administrador para funcionar.".to_string()];
    if cfg!(windows) {
        v.push("Opcional: executar como administrador permite ao XMRig ativar páginas grandes (huge pages), aumentando o desempenho. O aplicativo não pede elevação automaticamente.".into());
        v.push("Antivírus podem classificar mineradores como 'aplicativo potencialmente indesejado'. O aplicativo nunca desativa o antivírus; se o XMRig for bloqueado, a decisão de liberar é sua.".into());
    } else {
        v.push("Opcional: configurar huge pages (vm.nr_hugepages) melhora o desempenho; requer permissão de administrador e é feito por você.".into());
    }
    v
}

fn memory_speed() -> Option<u32> {
    #[cfg(windows)]
    {
        win::memory_speed_mhz()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_real_machine() {
        let r = detect();
        assert!(r.cpu.logical_threads > 0, "threads detectadas");
        assert!(r.memory.total_mb > 256, "memória detectada");
        assert!(!r.os.name.is_empty());
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
    }
}
