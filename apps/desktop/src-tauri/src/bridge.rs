//! Ponte entre o serviço remoto (celular) e o aplicativo desktop.

use crate::commands::{start_with, StartParams};
use crate::state::AppState;
use chm_communication::{Backend, BoxFut, PairRequestInfo, RemoteCommand, RemoteService};
use chm_core::profile::PerformanceProfile;
use chm_mining::PauseReason;
use serde_json::{json, Value};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tauri::Emitter;
use tokio::sync::broadcast;

pub struct Bridge {
    st: Weak<AppState>,
}

impl Bridge {
    fn st(&self) -> Option<Arc<AppState>> {
        self.st.upgrade()
    }
}

impl Backend for Bridge {
    fn status(&self) -> Value {
        let Some(st) = self.st() else { return json!({}) };
        crate::estimate::enrich(&st, &st.manager.snapshot())
    }
    fn hardware(&self) -> Value {
        let Some(st) = self.st() else { return json!({}) };
        let hw = st.hardware.read().unwrap().clone();
        serde_json::to_value(hw).unwrap_or_default()
    }
    fn statistics(&self) -> Value {
        let Some(st) = self.st() else { return json!({}) };
        let snap = st.manager.snapshot();
        json!({ "stats": snap.stats, "system": snap.system, "thermal": snap.thermal })
    }
    fn history(&self, days: u32) -> Value {
        let Some(st) = self.st() else { return json!({}) };
        let since = chrono::Utc::now() - chrono::Duration::days(days as i64);
        json!({
            "hourly": st.db.buckets("hour", since).unwrap_or_default(),
            "daily": st.db.buckets("day", since).unwrap_or_default(),
            "sessions": st.db.sessions(50).unwrap_or_default(),
            "payments": st.db.payments(None).unwrap_or_default(),
            "events": st.db.events(50).unwrap_or_default(),
        })
    }
    fn wallets(&self) -> Value {
        let Some(st) = self.st() else { return json!([]) };
        // O celular recebe só o endereço mascarado.
        let list: Vec<Value> = st
            .db
            .wallets()
            .unwrap_or_default()
            .into_iter()
            .map(|w| json!({ "id": w.id, "name": w.name, "coin": w.coin, "address": chm_mining::manager::mask_wallet(&w.address) }))
            .collect();
        Value::Array(list)
    }
    fn pools(&self) -> Value {
        let Some(st) = self.st() else { return json!([]) };
        serde_json::to_value(st.full_catalog().pools).unwrap_or_default()
    }
    fn settings(&self) -> Value {
        let Some(st) = self.st() else { return json!({}) };
        let s = st.settings();
        json!({ "profile": s.profile, "stop_on_battery": s.stop_on_battery, "thermal": s.thermal, "refresh_interval_ms": s.refresh_interval_ms, "worker_name": s.worker_name })
    }
    fn command(&self, device: String, cmd: RemoteCommand) -> BoxFut<Result<Value, String>> {
        let st = self.st();
        Box::pin(async move {
            let st = st.ok_or("aplicativo encerrando")?;
            let _ = st.db.add_event("info", "remote-command", &format!("Comando remoto de '{device}': {cmd:?}"), None);
            let _ = st.app.emit("remote-command", json!({ "device": device, "command": cmd }));
            match cmd {
                RemoteCommand::Start => {
                    let last = st.db.kv_get("last_start").ok().flatten().ok_or("Configure e inicie a mineração pelo computador pelo menos uma vez.")?;
                    let mut p: StartParams = serde_json::from_str(&last).map_err(|e| e.to_string())?;
                    p.profile = st.settings().profile;
                    start_with(&st, p).await?;
                }
                RemoteCommand::Pause => st.manager.pause(PauseReason::Remote).await.map_err(|e| e.to_string())?,
                RemoteCommand::Resume => {
                    st.manager.resume().await.map_err(|e| e.to_string())?;
                }
                RemoteCommand::Stop => st.manager.stop(&format!("encerrada pelo celular ({device})")).await.map_err(|e| e.to_string())?,
                RemoteCommand::Restart => st.manager.restart().await.map_err(|e| e.to_string())?,
                RemoteCommand::SetProfile { profile } => {
                    let pr: PerformanceProfile = serde_json::from_value(Value::String(profile)).map_err(|_| "perfil inválido")?;
                    if pr == PerformanceProfile::Personalizado {
                        return Err("O perfil personalizado só pode ser ajustado no computador.".into());
                    }
                    let mut s = st.settings();
                    s.profile = pr;
                    st.db.save_settings(&s).map_err(|e| e.to_string())?;
                    if st.manager.is_running().await {
                        // Reinicia para aplicar o novo limite de threads.
                        if let Some(last) = st.db.kv_get("last_start").ok().flatten() {
                            let mut p: StartParams = serde_json::from_str(&last).map_err(|e| e.to_string())?;
                            p.profile = pr;
                            st.manager.stop("troca de perfil").await.map_err(|e| e.to_string())?;
                            start_with(&st, p).await?;
                        }
                    }
                }
            }
            Ok(crate::estimate::enrich(&st, &st.manager.snapshot()))
        })
    }
    fn confirm_pairing(&self, info: PairRequestInfo) -> BoxFut<bool> {
        let st = self.st();
        Box::pin(async move {
            let Some(st) = st else { return false };
            let id = uuid::Uuid::new_v4().to_string();
            let (tx, rx) = tokio::sync::oneshot::channel();
            st.pending_pairs.lock().unwrap().insert(id.clone(), tx);
            let _ = st.app.emit("pair-request", json!({ "request_id": id, "info": info }));
            let ok = tokio::time::timeout(Duration::from_secs(110), rx).await.ok().and_then(|r| r.ok()).unwrap_or(false);
            st.pending_pairs.lock().unwrap().remove(&id);
            let _ = st.app.emit("pair-finished", json!({ "request_id": id, "approved": ok }));
            ok
        })
    }
    fn subscribe(&self) -> broadcast::Receiver<Value> {
        match self.st() {
            Some(st) => st.hub.subscribe(),
            None => broadcast::channel(1).1,
        }
    }
}

pub async fn enable_remote(st: &Arc<AppState>, enabled: bool) -> Result<(), String> {
    if !enabled {
        if let Some(r) = st.remote.write().unwrap().take() {
            r.stop();
        }
        return Ok(());
    }
    let existing = st.remote.read().unwrap().clone();
    if let Some(r) = existing {
        if r.is_running() {
            return Ok(());
        }
    }
    let identity = chm_security::tls_identity(&st.data_dir.join("remote")).map_err(|e| e.to_string())?;
    let name = sysinfo::System::host_name().unwrap_or_else(|| "Computador".into());
    let svc = RemoteService::new(Arc::new(Bridge { st: Arc::downgrade(st) }), st.db.clone(), identity, name);
    svc.start(st.settings().remote.port).await?;
    *st.remote.write().unwrap() = Some(svc);
    let _ = st.db.add_event("info", "remote", "Acesso pelo celular ativado na rede local.", None);
    Ok(())
}

pub fn status(st: &AppState) -> Value {
    let r = st.remote.read().unwrap().clone();
    json!({
        "enabled": st.settings().remote.enabled,
        "running": r.as_ref().map(|x| x.is_running()).unwrap_or(false),
        "port": r.as_ref().map(|x| x.port()),
        "fingerprint": r.as_ref().map(|x| x.fingerprint().to_string()),
        "hosts": chm_communication::lan_hosts(),
    })
}
