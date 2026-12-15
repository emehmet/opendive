use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::Response as HttpResponse;
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_BRIDGE_PORT: u16 = 47821;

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
    pub latest_dom_snapshot: RwLock<Option<DomSnapshot>>,
    pub cmd_tx: broadcast::Sender<String>,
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
        let has_dom = self.latest_dom_snapshot.read().await.is_some();
        BridgeStatus {
            port: self.port,
            url: format!("ws://127.0.0.1:{}", self.port),
            token: self.token.clone(),
            connected_clients: self.connected_clients.load(Ordering::Relaxed),
            has_dom_snapshot: has_dom,
        }
    }

    pub async fn format_dom_for_llm(&self) -> Option<String> {
        let guard = self.latest_dom_snapshot.read().await;
        let snap = guard.as_ref()?;
        let mut out = format!(
            "Chrome/Edge Extension DOM Bridge: \"{}\" ({})",
            snap.title, snap.url
        );
        for (idx, el) in snap.elements.iter().take(40).enumerate() {
            out.push_str(&format!(
                "\n- dom#{} <{}> \"{}\" ({}) @ ({},{})",
                idx, el.tag, el.text, el.selector, el.x, el.y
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

fn extract_token_from_request(req: &Request) -> Option<String> {
    if let Some(query) = req.uri().query() {
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("token=") {
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    if let Some(hdr) = req.headers().get("x-opendive-token") {
        if let Ok(s) = hdr.to_str() {
            return Some(s.trim().to_string());
        }
    }
    if let Some(auth) = req.headers().get("authorization") {
        if let Ok(s) = auth.to_str() {
            if let Some(token) = s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")) {
                return Some(token.trim().to_string());
            }
        }
    }
    None
}

async fn handle_connection(bridge: Arc<WsBridge>, stream: TcpStream) -> Result<(), String> {
    let expected_token = bridge.token.clone();
    let callback = |req: &Request, response: Response| -> Result<Response, ErrorResponse> {
        let provided = extract_token_from_request(req);
        if provided.as_deref() == Some(expected_token.as_str()) {
            Ok(response)
        } else {
            let err = HttpResponse::builder()
                .status(401)
                .body(Some("Unauthorized: invalid or missing OpenDive bridge token".to_string()))
                .unwrap();
            Err(err)
        }
    };

    let mut ws = accept_hdr_async(stream, callback)
        .await
        .map_err(|e| format!("WS handshake rejected: {e}"))?;

    bridge.connected_clients.fetch_add(1, Ordering::SeqCst);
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
                                        "client": client
                                    });
                                    let _ = ws.send(Message::Text(reply.to_string().into())).await;
                                }
                                Ok(BridgeIncoming::DomSnapshot { url, title, elements }) => {
                                    let mut guard = bridge.latest_dom_snapshot.write().await;
                                    *guard = Some(DomSnapshot { url, title, elements });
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

    bridge.connected_clients.fetch_sub(1, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::connect_async;

    #[tokio::test]
    async fn test_ws_bridge_auth_ping_and_dom_snapshot() {
        let (bridge, port) = start_ws_bridge(0).await.expect("bind ephemeral ws port");
        assert_eq!(bridge.token.len(), 64);

        // 1. Unauthenticated connection must fail with HTTP 401
        let unauth = connect_async(format!("ws://127.0.0.1:{port}/?token=wrong-token")).await;
        assert!(unauth.is_err(), "unauthenticated client must be rejected");

        // 2. Authenticated connection succeeds
        let url = format!("ws://127.0.0.1:{port}/?token={}", bridge.token);
        let (mut client, _) = connect_async(url).await.expect("valid token should connect");

        client
            .send(Message::Text(r#"{"type":"ping"}"#.into()))
            .await
            .unwrap();
        let pong = client.next().await.unwrap().unwrap();
        assert!(pong.to_text().unwrap().contains(r#""type":"pong""#));

        // 3. DOM snapshot ingestion
        let snap = serde_json::json!({
            "type": "dom_snapshot",
            "url": "https://example.com",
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
            .format_dom_for_llm()
            .await
            .expect("dom snapshot stored");
        assert!(dom_text.contains("Example Page"));
        assert!(dom_text.contains("Sign In"));
    }
}
