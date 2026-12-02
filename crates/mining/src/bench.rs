//! Medição de desempenho OFFLINE com o benchmark embutido do XMRig.
//!
//! Não conecta a nenhuma pool e não gera ganhos: serve apenas para medir a
//! taxa de hash real deste computador com o perfil escolhido.

use crate::installer::InstalledMiner;
use crate::process::{new_log_buffer, MinerProcess};
use crate::xmrig::{free_local_port, XmrigApi};
use crate::{err, MResult};
use chm_core::profile::CpuParams;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchResult {
    pub hashrate: f64,
    pub samples: Vec<f64>,
    pub seconds: u64,
    pub threads: Option<u64>,
    pub miner_version: String,
    pub threads_hint_percent: u8,
}

pub async fn run(miner: &InstalledMiner, cpu: &CpuParams, work_dir: &Path, max_seconds: u64, progress: impl Fn(String)) -> MResult<BenchResult> {
    let h = chm_security::sha256_file(&miner.executable).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
    if h != miner.executable_sha256 {
        return err("Executável do minerador alterado após a instalação; reinstale-o.");
    }
    std::fs::create_dir_all(work_dir)?;
    let port = free_local_port()?;
    let token = chm_security::random_token(24);
    let cfg = json!({
        "http": { "enabled": true, "host": "127.0.0.1", "port": port, "access-token": token, "restricted": true },
        "background": false, "colors": false,
        "randomx": { "mode": "auto", "1gb-pages": false, "rdmsr": false, "wrmsr": false },
        "cpu": { "enabled": true, "huge-pages": true, "priority": cpu.priority, "yield": cpu.yield_cpu, "max-threads-hint": cpu.max_threads_hint },
        "opencl": { "enabled": false }, "cuda": { "enabled": false },
        "pools": [], "print-time": 10
    });
    let cfg_path = work_dir.join("xmrig-bench.json");
    std::fs::write(&cfg_path, serde_json::to_string_pretty(&cfg).unwrap())?;
    let logs = new_log_buffer();
    let args = vec!["--config".to_string(), cfg_path.to_string_lossy().to_string(), "--bench=1M".to_string()];
    let mut p = MinerProcess::spawn(&miner.executable, &args, work_dir, logs.clone())?;
    let api = XmrigApi::new(port, &token);
    let start = Instant::now();
    let mut samples = vec![];
    let mut threads = None;
    progress("Preparando o algoritmo (pode levar até 1 minuto)...".into());
    while start.elapsed() < Duration::from_secs(max_seconds) {
        tokio::time::sleep(Duration::from_secs(3)).await;
        if let Some(code) = p.try_exit() {
            if samples.is_empty() {
                let tail: Vec<String> = logs.lock().unwrap().iter().rev().take(6).rev().cloned().collect();
                return err(format!("O benchmark terminou (código {:?}) sem medir o desempenho.\n{}", code, tail.join("\n")));
            }
            break;
        }
        if let Ok(s) = api.summary().await {
            threads = s.threads.or(threads);
            if let Some(h) = s.hashrate_10s.filter(|h| *h > 0.0) {
                samples.push(h);
                progress(format!("Medindo: {h:.0} H/s"));
                if samples.len() >= 8 {
                    break;
                }
            }
        }
    }
    p.terminate(Duration::from_secs(3)).await;
    let _ = std::fs::remove_file(&cfg_path);
    if samples.is_empty() {
        return err("Não foi possível medir o desempenho no tempo disponível.");
    }
    // Descarta as primeiras leituras (aquecimento) quando houver amostras suficientes.
    let used: Vec<f64> = if samples.len() > 4 { samples[samples.len() / 2..].to_vec() } else { samples.clone() };
    let hashrate = used.iter().sum::<f64>() / used.len() as f64;
    Ok(BenchResult {
        hashrate,
        samples,
        seconds: start.elapsed().as_secs(),
        threads,
        miner_version: miner.version.clone(),
        threads_hint_percent: cpu.max_threads_hint,
    })
}
