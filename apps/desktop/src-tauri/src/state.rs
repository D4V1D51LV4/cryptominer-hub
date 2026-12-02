//! Estado compartilhado do aplicativo desktop.

use chm_communication::RemoteService;
use chm_core::catalog::{Catalog, Pool};
use chm_core::settings::AppSettings;
use chm_hardware::HardwareReport;
use chm_mining::installer::Installer;
use chm_mining::manager::GuardSettings;
use chm_mining::MinerManager;
use chm_profitability::{MarketService, MarketSnapshot};
use chm_storage::Db;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::AppHandle;
use tokio::sync::{broadcast, oneshot};

pub struct AppState {
    pub app: AppHandle,
    pub db: Arc<Db>,
    pub data_dir: PathBuf,
    pub catalog_roots: Vec<PathBuf>,
    pub catalog: RwLock<Catalog>,
    pub installer: Installer,
    pub manager: Arc<MinerManager>,
    pub market: MarketService,
    pub market_cache: RwLock<Option<MarketSnapshot>>,
    pub hardware: RwLock<Option<HardwareReport>>,
    pub remote: RwLock<Option<Arc<RemoteService>>>,
    pub pending_pairs: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    /// Fluxo enviado ao celular via WebSocket.
    pub hub: broadcast::Sender<Value>,
    pub busy_install: Mutex<bool>,
}

impl AppState {
    pub fn settings(&self) -> AppSettings {
        self.db.load_settings().unwrap_or_default()
    }

    pub fn guards_from(s: &AppSettings) -> GuardSettings {
        GuardSettings {
            thermal: s.thermal.clone(),
            stop_on_battery: s.stop_on_battery,
            auto_restart: s.auto_restart_on_crash,
            max_restarts: s.max_auto_restarts,
            refresh_ms: s.refresh_interval_ms,
            hashrate_drop_percent: s.hashrate_drop_alert_percent,
        }
    }

    /// Catálogo + pools personalizadas do usuário.
    pub fn full_catalog(&self) -> Catalog {
        let mut c = self.catalog.read().unwrap().clone();
        for json in self.db.custom_pools().unwrap_or_default() {
            if let Ok(p) = serde_json::from_str::<Pool>(&json) {
                c.pools.retain(|x| x.id != p.id);
                c.pools.push(p);
            }
        }
        c
    }

    pub fn reload_catalog(&self) -> Result<(), String> {
        let c = Catalog::load_from_roots(&self.catalog_roots).map_err(|e| e.to_string())?;
        *self.catalog.write().unwrap() = c;
        Ok(())
    }

    pub fn work_dir(&self) -> PathBuf {
        self.data_dir.join("work")
    }
}
