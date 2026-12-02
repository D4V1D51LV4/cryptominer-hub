//! MINERADOR SIMULADO — USO EXCLUSIVO EM TESTES AUTOMATIZADOS.
//!
//! Imita a API HTTP do XMRig (`/2/summary`, `/json_rpc`) para testar o
//! gerenciador sem minerar de verdade. Só é compilado com a feature
//! `test-fake-miner` e nunca é empacotado no aplicativo final.
//! Os números produzidos são artificiais e identificados como tal.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg_path = args.iter().position(|a| a == "--config").and_then(|i| args.get(i + 1)).expect("--config");
    let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cfg_path).unwrap()).unwrap();
    let port = cfg["http"]["port"].as_u64().unwrap() as u16;
    let token = cfg["http"]["access-token"].as_str().unwrap().to_string();
    let pass = cfg["pools"][0]["pass"].as_str().unwrap_or("").to_string();
    let crash_after: Option<u64> = pass.strip_prefix("fake-crash-after=").and_then(|s| s.parse().ok());
    println!("[SIMULADO] minerador de teste iniciado — NÃO minera de verdade");

    let start = Instant::now();
    let paused = Arc::new(AtomicBool::new(false));
    if let Some(secs) = crash_after {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            println!("[SIMULADO] falha simulada");
            std::process::exit(3);
        });
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    for stream in listener.incoming() {
        let Ok(mut s) = stream else { continue };
        let mut reader = BufReader::new(s.try_clone().unwrap());
        let mut first = String::new();
        if reader.read_line(&mut first).is_err() {
            continue;
        }
        let mut auth_ok = false;
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h).is_err() || h == "\r\n" || h.is_empty() {
                break;
            }
            let hl = h.to_lowercase();
            if hl.starts_with("authorization:") && h.trim().ends_with(&format!("Bearer {token}")) {
                auth_ok = true;
            }
            if hl.starts_with("content-length:") {
                len = hl[15..].trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; len];
        let _ = reader.read_exact(&mut body);
        let (code, resp) = if !auth_ok {
            ("401 Unauthorized", "{}".to_string())
        } else if first.starts_with("GET /2/summary") {
            let up = start.elapsed().as_secs();
            let p = paused.load(Ordering::SeqCst);
            let h = if p { 0.0 } else { 1000.0 };
            (
                "200 OK",
                serde_json::json!({
                    "version": "simulado", "uptime": up, "paused": p, "algo": "rx/0",
                    "hashrate": {"total": [h, h, null], "highest": 1000.0},
                    "results": {"shares_good": up / 2, "shares_total": up / 2, "diff_current": 1000},
                    "connection": {"pool": "127.0.0.1:3333", "uptime": up, "ping": 1, "failures": 0, "accepted": up / 2, "rejected": 0},
                    "cpu": {"threads": 2}
                })
                .to_string(),
            )
        } else if first.starts_with("POST /json_rpc") {
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match v["method"].as_str() {
                Some("pause") => paused.store(true, Ordering::SeqCst),
                Some("resume") => paused.store(false, Ordering::SeqCst),
                _ => {}
            }
            ("200 OK", r#"{"id":1,"jsonrpc":"2.0","result":{"status":"OK"}}"#.to_string())
        } else {
            ("404 Not Found", "{}".to_string())
        };
        let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}", resp.len());
    }
}
