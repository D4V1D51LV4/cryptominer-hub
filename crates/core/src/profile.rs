//! Perfis de desempenho e sua tradução em parâmetros controlados do minerador.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PerformanceProfile {
    Economico,
    Equilibrado,
    Desempenho,
    Personalizado,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomLimits {
    /// Percentual de threads que o minerador pode usar (1–100).
    pub threads_percent: u8,
    /// Prioridade do processo no XMRig: 0 = ociosa ... 5 = máxima.
    pub priority: u8,
    /// Ceder CPU para outros programas (recomendado).
    pub yield_cpu: bool,
}

impl Default for CustomLimits {
    fn default() -> Self {
        Self { threads_percent: 50, priority: 1, yield_cpu: true }
    }
}

/// Parâmetros efetivos de CPU para o minerador.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CpuParams {
    pub max_threads_hint: u8,
    pub priority: u8,
    pub yield_cpu: bool,
}

impl PerformanceProfile {
    pub fn cpu_params(&self, custom: &CustomLimits) -> CpuParams {
        match self {
            // Valores conservadores por padrão. Mesmo "Desempenho" deixa folga para o sistema.
            PerformanceProfile::Economico => CpuParams { max_threads_hint: 25, priority: 0, yield_cpu: true },
            PerformanceProfile::Equilibrado => CpuParams { max_threads_hint: 50, priority: 1, yield_cpu: true },
            PerformanceProfile::Desempenho => CpuParams { max_threads_hint: 75, priority: 2, yield_cpu: true },
            PerformanceProfile::Personalizado => CpuParams {
                max_threads_hint: custom.threads_percent.clamp(1, 100),
                priority: custom.priority.min(5),
                yield_cpu: custom.yield_cpu,
            },
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            PerformanceProfile::Economico => "Econômico",
            PerformanceProfile::Equilibrado => "Equilibrado",
            PerformanceProfile::Desempenho => "Desempenho",
            PerformanceProfile::Personalizado => "Personalizado",
        }
    }

    /// Fração aproximada de threads usada (para estimativas antes de medir).
    pub fn thread_fraction(&self, custom: &CustomLimits) -> f64 {
        self.cpu_params(custom).max_threads_hint as f64 / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_is_clamped() {
        let p = PerformanceProfile::Personalizado.cpu_params(&CustomLimits { threads_percent: 0, priority: 9, yield_cpu: false });
        assert_eq!(p.max_threads_hint, 1);
        assert_eq!(p.priority, 5);
    }
    #[test]
    fn defaults_leave_headroom() {
        for p in [PerformanceProfile::Economico, PerformanceProfile::Equilibrado, PerformanceProfile::Desempenho] {
            assert!(p.cpu_params(&CustomLimits::default()).max_threads_hint < 100);
        }
    }
}
