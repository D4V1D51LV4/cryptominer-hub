//! Compatibilidade entre o hardware detectado e o catálogo de moedas.

use crate::HardwareReport;
use chm_core::catalog::{Catalog, CoinStatus, DeviceClass};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CompatStatus {
    /// Compatível com o perfil validado.
    Compatible,
    /// Funciona, com limitações importantes (ex.: modo leve por pouca RAM).
    Limited,
    Incompatible,
    /// Apenas monitoramento (ex.: ASIC), não minerável neste PC.
    MonitorOnly,
    /// Previsto na arquitetura, sem perfil validado.
    Planned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoinCompat {
    pub coin_id: String,
    pub coin_name: String,
    pub symbol: String,
    pub algorithm: String,
    pub status: CompatStatus,
    pub device: String,
    pub miners: Vec<String>,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
    /// fast | light, para RandomX
    pub memory_mode: Option<String>,
}

pub fn analyze(hw: &HardwareReport, catalog: &Catalog) -> Vec<CoinCompat> {
    let mut out = vec![];
    for coin in &catalog.coins {
        let mut c = CoinCompat {
            coin_id: coin.id.clone(),
            coin_name: coin.name.clone(),
            symbol: coin.symbol.clone(),
            algorithm: coin.algorithm.clone(),
            status: CompatStatus::Compatible,
            device: "CPU".into(),
            miners: coin.miners.clone(),
            reasons: vec![],
            warnings: vec![],
            memory_mode: None,
        };
        match coin.status {
            CoinStatus::MonitorOnly => {
                c.status = CompatStatus::MonitorOnly;
                c.device = "ASIC".into();
                c.reasons.push(format!(
                    "{} não é minerável de forma competitiva em CPU/GPU comum. Previsto apenas monitoramento de equipamentos dedicados (ASIC).",
                    coin.name
                ));
                out.push(c);
                continue;
            }
            CoinStatus::Planned => {
                c.status = CompatStatus::Planned;
                c.reasons.push("Perfil ainda não validado nesta versão.".into());
                out.push(c);
                continue;
            }
            CoinStatus::Enabled => {}
        }
        if !coin.devices.contains(&DeviceClass::Cpu) {
            // Perfis de GPU ainda não existem no catálogo validado.
            c.status = CompatStatus::Planned;
            c.device = "GPU".into();
            c.reasons.push("Perfil de GPU previsto, ainda não validado.".into());
            out.push(c);
            continue;
        }

        let req = &coin.requirements;
        if !req.cpu_arch.is_empty() && !req.cpu_arch.contains(&hw.cpu.arch) {
            c.status = CompatStatus::Incompatible;
            c.reasons.push(format!("Arquitetura {} não suportada pelo minerador (aceita: {}).", hw.cpu.arch, req.cpu_arch.join(", ")));
        }
        let has_build = coin.miners.iter().any(|mid| {
            catalog.miner(mid).map(|m| m.asset_for(&hw.os.family, &hw.cpu.arch).is_some()).unwrap_or(false)
        });
        if !has_build {
            c.status = CompatStatus::Incompatible;
            c.reasons.push(format!("Não há versão oficial do minerador para {} {}.", hw.os.family, hw.cpu.arch));
        }

        let avail = hw.memory.available_mb;
        let total = hw.memory.total_mb;
        match (req.ram_mb_fast, req.ram_mb_light) {
            (Some(fast), Some(light)) => {
                if avail >= fast {
                    c.memory_mode = Some("fast".into());
                    c.reasons.push(format!("Memória livre suficiente para o modo rápido ({avail} MB livres de {total} MB)."));
                } else if avail >= light {
                    c.memory_mode = Some("light".into());
                    if c.status == CompatStatus::Compatible {
                        c.status = CompatStatus::Limited;
                    }
                    c.warnings.push(format!(
                        "Pouca memória livre ({avail} MB). O minerador pode usar o modo leve, bem mais lento. Feche programas para liberar ao menos {fast} MB."
                    ));
                } else {
                    c.status = CompatStatus::Incompatible;
                    c.reasons.push(format!("Memória livre insuficiente ({avail} MB; mínimo {light} MB)."));
                }
            }
            _ => {}
        }
        for f in &req.cpu_features_recommended {
            let has = match f.as_str() {
                "aes" => hw.cpu.features.aes,
                "avx2" => hw.cpu.features.avx2,
                _ => true,
            };
            if !has {
                c.warnings.push(format!("Instrução recomendada '{f}' ausente: desempenho reduzido."));
                if c.status == CompatStatus::Compatible {
                    c.status = CompatStatus::Limited;
                }
            }
        }
        if hw.cpu.features.aes && c.status != CompatStatus::Incompatible {
            c.reasons.push("CPU com AES: adequada para RandomX.".into());
        }
        if hw.cpu.logical_threads <= 2 {
            c.warnings.push("Poucos núcleos: o computador pode ficar lento durante a mineração.".into());
        }
        if hw.power.has_battery == Some(true) {
            c.warnings.push("Notebook: mineração contínua aumenta temperatura e desgaste da bateria. Use o perfil Econômico e mantenha na tomada.".into());
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    use std::path::PathBuf;

    fn fake_hw(avail_mb: u64, aes: bool) -> HardwareReport {
        HardwareReport {
            cpu: CpuInfo {
                vendor: "GenuineIntel".into(),
                brand: "Teste".into(),
                arch: "x86_64".into(),
                physical_cores: Some(4),
                logical_threads: 8,
                current_frequency_mhz: None,
                max_frequency_mhz: None,
                features: CpuFeatures { aes, ..Default::default() },
                l2_cache_kb: None,
                l3_cache_kb: None,
            },
            gpus: vec![],
            memory: MemoryInfo { total_mb: 8000, available_mb: avail_mb, used_mb: 8000 - avail_mb, speed_mhz: None },
            os: OsInfo { name: "t".into(), version: "".into(), kernel: "".into(), arch: "x86_64".into(), family: "windows".into(), hostname: "".into(), notes: vec![] },
            power: PowerInfo::default(),
            temperature: TempReading::default(),
            warnings: vec![],
            detected_at: chrono::Utc::now(),
        }
    }

    fn cat() -> Catalog {
        Catalog::load_from_roots(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../integrations")]).unwrap()
    }

    #[test]
    fn monero_compatible_with_ram_and_aes() {
        let r = analyze(&fake_hw(4000, true), &cat());
        let x = r.iter().find(|c| c.coin_id == "monero").unwrap();
        assert_eq!(x.status, CompatStatus::Compatible);
        assert_eq!(x.memory_mode.as_deref(), Some("fast"));
    }

    #[test]
    fn low_ram_is_limited() {
        let r = analyze(&fake_hw(1000, true), &cat());
        assert_eq!(r.iter().find(|c| c.coin_id == "monero").unwrap().status, CompatStatus::Limited);
    }

    #[test]
    fn no_ram_is_incompatible() {
        let r = analyze(&fake_hw(100, true), &cat());
        assert_eq!(r.iter().find(|c| c.coin_id == "monero").unwrap().status, CompatStatus::Incompatible);
    }

    #[test]
    fn bitcoin_never_minable_on_pc() {
        let r = analyze(&fake_hw(8000, true), &cat());
        assert_eq!(r.iter().find(|c| c.coin_id == "bitcoin").unwrap().status, CompatStatus::MonitorOnly);
    }
}
