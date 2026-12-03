//! Lê a temperatura do LibreHardwareMonitor REAL (servidor web local ligado).
//! cargo test -p chm-hardware --test lhm_live -- --ignored --nocapture
#[test]
#[ignore]
fn reads_real_lhm() {
    let r = chm_hardware::lhm::cpu_temperature(chm_hardware::lhm::DEFAULT_PORT);
    println!("LHM: {r:?}");
    println!("leitura do app: {:?}", chm_hardware::sensors::read_cpu_temperature());
    let r = r.expect("servidor do LibreHardwareMonitor não respondeu ou sem sensor de CPU");
    assert!(r.tjmax.is_some(), "TjMax deveria vir dos sensores 'Distance to TjMax' (CPU Intel)");
}
