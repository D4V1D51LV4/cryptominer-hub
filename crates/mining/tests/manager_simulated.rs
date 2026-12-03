//! Testes do gerenciador com o MINERADOR SIMULADO (feature `test-fake-miner`).
//! Execute: cargo test -p chm-mining --features test-fake-miner
#![cfg(feature = "test-fake-miner")]

use chm_core::catalog::{Pool, PoolKind, PoolServer};
use chm_core::profile::{CpuParams, PerformanceProfile};
use chm_mining::installer::InstalledMiner;
use chm_mining::manager::GuardSettings;
use chm_mining::{MinerEvent, MinerManager, MiningState, PauseReason, StartRequest};
use chm_storage::Db;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn fake_miner() -> InstalledMiner {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_chm-fake-miner"));
    InstalledMiner {
        id: "fake".into(),
        name: "Minerador SIMULADO".into(),
        version: "0.0.0-teste".into(),
        executable_sha256: chm_security::sha256_file(&exe).unwrap(),
        executable: exe,
        archive_file: "".into(),
        archive_sha256: "".into(),
        source_url: "teste".into(),
        license: "teste".into(),
        installed_at: "".into(),
        verified_by: vec![],
    }
}

fn req(dir: &std::path::Path, pass: Option<&str>) -> StartRequest {
    StartRequest {
        miner: fake_miner(),
        coin_id: "monero".into(),
        coin_symbol: "XMR".into(),
        algorithm: "rx/0".into(),
        pool: Pool {
            id: "teste".into(),
            coin: "monero".into(),
            name: "Pool de teste".into(),
            kind: PoolKind::Pool,
            website: "".into(),
            servers: vec![PoolServer { host: "127.0.0.1".into(), port: 3333, tls: false, description: "".into(), region: None }],
            fee_percent: Some(0.0),
            fee_source: "".into(),
            min_payout: None,
            payout_scheme: "".into(),
            api: None,
            notes: vec![],
            verified_at: "".into(),
            beginner_summary: "".into(),
            custom: true,
        },
        server_index: 0,
        wallet_address: "4TESTE".into(),
        wallet_id: None,
        worker: "teste".into(),
        pool_password: pass.map(String::from),
        profile: PerformanceProfile::Economico,
        cpu: CpuParams { max_threads_hint: 25, priority: 0, yield_cpu: true },
        work_dir: dir.to_path_buf(),
    }
}

fn guards() -> GuardSettings {
    GuardSettings { refresh_ms: 300, stop_on_battery: false, ..Default::default() }
}

async fn wait_state(m: &MinerManager, want: MiningState, secs: u64) -> bool {
    let end = std::time::Instant::now() + Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        if m.snapshot().state == want {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let s = m.snapshot();
    eprintln!("estado={:?} erro={:?}\nlogs:\n{}", s.state, s.last_error, m.logs(20).join("\n"));
    false
}

#[tokio::test(flavor = "multi_thread")]
async fn full_lifecycle_start_pause_resume_stop() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db.clone(), false, guards());
    m.start(req(dir.path(), None)).await.unwrap();
    assert!(m.start(req(dir.path(), None)).await.is_err(), "não inicia duas vezes");
    assert!(wait_state(&m, MiningState::Mining, 15).await, "chega a Minerando");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let s = m.snapshot();
    assert_eq!(s.stats.as_ref().unwrap().hashrate_10s, Some(1000.0));
    assert!(s.run.as_ref().unwrap().pid > 0);

    m.pause(PauseReason::User).await.unwrap();
    assert!(wait_state(&m, MiningState::Paused, 5).await);
    m.resume().await.unwrap();
    assert!(wait_state(&m, MiningState::Mining, 5).await);

    m.stop("teste").await.unwrap();
    assert!(wait_state(&m, MiningState::Stopped, 5).await);
    let sessions = db.sessions(5).unwrap();
    assert_eq!(sessions.len(), 1);
    assert!(sessions[0].ended_at.is_some());
    assert_eq!(sessions[0].avg_hashrate, Some(1000.0));
    assert!(!db.events(50).unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn crash_is_detected_and_auto_restarted() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db, false, GuardSettings { max_restarts: 1, ..guards() });
    let mut ev = m.subscribe_events();
    m.start(req(dir.path(), Some("fake-crash-after=1"))).await.unwrap();
    let mut crashed = false;
    let end = std::time::Instant::now() + Duration::from_secs(15);
    while std::time::Instant::now() < end {
        if let Ok(Ok(MinerEvent::Crashed { restarting, .. })) = tokio::time::timeout(Duration::from_secs(1), ev.recv()).await {
            assert!(restarting);
            crashed = true;
            break;
        }
    }
    assert!(crashed, "falha detectada");
    // reinicia (tentativa 1) e falha de novo; sem mais tentativas -> Erro
    tokio::time::sleep(Duration::from_secs(9)).await;
    let s = m.snapshot();
    assert_eq!(s.auto_restarts, 1);
    assert!(wait_state(&m, MiningState::Error, 10).await);
    assert!(s.last_error.is_some() || m.snapshot().last_error.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn user_stop_never_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db, false, guards());
    m.start(req(dir.path(), None)).await.unwrap();
    assert!(wait_state(&m, MiningState::Mining, 15).await);
    m.stop("usuário").await.unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(m.snapshot().state, MiningState::Stopped);
    assert!(!m.is_running().await);
}

/// Cópia do minerador simulado que o teste pode apagar (simula o antivírus removendo o arquivo).
fn deletable_miner(dir: &std::path::Path) -> InstalledMiner {
    let mut m = fake_miner();
    let copy = dir.join("xmrig-teste.exe");
    std::fs::copy(&m.executable, &copy).unwrap();
    m.executable = copy;
    m
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_executable_explains_antivirus() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db, false, guards());
    let mut r = req(dir.path(), None);
    r.miner = deletable_miner(dir.path());
    std::fs::remove_file(&r.miner.executable).unwrap();
    let e = m.start(r).await.unwrap_err().to_string();
    assert!(e.contains("antivírus"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn executable_removed_after_crash_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db.clone(), false, GuardSettings { max_restarts: 3, ..guards() });
    let mut ev = m.subscribe_events();
    let mut r = req(dir.path(), Some("fake-crash-after=2"));
    r.miner = deletable_miner(dir.path());
    let exe = r.miner.executable.clone();
    m.start(r).await.unwrap();
    // Assim que o processo cair, o "antivírus" apaga o arquivo antes do reinício.
    let end = std::time::Instant::now() + Duration::from_secs(15);
    while std::time::Instant::now() < end {
        if let Ok(Ok(MinerEvent::Crashed { .. })) = tokio::time::timeout(Duration::from_millis(200), ev.recv()).await {
            break;
        }
        if !exe.exists() {
            break;
        }
        let _ = std::fs::remove_file(&exe);
    }
    tokio::time::sleep(Duration::from_secs(8)).await;
    let s = m.snapshot();
    assert_eq!(s.state, MiningState::Error);
    assert!(s.last_error.unwrap_or_default().contains("antivírus"));
    assert!(s.run.is_none(), "não deve mostrar processo antigo");
    assert!(s.stats.is_none(), "não deve mostrar estatísticas congeladas");
    assert!(!m.is_running().await);
    assert!(db.sessions(5).unwrap()[0].ended_at.is_some(), "sessão encerrada");
}

#[tokio::test(flavor = "multi_thread")]
async fn tampered_executable_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let m = MinerManager::new(db, false, guards());
    let mut r = req(dir.path(), None);
    r.miner.executable_sha256 = "0".repeat(64);
    let e = m.start(r).await.unwrap_err().to_string();
    assert!(e.contains("alterado"));
}
