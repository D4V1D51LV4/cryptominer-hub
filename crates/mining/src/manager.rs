//! Gerenciador de mineração: máquina de estados, supervisão do processo,
//! proteção térmica e de bateria, histórico e eventos.

use crate::installer::InstalledMiner;
use crate::process::{new_log_buffer, push_log, LogBuffer, MinerProcess};
use crate::xmrig::{build_config, free_local_port, XmrigApi, XmrigRunConfig, XmrigSummary};
use crate::{err, MResult};
use chm_core::catalog::Pool;
use chm_core::profile::{CpuParams, PerformanceProfile};
use chm_core::settings::ThermalSettings;
use chm_hardware::{LiveSample, Sensors, TempReading};
use chm_storage::{Db, Sample, SessionRecord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, watch, Mutex};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MiningState {
    Stopped,
    Starting,
    Connecting,
    Mining,
    Paused,
    Error,
    Disconnected,
}

impl MiningState {
    pub fn label(&self) -> &'static str {
        match self {
            MiningState::Stopped => "Mineração parada",
            MiningState::Starting => "Inicializando",
            MiningState::Connecting => "Conectando",
            MiningState::Mining => "Minerando",
            MiningState::Paused => "Pausada",
            MiningState::Error => "Erro",
            MiningState::Disconnected => "Desconectada",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum PauseReason {
    User,
    Remote,
    Thermal,
    Battery,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartRequest {
    pub miner: InstalledMiner,
    pub coin_id: String,
    pub coin_symbol: String,
    pub algorithm: String,
    pub pool: Pool,
    pub server_index: usize,
    pub wallet_address: String,
    pub wallet_id: Option<i64>,
    pub worker: String,
    pub pool_password: Option<String>,
    pub profile: PerformanceProfile,
    pub cpu: CpuParams,
    /// Pasta onde o arquivo de configuração do minerador é gravado.
    pub work_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunInfo {
    pub miner_id: String,
    pub miner_name: String,
    pub version: String,
    pub executable: String,
    pub pid: u32,
    pub started_at: String,
    pub coin: String,
    pub symbol: String,
    pub algorithm: String,
    pub pool_id: String,
    pub pool_name: String,
    pub pool_url: String,
    pub tls: bool,
    pub worker: String,
    pub wallet_masked: String,
    pub profile: PerformanceProfile,
    pub threads_hint_percent: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MinerStats {
    pub hashrate_10s: Option<f64>,
    pub hashrate_60s: Option<f64>,
    pub hashrate_15m: Option<f64>,
    pub hashrate_session_avg: Option<f64>,
    pub hashrate_max: Option<f64>,
    pub shares_accepted: u64,
    pub shares_rejected: u64,
    pub reject_rate_percent: Option<f64>,
    pub miner_uptime_s: u64,
    pub pool_uptime_s: u64,
    pub pool: Option<String>,
    pub ping_ms: Option<u64>,
    pub pool_failures: u64,
    pub difficulty: Option<u64>,
    pub hugepages: Option<(u64, u64)>,
    pub threads: Option<u64>,
    pub miner_version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ThermalStatus {
    pub protection_enabled: bool,
    pub sensor_available: bool,
    pub temperature_c: Option<f32>,
    pub pause_at_c: Option<f32>,
    pub resume_at_c: Option<f32>,
    pub source: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiningSnapshot {
    pub state: MiningState,
    pub state_label: String,
    pub pause_reasons: Vec<PauseReason>,
    pub last_error: Option<String>,
    pub run: Option<RunInfo>,
    pub stats: Option<MinerStats>,
    pub system: Option<LiveSample>,
    pub thermal: ThermalStatus,
    pub session_id: Option<i64>,
    pub auto_restarts: u32,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MinerEvent {
    Started { miner: String, pool: String },
    Stopped { reason: String },
    Crashed { code: Option<i32>, restarting: bool, message: String },
    PoolConnected { pool: String },
    PoolDisconnected { pool: String },
    Overheat { temperature_c: f32, limit_c: f32 },
    ThermalResumed { temperature_c: f32 },
    BatteryPaused,
    BatteryResumed,
    Paused { reason: PauseReason },
    Resumed,
    HashrateDrop { current: f64, average: f64 },
    SystemResumed,
    Error { message: String },
}

impl MinerEvent {
    pub fn level(&self) -> &'static str {
        match self {
            MinerEvent::Crashed { .. } | MinerEvent::Error { .. } | MinerEvent::Overheat { .. } => "error",
            MinerEvent::PoolDisconnected { .. } | MinerEvent::HashrateDrop { .. } | MinerEvent::BatteryPaused => "warning",
            _ => "info",
        }
    }
    pub fn message(&self) -> String {
        match self {
            MinerEvent::Started { miner, pool } => format!("Mineração iniciada com {miner} na pool {pool}."),
            MinerEvent::Stopped { reason } => format!("Mineração encerrada: {reason}."),
            MinerEvent::Crashed { message, .. } => message.clone(),
            MinerEvent::PoolConnected { pool } => format!("Conectado à pool {pool}."),
            MinerEvent::PoolDisconnected { pool } => format!("Conexão com a pool {pool} perdida. O minerador tentará reconectar."),
            MinerEvent::Overheat { temperature_c, limit_c } => format!("Superaquecimento: {temperature_c:.0} °C (limite {limit_c:.0} °C). Mineração pausada."),
            MinerEvent::ThermalResumed { temperature_c } => format!("Temperatura normalizada ({temperature_c:.0} °C). Mineração retomada."),
            MinerEvent::BatteryPaused => "Notebook na bateria: mineração pausada.".into(),
            MinerEvent::BatteryResumed => "Energia da tomada restabelecida: mineração retomada.".into(),
            MinerEvent::Paused { reason } => format!("Mineração pausada ({reason:?})."),
            MinerEvent::Resumed => "Mineração retomada.".into(),
            MinerEvent::HashrateDrop { current, average } => format!("Queda de desempenho: {current:.0} H/s (média {average:.0} H/s)."),
            MinerEvent::SystemResumed => "O computador voltou da suspensão.".into(),
            MinerEvent::Error { message } => message.clone(),
        }
    }
    pub fn kind(&self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v["kind"].as_str().map(String::from)).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuardSettings {
    pub thermal: ThermalSettings,
    pub stop_on_battery: bool,
    pub auto_restart: bool,
    pub max_restarts: u32,
    pub refresh_ms: u64,
    pub hashrate_drop_percent: f64,
}

impl Default for GuardSettings {
    fn default() -> Self {
        let s = chm_core::settings::AppSettings::default();
        Self {
            thermal: s.thermal,
            stop_on_battery: s.stop_on_battery,
            auto_restart: s.auto_restart_on_crash,
            max_restarts: s.max_auto_restarts,
            refresh_ms: s.refresh_interval_ms,
            hashrate_drop_percent: s.hashrate_drop_alert_percent,
        }
    }
}

/// (hashrate médio H/s, segundos) -> (moeda estimada, kWh estimado)
pub type Estimator = Arc<dyn Fn(f64, f64) -> (Option<f64>, Option<f64>) + Send + Sync>;

#[derive(Default)]
struct Acc {
    sum: f64,
    n: u64,
    max: f64,
    max_temp: Option<f32>,
}

struct Inner {
    proc: Option<MinerProcess>,
    api: Option<XmrigApi>,
    req: Option<StartRequest>,
    run: Option<RunInfo>,
    state: MiningState,
    reasons: BTreeSet<PauseReason>,
    last_error: Option<String>,
    session_id: Option<i64>,
    session: Option<SessionRecord>,
    acc: Acc,
    restarts: u32,
    restart_at: Option<Instant>,
    last_summary: Option<XmrigSummary>,
    was_connected: bool,
    started: Option<Instant>,
    mining_since: Option<Instant>,
    last_sample_write: Option<Instant>,
    last_drop_alert: Option<Instant>,
    api_failures: u32,
}

pub struct MinerManager {
    inner: Mutex<Inner>,
    events: broadcast::Sender<MinerEvent>,
    snap_tx: watch::Sender<MiningSnapshot>,
    logs: LogBuffer,
    db: Arc<Db>,
    sensors: Arc<std::sync::Mutex<Sensors>>,
    guards: RwLock<GuardSettings>,
    estimator: RwLock<Option<Estimator>>,
    last_system: std::sync::Mutex<Option<LiveSample>>,
}

pub fn mask_wallet(a: &str) -> String {
    let a = a.trim();
    if a.len() <= 14 {
        return a.into();
    }
    format!("{}…{}", &a[..6], &a[a.len() - 6..])
}

fn thermal_limits(t: &ThermalSettings, r: &TempReading) -> (Option<f32>, Option<f32>) {
    let pause = t.cpu_pause_c.or(r.critical_celsius.map(|c| c - t.margin_below_critical_c));
    let resume = t.cpu_resume_c.or(pause.map(|p| p - 10.0));
    (pause, resume)
}

impl MinerManager {
    pub fn new(db: Arc<Db>, has_nvidia: bool, guards: GuardSettings) -> Arc<Self> {
        let (events, _) = broadcast::channel(256);
        let (snap_tx, _) = watch::channel(MiningSnapshot {
            state: MiningState::Stopped,
            state_label: MiningState::Stopped.label().into(),
            pause_reasons: vec![],
            last_error: None,
            run: None,
            stats: None,
            system: None,
            thermal: ThermalStatus::default(),
            session_id: None,
            auto_restarts: 0,
            updated_at: chrono::Utc::now().to_rfc3339(),
        });
        let m = Arc::new(Self {
            inner: Mutex::new(Inner {
                proc: None,
                api: None,
                req: None,
                run: None,
                state: MiningState::Stopped,
                reasons: BTreeSet::new(),
                last_error: None,
                session_id: None,
                session: None,
                acc: Acc::default(),
                restarts: 0,
                restart_at: None,
                last_summary: None,
                was_connected: false,
                started: None,
                mining_since: None,
                last_sample_write: None,
                last_drop_alert: None,
                api_failures: 0,
            }),
            events,
            snap_tx,
            logs: new_log_buffer(),
            db,
            sensors: Arc::new(std::sync::Mutex::new(Sensors::new(has_nvidia))),
            guards: RwLock::new(guards),
            estimator: RwLock::new(None),
            last_system: std::sync::Mutex::new(None),
        });
        let weak = Arc::downgrade(&m);
        tokio::spawn(async move {
            let mut last_tick = Instant::now();
            loop {
                let Some(m) = weak.upgrade() else { break };
                let interval = Duration::from_millis(m.guards.read().unwrap().refresh_ms);
                let gap = last_tick.elapsed();
                last_tick = Instant::now();
                if gap > interval * 10 + Duration::from_secs(30) {
                    m.emit(MinerEvent::SystemResumed).await;
                }
                m.tick().await;
                drop(m);
                tokio::time::sleep(interval).await;
            }
        });
        m
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<MinerEvent> {
        self.events.subscribe()
    }
    pub fn subscribe_snapshots(&self) -> watch::Receiver<MiningSnapshot> {
        self.snap_tx.subscribe()
    }
    pub fn snapshot(&self) -> MiningSnapshot {
        self.snap_tx.borrow().clone()
    }
    pub fn logs(&self, max: usize) -> Vec<String> {
        let b = self.logs.lock().unwrap();
        b.iter().rev().take(max).rev().cloned().collect()
    }
    pub fn set_guards(&self, g: GuardSettings) {
        *self.guards.write().unwrap() = g;
    }
    pub fn set_estimator(&self, e: Estimator) {
        *self.estimator.write().unwrap() = Some(e);
    }

    async fn emit(&self, ev: MinerEvent) {
        let sid = self.inner.try_lock().ok().and_then(|i| i.session_id);
        let _ = self.db.add_event(ev.level(), &ev.kind(), &ev.message(), sid);
        let _ = self.events.send(ev);
    }

    fn emit_locked(&self, inner: &Inner, ev: MinerEvent) {
        let _ = self.db.add_event(ev.level(), &ev.kind(), &ev.message(), inner.session_id);
        let _ = self.events.send(ev);
    }

    pub async fn is_running(&self) -> bool {
        self.inner.lock().await.proc.is_some()
    }

    /// Inicia a mineração. Só acontece por ação explícita do usuário (ou do celular pareado).
    pub async fn start(&self, req: StartRequest) -> MResult<()> {
        let mut inner = self.inner.lock().await;
        if inner.proc.is_some() {
            return err("A mineração já está em execução.");
        }
        let g = self.guards.read().unwrap().clone();
        if g.stop_on_battery && chm_hardware::power::read().on_battery == Some(true) {
            return err("O notebook está funcionando na bateria. Conecte à tomada ou desative a opção 'Parar na bateria' nas configurações.");
        }
        inner.restarts = 0;
        inner.reasons.clear();
        self.spawn_locked(&mut inner, req, true)
    }

    fn spawn_locked(&self, inner: &mut Inner, req: StartRequest, new_session: bool) -> MResult<()> {
        // Integridade do executável conferida antes de CADA execução.
        if !req.miner.executable.exists() {
            return err(crate::ANTIVIRUS_REMOVED_MSG);
        }
        let h = chm_security::sha256_file(&req.miner.executable).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
        if h != req.miner.executable_sha256 {
            return err("O executável do minerador foi alterado depois da instalação. Por segurança ele não será executado; reinstale-o na tela Mineradores.");
        }
        chm_core::validate::worker_name(&req.worker).map_err(|e| crate::MiningError::Msg(e.to_string()))?;
        let port = free_local_port()?;
        let token = chm_security::random_token(24);
        let avail_mb = {
            let mut s = sysinfo::System::new();
            s.refresh_memory();
            s.available_memory() / 1024 / 1024
        };
        let rx_mode = crate::xmrig::choose_randomx_mode(avail_mb);
        if rx_mode == "light" {
            let msg = format!(
                "Pouca memória livre ({avail_mb} MB; o modo rápido precisa de {} MB). Usando o modo leve do RandomX: mais lento, mas evita que o computador use o disco como memória. Feche programas e reinicie a mineração para usar o modo rápido.",
                crate::xmrig::RANDOMX_FAST_MIN_FREE_MB
            );
            push_log(&self.logs, format!("[CryptoMiner Hub] {msg}"));
            let _ = self.db.add_event("warning", "low-memory", &msg, inner.session_id);
        }
        let cfg = build_config(&XmrigRunConfig {
            randomx_mode: rx_mode.to_string(),
            algorithm: req.algorithm.clone(),
            pool: req.pool.clone(),
            server_index: req.server_index,
            wallet: req.wallet_address.clone(),
            worker: req.worker.clone(),
            pool_password: req.pool_password.clone(),
            cpu: req.cpu.clone(),
            api_port: port,
            api_token: token.clone(),
        })?;
        std::fs::create_dir_all(&req.work_dir)?;
        let cfg_path = req.work_dir.join("xmrig-config.json");
        chm_security::write_private(&cfg_path, serde_json::to_string_pretty(&cfg).unwrap().as_bytes()).map_err(|e| crate::MiningError::Msg(e.to_string()))?;

        push_log(&self.logs, format!("[CryptoMiner Hub] Iniciando {} {} ({})", req.miner.name, req.miner.version, req.miner.executable.display()));
        let args = vec!["--config".to_string(), cfg_path.to_string_lossy().to_string()];
        let proc = MinerProcess::spawn(&req.miner.executable, &args, &req.work_dir, self.logs.clone())?;
        let server = &req.pool.servers[req.server_index.min(req.pool.servers.len() - 1)];
        let run = RunInfo {
            miner_id: req.miner.id.clone(),
            miner_name: req.miner.name.clone(),
            version: req.miner.version.clone(),
            executable: req.miner.executable.to_string_lossy().to_string(),
            pid: proc.pid,
            started_at: chrono::Utc::now().to_rfc3339(),
            coin: req.coin_id.clone(),
            symbol: req.coin_symbol.clone(),
            algorithm: req.algorithm.clone(),
            pool_id: req.pool.id.clone(),
            pool_name: req.pool.name.clone(),
            pool_url: format!("{}:{}", server.host, server.port),
            tls: server.tls,
            worker: req.worker.clone(),
            wallet_masked: mask_wallet(&req.wallet_address),
            profile: req.profile,
            threads_hint_percent: req.cpu.max_threads_hint,
        };
        push_log(&self.logs, format!("[CryptoMiner Hub] PID {} — pool {}", proc.pid, run.pool_url));

        if new_session {
            let rec = SessionRecord {
                started_at: run.started_at.clone(),
                coin: req.coin_id.clone(),
                algorithm: req.algorithm.clone(),
                miner: req.miner.id.clone(),
                miner_version: req.miner.version.clone(),
                pool_id: req.pool.id.clone(),
                pool_host: run.pool_url.clone(),
                wallet_id: req.wallet_id,
                profile: req.profile.label().into(),
                ..Default::default()
            };
            let id = self.db.start_session(&rec).ok();
            inner.session_id = id;
            inner.session = Some(SessionRecord { id: id.unwrap_or(0), ..rec });
            inner.acc = Acc::default();
        }
        inner.proc = Some(proc);
        inner.api = Some(XmrigApi::new(port, &token));
        inner.state = MiningState::Starting;
        inner.last_error = None;
        inner.last_summary = None;
        inner.was_connected = false;
        inner.started = Some(Instant::now());
        inner.mining_since = None;
        inner.api_failures = 0;
        inner.restart_at = None;
        let ev = MinerEvent::Started { miner: format!("{} {}", run.miner_name, run.version), pool: req.pool.name.clone() };
        inner.run = Some(run);
        inner.req = Some(req);
        self.emit_locked(inner, ev);
        Ok(())
    }

    /// Encerra a mineração por decisão do usuário. Nunca reinicia sozinho depois disso.
    pub async fn stop(&self, reason: &str) -> MResult<()> {
        let mut inner = self.inner.lock().await;
        inner.restart_at = None;
        let had = inner.proc.is_some() || inner.req.is_some();
        if let Some(mut p) = inner.proc.take() {
            p.terminate(Duration::from_secs(5)).await;
        }
        if had {
            push_log(&self.logs, format!("[CryptoMiner Hub] Minerador encerrado ({reason})."));
            self.finish_session(&mut inner, reason);
            self.emit_locked(&inner, MinerEvent::Stopped { reason: reason.into() });
        }
        inner.api = None;
        inner.req = None;
        inner.run = None;
        inner.reasons.clear();
        inner.state = MiningState::Stopped;
        inner.last_summary = None;
        Ok(())
    }

    pub async fn restart(&self) -> MResult<()> {
        let req = { self.inner.lock().await.req.clone() };
        let Some(req) = req else { return err("Não há mineração configurada para reiniciar.") };
        self.stop("reinício solicitado").await?;
        self.start(req).await
    }

    pub async fn pause(&self, reason: PauseReason) -> MResult<()> {
        let mut inner = self.inner.lock().await;
        if inner.proc.is_none() {
            return err("A mineração não está em execução.");
        }
        self.add_reason(&mut inner, reason).await
    }

    /// Retomada pelo usuário: remove pausas manuais. Pausas de segurança (temperatura,
    /// bateria) continuam valendo até a condição normalizar.
    pub async fn resume(&self) -> MResult<Vec<PauseReason>> {
        let mut inner = self.inner.lock().await;
        if inner.proc.is_none() {
            return err("A mineração não está em execução.");
        }
        self.remove_reason(&mut inner, PauseReason::User).await?;
        self.remove_reason(&mut inner, PauseReason::Remote).await?;
        Ok(inner.reasons.iter().copied().collect())
    }

    async fn add_reason(&self, inner: &mut Inner, r: PauseReason) -> MResult<()> {
        let was_empty = inner.reasons.is_empty();
        if inner.reasons.insert(r) {
            if was_empty {
                if let Some(api) = inner.api.clone() {
                    api.pause().await?;
                }
                inner.state = MiningState::Paused;
            }
            self.emit_locked(inner, MinerEvent::Paused { reason: r });
        }
        Ok(())
    }

    async fn remove_reason(&self, inner: &mut Inner, r: PauseReason) -> MResult<()> {
        if inner.reasons.remove(&r) && inner.reasons.is_empty() {
            if let Some(api) = inner.api.clone() {
                api.resume().await?;
            }
            inner.state = MiningState::Connecting;
            self.emit_locked(inner, MinerEvent::Resumed);
        }
        Ok(())
    }

    fn finish_session(&self, inner: &mut Inner, reason: &str) {
        if let Some(mut s) = inner.session.take() {
            let secs = inner.started.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
            s.ended_at = Some(chrono::Utc::now().to_rfc3339());
            s.avg_hashrate = (inner.acc.n > 0).then(|| inner.acc.sum / inner.acc.n as f64);
            s.max_hashrate = (inner.acc.max > 0.0).then_some(inner.acc.max);
            if let Some(sum) = &inner.last_summary {
                s.shares_accepted = sum.accepted as i64;
                s.shares_rejected = sum.rejected as i64;
            }
            s.max_temp_c = inner.acc.max_temp.map(|t| t as f64);
            s.end_reason = Some(reason.into());
            if let (Some(avg), Some(est)) = (s.avg_hashrate, self.estimator.read().unwrap().clone()) {
                let (coin, kwh) = est(avg, secs);
                s.estimated_coin = coin;
                s.energy_kwh = kwh;
            }
            let _ = self.db.update_session(&s);
        }
        inner.session_id = None;
    }

    pub async fn shutdown(&self) {
        let _ = self.stop("aplicativo fechado").await;
    }

    async fn tick(&self) {
        // 1) sensores (fora do lock)
        let sensors = self.sensors.clone();
        let sample = tokio::task::spawn_blocking(move || sensors.lock().unwrap().sample()).await.ok();
        if let Some(s) = &sample {
            *self.last_system.lock().unwrap() = Some(s.clone());
        }
        let g = self.guards.read().unwrap().clone();

        // 2) estatísticas do minerador (fora do lock)
        let api = { self.inner.lock().await.api.clone() };
        let summary = match api {
            Some(a) => Some(a.summary().await),
            None => None,
        };

        let mut inner = self.inner.lock().await;

        // reinício agendado após falha
        if inner.proc.is_none() {
            if let (Some(at), Some(req)) = (inner.restart_at, inner.req.clone()) {
                if Instant::now() >= at {
                    inner.restart_at = None;
                    push_log(&self.logs, format!("[CryptoMiner Hub] Reiniciando automaticamente (tentativa {}).", inner.restarts));
                    if let Err(e) = self.spawn_locked(&mut inner, req, false) {
                        // Reinício impossível: encerra a sessão e libera um novo início manual.
                        inner.state = MiningState::Error;
                        inner.last_error = Some(e.to_string());
                        self.emit_locked(&inner, MinerEvent::Error { message: e.to_string() });
                        self.finish_session(&mut inner, "reinício automático falhou");
                        inner.req = None;
                        inner.run = None;
                        inner.last_summary = None;
                    }
                }
            }
        }

        // 3) processo terminou sozinho?
        let exited = inner.proc.as_mut().and_then(|p| p.try_exit());
        if let Some(code) = exited {
            inner.proc = None;
            inner.api = None;
            inner.last_summary = None;
            let tail: Vec<String> = self.logs(8);
            // Se o executável sumiu, quase sempre foi o antivírus: não adianta reiniciar.
            let exe_gone = inner.req.as_ref().map(|r| !r.miner.executable.exists()).unwrap_or(false);
            let can_restart = !exe_gone && g.auto_restart && inner.restarts < g.max_restarts;
            let msg = if exe_gone {
                crate::ANTIVIRUS_REMOVED_MSG.to_string()
            } else {
                format!(
                    "O minerador fechou inesperadamente (código {}).{}",
                    code.map(|c| c.to_string()).unwrap_or_else(|| "desconhecido".into()),
                    if can_restart { " Tentando reiniciar." } else { " Verifique o registro do minerador." }
                )
            };
            if let Some(s) = inner.session.as_mut() {
                s.failures += 1;
            }
            inner.state = MiningState::Error;
            inner.last_error = Some(if exe_gone { msg.clone() } else { format!("{msg}\n{}", tail.join("\n")) });
            self.emit_locked(&inner, MinerEvent::Crashed { code, restarting: can_restart, message: msg });
            if can_restart {
                inner.restarts += 1;
                inner.restart_at = Some(Instant::now() + Duration::from_secs(5 * inner.restarts as u64));
            } else {
                self.finish_session(&mut inner, "falha do minerador");
                inner.req = None;
                inner.run = None;
            }
        }

        // 4) interpretar estatísticas
        if inner.proc.is_some() {
            match summary {
                Some(Ok(s)) => {
                    inner.api_failures = 0;
                    let connected = s.pool.is_some() && s.pool_uptime_s > 0;
                    let pool_name = inner.run.as_ref().map(|r| r.pool_name.clone()).unwrap_or_default();
                    if !inner.reasons.is_empty() {
                        inner.state = MiningState::Paused;
                    } else if connected {
                        if inner.state != MiningState::Mining {
                            self.emit_locked(&inner, MinerEvent::PoolConnected { pool: pool_name.clone() });
                            if inner.mining_since.is_none() {
                                inner.mining_since = Some(Instant::now());
                            }
                        }
                        inner.state = MiningState::Mining;
                        inner.was_connected = true;
                    } else if inner.was_connected {
                        if inner.state != MiningState::Disconnected {
                            self.emit_locked(&inner, MinerEvent::PoolDisconnected { pool: pool_name });
                        }
                        inner.state = MiningState::Disconnected;
                    } else {
                        inner.state = MiningState::Connecting;
                    }
                    if inner.state == MiningState::Mining {
                        if let Some(h) = s.hashrate_10s.filter(|h| *h > 0.0) {
                            inner.acc.sum += h;
                            inner.acc.n += 1;
                            inner.acc.max = inner.acc.max.max(h);
                        }
                        if let Some(h) = s.hashrate_highest {
                            inner.acc.max = inner.acc.max.max(h);
                        }
                        // queda de desempenho
                        let avg = (inner.acc.n > 0).then(|| inner.acc.sum / inner.acc.n as f64);
                        if let (Some(avg), Some(h60), Some(since)) = (avg, s.hashrate_60s, inner.mining_since) {
                            let recent_alert = inner.last_drop_alert.map(|t| t.elapsed() < Duration::from_secs(1800)).unwrap_or(false);
                            if since.elapsed() > Duration::from_secs(600) && !recent_alert && h60 < avg * (1.0 - g.hashrate_drop_percent / 100.0) {
                                inner.last_drop_alert = Some(Instant::now());
                                self.emit_locked(&inner, MinerEvent::HashrateDrop { current: h60, average: avg });
                            }
                        }
                    }
                    inner.last_summary = Some(s);
                }
                Some(Err(_)) => {
                    inner.api_failures += 1;
                    let starting_long = inner.started.map(|t| t.elapsed() > Duration::from_secs(90)).unwrap_or(false);
                    if inner.api_failures > 10 && starting_long {
                        inner.state = MiningState::Error;
                        inner.last_error = Some("O minerador está em execução, mas não responde à API local de estatísticas.".into());
                    } else if inner.state != MiningState::Paused {
                        inner.state = MiningState::Starting;
                    }
                }
                None => {}
            }
        }

        // 5) proteções (bateria e temperatura)
        let mut thermal = ThermalStatus { protection_enabled: g.thermal.enabled, ..Default::default() };
        if let Some(s) = &sample {
            let (pause_at, resume_at) = thermal_limits(&g.thermal, &s.cpu_temperature);
            thermal.sensor_available = s.cpu_temperature.celsius.is_some();
            thermal.temperature_c = s.cpu_temperature.celsius;
            thermal.source = s.cpu_temperature.source.clone();
            thermal.pause_at_c = pause_at;
            thermal.resume_at_c = resume_at;
            thermal.message = if !g.thermal.enabled {
                "Proteção térmica desativada pelo usuário.".into()
            } else if !thermal.sensor_available {
                "Temperatura indisponível neste computador: a proteção térmica automática NÃO pode agir.".into()
            } else if pause_at.is_none() {
                "Temperatura lida, mas sem limite definido: informe o limite recomendado pelo fabricante em Configurações.".into()
            } else {
                format!("Pausa automática em {:.0} °C, retomada abaixo de {:.0} °C.", pause_at.unwrap(), resume_at.unwrap_or(0.0))
            };
            if let Some(t) = s.cpu_temperature.celsius {
                if inner.proc.is_some() {
                    inner.acc.max_temp = Some(inner.acc.max_temp.map_or(t, |m| m.max(t)));
                }
            }
            if inner.proc.is_some() && inner.api.is_some() {
                if g.thermal.enabled {
                    if let (Some(t), Some(limit)) = (s.cpu_temperature.celsius, pause_at) {
                        if t >= limit && !inner.reasons.contains(&PauseReason::Thermal) {
                            self.emit_locked(&inner, MinerEvent::Overheat { temperature_c: t, limit_c: limit });
                            let _ = self.add_reason(&mut inner, PauseReason::Thermal).await;
                        } else if inner.reasons.contains(&PauseReason::Thermal) && resume_at.map(|r| t <= r).unwrap_or(false) {
                            self.emit_locked(&inner, MinerEvent::ThermalResumed { temperature_c: t });
                            let _ = self.remove_reason(&mut inner, PauseReason::Thermal).await;
                        }
                    }
                }
                let on_batt = s.power.on_battery == Some(true);
                if g.stop_on_battery && on_batt && !inner.reasons.contains(&PauseReason::Battery) {
                    self.emit_locked(&inner, MinerEvent::BatteryPaused);
                    let _ = self.add_reason(&mut inner, PauseReason::Battery).await;
                } else if inner.reasons.contains(&PauseReason::Battery) && (!on_batt || !g.stop_on_battery) {
                    self.emit_locked(&inner, MinerEvent::BatteryResumed);
                    let _ = self.remove_reason(&mut inner, PauseReason::Battery).await;
                }
            }
        }

        // 6) gravar amostra no histórico (a cada 10 s durante a mineração)
        if inner.proc.is_some() {
            let due = inner.last_sample_write.map(|t| t.elapsed() >= Duration::from_secs(10)).unwrap_or(true);
            if due {
                inner.last_sample_write = Some(Instant::now());
                let gpu = sample.as_ref().and_then(|s| s.gpus.first().cloned());
                let _ = self.db.add_sample(&Sample {
                    session_id: inner.session_id,
                    ts: chrono::Utc::now().to_rfc3339(),
                    hashrate: inner.last_summary.as_ref().and_then(|s| s.hashrate_10s),
                    cpu_usage: sample.as_ref().map(|s| s.cpu_usage_percent as f64),
                    cpu_temp_c: sample.as_ref().and_then(|s| s.cpu_temperature.celsius.map(|x| x as f64)),
                    gpu_usage: gpu.as_ref().and_then(|g| g.usage_percent.map(|x| x as f64)),
                    gpu_temp_c: gpu.as_ref().and_then(|g| g.temperature_c.map(|x| x as f64)),
                    power_w: gpu.as_ref().and_then(|g| g.power_w.map(|x| x as f64)),
                    mem_used_mb: sample.as_ref().map(|s| s.memory_used_mb as i64),
                });
            }
        }

        // 7) publicar snapshot
        // Sem processo em execução não há estatísticas "ao vivo" para mostrar.
        let stats = inner.last_summary.as_ref().filter(|_| inner.proc.is_some()).map(|s| {
            let total = s.accepted + s.rejected;
            MinerStats {
                hashrate_10s: s.hashrate_10s,
                hashrate_60s: s.hashrate_60s,
                hashrate_15m: s.hashrate_15m,
                hashrate_session_avg: (inner.acc.n > 0).then(|| inner.acc.sum / inner.acc.n as f64),
                hashrate_max: (inner.acc.max > 0.0).then_some(inner.acc.max),
                shares_accepted: s.accepted,
                shares_rejected: s.rejected,
                reject_rate_percent: (total > 0).then(|| s.rejected as f64 * 100.0 / total as f64),
                miner_uptime_s: s.uptime_s,
                pool_uptime_s: s.pool_uptime_s,
                pool: s.pool.clone(),
                ping_ms: s.ping_ms,
                pool_failures: s.failures,
                difficulty: s.diff_current,
                hugepages: s.hugepages,
                threads: s.threads,
                miner_version: s.version.clone(),
            }
        });
        let snap = MiningSnapshot {
            state: inner.state,
            state_label: inner.state.label().into(),
            pause_reasons: inner.reasons.iter().copied().collect(),
            last_error: inner.last_error.clone(),
            run: inner.run.clone(),
            stats,
            system: sample,
            thermal,
            session_id: inner.session_id,
            auto_restarts: inner.restarts,
            updated_at: chrono::Utc::now().to_rfc3339(),
        };
        // send_replace atualiza o valor mesmo sem ouvintes inscritos.
        self.snap_tx.send_replace(snap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_wallet() {
        assert_eq!(mask_wallet("4AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAZZZZZZ"), "4AAAAA…ZZZZZZ");
    }
    #[test]
    fn thermal_uses_sensor_critical_when_no_user_limit() {
        let t = ThermalSettings::default();
        let r = TempReading { celsius: Some(50.0), source: None, critical_celsius: Some(100.0) };
        assert_eq!(thermal_limits(&t, &r), (Some(85.0), Some(75.0)));
        let r2 = TempReading { celsius: Some(50.0), source: None, critical_celsius: None };
        assert_eq!(thermal_limits(&t, &r2), (None, None), "sem limite universal inventado");
    }
}
