use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_tungstenite::accept_hdr_async_with_config;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::Response as HttpResponse;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_BRIDGE_PORT: u16 = 47821;
const MAX_CLIENTS: usize = 1;
const MAX_MESSAGE_BYTES: usize = 256 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const DOM_TTL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DomElement {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub selector: String,
    #[serde(default)]
    pub x: u16,
    #[serde(default)]
    pub y: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DomSnapshot {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub elements: Vec<DomElement>,
}

impl DomSnapshot {
    pub fn matches(&self, window: &str) -> bool {
        let title = self.title.trim();
        if title.is_empty() {
            return false;
        }
        let candidate = window
            .trim()
            .strip_suffix(" - Google Chrome")
            .or_else(|| window.trim().strip_suffix(" - Microsoft Edge"))
            .or_else(|| window.trim().strip_suffix(" — Mozilla Firefox"))
            .unwrap_or(window.trim());
        candidate == title || crate::ui_tree::redact_sensitive_text(title) == candidate
    }
}

#[derive(Debug, Clone)]
struct TimedDomSnapshot {
    snapshot: DomSnapshot,
    captured_at: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeStatus {
    pub port: u16,
    pub url: String,
    pub token: String,
    pub connected_clients: usize,
    pub has_dom_snapshot: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum BridgeIncoming {
    Ping,
    Hello {
        #[serde(default)]
        client: String,
    },
    DomSnapshot {
        #[serde(default)]
        url: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        elements: Vec<DomElement>,
    },
}

pub struct WsBridge {
    pub port: u16,
    pub token: String,
    pub connected_clients: AtomicUsize,
    latest_dom_snapshot: RwLock<Option<TimedDomSnapshot>>,
    pub cmd_tx: broadcast::Sender<String>,
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        chars[..max_chars].iter().collect()
    }
}

fn constant_time_token_eq(provided: &str, expected: &str) -> bool {
    let a = provided.as_bytes();
    let b = expected.as_bytes();
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

fn is_allowed_origin(origin: Option<&str>) -> bool {
    match origin.map(str::trim) {
        // Non-browser native tools / local extension workers may omit Origin.
        None | Some("") => true,
        Some(orig) => {
            let lower = orig.to_ascii_lowercase();
            lower.starts_with("chrome-extension://")
                || lower.starts_with("moz-extension://")
                || lower.starts_with("safari-web-extension://")
                || lower.starts_with("extension://")
        }
    }
}

/// Rejects `?token=` query params so session tokens never leak into logs/URLs.
/// Accepts `Authorization: Bearer <TOKEN>`, `X-OpenDive-Token: <TOKEN>`, or
/// `Sec-WebSocket-Protocol: opendive-token.<TOKEN>`.
fn extract_header_token(req: &Request) -> (Option<String>, Option<String>) {
    if let Some(hdr) = req.headers().get("x-opendive-token") {
        if let Ok(s) = hdr.to_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return (Some(trimmed.to_string()), None);
            }
        }
    }
    if let Some(auth) = req.headers().get("authorization") {
        if let Ok(s) = auth.to_str() {
            if let Some(token) = s
                .strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
            {
                let trimmed = token.trim();
                if !trimmed.is_empty() {
                    return (Some(trimmed.to_string()), None);
                }
            }
        }
    }
    if let Some(proto) = req.headers().get("sec-websocket-protocol") {
        if let Ok(s) = proto.to_str() {
            for item in s.split(',').map(str::trim) {
                if let Some(tok) = item.strip_prefix("opendive-token.") {
                    if !tok.is_empty() {
                        return (Some(tok.to_string()), Some(item.to_string()));
                    }
                }
            }
        }
    }
    (None, None)
}

impl WsBridge {
    pub fn new(port: u16) -> Arc<Self> {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let token = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let (cmd_tx, _) = broadcast::channel(64);
        Arc::new(Self {
            port,
            token,
            connected_clients: AtomicUsize::new(0),
            latest_dom_snapshot: RwLock::new(None),
            cmd_tx,
        })
    }

    pub async fn status(&self) -> BridgeStatus {
        let has_dom = {
            let guard = self.latest_dom_snapshot.read().await;
            guard
                .as_ref()
                .is_some_and(|t| t.captured_at.elapsed() <= DOM_TTL)
        };
        BridgeStatus {
            port: self.port,
            url: format!("ws://127.0.0.1:{}", self.port),
            token: self.token.clone(),
            connected_clients: self.connected_clients.load(Ordering::Relaxed),
            has_dom_snapshot: has_dom,
        }
    }

    pub async fn clear_dom_snapshot(&self) {
        *self.latest_dom_snapshot.write().await = None;
    }

    pub async fn current_page(&self) -> Option<DomSnapshot> {
        let guard = self.latest_dom_snapshot.read().await;
        let timed = guard.as_ref()?;
        (timed.captured_at.elapsed() <= DOM_TTL
            && self.connected_clients.load(Ordering::SeqCst) == 1)
            .then(|| timed.snapshot.clone())
    }

    pub async fn format_dom_for_llm(&self, window: &str) -> Option<String> {
        use crate::ui_tree::redact_sensitive_text;
        let snap = self.current_page().await?;
        if !snap.matches(window) {
            return None;
        }
        let mut url = url::Url::parse(&snap.url).ok()?;
        if !matches!(url.scheme(), "https" | "http")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return None;
        }
        url.set_query(None);
        url.set_fragment(None);
        let mut out = format!(
            "Shared page (current sample only): {} ({})",
            redact_sensitive_text(&snap.title),
            truncate_str(url.as_str(), 200)
        );
        for el in snap.elements.iter().take(40) {
            out.push_str(&format!(
                "\n- {} {}",
                redact_sensitive_text(&el.tag),
                redact_sensitive_text(&el.text)
            ));
        }
        Some(out)
    }

    pub async fn start_on_listener(self: Arc<Self>, listener: TcpListener) {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let bridge = Arc::clone(&self);
                    tokio::spawn(async move {
                        let _ = handle_connection(bridge, stream).await;
                    });
                }
                Err(err) => {
                    tracing::warn!("ws_bridge accept error: {err}");
                    break;
                }
            }
        }
    }
}

pub async fn start_ws_bridge(port: u16) -> Result<(Arc<WsBridge>, u16), String> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Failed to bind ws_bridge on {addr}: {e}"))?;
    let bound_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let bridge = Arc::new(WsBridge {
        port: bound_port,
        ..Arc::try_unwrap(WsBridge::new(bound_port)).unwrap_or_else(|_| unreachable!())
    });

    let runner = Arc::clone(&bridge);
    tokio::spawn(async move {
        runner.start_on_listener(listener).await;
    });

    Ok((bridge, bound_port))
}

async fn handle_connection(bridge: Arc<WsBridge>, stream: TcpStream) -> Result<(), String> {
    if bridge.connected_clients.load(Ordering::SeqCst) >= MAX_CLIENTS {
        return Err("Max WS bridge clients reached".to_string());
    }

    let expected_token = bridge.token.clone();
    let active_count = bridge.connected_clients.load(Ordering::SeqCst);

    let callback = |req: &Request, mut response: Response| -> Result<Response, ErrorResponse> {
        if active_count >= MAX_CLIENTS {
            return Err(HttpResponse::builder()
                .status(429)
                .body(Some("Too Many Connections".to_string()))
                .unwrap());
        }

        let origin = req.headers().get("origin").and_then(|v| v.to_str().ok());
        if !is_allowed_origin(origin) {
            return Err(HttpResponse::builder()
                .status(403)
                .body(Some("Forbidden: disallowed Origin".to_string()))
                .unwrap());
        }

        let (provided, matched_proto) = extract_header_token(req);
        let valid = provided
            .as_deref()
            .is_some_and(|tok| constant_time_token_eq(tok, &expected_token));

        if !valid {
            return Err(HttpResponse::builder()
                .status(401)
                .body(Some(
                    "Unauthorized: missing or invalid header token".to_string(),
                ))
                .unwrap());
        }

        if let Some(proto) = matched_proto {
            if let Ok(val) = proto.parse() {
                response.headers_mut().append("Sec-WebSocket-Protocol", val);
            }
        }
        Ok(response)
    };

    let mut ws_cfg = WebSocketConfig::default();
    ws_cfg.max_message_size = Some(MAX_MESSAGE_BYTES);
    ws_cfg.max_frame_size = Some(MAX_MESSAGE_BYTES);

    let mut ws = tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        accept_hdr_async_with_config(stream, callback, Some(ws_cfg)),
    )
    .await
    .map_err(|_| "WS handshake timed out".to_string())?
    .map_err(|e| format!("WS handshake rejected: {e}"))?;

    bridge
        .connected_clients
        .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
        .map_err(|_| "A browser is already paired".to_string())?;
    let mut cmd_rx = bridge.cmd_tx.subscribe();

    loop {
        tokio::select! {
            incoming = ws.next() => {
                match incoming {
                    Some(Ok(msg)) => {
                        if msg.is_text() {
                            let text = msg.to_text().unwrap_or("");
                            match serde_json::from_str::<BridgeIncoming>(text) {
                                Ok(BridgeIncoming::Ping) => {
                                    let _ = ws.send(Message::Text(r#"{"type":"pong","protocol":"opendive-bridge/1.0"}"#.into())).await;
                                }
                                Ok(BridgeIncoming::Hello { client }) => {
                                    let reply = serde_json::json!({
                                        "type": "welcome",
                                        "protocol": "opendive-bridge/1.0",
                                        "client": truncate_str(&client, 64)
                                    });
                                    let _ = ws.send(Message::Text(reply.to_string().into())).await;
                                }
                                Ok(BridgeIncoming::DomSnapshot { url, title, mut elements }) => {
                                    if elements.len() > 40 {
                                        elements.truncate(40);
                                    }
                                    let snap = DomSnapshot {
                                        url: truncate_str(&url, 200),
                                        title: truncate_str(&title, 120),
                                        elements,
                                    };
                                    let mut guard = bridge.latest_dom_snapshot.write().await;
                                    *guard = Some(TimedDomSnapshot {
                                        snapshot: snap,
                                        captured_at: Instant::now(),
                                    });
                                    let _ = ws.send(Message::Text(r#"{"type":"ack"}"#.into())).await;
                                }
                                Err(err) => {
                                    let reply = serde_json::json!({
                                        "type": "error",
                                        "message": err.to_string()
                                    });
                                    let _ = ws.send(Message::Text(reply.to_string().into())).await;
                                }
                            }
                        } else if msg.is_close() {
                            break;
                        }
                    }
                    Some(Err(_)) | None => break,
                }
            }
            Ok(cmd) = cmd_rx.recv() => {
                if ws.send(Message::Text(cmd.into())).await.is_err() {
                    break;
                }
            }
        }
    }

    bridge.clear_dom_snapshot().await;
    bridge.connected_clients.store(0, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::connect_async;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    #[tokio::test]
    async fn extension_subprotocol_pairs_and_disconnect_clears_shared_page() {
        let (bridge, port) = start_ws_bridge(0).await.unwrap();
        let mut req = format!("ws://127.0.0.1:{port}/")
            .into_client_request()
            .unwrap();
        req.headers_mut()
            .insert("Origin", "chrome-extension://abc".parse().unwrap());
        let proto = format!("opendive-token.{}", bridge.token);
        req.headers_mut()
            .insert("Sec-WebSocket-Protocol", proto.parse().unwrap());
        let (mut client, res) = connect_async(req).await.unwrap();
        assert_eq!(res.headers()["sec-websocket-protocol"], proto);
        client.send(Message::Text(r#"{"type":"dom_snapshot","url":"https://www.youtube.com/shorts/AbC12345678","title":"Clip - YouTube","elements":[{"tag":"time","text":"2s / 10s"}]}"#.into())).await.unwrap();
        client.next().await.unwrap().unwrap();
        let title = "Clip - YouTube - Google Chrome";
        assert!(bridge
            .format_dom_for_llm(title)
            .await
            .unwrap()
            .contains("2s / 10s"));
        client.close(None).await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            while bridge.current_page().await.is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn test_ws_bridge_rejects_query_token_and_bad_origin_and_accepts_header() {
        let (bridge, port) = start_ws_bridge(0).await.expect("bind ephemeral ws port");
        assert_eq!(bridge.token.len(), 64);

        // 1. Query parameter ?token= MUST be rejected (P1-03)
        let query_res =
            connect_async(format!("ws://127.0.0.1:{port}/?token={}", bridge.token)).await;
        assert!(query_res.is_err(), "query param tokens must be rejected");

        // 2. Malicious web Origin MUST be rejected with 403
        let mut bad_orig_req = format!("ws://127.0.0.1:{port}/")
            .into_client_request()
            .unwrap();
        bad_orig_req.headers_mut().insert(
            "Authorization",
            format!("Bearer {}", bridge.token).parse().unwrap(),
        );
        bad_orig_req
            .headers_mut()
            .insert("Origin", "https://evil.example".parse().unwrap());
        assert!(connect_async(bad_orig_req).await.is_err());

        // 3. Valid extension Origin + header token succeeds
        let mut ok_req = format!("ws://127.0.0.1:{port}/")
            .into_client_request()
            .unwrap();
        ok_req
            .headers_mut()
            .insert("X-OpenDive-Token", bridge.token.parse().unwrap());
        ok_req
            .headers_mut()
            .insert("Origin", "chrome-extension://abcdef123456".parse().unwrap());

        let (mut client, _) = connect_async(ok_req)
            .await
            .expect("valid header token + extension origin should connect");

        client
            .send(Message::Text(r#"{"type":"ping"}"#.into()))
            .await
            .unwrap();
        let pong = client.next().await.unwrap().unwrap();
        assert!(pong.to_text().unwrap().contains(r#""type":"pong""#));

        // 4. DOM snapshot ingestion + clear
        let snap = serde_json::json!({
            "type": "dom_snapshot",
            "url": "https://example.com/?token=sensitive",
            "title": "Example Page",
            "elements": [
                { "tag": "button", "text": "Sign In", "selector": "#login", "x": 500, "y": 400 }
            ]
        });
        client
            .send(Message::Text(snap.to_string().into()))
            .await
            .unwrap();
        let ack = client.next().await.unwrap().unwrap();
        assert!(ack.to_text().unwrap().contains("ack"));

        let dom_text = bridge
            .format_dom_for_llm("Example Page - Google Chrome")
            .await
            .expect("dom snapshot stored");
        assert!(dom_text.contains("Example Page"));
        assert!(dom_text.contains("Sign In"));
        assert!(!dom_text.contains("sensitive"));
        assert!(bridge
            .format_dom_for_llm("Other tab - Google Chrome")
            .await
            .is_none());
        bridge
            .latest_dom_snapshot
            .write()
            .await
            .as_mut()
            .unwrap()
            .captured_at = Instant::now() - DOM_TTL - Duration::from_secs(1);
        assert!(bridge.current_page().await.is_none());

        bridge.clear_dom_snapshot().await;
        assert!(bridge
            .format_dom_for_llm("Example Page - Google Chrome")
            .await
            .is_none());
    }
}
