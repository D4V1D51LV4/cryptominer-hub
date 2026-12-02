use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

struct Mock {
    approve: AtomicBool,
    commands: AtomicU32,
    tx: broadcast::Sender<Value>,
}

impl Backend for Mock {
    fn status(&self) -> Value {
        json!({"state": "stopped"})
    }
    fn hardware(&self) -> Value {
        json!({})
    }
    fn statistics(&self) -> Value {
        json!({})
    }
    fn history(&self, days: u32) -> Value {
        json!({ "days": days })
    }
    fn wallets(&self) -> Value {
        json!([])
    }
    fn pools(&self) -> Value {
        json!([])
    }
    fn settings(&self) -> Value {
        json!({})
    }
    fn command(&self, _d: String, c: RemoteCommand) -> BoxFut<Result<Value, String>> {
        self.commands.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move { Ok(json!({ "ok": true, "cmd": c })) })
    }
    fn confirm_pairing(&self, _i: PairRequestInfo) -> BoxFut<bool> {
        let a = self.approve.load(Ordering::SeqCst);
        Box::pin(async move { a })
    }
    fn subscribe(&self) -> broadcast::Receiver<Value> {
        self.tx.subscribe()
    }
}

async fn setup(approve: bool) -> (Arc<RemoteService>, Arc<Mock>, reqwest::Client, String, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let id = chm_security::tls_identity(dir.path()).unwrap();
    let db = Arc::new(Db::open_in_memory().unwrap());
    let (tx, _) = broadcast::channel(8);
    let mock = Arc::new(Mock { approve: AtomicBool::new(approve), commands: AtomicU32::new(0), tx });
    let svc = RemoteService::new(mock.clone(), db, id.clone(), "PC de teste".into());
    let port = svc.start(0).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    // Cliente que valida o certificado de verdade (equivalente ao pinning do Android).
    let client = reqwest::Client::builder()
        .add_root_certificate(reqwest::Certificate::from_pem(id.cert_pem.as_bytes()).unwrap())
        .resolve("cryptominer-hub.local", SocketAddr::from(([127, 0, 0, 1], port)))
        .build()
        .unwrap();
    let _ = chm_security::secrets::delete(&chm_security::tls_key_name(dir.path()));
    (svc, mock, client, format!("https://cryptominer-hub.local:{port}"), dir)
}

fn code_of(t: &PairingTicket) -> String {
    let v: Value = serde_json::from_str(&t.qr_payload).unwrap();
    v["code"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn full_pairing_auth_command_and_revocation() {
    let (svc, mock, c, base, _d) = setup(true).await;
    let h: Value = c.get(format!("{base}/api/health")).send().await.unwrap().json().await.unwrap();
    assert_eq!(h["app"], "cryptominer-hub");
    assert_eq!(c.get(format!("{base}/api/status")).send().await.unwrap().status(), 401, "sem autenticação = 401");

    let t = svc.start_pairing().unwrap();
    let bad = c.post(format!("{base}/api/devices/pair")).json(&json!({"code": "errado", "device_name": "X"})).send().await.unwrap();
    assert_eq!(bad.status(), 401);

    let r: Value = c.post(format!("{base}/api/devices/pair")).json(&json!({"code": code_of(&t), "device_name": "Redmi"})).send().await.unwrap().json().await.unwrap();
    let dev_id = r["device_id"].as_str().unwrap().to_string();
    let dev_tok = r["device_token"].as_str().unwrap().to_string();
    assert_eq!(r["fingerprint"], svc.fingerprint());

    // código é de uso único
    let again = c.post(format!("{base}/api/devices/pair")).json(&json!({"code": code_of(&t), "device_name": "Outro"})).send().await.unwrap();
    assert_eq!(again.status(), 410);

    let s: Value = c.post(format!("{base}/api/auth/session")).json(&json!({"device_id": dev_id, "device_token": dev_tok})).send().await.unwrap().json().await.unwrap();
    let access = s["access_token"].as_str().unwrap().to_string();

    let st = c.get(format!("{base}/api/status")).bearer_auth(&access).send().await.unwrap();
    assert_eq!(st.status(), 200);
    let hist: Value = c.get(format!("{base}/api/mining/history?days=500")).bearer_auth(&access).send().await.unwrap().json().await.unwrap();
    assert_eq!(hist["days"], 90, "parâmetro limitado");

    let cmd = c.post(format!("{base}/api/mining/start")).bearer_auth(&access).send().await.unwrap();
    assert_eq!(cmd.status(), 200);
    assert_eq!(mock.commands.load(Ordering::SeqCst), 1);

    // não pode revogar outro aparelho pelo celular
    let other = c.delete(format!("{base}/api/devices/outro-id")).bearer_auth(&access).send().await.unwrap();
    assert_eq!(other.status(), 403);

    // revogação no computador derruba o acesso imediatamente
    assert!(svc.revoke(&dev_id));
    assert_eq!(c.get(format!("{base}/api/status")).bearer_auth(&access).send().await.unwrap().status(), 401);
    let s2 = c.post(format!("{base}/api/auth/session")).json(&json!({"device_id": dev_id, "device_token": dev_tok})).send().await.unwrap();
    assert_eq!(s2.status(), 401);
    svc.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn denied_pairing_creates_no_device() {
    let (svc, _m, c, base, _d) = setup(false).await;
    let t = svc.start_pairing().unwrap();
    let r = c.post(format!("{base}/api/devices/pair")).json(&json!({"code": code_of(&t), "device_name": "Intruso"})).send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert!(svc.db.devices().unwrap().is_empty());
    svc.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn brute_force_is_rate_limited() {
    let (svc, _m, c, base, _d) = setup(true).await;
    for _ in 0..MAX_FAILURES {
        let _ = c.get(format!("{base}/api/status")).bearer_auth("chute").send().await.unwrap();
    }
    assert_eq!(c.get(format!("{base}/api/status")).bearer_auth("chute").send().await.unwrap().status(), 429);
    svc.stop();
}
