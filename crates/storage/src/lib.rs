//! Persistência em SQLite com migrações versionadas (`database/migrations`).

use chm_core::settings::AppSettings;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

/// Migrações em ordem. Para evoluir o banco, acrescente um novo arquivo e uma entrada aqui.
const MIGRATIONS: &[(i64, &str)] = &[(1, include_str!("../../../database/migrations/0001_initial.sql"))];

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("banco de dados: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Other(String),
}
pub type SResult<T> = Result<T, StorageError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wallet {
    pub id: i64,
    pub name: String,
    pub coin: String,
    pub network: String,
    pub address: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionRecord {
    pub id: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub coin: String,
    pub algorithm: String,
    pub miner: String,
    pub miner_version: String,
    pub pool_id: String,
    pub pool_host: String,
    pub wallet_id: Option<i64>,
    pub profile: String,
    pub avg_hashrate: Option<f64>,
    pub max_hashrate: Option<f64>,
    pub shares_accepted: i64,
    pub shares_rejected: i64,
    pub shares_invalid: i64,
    pub failures: i64,
    pub max_temp_c: Option<f64>,
    pub energy_kwh: Option<f64>,
    pub estimated_coin: Option<f64>,
    pub end_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Sample {
    pub session_id: Option<i64>,
    pub ts: String,
    pub hashrate: Option<f64>,
    pub cpu_usage: Option<f64>,
    pub cpu_temp_c: Option<f64>,
    pub gpu_usage: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub power_w: Option<f64>,
    pub mem_used_mb: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub id: i64,
    pub ts: String,
    pub level: String,
    pub kind: String,
    pub message: String,
    pub session_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing)]
    pub token_hash: String,
    pub created_at: String,
    pub last_seen_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub pool_id: String,
    pub address: String,
    pub ts: String,
    pub amount: f64,
    pub tx_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Benchmark {
    pub ts: String,
    pub miner: String,
    pub version: String,
    pub algorithm: String,
    pub threads_pct: i64,
    pub hashrate: f64,
}

/// Agregado por período (hora ou dia) para gráficos e relatórios.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bucket {
    pub period: String,
    pub avg_hashrate: Option<f64>,
    pub max_hashrate: Option<f64>,
    pub avg_cpu_usage: Option<f64>,
    pub avg_cpu_temp: Option<f64>,
    pub max_cpu_temp: Option<f64>,
    pub avg_gpu_usage: Option<f64>,
    pub avg_power_w: Option<f64>,
    pub samples: i64,
}

pub struct Db {
    conn: Mutex<Connection>,
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

impl Db {
    pub fn open(path: &Path) -> SResult<Db> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| StorageError::Other(e.to_string()))?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> SResult<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> SResult<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);")?;
        let db = Db { conn: Mutex::new(conn) };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> SResult<()> {
        let mut c = self.conn.lock().unwrap();
        let current: i64 = c.query_row("SELECT COALESCE(MAX(version),0) FROM schema_version", [], |r| r.get(0))?;
        for (v, sql) in MIGRATIONS {
            if *v > current {
                let tx = c.transaction()?;
                tx.execute_batch(sql)?;
                tx.execute("INSERT INTO schema_version(version, applied_at) VALUES (?1, ?2)", params![v, now()])?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    pub fn schema_version(&self) -> SResult<i64> {
        Ok(self.conn.lock().unwrap().query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?)
    }

    // ---------- configurações ----------
    pub fn load_settings(&self) -> SResult<AppSettings> {
        let c = self.conn.lock().unwrap();
        let v: Option<String> = c.query_row("SELECT value FROM settings WHERE key='app'", [], |r| r.get(0)).optional()?;
        Ok(match v {
            Some(s) => serde_json::from_str::<AppSettings>(&s).unwrap_or_default().sanitize(),
            None => AppSettings::default(),
        })
    }

    pub fn save_settings(&self, s: &AppSettings) -> SResult<()> {
        let json = serde_json::to_string(&s.clone().sanitize())?;
        self.conn.lock().unwrap().execute(
            "INSERT INTO settings(key,value) VALUES('app',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn kv_get(&self, key: &str) -> SResult<Option<String>> {
        Ok(self.conn.lock().unwrap().query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get(0)).optional()?)
    }

    pub fn kv_set(&self, key: &str, value: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- carteiras ----------
    pub fn add_wallet(&self, name: &str, coin: &str, network: &str, address: &str) -> SResult<Wallet> {
        let c = self.conn.lock().unwrap();
        let t = now();
        c.execute(
            "INSERT INTO wallets(name,coin,network,address,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",
            params![name, coin, network, address.trim(), t],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => {
                StorageError::Other("Esta carteira já está cadastrada.".into())
            }
            other => other.into(),
        })?;
        let id = c.last_insert_rowid();
        drop(c);
        self.wallet(id)?.ok_or_else(|| StorageError::Other("carteira não encontrada".into()))
    }

    pub fn rename_wallet(&self, id: i64, name: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute("UPDATE wallets SET name=?1, updated_at=?2 WHERE id=?3", params![name, now(), id])?;
        Ok(())
    }

    pub fn delete_wallet(&self, id: i64) -> SResult<()> {
        self.conn.lock().unwrap().execute("DELETE FROM wallets WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn wallet(&self, id: i64) -> SResult<Option<Wallet>> {
        let c = self.conn.lock().unwrap();
        Ok(c.query_row("SELECT id,name,coin,network,address,created_at,updated_at FROM wallets WHERE id=?1", params![id], map_wallet).optional()?)
    }

    pub fn wallets(&self) -> SResult<Vec<Wallet>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id,name,coin,network,address,created_at,updated_at FROM wallets ORDER BY id")?;
        let rows = st.query_map([], map_wallet)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- pools personalizadas ----------
    pub fn save_custom_pool(&self, id: &str, json: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO custom_pools(id,json,created_at) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            params![id, json, now()],
        )?;
        Ok(())
    }
    pub fn delete_custom_pool(&self, id: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute("DELETE FROM custom_pools WHERE id=?1", params![id])?;
        Ok(())
    }
    pub fn custom_pools(&self) -> SResult<Vec<String>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT json FROM custom_pools ORDER BY created_at")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- sessões ----------
    pub fn start_session(&self, s: &SessionRecord) -> SResult<i64> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO sessions(started_at,coin,algorithm,miner,miner_version,pool_id,pool_host,wallet_id,profile) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![s.started_at, s.coin, s.algorithm, s.miner, s.miner_version, s.pool_id, s.pool_host, s.wallet_id, s.profile],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_session(&self, s: &SessionRecord) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE sessions SET ended_at=?1, avg_hashrate=?2, max_hashrate=?3, shares_accepted=?4, shares_rejected=?5, shares_invalid=?6, failures=?7, max_temp_c=?8, energy_kwh=?9, estimated_coin=?10, end_reason=?11 WHERE id=?12",
            params![
                s.ended_at, s.avg_hashrate, s.max_hashrate, s.shares_accepted, s.shares_rejected, s.shares_invalid, s.failures,
                s.max_temp_c, s.energy_kwh, s.estimated_coin, s.end_reason, s.id
            ],
        )?;
        Ok(())
    }

    /// Sessões que ficaram abertas (aplicativo fechado à força) são encerradas na abertura.
    pub fn close_dangling_sessions(&self) -> SResult<usize> {
        Ok(self.conn.lock().unwrap().execute(
            "UPDATE sessions SET ended_at=COALESCE((SELECT MAX(ts) FROM samples WHERE session_id=sessions.id), started_at), end_reason='interrompida (aplicativo fechado inesperadamente)' WHERE ended_at IS NULL",
            [],
        )?)
    }

    pub fn sessions(&self, limit: i64) -> SResult<Vec<SessionRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT id,started_at,ended_at,coin,algorithm,miner,miner_version,pool_id,pool_host,wallet_id,profile,avg_hashrate,max_hashrate,shares_accepted,shares_rejected,shares_invalid,failures,max_temp_c,energy_kwh,estimated_coin,end_reason FROM sessions ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![limit], |r| {
                Ok(SessionRecord {
                    id: r.get(0)?,
                    started_at: r.get(1)?,
                    ended_at: r.get(2)?,
                    coin: r.get(3)?,
                    algorithm: r.get(4)?,
                    miner: r.get(5)?,
                    miner_version: r.get(6)?,
                    pool_id: r.get(7)?,
                    pool_host: r.get(8)?,
                    wallet_id: r.get(9)?,
                    profile: r.get(10)?,
                    avg_hashrate: r.get(11)?,
                    max_hashrate: r.get(12)?,
                    shares_accepted: r.get(13)?,
                    shares_rejected: r.get(14)?,
                    shares_invalid: r.get(15)?,
                    failures: r.get(16)?,
                    max_temp_c: r.get(17)?,
                    energy_kwh: r.get(18)?,
                    estimated_coin: r.get(19)?,
                    end_reason: r.get(20)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- amostras ----------
    pub fn add_sample(&self, s: &Sample) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO samples(session_id,ts,hashrate,cpu_usage,cpu_temp_c,gpu_usage,gpu_temp_c,power_w,mem_used_mb) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![s.session_id, s.ts, s.hashrate, s.cpu_usage, s.cpu_temp_c, s.gpu_usage, s.gpu_temp_c, s.power_w, s.mem_used_mb],
        )?;
        Ok(())
    }

    pub fn samples_since(&self, since: DateTime<Utc>, max: i64) -> SResult<Vec<Sample>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT session_id,ts,hashrate,cpu_usage,cpu_temp_c,gpu_usage,gpu_temp_c,power_w,mem_used_mb FROM samples WHERE ts >= ?1 ORDER BY ts DESC LIMIT ?2",
        )?;
        let mut rows = st
            .query_map(params![since.to_rfc3339(), max], |r| {
                Ok(Sample {
                    session_id: r.get(0)?,
                    ts: r.get(1)?,
                    hashrate: r.get(2)?,
                    cpu_usage: r.get(3)?,
                    cpu_temp_c: r.get(4)?,
                    gpu_usage: r.get(5)?,
                    gpu_temp_c: r.get(6)?,
                    power_w: r.get(7)?,
                    mem_used_mb: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.reverse();
        Ok(rows)
    }

    /// Agrega amostras por hora (`hour`) ou dia (`day`), em horário UTC.
    pub fn buckets(&self, granularity: &str, since: DateTime<Utc>) -> SResult<Vec<Bucket>> {
        let len = if granularity == "day" { 10 } else { 13 };
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(&format!(
            "SELECT substr(ts,1,{len}) AS p, AVG(hashrate), MAX(hashrate), AVG(cpu_usage), AVG(cpu_temp_c), MAX(cpu_temp_c), AVG(gpu_usage), AVG(power_w), COUNT(*) FROM samples WHERE ts >= ?1 GROUP BY p ORDER BY p"
        ))?;
        let rows = st
            .query_map(params![since.to_rfc3339()], |r| {
                Ok(Bucket {
                    period: r.get(0)?,
                    avg_hashrate: r.get(1)?,
                    max_hashrate: r.get(2)?,
                    avg_cpu_usage: r.get(3)?,
                    avg_cpu_temp: r.get(4)?,
                    max_cpu_temp: r.get(5)?,
                    avg_gpu_usage: r.get(6)?,
                    avg_power_w: r.get(7)?,
                    samples: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Mantém o banco enxuto: remove amostras detalhadas antigas.
    pub fn prune_samples(&self, older_than: DateTime<Utc>) -> SResult<usize> {
        Ok(self.conn.lock().unwrap().execute("DELETE FROM samples WHERE ts < ?1", params![older_than.to_rfc3339()])?)
    }

    // ---------- eventos ----------
    pub fn add_event(&self, level: &str, kind: &str, message: &str, session_id: Option<i64>) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO events(ts,level,kind,message,session_id) VALUES(?1,?2,?3,?4,?5)",
            params![now(), level, kind, message, session_id],
        )?;
        Ok(())
    }

    pub fn events(&self, limit: i64) -> SResult<Vec<EventRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id,ts,level,kind,message,session_id FROM events ORDER BY id DESC LIMIT ?1")?;
        let rows = st
            .query_map(params![limit], |r| {
                Ok(EventRecord { id: r.get(0)?, ts: r.get(1)?, level: r.get(2)?, kind: r.get(3)?, message: r.get(4)?, session_id: r.get(5)? })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- dispositivos pareados ----------
    pub fn add_device(&self, id: &str, name: &str, token_hash: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO devices(id,name,token_hash,created_at) VALUES(?1,?2,?3,?4)",
            params![id, name, token_hash, now()],
        )?;
        Ok(())
    }

    pub fn devices(&self) -> SResult<Vec<Device>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id,name,token_hash,created_at,last_seen_at,revoked_at FROM devices ORDER BY created_at DESC")?;
        let rows = st
            .query_map([], |r| {
                Ok(Device { id: r.get(0)?, name: r.get(1)?, token_hash: r.get(2)?, created_at: r.get(3)?, last_seen_at: r.get(4)?, revoked_at: r.get(5)? })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn active_device(&self, id: &str) -> SResult<Option<Device>> {
        Ok(self.devices()?.into_iter().find(|d| d.id == id && d.revoked_at.is_none()))
    }

    pub fn touch_device(&self, id: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute("UPDATE devices SET last_seen_at=?1 WHERE id=?2", params![now(), id])?;
        Ok(())
    }

    pub fn revoke_device(&self, id: &str) -> SResult<bool> {
        let n = self.conn.lock().unwrap().execute(
            "UPDATE devices SET revoked_at=?1 WHERE id=?2 AND revoked_at IS NULL",
            params![now(), id],
        )?;
        Ok(n > 0)
    }

    // ---------- cache de mercado ----------
    pub fn cache_put(&self, key: &str, json: &str, source: &str) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO market_cache(key,json,source,fetched_at) VALUES(?1,?2,?3,?4) ON CONFLICT(key) DO UPDATE SET json=excluded.json, source=excluded.source, fetched_at=excluded.fetched_at",
            params![key, json, source, now()],
        )?;
        Ok(())
    }

    pub fn cache_get(&self, key: &str) -> SResult<Option<(String, String, String)>> {
        Ok(self
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT json,source,fetched_at FROM market_cache WHERE key=?1", params![key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?)
    }

    // ---------- pagamentos informados pela pool ----------
    pub fn upsert_payments(&self, list: &[Payment]) -> SResult<()> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        for p in list {
            tx.execute(
                "INSERT OR IGNORE INTO pool_payments(pool_id,address,ts,amount,tx_hash) VALUES(?1,?2,?3,?4,?5)",
                params![p.pool_id, p.address, p.ts, p.amount, p.tx_hash],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn payments(&self, address: Option<&str>) -> SResult<Vec<Payment>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT pool_id,address,ts,amount,tx_hash FROM pool_payments WHERE (?1 IS NULL OR address=?1) ORDER BY ts DESC")?;
        let rows = st
            .query_map(params![address], |r| Ok(Payment { pool_id: r.get(0)?, address: r.get(1)?, ts: r.get(2)?, amount: r.get(3)?, tx_hash: r.get(4)? }))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- benchmarks ----------
    pub fn add_benchmark(&self, b: &Benchmark) -> SResult<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO benchmarks(ts,miner,version,algorithm,threads_pct,hashrate) VALUES(?1,?2,?3,?4,?5,?6)",
            params![b.ts, b.miner, b.version, b.algorithm, b.threads_pct, b.hashrate],
        )?;
        Ok(())
    }

    pub fn latest_benchmark(&self, algorithm: &str) -> SResult<Option<Benchmark>> {
        Ok(self
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT ts,miner,version,algorithm,threads_pct,hashrate FROM benchmarks WHERE algorithm=?1 ORDER BY id DESC LIMIT 1",
                params![algorithm],
                |r| Ok(Benchmark { ts: r.get(0)?, miner: r.get(1)?, version: r.get(2)?, algorithm: r.get(3)?, threads_pct: r.get(4)?, hashrate: r.get(5)? }),
            )
            .optional()?)
    }
}

fn map_wallet(r: &rusqlite::Row) -> rusqlite::Result<Wallet> {
    Ok(Wallet { id: r.get(0)?, name: r.get(1)?, coin: r.get(2)?, network: r.get(3)?, address: r.get(4)?, created_at: r.get(5)?, updated_at: r.get(6)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_and_settings_persist_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.db");
        {
            let db = Db::open(&p).unwrap();
            assert_eq!(db.schema_version().unwrap(), 1);
            let mut s = db.load_settings().unwrap();
            assert!(!s.first_run_done);
            s.first_run_done = true;
            s.worker_name = "pc-sala".into();
            db.save_settings(&s).unwrap();
        }
        let db = Db::open(&p).unwrap();
        let s = db.load_settings().unwrap();
        assert!(s.first_run_done);
        assert_eq!(s.worker_name, "pc-sala");
        assert_eq!(db.schema_version().unwrap(), 1, "migração não reaplicada");
    }

    #[test]
    fn wallets_crud_and_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let w = db.add_wallet("Principal", "monero", "mainnet", " 4abc ").unwrap();
        assert_eq!(w.address, "4abc");
        assert!(db.add_wallet("Dup", "monero", "mainnet", "4abc").is_err());
        db.rename_wallet(w.id, "Nova").unwrap();
        assert_eq!(db.wallet(w.id).unwrap().unwrap().name, "Nova");
        db.delete_wallet(w.id).unwrap();
        assert!(db.wallets().unwrap().is_empty());
    }

    #[test]
    fn sessions_samples_buckets() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .start_session(&SessionRecord { started_at: now(), coin: "monero".into(), algorithm: "rx/0".into(), miner: "xmrig".into(), miner_version: "6.27.0".into(), pool_id: "supportxmr".into(), pool_host: "h".into(), profile: "equilibrado".into(), ..Default::default() })
            .unwrap();
        for h in [100.0, 200.0, 300.0] {
            db.add_sample(&Sample { session_id: Some(id), ts: now(), hashrate: Some(h), cpu_usage: Some(50.0), ..Default::default() }).unwrap();
        }
        let b = db.buckets("hour", Utc::now() - chrono::Duration::hours(1)).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].avg_hashrate, Some(200.0));
        assert_eq!(b[0].max_hashrate, Some(300.0));
        assert_eq!(db.close_dangling_sessions().unwrap(), 1);
        assert!(db.sessions(10).unwrap()[0].ended_at.is_some());
    }

    #[test]
    fn devices_revocation() {
        let db = Db::open_in_memory().unwrap();
        db.add_device("d1", "Celular", "hash").unwrap();
        assert!(db.active_device("d1").unwrap().is_some());
        assert!(db.revoke_device("d1").unwrap());
        assert!(db.active_device("d1").unwrap().is_none());
        assert!(!db.revoke_device("d1").unwrap());
        // token_hash nunca é serializado para a interface
        let json = serde_json::to_string(&db.devices().unwrap()).unwrap();
        assert!(!json.contains("hash\""));
    }
}
