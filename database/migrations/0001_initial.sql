-- CryptoMiner Hub - esquema inicial (versão 1)
-- Nunca armazene frases-semente ou chaves privadas neste banco.

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS wallets (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    coin       TEXT NOT NULL,
    network    TEXT NOT NULL,
    address    TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (coin, address)
);

CREATE TABLE IF NOT EXISTS custom_pools (
    id         TEXT PRIMARY KEY,
    json       TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at       TEXT NOT NULL,
    ended_at         TEXT,
    coin             TEXT NOT NULL,
    algorithm        TEXT NOT NULL,
    miner            TEXT NOT NULL,
    miner_version    TEXT NOT NULL,
    pool_id          TEXT NOT NULL,
    pool_host        TEXT NOT NULL,
    wallet_id        INTEGER,
    profile          TEXT NOT NULL,
    avg_hashrate     REAL,
    max_hashrate     REAL,
    shares_accepted  INTEGER NOT NULL DEFAULT 0,
    shares_rejected  INTEGER NOT NULL DEFAULT 0,
    shares_invalid   INTEGER NOT NULL DEFAULT 0,
    failures         INTEGER NOT NULL DEFAULT 0,
    max_temp_c       REAL,
    energy_kwh       REAL,
    estimated_coin   REAL,
    end_reason       TEXT
);

CREATE TABLE IF NOT EXISTS samples (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id   INTEGER REFERENCES sessions(id) ON DELETE CASCADE,
    ts           TEXT NOT NULL,
    hashrate     REAL,
    cpu_usage    REAL,
    cpu_temp_c   REAL,
    gpu_usage    REAL,
    gpu_temp_c   REAL,
    power_w      REAL,
    mem_used_mb  INTEGER
);
CREATE INDEX IF NOT EXISTS idx_samples_ts ON samples(ts);
CREATE INDEX IF NOT EXISTS idx_samples_session ON samples(session_id);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    ts         TEXT NOT NULL,
    level      TEXT NOT NULL,
    kind       TEXT NOT NULL,
    message    TEXT NOT NULL,
    session_id INTEGER
);
CREATE INDEX IF NOT EXISTS idx_events_ts ON events(ts);

CREATE TABLE IF NOT EXISTS devices (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    token_hash   TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    last_seen_at TEXT,
    revoked_at   TEXT
);

CREATE TABLE IF NOT EXISTS market_cache (
    key        TEXT PRIMARY KEY,
    json       TEXT NOT NULL,
    source     TEXT NOT NULL,
    fetched_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS pool_payments (
    pool_id   TEXT NOT NULL,
    address   TEXT NOT NULL,
    ts        TEXT NOT NULL,
    amount    REAL NOT NULL,
    tx_hash   TEXT NOT NULL,
    PRIMARY KEY (pool_id, tx_hash)
);

CREATE TABLE IF NOT EXISTS benchmarks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts          TEXT NOT NULL,
    miner       TEXT NOT NULL,
    version     TEXT NOT NULL,
    algorithm   TEXT NOT NULL,
    threads_pct INTEGER NOT NULL,
    hashrate    REAL NOT NULL
);
