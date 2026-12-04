//! Comandos IPC chamados pela interface. Toda entrada é validada aqui.

use crate::bridge;
use crate::state::AppState;
use base64::Engine;
use chm_core::catalog::{Catalog, CoinStatus, Pool, PoolKind, PoolServer};
use chm_core::profile::PerformanceProfile;
use chm_core::settings::AppSettings;
use chm_core::validate;
use chm_core::wallet::{check_address, AddressCheck};
use chm_hardware::{CoinCompat, HardwareReport};
use chm_mining::installer::InstalledMiner;
use chm_mining::{PauseReason, StartRequest};
use chm_profitability::{CalcInput, CalcResult, MarketSnapshot};
use chm_storage::{Benchmark, Payment, Wallet};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, State};
use tauri_plugin_autostart::ManagerExt;

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

#[tauri::command]
pub fn app_info(st: S<'_>) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "data_dir": st.data_dir,
        "catalog_sources": st.catalog.read().unwrap().sources,
        "os": chm_hardware::os_family(),
        "arch": chm_hardware::normalized_arch(),
        "db_schema": st.db.schema_version().unwrap_or(0),
        "portable": st.db.kv_get("portable").ok().flatten().and_then(|s| serde_json::from_str::<Value>(&s).ok()),
    })
}

#[tauri::command]
pub fn get_settings(st: S<'_>) -> AppSettings {
    st.settings()
}

#[tauri::command]
pub async fn save_settings(st: S<'_>, settings: AppSettings) -> R<AppSettings> {
    let old = st.settings();
    let s = settings.sanitize();
    if let Some(p) = s.thermal.cpu_pause_c {
        if !(40.0..=110.0).contains(&p) {
            return Err("Limite de temperatura deve estar entre 40 °C e 110 °C.".into());
        }
    }
    st.db.save_settings(&s).map_err(e)?;
    st.manager.set_guards(AppState::guards_from(&s));
    if s.autostart != old.autostart {
        let al = st.app.autolaunch();
        if s.autostart { al.enable().map_err(e)?; } else { al.disable().map_err(e)?; }
    }
    if s.remote.enabled != old.remote.enabled || (s.remote.enabled && s.remote.port != old.remote.port) {
        bridge::enable_remote(&st, s.remote.enabled).await?;
    }
    Ok(s)
}

#[tauri::command]
pub async fn detect_hardware(st: S<'_>, force: bool) -> R<HardwareReport> {
    if !force {
        if let Some(h) = st.hardware.read().unwrap().clone() {
            return Ok(h);
        }
    }
    let h = tauri::async_runtime::spawn_blocking(chm_hardware::detect).await.map_err(e)?;
    *st.hardware.write().unwrap() = Some(h.clone());
    Ok(h)
}

#[tauri::command]
pub async fn compatibility(st: S<'_>) -> R<Vec<CoinCompat>> {
    let hw = detect_hardware(st.clone(), false).await?;
    Ok(chm_hardware::analyze(&hw, &st.full_catalog()))
}

#[tauri::command]
pub fn get_catalog(st: S<'_>) -> Catalog {
    st.full_catalog()
}

#[tauri::command]
pub fn reload_catalog(st: S<'_>) -> R<Catalog> {
    st.reload_catalog()?;
    Ok(st.full_catalog())
}

#[tauri::command]
pub fn validate_address(st: S<'_>, coin_id: String, address: String) -> R<AddressCheck> {
    let cat = st.full_catalog();
    let coin = cat.coin(&coin_id).ok_or("moeda desconhecida")?;
    Ok(check_address(&coin.address_format, &address))
}

#[tauri::command]
pub fn wallets_list(st: S<'_>) -> R<Vec<Wallet>> {
    st.db.wallets().map_err(e)
}

#[tauri::command]
pub fn wallet_add(st: S<'_>, name: String, coin_id: String, address: String) -> R<Wallet> {
    let name = validate::label(&name).map_err(e)?;
    let cat = st.full_catalog();
    let coin = cat.coin(&coin_id).ok_or("moeda desconhecida")?;
    let chk = check_address(&coin.address_format, &address);
    if !chk.valid {
        return Err(chk.message);
    }
    st.db.add_wallet(&name, &coin_id, chk.network.as_deref().unwrap_or("mainnet"), address.trim()).map_err(e)
}

#[tauri::command]
pub fn wallet_rename(st: S<'_>, id: i64, name: String) -> R<()> {
    let name = validate::label(&name).map_err(e)?;
    st.db.rename_wallet(id, &name).map_err(e)
}

#[tauri::command]
pub fn wallet_delete(st: S<'_>, id: i64) -> R<()> {
    let mut s = st.settings();
    if s.active_wallet_id == Some(id) {
        s.active_wallet_id = None;
        st.db.save_settings(&s).map_err(e)?;
    }
    st.db.delete_wallet(id).map_err(e)
}

#[derive(Deserialize)]
pub struct CustomPoolInput {
    pub name: String,
    pub coin_id: String,
    pub host: String,
    pub port: u32,
    pub tls: bool,
    pub backup_host: Option<String>,
    pub backup_port: Option<u32>,
    pub fee_percent: Option<f64>,
    pub min_payout: Option<f64>,
    pub website: Option<String>,
    pub kind: Option<String>,
}

#[tauri::command]
pub fn pool_add_custom(st: S<'_>, input: CustomPoolInput) -> R<Pool> {
    let name = validate::label(&input.name).map_err(e)?;
    validate::hostname(&input.host).map_err(e)?;
    let port = validate::port(input.port).map_err(e)?;
    if let Some(f) = input.fee_percent {
        validate::percent(f, "Taxa").map_err(e)?;
    }
    if st.full_catalog().coin(&input.coin_id).is_none() {
        return Err("moeda desconhecida".into());
    }
    let mut servers = vec![PoolServer { host: input.host.trim().into(), port, tls: input.tls, description: "Servidor principal (cadastrado por você)".into(), region: None }];
    if let (Some(h), Some(p)) = (input.backup_host.filter(|h| !h.trim().is_empty()), input.backup_port) {
        validate::hostname(&h).map_err(e)?;
        servers.push(PoolServer { host: h.trim().into(), port: validate::port(p).map_err(e)?, tls: input.tls, description: "Servidor alternativo".into(), region: None });
    }
    let kind = match input.kind.as_deref() {
        Some("solo") => PoolKind::Solo,
        Some("p2pool") => PoolKind::P2pool,
        _ => PoolKind::Pool,
    };
    let website = input.website.unwrap_or_default();
    if !website.is_empty() && !website.starts_with("https://") && !website.starts_with("http://") {
        return Err("Site deve começar com https://".into());
    }
    let pool = Pool {
        id: format!("custom-{}", uuid::Uuid::new_v4().simple()),
        coin: input.coin_id,
        name,
        kind,
        website,
        servers,
        fee_percent: input.fee_percent,
        fee_source: "Informado por você".into(),
        min_payout: input.min_payout,
        payout_scheme: "Informado por você / consulte a pool".into(),
        api: None,
        notes: vec!["Pool cadastrada manualmente. Confira taxas e regras no site da pool.".into()],
        verified_at: chrono::Utc::now().format("%Y-%m-%d").to_string(),
        beginner_summary: "Pool cadastrada por você.".into(),
        custom: true,
    };
    st.db.save_custom_pool(&pool.id, &serde_json::to_string(&pool).map_err(e)?).map_err(e)?;
    Ok(pool)
}

#[tauri::command]
pub fn pool_delete_custom(st: S<'_>, id: String) -> R<()> {
    if !id.starts_with("custom-") {
        return Err("Somente pools cadastradas por você podem ser removidas.".into());
    }
    st.db.delete_custom_pool(&id).map_err(e)
}

#[tauri::command]
pub async fn pool_test(host: String, port: u32) -> R<u64> {
    let port = validate::port(port).map_err(e)?;
    chm_mining::pool_api::test_connection(&host, port).await.map_err(e)
}

#[derive(Serialize)]
pub struct MinerStatus {
    pub id: String,
    pub name: String,
    pub license: String,
    pub website: String,
    pub pinned_version: String,
    pub dev_fee_percent: f64,
    pub dev_fee_note: String,
    pub installed: Vec<InstalledMiner>,
    pub active: Option<InstalledMiner>,
    pub platform_supported: bool,
}

#[tauri::command]
pub fn miners_status(st: S<'_>) -> Vec<MinerStatus> {
    let os = chm_hardware::os_family();
    let arch = chm_hardware::normalized_arch();
    st.full_catalog()
        .miners
        .iter()
        .map(|m| MinerStatus {
            id: m.id.clone(),
            name: m.name.clone(),
            license: m.license.clone(),
            website: m.website.clone(),
            pinned_version: m.pinned.version.clone(),
            dev_fee_percent: m.dev_fee_percent,
            dev_fee_note: m.dev_fee_note.clone(),
            installed: st.installer.list(&m.id),
            active: st.installer.active(&m.id),
            platform_supported: m.asset_for(os, &arch).is_some(),
        })
        .collect()
}

struct BusyGuard<'a>(&'a std::sync::Mutex<bool>);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = false;
    }
}
fn busy(st: &AppState) -> R<BusyGuard<'_>> {
    let mut b = st.busy_install.lock().unwrap();
    if *b {
        return Err("Já existe uma instalação em andamento.".into());
    }
    *b = true;
    Ok(BusyGuard(&st.busy_install))
}

fn progress_cb(st: &AppState, id: &str) -> impl Fn(u64, Option<u64>) {
    let app = st.app.clone();
    let id = id.to_string();
    move |done, total| {
        let _ = app.emit("install-progress", json!({ "id": id, "done": done, "total": total }));
    }
}

#[tauri::command]
pub async fn miner_install(st: S<'_>, id: String) -> R<InstalledMiner> {
    let _g = busy(&st)?;
    let def = st.full_catalog().miner(&id).cloned().ok_or("minerador desconhecido")?;
    let r = st.installer.install_pinned(&def, progress_cb(&st, &id)).await.map_err(e)?;
    let _ = st.db.add_event("info", "miner-installed", &format!("{} {} instalado de {} (verificado: {}).", r.name, r.version, r.source_url, r.verified_by.join("; ")), None);
    Ok(r)
}

#[tauri::command]
pub async fn miner_check_update(st: S<'_>, id: String) -> R<chm_mining::installer::UpdateCheck> {
    let def = st.full_catalog().miner(&id).cloned().ok_or("minerador desconhecido")?;
    st.installer.check_update(&def).await.map_err(e)
}

#[tauri::command]
pub async fn miner_update(st: S<'_>, id: String) -> R<InstalledMiner> {
    if st.manager.is_running().await {
        return Err("Encerre a mineração antes de atualizar o minerador.".into());
    }
    let _g = busy(&st)?;
    let def = st.full_catalog().miner(&id).cloned().ok_or("minerador desconhecido")?;
    let r = st.installer.update(&def, progress_cb(&st, &id)).await.map_err(e)?;
    let _ = st.db.add_event("info", "miner-updated", &format!("{} atualizado para {} ({}).", r.name, r.version, r.verified_by.join("; ")), None);
    Ok(r)
}

#[tauri::command]
pub async fn miner_rollback(st: S<'_>, id: String) -> R<InstalledMiner> {
    if st.manager.is_running().await {
        return Err("Encerre a mineração antes de trocar a versão.".into());
    }
    st.installer.rollback(&id).map_err(e)
}

#[tauri::command]
pub async fn miner_remove(st: S<'_>, id: String, version: Option<String>) -> R<()> {
    if st.manager.is_running().await {
        return Err("Encerre a mineração antes de remover o minerador.".into());
    }
    match version {
        Some(v) => st.installer.remove(&id, &v).map_err(e),
        None => st.installer.remove_all(&id).map_err(e),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartParams {
    pub coin_id: String,
    pub wallet_id: i64,
    pub pool_id: String,
    pub server_index: usize,
    pub profile: PerformanceProfile,
    pub worker: Option<String>,
}

pub async fn start_with(st: &AppState, p: StartParams) -> R<()> {
    let cat = st.full_catalog();
    let coin = cat.coin(&p.coin_id).ok_or("moeda desconhecida")?.clone();
    if coin.status != CoinStatus::Enabled {
        return Err(format!("{} não está disponível para mineração neste aplicativo.", coin.name));
    }
    let wallet = st.db.wallet(p.wallet_id).map_err(e)?.ok_or("Carteira não encontrada.")?;
    if wallet.coin != coin.id {
        return Err("A carteira escolhida é de outra moeda/rede. Recompensas seriam perdidas.".into());
    }
    let chk = check_address(&coin.address_format, &wallet.address);
    if !chk.valid {
        return Err(chk.message);
    }
    let pool = cat.pool(&p.pool_id).ok_or("Pool não encontrada.")?.clone();
    if pool.coin != coin.id {
        return Err("A pool escolhida não é desta moeda.".into());
    }
    if pool.kind == PoolKind::P2pool && chk.kind.as_deref() != Some("standard") {
        return Err("O P2Pool exige o endereço principal da carteira (começa com 4).".into());
    }
    let miner_id = coin.miners.first().ok_or("moeda sem minerador")?;
    let miner = st.installer.active(miner_id).ok_or("O minerador ainda não está instalado. Vá em Mineradores e clique em Instalar.")?;
    let mut s = st.settings();
    let worker = p.worker.clone().unwrap_or_else(|| s.worker_name.clone());
    validate::worker_name(&worker).map_err(e)?;
    let cpu = p.profile.cpu_params(&s.custom);
    let req = StartRequest {
        miner,
        coin_id: coin.id.clone(),
        coin_symbol: coin.symbol.clone(),
        algorithm: coin.algorithm.clone(),
        server_index: p.server_index.min(pool.servers.len().saturating_sub(1)),
        pool,
        wallet_address: wallet.address.clone(),
        wallet_id: Some(wallet.id),
        worker: worker.clone(),
        pool_password: None,
        profile: p.profile,
        cpu,
        work_dir: st.work_dir(),
    };
    st.manager.start(req).await.map_err(e)?;
    s.active_wallet_id = Some(p.wallet_id);
    s.active_pool_id = Some(p.pool_id.clone());
    s.active_server_index = p.server_index;
    s.profile = p.profile;
    s.worker_name = worker;
    let _ = st.db.save_settings(&s);
    let _ = st.db.kv_set("last_start", &serde_json::to_string(&p).unwrap_or_default());
    Ok(())
}

#[tauri::command]
pub async fn start_mining(st: S<'_>, params: StartParams) -> R<()> {
    start_with(&st, params).await
}

#[tauri::command]
pub async fn pause_mining(st: S<'_>) -> R<()> {
    st.manager.pause(PauseReason::User).await.map_err(e)
}

#[tauri::command]
pub async fn resume_mining(st: S<'_>) -> R<Vec<PauseReason>> {
    st.manager.resume().await.map_err(e)
}

#[tauri::command]
pub async fn stop_mining(st: S<'_>) -> R<()> {
    st.manager.stop("encerrada pelo usuário").await.map_err(e)
}

#[tauri::command]
pub async fn restart_mining(st: S<'_>) -> R<()> {
    st.manager.restart().await.map_err(e)
}

#[tauri::command]
pub fn mining_snapshot(st: S<'_>) -> Value {
    crate::estimate::enrich(&st, &st.manager.snapshot())
}

#[tauri::command]
pub fn miner_logs(st: S<'_>, max: Option<usize>) -> Vec<String> {
    st.manager.logs(max.unwrap_or(300).min(1000))
}

#[tauri::command]
pub async fn market_snapshot(st: S<'_>, force: bool) -> R<MarketSnapshot> {
    let age = if force { Duration::from_secs(30) } else { Duration::from_secs(300) };
    let s = st.market.snapshot("monero", age).await;
    *st.market_cache.write().unwrap() = Some(s.clone());
    Ok(s)
}

#[tauri::command]
pub fn calculate(input: CalcInput) -> R<CalcResult> {
    chm_profitability::calculate(&input)
}

#[tauri::command]
pub async fn run_benchmark(st: S<'_>, profile: PerformanceProfile) -> R<chm_mining::bench::BenchResult> {
    if st.manager.is_running().await {
        return Err("Encerre a mineração antes de medir o desempenho.".into());
    }
    let miner = st.installer.active("xmrig").ok_or("Instale o minerador antes de medir o desempenho.")?;
    let cpu = profile.cpu_params(&st.settings().custom);
    let app = st.app.clone();
    let r = chm_mining::bench::run(&miner, &cpu, &st.work_dir(), 180, move |m| {
        let _ = app.emit("bench-progress", m);
    })
    .await
    .map_err(e)?;
    let _ = st.db.add_benchmark(&Benchmark {
        ts: chrono::Utc::now().to_rfc3339(),
        miner: "xmrig".into(),
        version: r.miner_version.clone(),
        algorithm: "rx/0".into(),
        threads_pct: r.threads_hint_percent as i64,
        hashrate: r.hashrate,
    });
    Ok(r)
}

#[tauri::command]
pub fn latest_benchmark(st: S<'_>) -> Option<Benchmark> {
    st.db.latest_benchmark("rx/0").ok().flatten()
}

#[tauri::command]
pub fn history(st: S<'_>, days: u32) -> R<Value> {
    let days = days.clamp(1, 365);
    let since = chrono::Utc::now() - chrono::Duration::days(days as i64);
    Ok(json!({
        "hourly": st.db.buckets("hour", since).map_err(e)?,
        "daily": st.db.buckets("day", since).map_err(e)?,
        "sessions": st.db.sessions(200).map_err(e)?,
        "payments": st.db.payments(None).map_err(e)?,
        "recent": st.db.samples_since(chrono::Utc::now() - chrono::Duration::hours(2), 2000).map_err(e)?,
    }))
}

#[tauri::command]
pub fn report_data(st: S<'_>, days: u32) -> R<chm_telemetry::Report> {
    chm_telemetry::build(&st.db, days.clamp(1, 365))
}

fn check_export_path(path: &str, exts: &[&str]) -> R<std::path::PathBuf> {
    let p = std::path::PathBuf::from(path);
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    if !p.is_absolute() || !exts.contains(&ext.as_str()) {
        return Err("Caminho de arquivo inválido.".into());
    }
    Ok(p)
}

#[tauri::command]
pub fn export_report(st: S<'_>, days: u32, format: String, path: String) -> R<String> {
    let r = chm_telemetry::build(&st.db, days.clamp(1, 365))?;
    match format.as_str() {
        "csv" => {
            let p = check_export_path(&path, &["csv"])?;
            // BOM para o Excel reconhecer UTF-8.
            std::fs::write(&p, format!("\u{feff}{}", chm_telemetry::to_csv(&r))).map_err(e)?;
            Ok(p.display().to_string())
        }
        "xlsx" => {
            let p = check_export_path(&path, &["xlsx"])?;
            chm_telemetry::to_xlsx(&r, &p)?;
            Ok(p.display().to_string())
        }
        _ => Err("formato não suportado".into()),
    }
}

/// Grava arquivo gerado pela interface (PDF). Somente caminho escolhido no diálogo "Salvar".
#[tauri::command]
pub fn save_file_base64(path: String, data: String) -> R<String> {
    let p = check_export_path(&path, &["pdf"])?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(e)?;
    if bytes.len() > 30 * 1024 * 1024 {
        return Err("arquivo grande demais".into());
    }
    std::fs::write(&p, bytes).map_err(e)?;
    Ok(p.display().to_string())
}

#[tauri::command]
pub async fn pool_rewards(st: S<'_>, wallet_id: i64, pool_id: String) -> R<Value> {
    let cat = st.full_catalog();
    let pool = cat.pool(&pool_id).cloned().ok_or("pool desconhecida")?;
    let wallet = st.db.wallet(wallet_id).map_err(e)?.ok_or("carteira não encontrada")?;
    let dec = cat.coin(&wallet.coin).map(|c| c.atomic_decimals).unwrap_or(12);
    let stats = chm_mining::pool_api::miner_stats(&pool, &wallet.address, dec).await.map_err(e)?;
    let pays = chm_mining::pool_api::payments(&pool, &wallet.address, dec).await.unwrap_or_default();
    let rows: Vec<Payment> = pays
        .iter()
        .map(|p| Payment { pool_id: pool.id.clone(), address: wallet.address.clone(), ts: p.ts.clone(), amount: p.amount, tx_hash: p.tx_hash.clone() })
        .collect();
    let _ = st.db.upsert_payments(&rows);
    Ok(json!({ "kind": "REGISTRADO PELA POOL", "stats": stats, "payments": pays }))
}

#[tauri::command]
pub fn events_list(st: S<'_>, limit: Option<i64>) -> R<Vec<chm_storage::EventRecord>> {
    st.db.events(limit.unwrap_or(200).min(2000)).map_err(e)
}

#[tauri::command]
pub fn remote_status(st: S<'_>) -> Value {
    bridge::status(&st)
}

#[tauri::command]
pub async fn remote_enable(st: S<'_>, enabled: bool) -> R<Value> {
    let mut s = st.settings();
    s.remote.enabled = enabled;
    st.db.save_settings(&s).map_err(e)?;
    bridge::enable_remote(&st, enabled).await?;
    Ok(bridge::status(&st))
}

#[tauri::command]
pub fn pairing_start(st: S<'_>) -> R<chm_communication::PairingTicket> {
    let r = st.remote.read().unwrap().clone().ok_or("Ative o acesso pelo celular primeiro.")?;
    r.start_pairing()
}

#[tauri::command]
pub fn pairing_cancel(st: S<'_>) {
    if let Some(r) = st.remote.read().unwrap().clone() {
        r.cancel_pairing();
    }
}

#[tauri::command]
pub fn pairing_answer(st: S<'_>, request_id: String, approve: bool) -> R<()> {
    let tx = st.pending_pairs.lock().unwrap().remove(&request_id).ok_or("Solicitação expirada.")?;
    let _ = tx.send(approve);
    Ok(())
}

#[tauri::command]
pub fn devices_list(st: S<'_>) -> R<Vec<chm_storage::Device>> {
    st.db.devices().map_err(e)
}

#[tauri::command]
pub fn device_revoke(st: S<'_>, id: String) -> R<bool> {
    let ok = match st.remote.read().unwrap().clone() {
        Some(r) => r.revoke(&id),
        None => st.db.revoke_device(&id).map_err(e)?,
    };
    let _ = st.db.add_event("info", "device-revoked", "Smartphone revogado pelo usuário.", None);
    Ok(ok)
}
