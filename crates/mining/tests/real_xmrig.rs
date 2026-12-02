//! Testes com o XMRig REAL (download oficial + verificação + execução).
//! Ignorados por padrão. Execute:
//!   cargo test -p chm-mining --test real_xmrig -- --ignored --nocapture --test-threads=1
//! Mineração real (requer endereço Monero do próprio usuário):
//!   CHM_TEST_WALLET=<endereço> cargo test -p chm-mining --test real_xmrig real_mining -- --ignored --nocapture

use chm_core::catalog::Catalog;
use chm_core::profile::{CustomLimits, PerformanceProfile};
use chm_mining::installer::Installer;
use chm_mining::manager::GuardSettings;
use chm_mining::{MinerManager, MiningState, StartRequest};
use chm_storage::Db;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn catalog() -> Catalog {
    Catalog::load_from_roots(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../integrations")]).unwrap()
}

fn test_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/real-test")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn real_install_verify_and_benchmark() {
    let cat = catalog();
    let def = cat.miner("xmrig").unwrap();
    let inst = Installer::new(test_root().join("miners"));
    let im = inst.install_pinned(def, |_, _| {}).await.expect("instalação verificada");
    println!("Instalado: {}", serde_json::to_string_pretty(&im).unwrap());
    assert!(im.executable.exists());
    assert!(im.verified_by.iter().any(|v| v.contains("SHA256SUMS interno")), "executável conferido com SHA256SUMS interno");
    inst.verify_installed(&im).unwrap();
    assert_eq!(inst.active("xmrig").unwrap().version, def.pinned.version);

    let upd = inst.check_update(def).await.expect("consulta de versão no GitHub");
    println!("Atualização: {upd:?}");

    let cpu = PerformanceProfile::Equilibrado.cpu_params(&CustomLimits::default());
    let r = chm_mining::bench::run(&im, &cpu, &test_root().join("work"), 150, |m| println!("{m}")).await.expect("benchmark");
    println!("BENCHMARK REAL: {:.1} H/s ({} amostras, {} s, threads {:?})", r.hashrate, r.samples.len(), r.seconds, r.threads);
    assert!(r.hashrate > 10.0);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn real_mining_supportxmr() {
    let Ok(wallet) = std::env::var("CHM_TEST_WALLET") else {
        println!("CHM_TEST_WALLET não definido: teste de mineração real NÃO executado.");
        return;
    };
    let chk = chm_core::wallet::check_monero(&wallet);
    assert!(chk.valid, "{}", chk.message);
    let cat = catalog();
    let inst = Installer::new(test_root().join("miners"));
    let im = match inst.active("xmrig") {
        Some(m) => m,
        None => inst.install_pinned(cat.miner("xmrig").unwrap(), |_, _| {}).await.unwrap(),
    };
    let db = Arc::new(Db::open(&test_root().join("real.db")).unwrap());
    let m = MinerManager::new(db.clone(), false, GuardSettings { refresh_ms: 2000, ..Default::default() });
    let pool = cat.pool("supportxmr").unwrap().clone();
    m.start(StartRequest {
        miner: im,
        coin_id: "monero".into(),
        coin_symbol: "XMR".into(),
        algorithm: "rx/0".into(),
        pool,
        server_index: 0,
        wallet_address: wallet,
        wallet_id: None,
        worker: "chm-teste".into(),
        pool_password: None,
        profile: PerformanceProfile::Economico,
        cpu: PerformanceProfile::Economico.cpu_params(&CustomLimits::default()),
        work_dir: test_root().join("work"),
    })
    .await
    .unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(240);
    let mut reached = false;
    while std::time::Instant::now() < end {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let s = m.snapshot();
        println!("{} | {:?}", s.state_label, s.stats.as_ref().map(|x| (x.hashrate_10s, x.shares_accepted, x.shares_rejected, x.pool.clone())));
        if s.state == MiningState::Mining && s.stats.as_ref().and_then(|x| x.hashrate_10s).unwrap_or(0.0) > 0.0 {
            reached = true;
            if s.stats.as_ref().map(|x| x.shares_accepted).unwrap_or(0) > 0 {
                break;
            }
        }
    }
    println!("{}", m.logs(40).join("\n"));
    m.stop("fim do teste").await.unwrap();
    assert!(reached, "minerou com hashrate real");
}
