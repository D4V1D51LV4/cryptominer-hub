//! Adaptador XMRig: configuração controlada e API HTTP local.
//!
//! O XMRig recebe apenas `--config <arquivo>` (e `--bench` na medição). Toda a
//! configuração é serializada em JSON pelo aplicativo; nenhum valor do usuário
//! é concatenado em linha de comando.

use crate::{err, MResult};
use chm_core::catalog::{Pool, PoolKind};
use chm_core::profile::CpuParams;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XmrigRunConfig {
    pub algorithm: String,
    pub pool: Pool,
    /// Servidor escolhido; os demais servidores da pool viram reservas (failover).
    pub server_index: usize,
    pub wallet: String,
    pub worker: String,
    /// Senha do worker (campo "pass"); padrão = nome do equipamento.
    pub pool_password: Option<String>,
    pub cpu: CpuParams,
    pub api_port: u16,
    pub api_token: String,
    /// "fast" (dataset de ~2,3 GB) ou "light" (256 MB). Decidido pela RAM LIVRE:
    /// o modo "auto" do XMRig considera a RAM total e, com pouca memória livre,
    /// o dataset vai para o arquivo de paginação e o hashrate despenca.
    #[serde(default = "default_rx_mode")]
    pub randomx_mode: String,
}

fn default_rx_mode() -> String {
    "auto".into()
}

/// RAM livre mínima (MB) para usar o modo rápido do RandomX com folga para o sistema.
pub const RANDOMX_FAST_MIN_FREE_MB: u64 = 2400;

pub fn choose_randomx_mode(available_mb: u64) -> &'static str {
    if available_mb >= RANDOMX_FAST_MIN_FREE_MB {
        "fast"
    } else {
        "light"
    }
}

pub fn build_config(c: &XmrigRunConfig) -> MResult<Value> {
    chm_core::validate::worker_name(&c.worker).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
    if let Some(p) = &c.pool_password {
        chm_core::validate::pool_password(p).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
    }
    if c.pool.servers.is_empty() {
        return err("pool sem servidores");
    }
    let idx = c.server_index.min(c.pool.servers.len() - 1);
    let mut order: Vec<usize> = vec![idx];
    order.extend((0..c.pool.servers.len()).filter(|i| *i != idx));
    let solo = c.pool.kind == PoolKind::Solo;
    let pools: Vec<Value> = order
        .into_iter()
        .map(|i| {
            let s = &c.pool.servers[i];
            json!({
                "algo": c.algorithm,
                "coin": null,
                "url": format!("{}:{}", s.host, s.port),
                "user": c.wallet.trim(),
                "pass": c.pool_password.clone().unwrap_or_else(|| c.worker.clone()),
                "rig-id": c.worker,
                "nicehash": false,
                "keepalive": true,
                "enabled": true,
                "tls": s.tls,
                "daemon": solo,
            })
        })
        .collect();

    Ok(json!({
        "api": { "id": null, "worker-id": c.worker },
        "http": {
            "enabled": true,
            "host": "127.0.0.1",
            "port": c.api_port,
            "access-token": c.api_token,
            "restricted": false
        },
        "autosave": false,
        "background": false,
        "colors": false,
        "title": true,
        "randomx": {
            "init": -1,
            "init-avx2": -1,
            "mode": if ["fast", "light", "auto"].contains(&c.randomx_mode.as_str()) { c.randomx_mode.as_str() } else { "auto" },
            "1gb-pages": false,
            "rdmsr": false,
            "wrmsr": false,
            "cache_qos": false,
            "numa": true,
            "scratchpad_prefetch_mode": 1
        },
        "cpu": {
            "enabled": true,
            "huge-pages": true,
            "huge-pages-jit": false,
            "hw-aes": null,
            "priority": c.cpu.priority,
            "memory-pool": false,
            "yield": c.cpu.yield_cpu,
            "max-threads-hint": c.cpu.max_threads_hint,
            "asm": true,
            "argon2-impl": null
        },
        "opencl": { "enabled": false },
        "cuda": { "enabled": false },
        "donate-level": 1,
        "donate-over-proxy": 1,
        "log-file": null,
        "pools": pools,
        "print-time": 60,
        "health-print-time": 60,
        "dmi": false,
        "retries": 5,
        "retry-pause": 5,
        "syslog": false,
        "tls": { "enabled": false },
        "user-agent": null,
        "verbose": 0,
        "watch": false,
        "pause-on-battery": false,
        "pause-on-active": false
    }))
}

/// Estatísticas lidas da API do XMRig (`/2/summary`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct XmrigSummary {
    pub version: Option<String>,
    pub uptime_s: u64,
    pub hashrate_10s: Option<f64>,
    pub hashrate_60s: Option<f64>,
    pub hashrate_15m: Option<f64>,
    pub hashrate_highest: Option<f64>,
    pub shares_good: u64,
    pub shares_total: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub pool: Option<String>,
    pub pool_uptime_s: u64,
    pub ping_ms: Option<u64>,
    pub failures: u64,
    pub tls: Option<String>,
    pub diff_current: Option<u64>,
    pub paused: bool,
    pub algo: Option<String>,
    pub hugepages: Option<(u64, u64)>,
    pub threads: Option<u64>,
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

pub fn parse_summary(v: &Value) -> XmrigSummary {
    let total = &v["hashrate"]["total"];
    let conn = &v["connection"];
    let pool = conn["pool"].as_str().filter(|s| !s.is_empty()).map(String::from);
    XmrigSummary {
        version: v["version"].as_str().map(String::from),
        uptime_s: v["uptime"].as_u64().unwrap_or(0),
        hashrate_10s: f(&total[0]),
        hashrate_60s: f(&total[1]),
        hashrate_15m: f(&total[2]),
        hashrate_highest: f(&v["hashrate"]["highest"]),
        shares_good: v["results"]["shares_good"].as_u64().unwrap_or(0),
        shares_total: v["results"]["shares_total"].as_u64().unwrap_or(0),
        accepted: conn["accepted"].as_u64().unwrap_or(0),
        rejected: conn["rejected"].as_u64().unwrap_or(0),
        pool,
        pool_uptime_s: conn["uptime"].as_u64().unwrap_or(0),
        ping_ms: conn["ping"].as_u64(),
        failures: conn["failures"].as_u64().unwrap_or(0),
        tls: conn["tls"].as_str().map(String::from),
        diff_current: v["results"]["diff_current"].as_u64(),
        paused: v["paused"].as_bool().unwrap_or(false),
        algo: v["algo"].as_str().map(String::from),
        hugepages: v["hugepages"].as_array().and_then(|a| Some((a.first()?.as_u64()?, a.get(1)?.as_u64()?))),
        threads: v["cpu"]["threads"].as_u64().or_else(|| v["hashrate"]["threads"].as_array().map(|a| a.len() as u64)),
    }
}

#[derive(Clone)]
pub struct XmrigApi {
    base: String,
    token: String,
    http: reqwest::Client,
}

impl XmrigApi {
    pub fn new(port: u16, token: &str) -> Self {
        Self {
            base: format!("http://127.0.0.1:{port}"),
            token: token.into(),
            http: reqwest::Client::builder().timeout(Duration::from_secs(3)).no_proxy().build().expect("cliente"),
        }
    }

    pub async fn summary(&self) -> MResult<XmrigSummary> {
        let v: Value = self.http.get(format!("{}/2/summary", self.base)).bearer_auth(&self.token).send().await?.error_for_status()?.json().await?;
        Ok(parse_summary(&v))
    }

    async fn rpc(&self, method: &str) -> MResult<()> {
        let body = json!({ "method": method, "id": 1, "jsonrpc": "2.0" });
        let r: Value = self.http.post(format!("{}/json_rpc", self.base)).bearer_auth(&self.token).json(&body).send().await?.error_for_status()?.json().await?;
        if r.get("error").map(|e| !e.is_null()).unwrap_or(false) {
            return err(format!("XMRig recusou '{method}': {}", r["error"]));
        }
        Ok(())
    }

    pub async fn pause(&self) -> MResult<()> {
        self.rpc("pause").await
    }
    pub async fn resume(&self) -> MResult<()> {
        self.rpc("resume").await
    }
}

/// Porta TCP livre em 127.0.0.1 para a API local do minerador.
pub fn free_local_port() -> MResult<u16> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chm_core::catalog::PoolServer;

    fn pool() -> Pool {
        Pool {
            id: "p".into(),
            coin: "monero".into(),
            name: "P".into(),
            kind: PoolKind::Pool,
            website: "https://x".into(),
            servers: vec![
                PoolServer { host: "a.example".into(), port: 3333, tls: false, description: "".into(), region: None },
                PoolServer { host: "b.example".into(), port: 443, tls: true, description: "".into(), region: None },
            ],
            fee_percent: Some(1.0),
            fee_source: "".into(),
            min_payout: None,
            payout_scheme: "".into(),
            api: None,
            notes: vec![],
            verified_at: "".into(),
            beginner_summary: "".into(),
            custom: false,
        }
    }

    fn cfg() -> XmrigRunConfig {
        XmrigRunConfig {
            algorithm: "rx/0".into(),
            pool: pool(),
            server_index: 1,
            wallet: "4ADDR".into(),
            worker: "pc-1".into(),
            pool_password: None,
            cpu: CpuParams { max_threads_hint: 50, priority: 1, yield_cpu: true },
            api_port: 12345,
            api_token: "tok".into(),
            randomx_mode: "light".into(),
        }
    }

    #[test]
    fn randomx_mode_by_free_memory() {
        assert_eq!(choose_randomx_mode(4000), "fast");
        assert_eq!(choose_randomx_mode(2289), "light");
        assert_eq!(build_config(&cfg()).unwrap()["randomx"]["mode"], "light");
    }

    #[test]
    fn config_is_safe_and_ordered() {
        let v = build_config(&cfg()).unwrap();
        assert_eq!(v["pools"][0]["url"], "b.example:443");
        assert_eq!(v["pools"][0]["tls"], true);
        assert_eq!(v["pools"][1]["url"], "a.example:3333", "servidor reserva");
        assert_eq!(v["http"]["host"], "127.0.0.1", "API só local");
        assert_eq!(v["background"], false, "nunca em modo oculto");
        assert_eq!(v["cpu"]["max-threads-hint"], 50);
        assert_eq!(v["randomx"]["wrmsr"], false, "sem driver MSR");
    }

    #[test]
    fn rejects_injection_in_worker() {
        let mut c = cfg();
        c.worker = "x\" --background".into();
        assert!(build_config(&c).is_err());
    }

    #[test]
    fn parses_real_summary_shape() {
        let v = serde_json::json!({
            "version": "6.27.0", "uptime": 120, "paused": false, "algo": "rx/0",
            "hashrate": {"total": [1500.5, 1480.0, null], "highest": 1600.2},
            "results": {"shares_good": 3, "shares_total": 4, "diff_current": 75000},
            "connection": {"pool": "pool.supportxmr.com:3333", "uptime": 110, "ping": 40, "failures": 0, "accepted": 3, "rejected": 1, "tls": null},
            "hugepages": [0, 1168]
        });
        let s = parse_summary(&v);
        assert_eq!(s.hashrate_10s, Some(1500.5));
        assert_eq!(s.hashrate_15m, None);
        assert_eq!(s.rejected, 1);
        assert_eq!(s.pool.as_deref(), Some("pool.supportxmr.com:3333"));
        assert_eq!(s.hugepages, Some((0, 1168)));
    }
}
