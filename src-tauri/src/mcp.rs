//! Optional Streamable HTTP MCP (stateless JSON responses). This service never
//! shares a listener or credentials with the extension. No arbitrary tool RPC.
use crate::{agent::ConfirmationRequestEvent, capture, settings::AgentMode, AppState};
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use subtle::ConstantTimeEq;
use tauri::{AppHandle, Emitter, Manager};
use tokio::{
    net::TcpListener,
    sync::{oneshot, Mutex as AsyncMutex},
};
use tokio_util::sync::CancellationToken;

static NEXT: AtomicU64 = AtomicU64::new(1);
pub fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}
#[derive(Clone, Serialize)]
pub struct Connection {
    url: String,
    token: String,
}
#[derive(Default)]
pub struct Hub(AsyncMutex<Option<(Connection, Arc<Server>)>>);
type Pending = Option<(u64, oneshot::Sender<bool>)>;
struct Server {
    auth: String,
    host: String,
    cancel: CancellationToken,
    pending: Mutex<Pending>,
    app: Option<AppHandle>,
}
impl Hub {
    pub async fn configure(
        &self,
        app: AppHandle,
        enable: Option<bool>,
    ) -> Result<Option<Connection>, String> {
        let mut guard = self.0.lock().await;
        if let Some(enabled) = enable {
            if let Some((_, old)) = guard.take() {
                old.cancel.cancel();
            }
            if enabled {
                *guard = Some(start(Some(app)).await.map_err(|_| "MCP could not start")?);
            }
        }
        Ok(guard.as_ref().map(|(c, _)| c.clone()))
    }
    pub async fn resolve(&self, id: u64, ok: bool) -> bool {
        self.0
            .lock()
            .await
            .as_ref()
            .is_some_and(|(_, s)| s.resolve(id, ok))
    }
    pub async fn dismiss(&self) {
        if let Some((_, s)) = self.0.lock().await.as_ref() {
            s.pending.lock().unwrap().take();
        }
    }
}

async fn start(app: Option<AppHandle>) -> std::io::Result<(Connection, Arc<Server>)> {
    let socket = TcpListener::bind("127.0.0.1:0").await?;
    let host = socket.local_addr()?.to_string();
    let token = rand::random::<[u8; 32]>()
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    let info = Connection {
        url: format!("http://{host}/mcp"),
        token,
    };
    let server = Arc::new(Server {
        auth: format!("Bearer {}", info.token),
        host,
        cancel: CancellationToken::new(),
        pending: Mutex::new(None),
        app,
    });
    let http = Router::new()
        .route("/mcp", post(rpc))
        .layer(DefaultBodyLimit::max(16384))
        .with_state(server.clone());
    let cancel = server.cancel.clone();
    tokio::spawn(async move {
        let _ = axum::serve(socket, http)
            .with_graceful_shutdown(cancel.cancelled_owned())
            .await;
    });
    Ok((info, server))
}

fn tools() -> Value {
    let mut tools = Vec::new();
    for (name,description) in [
        ("opendive_status","Current stage, step and mode. No window titles or screen data."),
        ("opendive_run_task","Ask the local user to start a task in the current OpenDive mode. Approval starts the task asynchronously. Never send secrets."),
        ("opendive_observe","Request one full screenshot of the primary display. Requires fresh local approval every time."),
        ("opendive_stop","Stop the current OpenDive task and cancel pending approval."),
    ]{
        let mut schema=json!({"type":"object","additionalProperties":false,"properties":{}});
        if name=="opendive_run_task"{
            schema["properties"]["prompt"]=json!({"type":"string","minLength":1,"maxLength":1000});
            schema["required"]=json!(["prompt"]);
        }
        tools.push(json!({"name":name,"description":description,"inputSchema":schema,
            "annotations":{"readOnlyHint":matches!(name,"opendive_status"|"opendive_observe")}}));
    }
    json!({"tools":tools})
}

fn err(id: &Value, code: i32, message: &str) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})).into_response()
}
fn text(message: &str) -> Value {
    json!({"content":[{"type":"text","text":message}]})
}
fn denied(message: &str) -> Value {
    let mut v = text(message);
    v["isError"] = json!(true);
    v
}
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2026-07-28"];
async fn rpc(State(s): State<Arc<Server>>, headers: HeaderMap, Json(req): Json<Value>) -> Response {
    if s.cancel.is_cancelled()
        || headers.contains_key(header::ORIGIN)
        || headers.get(header::HOST).map(|v| v.as_bytes()) != Some(s.host.as_bytes())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !headers
        .get(header::AUTHORIZATION)
        .is_some_and(|v| bool::from(v.as_bytes().ct_eq(s.auth.as_bytes())))
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if headers
        .get("mcp-protocol-version")
        .is_some_and(|v| !VERSIONS.contains(&v.to_str().unwrap_or_default()))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let id = &req["id"];
    let method = req["method"].as_str().unwrap_or_default();
    if req["jsonrpc"] != "2.0" || method.is_empty() {
        return err(&Value::Null, -32600, "Invalid request");
    }
    if req.get("id").is_none() {
        // Never execute tools in a notification.
        return StatusCode::ACCEPTED.into_response();
    }
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return err(&Value::Null, -32600, "Invalid id");
    }
    let p = &req["params"];
    let result = match method {
        "initialize" => {
            let requested = p["protocolVersion"].as_str().unwrap_or_default();
            let version = if VERSIONS.contains(&requested) {
                requested
            } else {
                VERSIONS[0]
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"opendive","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or_default();
            let empty = json!({});
            let args = p.get("arguments").unwrap_or(&empty);
            let Some(fields) = args.as_object() else {
                return err(id, -32602, "Expected an argument object");
            };
            let prompt = if name == "opendive_run_task" {
                let t = args["prompt"].as_str().unwrap_or_default().trim();
                if fields.len() != 1
                    || t.is_empty()
                    || t.chars().count() > 1000
                    || t.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202A}'..='\u{202E}'|'\u{2066}'..='\u{2069}')
                    })
                {
                    return err(id, -32602, "Invalid task");
                }
                Some(t)
            } else {
                if !fields.is_empty()
                    || !matches!(
                        name,
                        "opendive_observe" | "opendive_stop" | "opendive_status"
                    )
                {
                    return err(id, -32602, "Unknown tool or arguments");
                }
                None
            };
            s.call(name, prompt).await
        }
        _ => return err(id, -32601, "Unsupported method"),
    };
    Json(json!({"jsonrpc":"2.0","id":id,"result":result})).into_response()
}

struct Approval<'a>(&'a Server, u64);
impl Drop for Approval<'_> {
    fn drop(&mut self) {
        let mut pending = self.0.pending.lock().unwrap();
        if pending.as_ref().is_some_and(|(id, _)| *id == self.1) {
            pending.take();
        }
        if let Some(app) = &self.0.app {
            let _ = app.emit_to("command-bar", "mcp:closed", self.1);
        }
    }
}
impl Server {
    fn reserve(&self) -> Option<(Approval<'_>, oneshot::Receiver<bool>)> {
        let mut guard = self.pending.lock().unwrap();
        if guard.is_some() || self.cancel.is_cancelled() {
            return None;
        }
        let id = next_id();
        let (tx, rx) = oneshot::channel();
        *guard = Some((id, tx));
        Some((Approval(self, id), rx))
    }
    fn resolve(&self, id: u64, ok: bool) -> bool {
        let mut guard = self.pending.lock().unwrap();
        if !guard.as_ref().is_some_and(|(current, _)| *current == id) {
            return false;
        }
        guard.take().unwrap().1.send(ok).is_ok()
    }
    async fn call(&self, name: &str, prompt: Option<&str>) -> Value {
        let Some(app) = &self.app else {
            return denied("No desktop");
        };
        let state = app.state::<AppState>();
        let rt = &state.runtime;
        let mode = state.settings.read().await.mode;
        if name == "opendive_status" {
            let snap = rt.snapshot();
            return text(
                &json!({"mode":mode,"active":snap.active,"stage":snap.status,"step":snap.step})
                    .to_string(),
            );
        }
        if name == "opendive_stop" {
            self.pending.lock().unwrap().take();
            rt.emergency_stop(app, "Local MCP stop").await;
            return text("Stopped");
        }
        let Some((approval, rx)) = self.reserve() else {
            return denied("Another request is pending");
        };
        if rt.coordinator.is_active() {
            return denied("Desktop is busy");
        }
        let tr = state.settings.read().await.language == "tr";
        let reason = match (prompt, tr, mode) {
            (None, true, _) => "MCP · Ana ekranın tamamını bağlı istemciyle bir kez paylaş?",
            (None, false, _) => {
                "MCP · Share the entire primary display with the connected client once?"
            }
            (Some(_), true, AgentMode::Autonomous) => "MCP · Fare ve klavye denetimine izin ver?",
            (Some(_), false, AgentMode::Autonomous) => {
                "MCP · Allow mouse and keyboard control for this task?"
            }
            (Some(_), true, _) => "MCP · Rehber görevini başlat?",
            _ => "MCP · Start this task in Guide Mode?",
        };
        crate::show_and_focus_pill(app);
        let event = ConfirmationRequestEvent {
            id: approval.1,
            run_id: 0,
            window_title: String::new(),
            reasons: vec![reason.into()],
            matched_keywords: vec![],
            actions: vec![],
            target_control: None,
            overlay_text: prompt.unwrap_or_default().into(),
        };
        if app
            .emit_to("command-bar", "agent:confirmation-required", event)
            .is_err()
        {
            return denied("No local approval UI");
        }
        let ok = tokio::select! {_ = self.cancel.cancelled()=>false, _=tokio::time::sleep(Duration::from_secs(45))=>false, answer=rx=>answer.unwrap_or(false)};
        drop(approval);
        if !ok
            || self.cancel.is_cancelled()
            || rt.coordinator.is_active()
            || state.settings.read().await.mode != mode
        {
            return denied("Declined, busy or expired");
        }
        crate::platform_win::restore_external_foreground();
        if let Some(task) = prompt {
            return match rt
                .submit_external(app.clone(), task.to_owned(), mode, &self.cancel)
                .await
            {
                Ok(_) => text("Started. Check opendive_status for progress."),
                Err(_) => denied("Could not start task"),
            };
        }
        let frame = tokio::task::spawn_blocking(|| {
            capture::capture_active_screen(
                &mut capture::FrameDeduplicator::new(),
                capture::CaptureFormat::Jpeg,
                None,
            )
        })
        .await;
        match frame {
            Ok(Ok(f)) if !self.cancel.is_cancelled() => {
                json!({"content":[{"type":"image","data":f.base64_data,"mimeType":f.mime_type}]})
            }
            _ => denied("Capture unavailable"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn mcp_loopback_auth_discovery_and_denial() {
        let (info, service) = start(None).await.unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let post = |method: &str, params: Value| {
            client
                .post(&info.url)
                .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
        };
        assert_eq!(
            post("tools/list", json!({})).send().await.unwrap().status(),
            401
        );
        let auth = |method: &str, p: Value| post(method, p).bearer_auth(&info.token);
        for (key, value) in [
            ("Origin", "https://example.org"),
            ("Host", "attacker.invalid"),
        ] {
            assert_eq!(
                auth("tools/list", json!({}))
                    .header(key, value)
                    .send()
                    .await
                    .unwrap()
                    .status(),
                403
            );
        }
        let result = auth("initialize", json!({"protocolVersion":"2025-06-18"}))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(result["result"]["protocolVersion"], "2025-06-18");
        let names = auth("tools/list", json!({}))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(names["result"]["tools"].as_array().unwrap().len(), 4);
        for params in [
            json!({"name":"shell"}),
            json!({"name":"opendive_run_task","arguments":{"prompt":"hi","approve":true}}),
            json!({"name":"opendive_run_task","arguments":{"prompt":" "}}),
        ] {
            let v = auth("tools/call", params)
                .send()
                .await
                .unwrap()
                .json::<Value>()
                .await
                .unwrap();
            assert_eq!(v["error"]["code"], -32602);
        }
        let v = auth("tools/call", json!({"name":"opendive_observe"}))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(v["result"]["isError"], true);
        assert!(!v.to_string().contains(&info.token));
        service.cancel.cancel();
        assert!(service.reserve().is_none());
    }
    #[tokio::test]
    async fn approvals_expire_and_cannot_be_replayed() {
        let (_, s) = start(None).await.unwrap();
        let (approval, rx) = s.reserve().unwrap();
        assert!(s.reserve().is_none());
        let expired = approval.1;
        drop(approval);
        assert!(rx.await.is_err());
        let (new, rx) = s.reserve().unwrap();
        assert!(!s.resolve(expired, true));
        assert!(s.resolve(new.1, false));
        assert!(!s.resolve(new.1, true));
        assert!(!rx.await.unwrap());
        s.cancel.cancel();
    }
}

#[cfg(test)]
#[tokio::test]
#[ignore = "Needs the Python MCP SDK installed in OPENDIVE_MCP_PYTHON"]
async fn official_sdk_over_http() {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    let (info, svc) = start(None).await.unwrap();
    let mut child = tokio::process::Command::new(
        std::env::var_os("OPENDIVE_MCP_PYTHON").expect("set OPENDIVE_MCP_PYTHON"),
    )
    .arg("../tests/mcp_client.py")
    .kill_on_drop(true)
    .stdin(Stdio::piped())
    .spawn()
    .unwrap();
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(serde_json::to_string(&info).unwrap().as_bytes())
        .await
        .unwrap();
    drop(input);
    let status = tokio::time::timeout(Duration::from_secs(20), child.wait())
        .await
        .unwrap()
        .unwrap();
    svc.cancel.cancel();
    assert!(status.success());
}
