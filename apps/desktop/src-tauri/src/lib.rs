//! CryptoMiner Hub Desktop — ponto de entrada do Tauri.

mod bridge;
mod commands;
mod estimate;
mod state;

use chm_core::catalog::Catalog;
use chm_mining::installer::Installer;
use chm_mining::MinerManager;
use chm_profitability::MarketService;
use chm_storage::Db;
use serde_json::json;
use state::AppState;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = Arc::new(Db::open(&data_dir.join("cryptominer-hub.db")).map_err(|e| e.to_string())?);
            let _ = db.close_dangling_sessions();
            let _ = db.prune_samples(chrono::Utc::now() - chrono::Duration::days(120));

            // Catálogo: embutido no instalador + pasta do usuário (extensível sem recompilar).
            let mut roots = vec![];
            if let Ok(res) = app.path().resource_dir() {
                roots.push(res.join("integrations"));
            }
            // Em desenvolvimento, usa o catálogo do repositório.
            roots.push(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../integrations"));
            let user_catalog = data_dir.join("catalog");
            for sub in ["cryptocurrencies", "pools", "miners"] {
                let _ = std::fs::create_dir_all(user_catalog.join(sub));
            }
            roots.push(user_catalog);
            let roots: Vec<_> = roots.into_iter().filter(|r| r.exists()).collect();
            let catalog = Catalog::load_from_roots(&roots).map_err(|e| e.to_string())?;

            let settings = db.load_settings().unwrap_or_default();
            let (hub, _) = tokio::sync::broadcast::channel(64);
            let state = tauri::async_runtime::block_on(async {
                let manager = MinerManager::new(db.clone(), false, AppState::guards_from(&settings));
                Arc::new(AppState {
                    app: handle.clone(),
                    market: MarketService::new(db.clone()),
                    installer: Installer::new(data_dir.join("miners")),
                    db: db.clone(),
                    data_dir: data_dir.clone(),
                    catalog_roots: roots,
                    catalog: RwLock::new(catalog),
                    manager,
                    market_cache: RwLock::new(None),
                    hardware: RwLock::new(None),
                    remote: RwLock::new(None),
                    pending_pairs: Mutex::new(Default::default()),
                    hub,
                    busy_install: Mutex::new(false),
                })
            });
            app.manage(state.clone());

            // Estimador usado ao encerrar sessões (projeção, nunca pagamento).
            {
                let st = state.clone();
                state.manager.set_estimator(Arc::new(move |avg, secs| estimate::session_estimate(&st, avg, secs)));
            }

            spawn_forwarders(state.clone());

            // Acesso remoto só é religado se o próprio usuário deixou ativado.
            if settings.remote.enabled {
                let st = state.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = bridge::enable_remote(&st, true).await {
                        let _ = st.db.add_event("warning", "remote", &format!("Acesso pelo celular não pôde ser ativado: {e}"), None);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                // Fechar a janela encerra a mineração: nada roda escondido em segundo plano.
                let st = window.app_handle().state::<Arc<AppState>>().inner().clone();
                tauri::async_runtime::block_on(async move {
                    st.manager.shutdown().await;
                    if let Some(r) = st.remote.read().unwrap().clone() {
                        r.stop();
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::detect_hardware,
            commands::compatibility,
            commands::get_catalog,
            commands::validate_address,
            commands::wallets_list,
            commands::wallet_add,
            commands::wallet_rename,
            commands::wallet_delete,
            commands::pool_add_custom,
            commands::pool_delete_custom,
            commands::pool_test,
            commands::miners_status,
            commands::miner_install,
            commands::miner_check_update,
            commands::miner_update,
            commands::miner_rollback,
            commands::miner_remove,
            commands::start_mining,
            commands::pause_mining,
            commands::resume_mining,
            commands::stop_mining,
            commands::restart_mining,
            commands::mining_snapshot,
            commands::miner_logs,
            commands::market_snapshot,
            commands::calculate,
            commands::run_benchmark,
            commands::latest_benchmark,
            commands::history,
            commands::report_data,
            commands::export_report,
            commands::save_file_base64,
            commands::pool_rewards,
            commands::events_list,
            commands::remote_status,
            commands::remote_enable,
            commands::pairing_start,
            commands::pairing_cancel,
            commands::pairing_answer,
            commands::devices_list,
            commands::device_revoke,
            commands::reload_catalog,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar o CryptoMiner Hub");
}

/// Repassa snapshots/eventos para a interface, notificações e o celular.
fn spawn_forwarders(state: Arc<AppState>) {
    let st = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut rx = st.manager.subscribe_snapshots();
        while rx.changed().await.is_ok() {
            let snap = rx.borrow().clone();
            let v = estimate::enrich(&st, &snap);
            let _ = st.app.emit("mining-snapshot", &v);
            let _ = st.hub.send(json!({ "type": "snapshot", "data": v }));
        }
    });
    let st = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut rx = st.manager.subscribe_events();
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let payload = json!({ "kind": ev.kind(), "level": ev.level(), "message": ev.message(), "ts": chrono::Utc::now().to_rfc3339() });
                    let _ = st.app.emit("miner-event", &payload);
                    let _ = st.hub.send(json!({ "type": "event", "data": payload }));
                    if st.settings().notify_desktop && ev.level() != "info" {
                        let _ = st.app.notification().builder().title("CryptoMiner Hub").body(ev.message()).show();
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    // Atualização periódica dos dados de mercado (com cache).
    let st = state;
    tauri::async_runtime::spawn(async move {
        loop {
            let s = st.market.snapshot("monero", Duration::from_secs(300)).await;
            *st.market_cache.write().unwrap() = Some(s);
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}
