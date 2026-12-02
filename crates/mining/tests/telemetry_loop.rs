use chm_mining::manager::GuardSettings;
use chm_mining::MinerManager;
use chm_storage::Db;
use std::sync::Arc;

#[tokio::test(flavor = "multi_thread")]
async fn snapshot_updates_without_mining() {
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db, false, GuardSettings { refresh_ms: 300, ..Default::default() });
    let first = m.snapshot().updated_at;
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let s = m.snapshot();
    eprintln!("{}", serde_json::to_string_pretty(&s).unwrap());
    assert_ne!(first, s.updated_at, "o laço de telemetria publica snapshots");
    assert!(s.system.is_some(), "amostra de sistema presente");
}
