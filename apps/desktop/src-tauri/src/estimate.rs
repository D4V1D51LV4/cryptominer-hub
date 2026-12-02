//! Estimativas ao vivo. SEMPRE rotuladas como projeção calculada pelo aplicativo.

use crate::state::AppState;
use chm_mining::MiningSnapshot;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub struct LiveEstimate {
    pub kind: &'static str,
    pub hashrate_used: f64,
    pub coin_per_day: f64,
    pub symbol: String,
    pub currency: String,
    pub fiat_per_day: Option<f64>,
    pub energy_cost_day: Option<f64>,
    pub result_day: Option<f64>,
    pub pool_fee_percent: Option<f64>,
    pub miner_fee_percent: f64,
    pub price_source: Option<String>,
    pub network_source: Option<String>,
    pub data_updated_at: Option<String>,
    pub stale: bool,
    pub note: String,
}

fn price_in(m: &chm_profitability::PriceData, cur: &str) -> Option<f64> {
    match cur {
        "USD" => m.usd,
        "EUR" => m.eur,
        _ => m.brl,
    }
}

pub fn live_estimate(st: &AppState, hashrate: f64, pool_id: Option<&str>) -> Option<LiveEstimate> {
    let market = st.market_cache.read().unwrap().clone()?;
    let net = market.network.as_ref()?;
    let s = st.settings();
    let cat = st.full_catalog();
    let pool_fee = pool_id.and_then(|p| cat.pool(p)).and_then(|p| p.fee_percent);
    let miner_fee = cat.miner("xmrig").map(|m| m.dev_fee_percent).unwrap_or(1.0);
    let fees = (pool_fee.unwrap_or(0.0) + miner_fee) / 100.0;
    let hours = s.energy.hours_per_day;
    let coin_day = hashrate * hours * 3600.0 / net.value.difficulty * net.value.block_reward * (1.0 - fees);
    let price = market.price.as_ref().and_then(|p| price_in(&p.value, &s.energy.currency));
    let fiat = price.map(|p| coin_day * p);
    let energy = match (s.energy.watts, s.energy.tariff_per_kwh) {
        (Some(w), Some(t)) => Some(w / 1000.0 * hours * t),
        _ => None,
    };
    Some(LiveEstimate {
        kind: "ESTIMATIVA",
        hashrate_used: hashrate,
        coin_per_day: coin_day,
        symbol: "XMR".into(),
        currency: s.energy.currency.clone(),
        fiat_per_day: fiat,
        energy_cost_day: energy,
        result_day: match (fiat, energy) {
            (Some(f), Some(e)) => Some(f - e),
            (Some(f), None) => Some(f),
            _ => None,
        },
        pool_fee_percent: pool_fee,
        miner_fee_percent: miner_fee,
        price_source: market.price.as_ref().map(|p| p.source.clone()),
        network_source: Some(net.source.clone()),
        data_updated_at: Some(net.fetched_at.clone()),
        stale: net.stale || market.price.as_ref().map(|p| p.stale).unwrap_or(true),
        note: if energy.is_none() {
            "Projeção sem custo de energia (informe potência e tarifa na Calculadora). Não é pagamento.".into()
        } else {
            "Projeção calculada pelo aplicativo com dados atuais da rede. Não é pagamento.".into()
        },
    })
}

pub fn session_estimate(st: &AppState, avg: f64, secs: f64) -> (Option<f64>, Option<f64>) {
    let net = st.market_cache.read().unwrap().as_ref().and_then(|m| m.network.clone());
    let s = st.settings();
    let miner_fee = 1.0;
    let pool_fee = s.active_pool_id.as_deref().and_then(|p| st.full_catalog().pool(p).and_then(|p| p.fee_percent)).unwrap_or(0.0);
    let coin = net.map(|n| avg * secs / n.value.difficulty * n.value.block_reward * (1.0 - (miner_fee + pool_fee) / 100.0));
    let kwh = s.energy.watts.map(|w| w * secs / 3600.0 / 1000.0);
    (coin, kwh)
}

/// Snapshot + estimativa ao vivo (separada e rotulada).
pub fn enrich(st: &AppState, snap: &MiningSnapshot) -> Value {
    let mut v = serde_json::to_value(snap).unwrap_or_default();
    let h = snap.stats.as_ref().and_then(|s| s.hashrate_60s.or(s.hashrate_10s)).filter(|h| *h > 0.0);
    let pool = snap.run.as_ref().map(|r| r.pool_id.clone());
    if let Some(h) = h {
        if let Some(e) = live_estimate(st, h, pool.as_deref()) {
            v["estimate"] = serde_json::to_value(e).unwrap_or_default();
        }
    }
    v["computer_name"] = Value::String(sysinfo::System::host_name().unwrap_or_default());
    v
}
