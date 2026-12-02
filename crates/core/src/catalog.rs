//! Catálogo extensível de moedas, pools e mineradores.
//!
//! O catálogo é carregado de arquivos JSON (`integrations/cryptocurrencies`,
//! `integrations/pools`, `integrations/miners`). Novas moedas podem ser
//! adicionadas colocando arquivos JSON na pasta de catálogo do usuário, sem
//! recompilar o aplicativo. Arquivos posteriores substituem entradas com o
//! mesmo `id`.

use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CoinStatus {
    /// Mineração disponível no aplicativo (perfil validado).
    Enabled,
    /// Apenas monitoramento (ex.: Bitcoin com ASIC). Não é minerável em PC comum.
    MonitorOnly,
    /// Previsto na arquitetura, ainda sem perfil validado.
    Planned,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DeviceClass {
    Cpu,
    Nvidia,
    Amd,
    Intel,
    Asic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requirements {
    /// RAM livre recomendada para o modo rápido do algoritmo (MB).
    pub ram_mb_fast: Option<u64>,
    /// RAM mínima para o modo leve (MB).
    pub ram_mb_light: Option<u64>,
    /// Arquiteturas de CPU suportadas pelo minerador (ex.: x86_64, aarch64).
    #[serde(default)]
    pub cpu_arch: Vec<String>,
    /// Instruções recomendadas (ex.: aes). Ausência gera aviso, não bloqueio.
    #[serde(default)]
    pub cpu_features_recommended: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Coin {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub network: String,
    pub algorithm: String,
    /// Deve ser "pow". Moedas que deixaram o Proof of Work não são listadas como mineráveis.
    pub consensus: String,
    pub hashrate_unit: String,
    pub block_time_seconds: u64,
    /// Casas decimais da unidade atômica (Monero = 12).
    pub atomic_decimals: u32,
    pub status: CoinStatus,
    pub devices: Vec<DeviceClass>,
    /// Indica se CPU/GPU comum é competitiva. Bitcoin = false.
    pub consumer_hardware_competitive: bool,
    pub miners: Vec<String>,
    pub pools: Vec<String>,
    pub address_format: String,
    pub requirements: Requirements,
    pub reward_info: String,
    #[serde(default)]
    pub network_data_sources: Vec<Link>,
    #[serde(default)]
    pub price_sources: Vec<Link>,
    #[serde(default)]
    pub docs: Vec<Link>,
    #[serde(default)]
    pub configuration: String,
    #[serde(default)]
    pub coingecko_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PoolKind {
    /// Pool tradicional de terceiros.
    Pool,
    /// P2Pool descentralizada (exige nó próprio).
    P2pool,
    /// Mineração solo direta contra um nó próprio.
    Solo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolServer {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub description: String,
    #[serde(default)]
    pub region: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolApi {
    /// Tipo de API conhecido. Atualmente: "nodejs-pool".
    pub kind: String,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pool {
    pub id: String,
    pub coin: String,
    pub name: String,
    pub kind: PoolKind,
    pub website: String,
    pub servers: Vec<PoolServer>,
    /// Taxa em %. `None` quando não foi possível confirmar em fonte oficial.
    pub fee_percent: Option<f64>,
    pub fee_source: String,
    /// Pagamento mínimo padrão na moeda minerada.
    pub min_payout: Option<f64>,
    pub payout_scheme: String,
    #[serde(default)]
    pub api: Option<PoolApi>,
    #[serde(default)]
    pub notes: Vec<String>,
    /// Data (AAAA-MM-DD) em que os dados foram conferidos.
    pub verified_at: String,
    /// Nível de dificuldade para iniciantes (texto explicativo).
    #[serde(default)]
    pub beginner_summary: String,
    #[serde(default)]
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinerAsset {
    /// windows | linux | macos
    pub os: String,
    /// x86_64 | aarch64
    pub arch: String,
    /// Modelo do nome do arquivo; `{version}` é substituído.
    pub file_template: String,
    /// zip | tar.gz
    pub archive: String,
    /// Caminho do executável dentro do pacote; `{version}` é substituído.
    pub executable_in_archive: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedRelease {
    pub version: String,
    /// nome do arquivo -> sha256 (hex minúsculo), copiados da release oficial.
    pub sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinerDef {
    pub id: String,
    pub name: String,
    pub website: String,
    pub github_owner: String,
    pub github_repo: String,
    pub license: String,
    pub algorithms: Vec<String>,
    pub devices: Vec<DeviceClass>,
    /// Taxa de doação embutida no minerador (%), quando existir.
    pub dev_fee_percent: f64,
    pub dev_fee_note: String,
    pub assets: Vec<MinerAsset>,
    pub pinned: PinnedRelease,
}

impl MinerDef {
    /// URL de download sempre derivada do repositório oficial do catálogo.
    /// Nunca aceita URL arbitrária vinda de servidor externo.
    pub fn download_url(&self, version: &str, file: &str) -> String {
        format!(
            "https://github.com/{}/{}/releases/download/v{}/{}",
            self.github_owner, self.github_repo, version, file
        )
    }

    pub fn asset_for(&self, os: &str, arch: &str) -> Option<&MinerAsset> {
        self.assets.iter().find(|a| a.os == os && a.arch == arch)
    }
}

impl MinerAsset {
    pub fn file_name(&self, version: &str) -> String {
        self.file_template.replace("{version}", version)
    }
    pub fn executable(&self, version: &str) -> String {
        self.executable_in_archive.replace("{version}", version)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub coins: Vec<Coin>,
    pub pools: Vec<Pool>,
    pub miners: Vec<MinerDef>,
    /// Arquivos efetivamente carregados (para auditoria).
    pub sources: Vec<String>,
}

impl Catalog {
    /// Carrega o catálogo de uma lista de diretórios raiz. Cada raiz pode conter
    /// `cryptocurrencies/`, `pools/` e `miners/`. Diretórios inexistentes são ignorados.
    pub fn load_from_roots(roots: &[PathBuf]) -> CoreResult<Catalog> {
        let mut coins: BTreeMap<String, Coin> = BTreeMap::new();
        let mut pools: BTreeMap<String, Pool> = BTreeMap::new();
        let mut miners: BTreeMap<String, MinerDef> = BTreeMap::new();
        let mut sources = Vec::new();

        for root in roots {
            for file in json_files(&root.join("cryptocurrencies"))? {
                let coin: Coin = read_json(&file)?;
                sources.push(file.display().to_string());
                coins.insert(coin.id.clone(), coin);
            }
            for file in json_files(&root.join("pools"))? {
                let list: Vec<Pool> = read_json(&file)?;
                sources.push(file.display().to_string());
                for p in list {
                    pools.insert(p.id.clone(), p);
                }
            }
            for file in json_files(&root.join("miners"))? {
                let m: MinerDef = read_json(&file)?;
                sources.push(file.display().to_string());
                miners.insert(m.id.clone(), m);
            }
        }

        let cat = Catalog {
            coins: coins.into_values().collect(),
            pools: pools.into_values().collect(),
            miners: miners.into_values().collect(),
            sources,
        };
        cat.validate()?;
        Ok(cat)
    }

    /// Regras de integridade do catálogo.
    pub fn validate(&self) -> CoreResult<()> {
        for c in &self.coins {
            if c.status == CoinStatus::Enabled && c.consensus != "pow" {
                return Err(CoreError::Catalog {
                    file: c.id.clone(),
                    reason: "moeda habilitada para mineração precisa usar Proof of Work".into(),
                });
            }
            for m in &c.miners {
                if !self.miners.iter().any(|x| &x.id == m) && c.status == CoinStatus::Enabled {
                    return Err(CoreError::Catalog {
                        file: c.id.clone(),
                        reason: format!("minerador '{m}' não existe no catálogo"),
                    });
                }
            }
        }
        for m in &self.miners {
            let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
            if !ok(&m.github_owner) || !ok(&m.github_repo) {
                return Err(CoreError::Catalog {
                    file: m.id.clone(),
                    reason: "repositório oficial inválido".into(),
                });
            }
            for (file, hash) in &m.pinned.sha256 {
                if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(CoreError::Catalog {
                        file: m.id.clone(),
                        reason: format!("hash SHA-256 inválido para {file}"),
                    });
                }
            }
        }
        for p in &self.pools {
            for s in &p.servers {
                crate::validate::hostname(&s.host).map_err(|e| CoreError::Catalog {
                    file: p.id.clone(),
                    reason: e.to_string(),
                })?;
            }
        }
        Ok(())
    }

    pub fn coin(&self, id: &str) -> Option<&Coin> {
        self.coins.iter().find(|c| c.id == id)
    }
    pub fn pool(&self, id: &str) -> Option<&Pool> {
        self.pools.iter().find(|p| p.id == id)
    }
    pub fn miner(&self, id: &str) -> Option<&MinerDef> {
        self.miners.iter().find(|m| m.id == id)
    }
    pub fn pools_for(&self, coin: &str) -> Vec<&Pool> {
        self.pools.iter().filter(|p| p.coin == coin).collect()
    }
}

fn json_files(dir: &Path) -> CoreResult<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
        .collect();
    out.sort();
    Ok(out)
}

fn read_json<T: for<'de> Deserialize<'de>>(file: &Path) -> CoreResult<T> {
    let text = std::fs::read_to_string(file)?;
    serde_json::from_str(&text).map_err(|e| CoreError::Catalog {
        file: file.display().to_string(),
        reason: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_integrations() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../integrations")
    }

    #[test]
    fn loads_repository_catalog() {
        let cat = Catalog::load_from_roots(&[repo_integrations()]).expect("catálogo");
        let xmr = cat.coin("monero").expect("monero");
        assert_eq!(xmr.algorithm, "rx/0");
        assert_eq!(xmr.status, CoinStatus::Enabled);
        assert!(cat.miner("xmrig").is_some());
        assert!(!cat.pools_for("monero").is_empty());
        // Bitcoin nunca pode aparecer como minerável em hardware comum.
        let btc = cat.coin("bitcoin").expect("bitcoin");
        assert!(!btc.consumer_hardware_competitive);
        assert_ne!(btc.status, CoinStatus::Enabled);
    }

    #[test]
    fn download_url_is_always_official_repo() {
        let cat = Catalog::load_from_roots(&[repo_integrations()]).unwrap();
        let m = cat.miner("xmrig").unwrap();
        let a = m.asset_for("windows", "x86_64").unwrap();
        let url = m.download_url("6.27.0", &a.file_name("6.27.0"));
        assert_eq!(
            url,
            "https://github.com/xmrig/xmrig/releases/download/v6.27.0/xmrig-6.27.0-windows-x64.zip"
        );
    }

    #[test]
    fn user_override_replaces_entry() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("pools")).unwrap();
        std::fs::write(
            dir.path().join("pools/custom.json"),
            r#"[{"id":"supportxmr","coin":"monero","name":"Teste","kind":"pool","website":"https://x","servers":[{"host":"pool.example.org","port":3333,"tls":false,"description":"t"}],"fee_percent":1.0,"fee_source":"t","min_payout":null,"payout_scheme":"PPLNS","verified_at":"2026-12-01"}]"#,
        )
        .unwrap();
        let cat = Catalog::load_from_roots(&[repo_integrations(), dir.path().to_path_buf()]).unwrap();
        assert_eq!(cat.pool("supportxmr").unwrap().name, "Teste");
    }

    #[test]
    fn rejects_bad_hostname() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("pools")).unwrap();
        std::fs::write(
            dir.path().join("pools/bad.json"),
            r#"[{"id":"bad","coin":"monero","name":"x","kind":"pool","website":"https://x","servers":[{"host":"a b;rm -rf","port":1,"tls":false,"description":"t"}],"fee_percent":null,"fee_source":"","min_payout":null,"payout_scheme":"","verified_at":""}]"#,
        )
        .unwrap();
        assert!(Catalog::load_from_roots(&[dir.path().to_path_buf()]).is_err());
    }
}
