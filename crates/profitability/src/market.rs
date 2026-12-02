//! Dados externos (cotação e rede) com fonte, horário, unidade e cache.
//!
//! Se todas as fontes falharem, o último valor em cache é devolvido marcado
//! como desatualizado (`stale = true`). Se nem cache existir, o campo fica `None`
//! e o motivo é informado em `errors`.

use chm_storage::Db;
use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataPoint<T> {
    pub value: T,
    pub source: String,
    pub fetched_at: String,
    pub unit: String,
    /// true quando veio do cache porque a atualização falhou.
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PriceData {
    pub brl: Option<f64>,
    pub usd: Option<f64>,
    pub eur: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NetworkData {
    pub difficulty: f64,
    pub height: u64,
    /// Recompensa do último bloco, na moeda.
    pub block_reward: f64,
    /// Hashrate estimado da rede (H/s) = dificuldade / tempo de bloco.
    pub network_hashrate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSnapshot {
    pub coin: String,
    pub price: Option<DataPoint<PriceData>>,
    pub network: Option<DataPoint<NetworkData>>,
    pub errors: Vec<String>,
}

pub struct MarketService {
    db: Arc<Db>,
    http: reqwest::Client,
}

const UA: &str = "CryptoMinerHub/1.0 (+desktop)";

impl MarketService {
    pub fn new(db: Arc<Db>) -> Self {
        let http = reqwest::Client::builder().user_agent(UA).timeout(Duration::from_secs(15)).build().expect("cliente HTTP");
        Self { db, http }
    }

    async fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T, String> {
        let r = self.http.get(url).send().await.map_err(|e| format!("{url}: {e}"))?;
        if !r.status().is_success() {
            return Err(format!("{url}: HTTP {}", r.status()));
        }
        r.json::<T>().await.map_err(|e| format!("{url}: resposta inesperada ({e})"))
    }

    /// Somente Monero tem fontes implementadas nesta versão.
    pub async fn snapshot(&self, coin: &str, max_age: Duration) -> MarketSnapshot {
        let mut errors = vec![];
        let price = self.cached_or_fetch(&format!("price:{coin}"), max_age, &mut errors, || self.fetch_price(coin)).await;
        let network = self.cached_or_fetch(&format!("network:{coin}"), max_age, &mut errors, || self.fetch_network(coin)).await;
        MarketSnapshot { coin: coin.into(), price, network, errors }
    }

    async fn cached_or_fetch<T, F, Fut>(&self, key: &str, max_age: Duration, errors: &mut Vec<String>, fetch: F) -> Option<DataPoint<T>>
    where
        T: Serialize + DeserializeOwned + Clone,
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<DataPoint<T>, Vec<String>>>,
    {
        let cached: Option<DataPoint<T>> = self
            .db
            .cache_get(key)
            .ok()
            .flatten()
            .and_then(|(json, _, _)| serde_json::from_str::<DataPoint<T>>(&json).ok());
        if let Some(c) = &cached {
            if let Ok(t) = DateTime::parse_from_rfc3339(&c.fetched_at) {
                let age = Utc::now().signed_duration_since(t.with_timezone(&Utc));
                if age.to_std().map(|a| a < max_age).unwrap_or(false) {
                    return cached;
                }
            }
        }
        match fetch().await {
            Ok(dp) => {
                if let Ok(json) = serde_json::to_string(&dp) {
                    let _ = self.db.cache_put(key, &json, &dp.source);
                }
                Some(dp)
            }
            Err(errs) => {
                errors.extend(errs);
                cached.map(|mut c| {
                    c.stale = true;
                    c
                })
            }
        }
    }

    async fn fetch_price(&self, coin: &str) -> Result<DataPoint<PriceData>, Vec<String>> {
        if coin != "monero" {
            return Err(vec![format!("Sem fonte de cotação para '{coin}'.")]);
        }
        let mut errs = vec![];
        #[derive(Deserialize)]
        struct Cg {
            monero: CgInner,
        }
        #[derive(Deserialize)]
        struct CgInner {
            brl: Option<f64>,
            usd: Option<f64>,
            eur: Option<f64>,
        }
        match self
            .get_json::<Cg>("https://api.coingecko.com/api/v3/simple/price?ids=monero&vs_currencies=brl,usd,eur&include_last_updated_at=true")
            .await
        {
            Ok(v) => {
                return Ok(DataPoint {
                    value: PriceData { brl: v.monero.brl, usd: v.monero.usd, eur: v.monero.eur },
                    source: "CoinGecko (api.coingecko.com)".into(),
                    fetched_at: Utc::now().to_rfc3339(),
                    unit: "preço de 1 XMR".into(),
                    stale: false,
                })
            }
            Err(e) => errs.push(e),
        }
        // Alternativa: Kraken (USD/EUR) + câmbio do BCE via Frankfurter (BRL).
        let kraken: Result<serde_json::Value, String> = self.get_json("https://api.kraken.com/0/public/Ticker?pair=XMRUSD,XMREUR").await;
        match kraken {
            Ok(v) => {
                let last = |pair: &str| -> Option<f64> { v["result"][pair]["c"][0].as_str().and_then(|s| s.parse().ok()) };
                let usd = last("XXMRZUSD");
                let eur = last("XXMRZEUR");
                let mut brl = None;
                let mut src = "Kraken (api.kraken.com)".to_string();
                if let Some(u) = usd {
                    if let Ok(fx) = self.get_json::<serde_json::Value>("https://api.frankfurter.dev/v1/latest?base=USD&symbols=BRL").await {
                        brl = fx["rates"]["BRL"].as_f64().map(|r| r * u);
                        src.push_str(" + câmbio BCE (Frankfurter)");
                    }
                }
                if usd.is_some() || eur.is_some() {
                    return Ok(DataPoint { value: PriceData { brl, usd, eur }, source: src, fetched_at: Utc::now().to_rfc3339(), unit: "preço de 1 XMR".into(), stale: false });
                }
                errs.push("Kraken: resposta sem cotação".into());
            }
            Err(e) => errs.push(e),
        }
        Err(errs)
    }

    async fn fetch_network(&self, coin: &str) -> Result<DataPoint<NetworkData>, Vec<String>> {
        if coin != "monero" {
            return Err(vec![format!("Sem fonte de dados de rede para '{coin}'.")]);
        }
        #[derive(Deserialize)]
        struct Net {
            difficulty: f64,
            height: u64,
            value: Option<f64>,
        }
        let mut errs = vec![];
        let mk = |n: Net, src: &str| -> Option<DataPoint<NetworkData>> {
            let reward = n.value? / 1e12;
            if n.difficulty <= 0.0 || reward <= 0.0 {
                return None;
            }
            Some(DataPoint {
                value: NetworkData { difficulty: n.difficulty, height: n.height, block_reward: reward, network_hashrate: n.difficulty / 120.0 },
                source: src.into(),
                fetched_at: Utc::now().to_rfc3339(),
                unit: "dificuldade (hashes por bloco); recompensa em XMR".into(),
                stale: false,
            })
        };
        match self.get_json::<Net>("https://supportxmr.com/api/network/stats").await {
            Ok(n) => {
                if let Some(dp) = mk(n, "SupportXMR (supportxmr.com/api/network/stats)") {
                    return Ok(dp);
                }
                errs.push("SupportXMR: dados de rede incompletos".into());
            }
            Err(e) => errs.push(e),
        }
        match self.get_json::<serde_json::Value>("https://api.moneroocean.stream/network/stats").await {
            Ok(v) => {
                if let Ok(n) = serde_json::from_value::<Net>(v["18081"].clone()) {
                    if let Some(dp) = mk(n, "MoneroOcean (api.moneroocean.stream/network/stats)") {
                        return Ok(dp);
                    }
                }
                errs.push("MoneroOcean: dados de rede incompletos".into());
            }
            Err(e) => errs.push(e),
        }
        Err(errs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Consulta as APIs reais (requer internet).
    #[tokio::test]
    async fn live_snapshot_and_cache() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let m = MarketService::new(db.clone());
        let s = m.snapshot("monero", Duration::from_secs(300)).await;
        println!("{}", serde_json::to_string_pretty(&s).unwrap());
        let net = s.network.expect("dados de rede");
        assert!(net.value.difficulty > 1e9);
        assert!(net.value.block_reward > 0.5 && net.value.block_reward < 5.0);
        let price = s.price.expect("cotação");
        assert!(price.value.usd.unwrap_or(0.0) > 0.0);
        // Segunda chamada deve vir do cache (mesmo horário de busca).
        let s2 = m.snapshot("monero", Duration::from_secs(300)).await;
        assert_eq!(s2.network.unwrap().fetched_at, net.fetched_at);
    }

    #[tokio::test]
    async fn unknown_coin_reports_errors() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let s = MarketService::new(db).snapshot("naoexiste", Duration::from_secs(1)).await;
        assert!(s.price.is_none() && s.network.is_none());
        assert!(!s.errors.is_empty());
    }
}
