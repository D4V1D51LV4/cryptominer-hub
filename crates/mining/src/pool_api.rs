//! Consultas às APIs públicas das pools (valores REGISTRADOS pela pool).
//! Suporte atual: software "nodejs-pool" (SupportXMR, MoneroOcean).

use crate::{err, MResult};
use chm_core::catalog::Pool;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolMinerStats {
    pub pool_id: String,
    /// Hashrate que a POOL enxerga (H/s).
    pub pool_hashrate: Option<f64>,
    pub amount_due: f64,
    pub amount_paid: f64,
    pub valid_shares: Option<u64>,
    pub invalid_shares: Option<u64>,
    pub last_share_at: Option<String>,
    pub min_payout: Option<f64>,
    pub source: String,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolPayment {
    pub ts: String,
    pub amount: f64,
    pub tx_hash: String,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("CryptoMinerHub/1.0").timeout(Duration::from_secs(15)).build().expect("cliente")
}

fn ts(secs: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(secs, 0).map(|d| d.to_rfc3339())
}

pub async fn miner_stats(pool: &Pool, address: &str, decimals: u32) -> MResult<PoolMinerStats> {
    let Some(api) = &pool.api else { return err(format!("A pool {} não tem consulta automática de recompensas. Consulte o site: {}", pool.name, pool.website)) };
    if api.kind != "nodejs-pool" {
        return err("tipo de API de pool não suportado");
    }
    if !address.chars().all(|c| c.is_ascii_alphanumeric()) {
        return err("endereço inválido");
    }
    let unit = 10f64.powi(decimals as i32);
    let url = format!("{}/miner/{}/stats", api.base_url.trim_end_matches('/'), address);
    let v: serde_json::Value = client().get(&url).send().await?.error_for_status()?.json().await?;
    Ok(PoolMinerStats {
        pool_id: pool.id.clone(),
        pool_hashrate: v["hash"].as_f64(),
        amount_due: v["amtDue"].as_f64().unwrap_or(0.0) / unit,
        amount_paid: v["amtPaid"].as_f64().unwrap_or(0.0) / unit,
        valid_shares: v["validShares"].as_u64(),
        invalid_shares: v["invalidShares"].as_u64(),
        last_share_at: v["lastHash"].as_i64().filter(|x| *x > 0).and_then(ts),
        min_payout: pool.min_payout,
        source: format!("{} ({})", pool.name, api.base_url),
        fetched_at: chrono::Utc::now().to_rfc3339(),
    })
}

pub async fn payments(pool: &Pool, address: &str, decimals: u32) -> MResult<Vec<PoolPayment>> {
    let Some(api) = &pool.api else { return Ok(vec![]) };
    if api.kind != "nodejs-pool" || !address.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(vec![]);
    }
    let unit = 10f64.powi(decimals as i32);
    let url = format!("{}/miner/{}/payments?page=0&limit=50", api.base_url.trim_end_matches('/'), address);
    let v: serde_json::Value = client().get(&url).send().await?.error_for_status()?.json().await?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some(PoolPayment {
                        ts: ts(p["ts"].as_i64()?)?,
                        amount: p["amount"].as_f64()? / unit,
                        tx_hash: p["txnHash"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Teste de conexão: resolve o nome e abre conexão TCP medindo a latência.
/// Não envia carteira nem inicia mineração.
pub async fn test_connection(host: &str, port: u16) -> MResult<u64> {
    chm_core::validate::hostname(host).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
    let start = std::time::Instant::now();
    match tokio::time::timeout(Duration::from_secs(8), tokio::net::TcpStream::connect((host, port))).await {
        Ok(Ok(_)) => Ok(start.elapsed().as_millis() as u64),
        Ok(Err(e)) => err(format!("Não foi possível conectar a {host}:{port}: {e}")),
        Err(_) => err(format!("Tempo esgotado ao conectar a {host}:{port}.")),
    }
}
