//! Amostragem periódica: uso de CPU, memória, temperatura, GPU e energia.

use crate::gpu::GpuLive;
use crate::power::PowerInfo;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TempReading {
    pub celsius: Option<f32>,
    pub source: Option<String>,
    /// Temperatura crítica informada pelo próprio sensor, quando existir.
    pub critical_celsius: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveSample {
    pub cpu_usage_percent: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub cpu_temperature: TempReading,
    pub gpus: Vec<GpuLive>,
    pub power: PowerInfo,
    pub at: chrono::DateTime<chrono::Utc>,
}

pub fn read_cpu_temperature() -> TempReading {
    #[cfg(windows)]
    {
        // 1) LibreHardwareMonitor com o servidor web local ativado (versões 0.9.x)
        if let Some(c) = crate::lhm::cpu_temperature(crate::lhm::DEFAULT_PORT) {
            return TempReading { celsius: Some(c.celsius), source: Some(c.sensor), critical_celsius: c.tjmax };
        }
        // 2) WMI (LibreHardwareMonitor/OpenHardwareMonitor antigos, zona térmica ACPI)
        match crate::win::cpu_temperature() {
            Some((c, src, crit)) => TempReading { celsius: Some(c), source: Some(src), critical_celsius: crit },
            None => TempReading::default(),
        }
    }
    #[cfg(not(windows))]
    {
        let comps = sysinfo::Components::new_with_refreshed_list();
        let prefs = ["package id 0", "tctl", "tdie", "cpu_thermal", "coretemp", "k10temp", "cpu"];
        for p in prefs {
            if let Some(c) = comps.iter().find(|c| c.label().to_lowercase().contains(p)) {
                if let Some(t) = c.temperature() {
                    if t > 0.0 && t < 130.0 {
                        return TempReading {
                            celsius: Some(t),
                            source: Some(format!("hwmon: {}", c.label())),
                            critical_celsius: c.critical().filter(|x| *x > 40.0 && *x < 150.0),
                        };
                    }
                }
            }
        }
        TempReading::default()
    }
}

/// Mantém o estado necessário para medir uso de CPU entre amostras.
pub struct Sensors {
    sys: System,
    last_temp: TempReading,
    last_temp_at: Option<Instant>,
    temp_interval: Duration,
    gpu_enabled: bool,
}

impl Sensors {
    pub fn new(has_nvidia: bool) -> Self {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::everything()),
        );
        Self { sys, last_temp: TempReading::default(), last_temp_at: None, temp_interval: Duration::from_secs(5), gpu_enabled: has_nvidia }
    }

    pub fn sample(&mut self) -> LiveSample {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        let due = self.last_temp_at.map(|t| t.elapsed() >= self.temp_interval).unwrap_or(true);
        if due {
            self.last_temp = read_cpu_temperature();
            self.last_temp_at = Some(Instant::now());
        }
        LiveSample {
            cpu_usage_percent: self.sys.global_cpu_usage(),
            memory_used_mb: self.sys.used_memory() / 1024 / 1024,
            memory_total_mb: self.sys.total_memory() / 1024 / 1024,
            cpu_temperature: self.last_temp.clone(),
            gpus: if self.gpu_enabled { crate::gpu::live() } else { vec![] },
            power: crate::power::read(),
            at: chrono::Utc::now(),
        }
    }
}
