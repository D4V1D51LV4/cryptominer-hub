//! Configurações persistentes do aplicativo (gravadas no SQLite como JSON).

use crate::profile::{CustomLimits, PerformanceProfile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UiMode {
    Simples,
    Avancado,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThermalSettings {
    pub enabled: bool,
    /// Pausa quando a CPU atingir esta temperatura (°C). `None` = usar o valor
    /// crítico informado pelo próprio sensor menos a margem.
    pub cpu_pause_c: Option<f32>,
    /// Retoma quando a temperatura cair abaixo deste valor.
    pub cpu_resume_c: Option<f32>,
    /// Margem abaixo da temperatura crítica do sensor (quando disponível).
    pub margin_below_critical_c: f32,
    pub gpu_pause_c: Option<f32>,
    pub gpu_resume_c: Option<f32>,
}

impl Default for ThermalSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            cpu_pause_c: None,
            cpu_resume_c: None,
            margin_below_critical_c: 15.0,
            gpu_pause_c: None,
            gpu_resume_c: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnergySettings {
    pub country: String,
    pub currency: String,
    pub tariff_per_kwh: Option<f64>,
    pub watts: Option<f64>,
    pub hours_per_day: f64,
}

impl Default for EnergySettings {
    fn default() -> Self {
        Self { country: "BR".into(), currency: "BRL".into(), tariff_per_kwh: None, watts: None, hours_per_day: 24.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RemoteSettings {
    /// Desativado por padrão. Só escuta na rede local quando o usuário liga.
    pub enabled: bool,
    pub port: u16,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self { enabled: false, port: 47831 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub first_run_done: bool,
    pub ui_mode: UiMode,
    pub language: String,
    pub profile: PerformanceProfile,
    pub custom: CustomLimits,
    pub thermal: ThermalSettings,
    /// Em notebooks: parar quando estiver apenas na bateria (padrão: sim).
    pub stop_on_battery: bool,
    /// Intervalo de atualização das estatísticas (ms).
    pub refresh_interval_ms: u64,
    /// Reiniciar o minerador se ele fechar sozinho (nunca após parada pelo usuário).
    pub auto_restart_on_crash: bool,
    pub max_auto_restarts: u32,
    pub energy: EnergySettings,
    pub remote: RemoteSettings,
    /// Iniciar com o sistema (desativado por padrão).
    pub autostart: bool,
    pub active_wallet_id: Option<i64>,
    pub active_pool_id: Option<String>,
    pub active_server_index: usize,
    pub worker_name: String,
    pub notify_desktop: bool,
    /// Queda de hashrate (%) que gera alerta.
    pub hashrate_drop_alert_percent: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            first_run_done: false,
            ui_mode: UiMode::Simples,
            language: "pt-BR".into(),
            profile: PerformanceProfile::Equilibrado,
            custom: CustomLimits::default(),
            thermal: ThermalSettings::default(),
            stop_on_battery: true,
            refresh_interval_ms: 3000,
            auto_restart_on_crash: true,
            max_auto_restarts: 3,
            energy: EnergySettings::default(),
            remote: RemoteSettings::default(),
            autostart: false,
            active_wallet_id: None,
            active_pool_id: None,
            active_server_index: 0,
            worker_name: "meu-pc".into(),
            notify_desktop: true,
            hashrate_drop_alert_percent: 40.0,
        }
    }
}

impl AppSettings {
    pub fn sanitize(mut self) -> Self {
        self.refresh_interval_ms = self.refresh_interval_ms.clamp(1000, 60_000);
        self.max_auto_restarts = self.max_auto_restarts.min(10);
        self.energy.hours_per_day = self.energy.hours_per_day.clamp(0.0, 24.0);
        if crate::validate::worker_name(&self.worker_name).is_err() {
            self.worker_name = "meu-pc".into();
        }
        if !["pt-BR", "en", "es"].contains(&self.language.as_str()) {
            self.language = "pt-BR".into();
        }
        self.hashrate_drop_alert_percent = self.hashrate_drop_alert_percent.clamp(5.0, 95.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_defaults() {
        let s = AppSettings::default();
        assert!(!s.autostart, "inicialização automática deve vir desligada");
        assert!(!s.remote.enabled, "acesso remoto deve vir desligado");
        assert!(s.stop_on_battery);
        assert_eq!(s.ui_mode, UiMode::Simples);
    }
    #[test]
    fn partial_json_uses_defaults() {
        let s: AppSettings = serde_json::from_str(r#"{"worker_name":"x y"}"#).unwrap();
        let s = s.sanitize();
        assert_eq!(s.worker_name, "meu-pc");
        assert_eq!(s.refresh_interval_ms, 3000);
    }
}
