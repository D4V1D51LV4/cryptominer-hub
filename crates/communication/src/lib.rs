//! Serviço local de comunicação com o CryptoMiner Hub Mobile.
//!
//! * Desligado por padrão; só escuta quando o usuário ativa "Conectar smartphone".
//! * HTTPS/WSS com certificado autoassinado; o celular fixa a impressão digital
//!   SHA-256 recebida no QR Code (certificate pinning).
//! * Pareamento: código de uso único que expira em 5 minutos + confirmação do
//!   usuário na tela do computador. Cada aparelho recebe um token próprio
//!   (guardado só como hash) e pode ser revogado a qualquer momento.
//! * Acesso: token de sessão de curta duração (1 h) obtido com o token do aparelho.
//! * Nunca abre portas no roteador nem usa UPnP.

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chm_security::{ct_eq, hash_token, random_token, TlsIdentity};
use chm_storage::Db;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

pub const API_VERSION: &str = "1";
const PAIR_TTL: Duration = Duration::from_secs(300);
const SESSION_TTL: Duration = Duration::from_secs(3600);
const MAX_FAILURES: u32 = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum RemoteCommand {
    Start,
    Pause,
    Resume,
    Stop,
    Restart,
    SetProfile { profile: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRequestInfo {
    pub device_name: String,
    pub device_model: String,
    pub remote_ip: String,
    pub short_code: String,
}

/// Dados e ações do aplicativo desktop expostos ao celular.
pub trait Backend: Send + Sync + 'static {
    fn status(&self) -> Value;
    fn hardware(&self) -> Value;
    fn statistics(&self) -> Value;
    fn history(&self, days: u32) -> Value;
    fn wallets(&self) -> Value;
    fn pools(&self) -> Value;
    fn settings(&self) -> Value;
    fn command(&self, device_name: String, cmd: RemoteCommand) -> BoxFut<Result<Value, String>>;
    /// Pede confirmação ao usuário no computador. `true` = aprovado.
    fn confirm_pairing(&self, info: PairRequestInfo) -> BoxFut<bool>;
    /// Fluxo de atualizações (snapshots e eventos) para o WebSocket.
    fn subscribe(&self) -> broadcast::Receiver<Value>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingTicket {
    pub short_code: String,
    pub expires_at: String,
    /// Conteúdo do QR Code (JSON).
    pub qr_payload: String,
    pub hosts: Vec<String>,
    pub port: u16,
    pub fingerprint: String,
}

struct PendingPair {
    code_hash: String,
    short_code: String,
    expires: Instant,
    attempts: u32,
    in_use: bool,
}

struct SessionTok {
    device_id: String,
    device_name: String,
    expires: Instant,
}

pub struct RemoteService {
    backend: Arc<dyn Backend>,
    db: Arc<Db>,
    identity: TlsIdentity,
    desktop_name: String,
    pairing: Mutex<Option<PendingPair>>,
    sessions: Mutex<HashMap<String, SessionTok>>,
    failures: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    handle: Mutex<Option<axum_server::Handle>>,
    port: Mutex<u16>,
}

#[derive(Debug)]
pub struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
fn api_err(code: StatusCode, msg: impl Into<String>) -> ApiError {
    ApiError(code, msg.into())
}

/// Endereços IPv4 privados da rede local (não inclui loopback nem endereços públicos).
pub fn lan_hosts() -> Vec<String> {
    let mut v: Vec<String> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some(ip.to_string()),
            _ => None,
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

impl RemoteService {
    pub fn new(backend: Arc<dyn Backend>, db: Arc<Db>, identity: TlsIdentity, desktop_name: String) -> Arc<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        Arc::new(Self {
            backend,
            db,
            identity,
            desktop_name,
            pairing: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            failures: Mutex::new(HashMap::new()),
            handle: Mutex::new(None),
            port: Mutex::new(0),
        })
    }

    pub fn fingerprint(&self) -> &str {
        &self.identity.fingerprint
    }

    pub fn is_running(&self) -> bool {
        self.handle.lock().unwrap().is_some()
    }

    pub fn port(&self) -> u16 {
        *self.port.lock().unwrap()
    }

    pub fn router(self: &Arc<Self>) -> Router {
        Router::new()
            .route("/api/health", get(health))
            .route("/api/devices/pair", post(pair))
            .route("/api/auth/session", post(session))
            .route("/api/status", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.status()) }))
            .route("/api/hardware", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.hardware()) }))
            .route("/api/mining/statistics", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.statistics()) }))
            .route("/api/mining/history", get(history))
            .route("/api/wallets", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.wallets()) }))
            .route("/api/pools", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.pools()) }))
            .route("/api/settings", get(|a: AuthDevice, s: State<Arc<RemoteService>>| async move { let _ = a; Json(s.backend.settings()) }))
            .route("/api/devices", get(list_devices))
            .route("/api/devices/{id}", delete(revoke_device))
            .route("/api/mining/start", post(|a: AuthDevice, s: State<Arc<RemoteService>>| cmd(a, s, RemoteCommand::Start)))
            .route("/api/mining/pause", post(|a: AuthDevice, s: State<Arc<RemoteService>>| cmd(a, s, RemoteCommand::Pause)))
            .route("/api/mining/resume", post(|a: AuthDevice, s: State<Arc<RemoteService>>| cmd(a, s, RemoteCommand::Resume)))
            .route("/api/mining/stop", post(|a: AuthDevice, s: State<Arc<RemoteService>>| cmd(a, s, RemoteCommand::Stop)))
            .route("/api/mining/restart", post(|a: AuthDevice, s: State<Arc<RemoteService>>| cmd(a, s, RemoteCommand::Restart)))
            .route("/api/mining/profile", post(set_profile))
            .route("/api/ws", get(ws_upgrade))
            .with_state(self.clone())
    }

    /// Inicia o serviço HTTPS em todas as interfaces locais, na porta indicada.
    pub async fn start(self: &Arc<Self>, port: u16) -> Result<u16, String> {
        if self.is_running() {
            return Ok(self.port());
        }
        let cfg = axum_server::tls_rustls::RustlsConfig::from_pem(self.identity.cert_pem.as_bytes().to_vec(), self.identity.key_pem.as_bytes().to_vec())
            .await
            .map_err(|e| format!("certificado TLS: {e}"))?;
        let addr = SocketAddr::from(([0, 0, 0, 0], port));
        // Testa a porta antes para dar erro claro.
        let probe = std::net::TcpListener::bind(addr).map_err(|e| format!("A porta {port} está em uso ou bloqueada: {e}"))?;
        let real_port = probe.local_addr().map(|a| a.port()).unwrap_or(port);
        drop(probe);
        let addr = SocketAddr::from(([0, 0, 0, 0], real_port));
        let handle = axum_server::Handle::new();
        let app = self.router();
        let h2 = handle.clone();
        tokio::spawn(async move {
            if let Err(e) = axum_server::bind_rustls(addr, cfg).handle(h2).serve(app.into_make_service_with_connect_info::<SocketAddr>()).await {
                tracing::error!("serviço remoto encerrado: {e}");
            }
        });
        *self.handle.lock().unwrap() = Some(handle);
        *self.port.lock().unwrap() = real_port;
        Ok(real_port)
    }

    pub fn stop(&self) {
        if let Some(h) = self.handle.lock().unwrap().take() {
            h.graceful_shutdown(Some(Duration::from_secs(2)));
        }
        self.sessions.lock().unwrap().clear();
        *self.pairing.lock().unwrap() = None;
    }

    /// Gera um novo código de pareamento (uso único, 5 minutos).
    pub fn start_pairing(&self) -> Result<PairingTicket, String> {
        if !self.is_running() {
            return Err("Ative o acesso pelo celular antes de parear.".into());
        }
        let code = random_token(24);
        let short = chm_security::numeric_code(6);
        let hosts = lan_hosts();
        if hosts.is_empty() {
            return Err("Nenhuma rede local encontrada. Conecte o computador ao Wi-Fi ou cabo da mesma rede do celular.".into());
        }
        let port = self.port();
        let payload = json!({
            "v": 1,
            "app": "cryptominer-hub",
            "name": self.desktop_name,
            "hosts": hosts,
            "port": port,
            "fp": self.identity.fingerprint,
            "code": code,
            "short": short,
        })
        .to_string();
        *self.pairing.lock().unwrap() = Some(PendingPair { code_hash: hash_token(&code), short_code: short.clone(), expires: Instant::now() + PAIR_TTL, attempts: 0, in_use: false });
        Ok(PairingTicket {
            short_code: short,
            expires_at: (chrono::Utc::now() + chrono::Duration::from_std(PAIR_TTL).unwrap()).to_rfc3339(),
            qr_payload: payload,
            hosts,
            port,
            fingerprint: self.identity.fingerprint.clone(),
        })
    }

    pub fn cancel_pairing(&self) {
        *self.pairing.lock().unwrap() = None;
    }

    /// Revoga o aparelho e derruba as sessões dele imediatamente.
    pub fn revoke(&self, device_id: &str) -> bool {
        let ok = self.db.revoke_device(device_id).unwrap_or(false);
        self.sessions.lock().unwrap().retain(|_, s| s.device_id != device_id);
        ok
    }

    fn blocked(&self, ip: IpAddr) -> bool {
        let mut f = self.failures.lock().unwrap();
        if let Some((n, since)) = f.get(&ip).copied() {
            if since.elapsed() > Duration::from_secs(600) {
                f.remove(&ip);
                return false;
            }
            return n >= MAX_FAILURES;
        }
        false
    }

    fn fail(&self, ip: IpAddr) {
        let mut f = self.failures.lock().unwrap();
        let e = f.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
    }

    fn authenticate(&self, token: &str) -> Option<(String, String)> {
        let h = hash_token(token);
        let mut s = self.sessions.lock().unwrap();
        s.retain(|_, v| v.expires > Instant::now());
        let tok = s.get(&h)?;
        let dev = self.db.active_device(&tok.device_id).ok().flatten()?;
        Some((dev.id, tok.device_name.clone()))
    }
}

// ---------------- extrator de autenticação ----------------

pub struct AuthDevice {
    pub device_id: String,
    pub device_name: String,
}

impl FromRequestParts<Arc<RemoteService>> for AuthDevice {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &Arc<RemoteService>) -> Result<Self, Self::Rejection> {
        let ip = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
        if st.blocked(ip) {
            return Err(api_err(StatusCode::TOO_MANY_REQUESTS, "Muitas tentativas inválidas. Aguarde alguns minutos."));
        }
        let header = parts.headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(String::from);
        let query = parts.uri.query().and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("access_token=")).map(String::from));
        let Some(tok) = header.or(query) else {
            return Err(api_err(StatusCode::UNAUTHORIZED, "Autenticação necessária."));
        };
        match st.authenticate(&tok) {
            Some((id, name)) => {
                let _ = st.db.touch_device(&id);
                Ok(AuthDevice { device_id: id, device_name: name })
            }
            None => {
                st.fail(ip);
                Err(api_err(StatusCode::UNAUTHORIZED, "Sessão inválida, expirada ou aparelho revogado."))
            }
        }
    }
}

// ---------------- handlers ----------------

async fn health(State(st): State<Arc<RemoteService>>) -> Json<Value> {
    Json(json!({ "app": "cryptominer-hub", "api_version": API_VERSION, "name": st.desktop_name, "pairing_required": true }))
}

#[derive(Deserialize)]
struct PairBody {
    code: String,
    device_name: String,
    #[serde(default)]
    device_model: String,
}

fn clean_name(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).take(40).collect();
    if t.trim().is_empty() {
        "Celular".into()
    } else {
        t.trim().into()
    }
}

async fn pair(State(st): State<Arc<RemoteService>>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(b): Json<PairBody>) -> Result<Json<Value>, ApiError> {
    let ip = addr.ip();
    if st.blocked(ip) {
        return Err(api_err(StatusCode::TOO_MANY_REQUESTS, "Muitas tentativas inválidas."));
    }
    let short = {
        let mut p = st.pairing.lock().unwrap();
        let Some(pp) = p.as_mut() else {
            return Err(api_err(StatusCode::GONE, "Nenhum pareamento em andamento. Gere um novo QR Code no computador."));
        };
        if pp.expires < Instant::now() {
            *p = None;
            return Err(api_err(StatusCode::GONE, "O QR Code expirou. Gere um novo no computador."));
        }
        if pp.in_use {
            return Err(api_err(StatusCode::CONFLICT, "Outro pareamento está aguardando confirmação."));
        }
        pp.attempts += 1;
        if !ct_eq(&pp.code_hash, &hash_token(&b.code)) {
            let too_many = pp.attempts >= 5;
            if too_many {
                *p = None;
            }
            drop(p);
            st.fail(ip);
            return Err(api_err(StatusCode::UNAUTHORIZED, "Código de pareamento inválido."));
        }
        pp.in_use = true;
        pp.short_code.clone()
    };
    let info = PairRequestInfo { device_name: clean_name(&b.device_name), device_model: clean_name(&b.device_model), remote_ip: ip.to_string(), short_code: short };
    let approved = tokio::time::timeout(Duration::from_secs(120), st.backend.confirm_pairing(info.clone())).await.unwrap_or(false);
    *st.pairing.lock().unwrap() = None; // uso único, aprovado ou não
    if !approved {
        return Err(api_err(StatusCode::FORBIDDEN, "Pareamento recusado ou não confirmado no computador."));
    }
    let device_id = uuid::Uuid::new_v4().to_string();
    let token = random_token(32);
    st.db.add_device(&device_id, &info.device_name, &hash_token(&token)).map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let _ = st.db.add_event("info", "device-paired", &format!("Smartphone '{}' pareado ({}).", info.device_name, info.remote_ip), None);
    Ok(Json(json!({ "device_id": device_id, "device_token": token, "desktop_name": st.desktop_name, "fingerprint": st.identity.fingerprint })))
}

#[derive(Deserialize)]
struct SessionBody {
    device_id: String,
    device_token: String,
}

async fn session(State(st): State<Arc<RemoteService>>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(b): Json<SessionBody>) -> Result<Json<Value>, ApiError> {
    let ip = addr.ip();
    if st.blocked(ip) {
        return Err(api_err(StatusCode::TOO_MANY_REQUESTS, "Muitas tentativas inválidas."));
    }
    let dev = st.db.active_device(&b.device_id).ok().flatten();
    match dev {
        Some(d) if ct_eq(&d.token_hash, &hash_token(&b.device_token)) => {
            let access = random_token(32);
            st.sessions.lock().unwrap().insert(hash_token(&access), SessionTok { device_id: d.id.clone(), device_name: d.name.clone(), expires: Instant::now() + SESSION_TTL });
            let _ = st.db.touch_device(&d.id);
            Ok(Json(json!({ "access_token": access, "expires_in": SESSION_TTL.as_secs(), "device_name": d.name })))
        }
        _ => {
            st.fail(ip);
            Err(api_err(StatusCode::UNAUTHORIZED, "Aparelho não autorizado ou revogado. Faça o pareamento novamente."))
        }
    }
}

#[derive(Deserialize)]
struct HistQ {
    days: Option<u32>,
}

async fn history(_a: AuthDevice, State(st): State<Arc<RemoteService>>, Query(q): Query<HistQ>) -> Json<Value> {
    Json(st.backend.history(q.days.unwrap_or(7).clamp(1, 90)))
}

async fn list_devices(_a: AuthDevice, State(st): State<Arc<RemoteService>>) -> Json<Value> {
    Json(serde_json::to_value(st.db.devices().unwrap_or_default()).unwrap_or_default())
}

/// Pelo celular, um aparelho só pode revogar a si mesmo. Outros aparelhos são revogados no computador.
async fn revoke_device(a: AuthDevice, State(st): State<Arc<RemoteService>>, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    if id != a.device_id {
        return Err(api_err(StatusCode::FORBIDDEN, "Pelo celular só é possível desconectar este próprio aparelho. Use o computador para revogar outros."));
    }
    st.revoke(&id);
    Ok(Json(json!({ "revoked": true })))
}

async fn cmd(a: AuthDevice, State(st): State<Arc<RemoteService>>, c: RemoteCommand) -> Result<Json<Value>, ApiError> {
    st.backend.command(a.device_name, c).await.map(Json).map_err(|e| api_err(StatusCode::CONFLICT, e))
}

#[derive(Deserialize)]
struct ProfileBody {
    profile: String,
}

async fn set_profile(a: AuthDevice, s: State<Arc<RemoteService>>, Json(b): Json<ProfileBody>) -> Result<Json<Value>, ApiError> {
    cmd(a, s, RemoteCommand::SetProfile { profile: b.profile }).await
}

async fn ws_upgrade(a: AuthDevice, State(st): State<Arc<RemoteService>>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |sock| ws_loop(sock, st, a.device_id))
}

async fn ws_loop(mut sock: WebSocket, st: Arc<RemoteService>, device_id: String) {
    let mut rx = st.backend.subscribe();
    let first = json!({ "type": "status", "data": st.backend.status() }).to_string();
    if sock.send(Message::Text(first.into())).await.is_err() {
        return;
    }
    let mut check = tokio::time::interval(Duration::from_secs(15));
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(v) => { if sock.send(Message::Text(v.to_string().into())).await.is_err() { break; } }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            _ = check.tick() => {
                // Revogação tem efeito imediato também no WebSocket.
                if st.db.active_device(&device_id).ok().flatten().is_none() {
                    let _ = sock.send(Message::Close(None)).await;
                    break;
                }
                if sock.send(Message::Ping(Vec::new().into())).await.is_err() { break; }
            }
            incoming = sock.recv() => {
                match incoming { Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break, _ => {} }
            }
        }
    }
}

#[cfg(test)]
mod tests;
