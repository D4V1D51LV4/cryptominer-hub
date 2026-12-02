//! Servidor REAL do CryptoMiner Hub (RemoteService) com backend de TESTE, para validar a
//! interoperabilidade com o cliente Kotlin do Android. Aprova pareamentos automaticamente
//! (somente neste exemplo) e grava o conteúdo do QR Code em um arquivo.
//!
//!   cargo run -p chm-communication --example interop_server -- <arquivo_qr.json> <segundos>

use chm_communication::*;
use chm_storage::Db;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::broadcast;

struct TestBackend {
    tx: broadcast::Sender<Value>,
}

impl Backend for TestBackend {
    fn status(&self) -> Value {
        json!({"state": "stopped", "state_label": "Mineração parada (servidor de teste)", "computer_name": "interop"})
    }
    fn hardware(&self) -> Value { json!({}) }
    fn statistics(&self) -> Value { json!({}) }
    fn history(&self, _d: u32) -> Value { json!({"sessions": [], "hourly": [], "daily": [], "payments": [], "events": []}) }
    fn wallets(&self) -> Value { json!([]) }
    fn pools(&self) -> Value { json!([]) }
    fn settings(&self) -> Value { json!({"profile": "equilibrado"}) }
    fn command(&self, _d: String, c: RemoteCommand) -> BoxFut<Result<Value, String>> {
        let tx = self.tx.clone();
        Box::pin(async move {
            let _ = tx.send(json!({"type": "event", "data": {"kind": "started", "level": "info", "message": format!("comando {c:?} recebido")}}));
            Ok(json!({"state": "mining", "state_label": "Minerando (teste)", "computer_name": "interop"}))
        })
    }
    fn confirm_pairing(&self, _i: PairRequestInfo) -> BoxFut<bool> {
        Box::pin(async { true })
    }
    fn subscribe(&self) -> broadcast::Receiver<Value> {
        self.tx.subscribe()
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "interop-qr.json".into());
    let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(120);
    let dir = tempfile_dir();
    let id = chm_security::tls_identity(&dir).expect("tls");
    let db = Arc::new(Db::open_in_memory().unwrap());
    let (tx, _) = broadcast::channel(16);
    let svc = RemoteService::new(Arc::new(TestBackend { tx }), db, id, "interop".into());
    let port = svc.start(0).await.unwrap();
    let mut t = svc.start_pairing().unwrap();
    // Para o teste local, o primeiro host é o loopback.
    let mut v: Value = serde_json::from_str(&t.qr_payload).unwrap();
    v["hosts"] = json!(["127.0.0.1"]);
    t.qr_payload = v.to_string();
    std::fs::write(&out, &t.qr_payload).unwrap();
    println!("pronto na porta {port}; QR em {out}");
    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
    svc.stop();
    let _ = chm_security::secrets::delete(&chm_security::tls_key_name(&dir));
}

fn tempfile_dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("chm-interop-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
