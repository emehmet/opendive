//! Exercise the HTTP client against a local fixture, with no API keys or screen data.
use opendive_lib::{
    providers::LlmClient,
    schema::parse_agent_response,
    settings::{AppSettings, MemorySecretStore, ProviderKind},
};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

#[tokio::test]
async fn retries_unsupported_json_format_once_and_preserves_the_image() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let settings = AppSettings {
        active_provider: ProviderKind::Ollama,
        ollama_base_url: format!("http://{}/v1", server.local_addr().unwrap()),
        ..Default::default()
    };
    let fixture = tokio::spawn(async move {
        for first in [true, false] {
            let (stream, _) = server.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut header = String::new();
            let mut len = None;
            loop {
                header.clear();
                assert!(stream.read_line(&mut header).await.unwrap() > 0);
                if header == "\r\n" {
                    break;
                }
                if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
                    len = Some(n.trim().parse::<usize>().unwrap());
                }
            }
            let mut buf = vec![0; len.unwrap()];
            stream.read_exact(&mut buf).await.unwrap();
            let body: Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(body.get("response_format").is_some(), first);
            assert_eq!(
                body["messages"][1]["content"][0]["text"],
                "test observation"
            );
            assert_eq!(
                body["messages"][1]["content"][1]["image_url"]["url"],
                "data:image/jpeg;base64,ZGVtbw=="
            );
            let (code, response) = if first {
                (
                    "400 Bad Request",
                    String::from("unsupported response_format"),
                )
            } else {
                ("200 OK",json!({"choices":[{"message":{"content":r#"{"done":true,"overlay_text":"ok"}"#}}]}).to_string())
            };
            let reply = format!(
                "HTTP/1.1 {code}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{response}",
                response.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    let raw = LlmClient::new()
        .call_vision_model(
            &settings,
            &MemorySecretStore::default(),
            "test",
            &[],
            "ZGVtbw==",
            "image/jpeg",
            "test observation",
            0,
        )
        .await
        .unwrap();
    fixture.await.unwrap();
    let result = parse_agent_response(&raw).unwrap();
    assert!(result.done && result.overlay_text == "ok" && result.actions.is_empty());
}

// Exercise real HTTP status handling. The fixture never handles a desktop input.
async fn service(
    code: u16,
    recover: bool,
    wait: Option<&'static str>,
) -> (
    AppSettings,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    use axum::{
        http::{HeaderMap, StatusCode},
        routing::post,
        Json, Router,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cfg = AppSettings {
        active_provider: ProviderKind::Ollama,
        ollama_base_url: format!("http://{}/v1", server.local_addr().unwrap()),
        ..Default::default()
    };
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let router=Router::new().route("/v1/chat/completions",post(move|Json(data):Json<Value>|{
        let calls=calls.clone();
        async move{
            assert_eq!(data["messages"][1]["content"][1]["image_url"]["url"],"data:image/jpeg;base64,ZGVtbw==");
            let n=calls.fetch_add(1,Ordering::SeqCst);
            let mut headers=HeaderMap::new();
            if let Some(wait)=wait {headers.insert("retry-after",wait.parse().unwrap());}
            if recover && n==1 {
                (StatusCode::OK,headers,Json(json!({"choices":[{"message":{"content":r#"{"actions":[{"type":"click","x":101,"y":220}]}"#}}]})))
            }else{
                (StatusCode::from_u16(code).unwrap(),headers,Json(json!({"error":"private-provider-detail"})))
            }
        }
    }));
    (
        cfg,
        count,
        tokio::spawn(async move { axum::serve(server, router).await.unwrap() }),
    )
}

async fn infer(cfg: &AppSettings) -> Result<String, opendive_lib::providers::ProviderError> {
    LlmClient::new()
        .call_vision_model(
            cfg,
            &MemorySecretStore::default(),
            "test",
            &[],
            "ZGVtbw==",
            "image/jpeg",
            "photo",
            0,
        )
        .await
}

#[tokio::test]
async fn transient_503_yields_one_plan_and_no_duplicate_actions() {
    let (cfg, count, server) = service(503, true, Some("0")).await;
    let plan = parse_agent_response(&infer(&cfg).await.unwrap()).unwrap();
    assert_eq!(plan.actions.len(), 1);
    assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 2);
    server.abort();
}

#[tokio::test]
async fn outages_are_bounded_and_credentials_and_long_retry_after_are_not_retried() {
    for (code, wait, expected) in [
        (503, None, 2),
        (503, Some("120"), 1),
        (401, None, 1),
        (403, None, 1),
        (429, None, 1),
    ] {
        let (cfg, count, server) = service(code, false, wait).await;
        let err = tokio::time::timeout(std::time::Duration::from_secs(4), infer(&cfg))
            .await
            .unwrap()
            .unwrap_err();
        let msg = err.for_stage("Görsel model", true);
        assert!(msg.contains("Görsel model") && !msg.contains("private-provider-detail"));
        assert!(msg.contains(&code.to_string()));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), expected);
        server.abort();
    }
}

#[tokio::test]
async fn cancelling_during_backoff_abandons_retry() {
    use std::{sync::atomic::Ordering, time::Duration};
    let (cfg, count, server) = service(503, true, Some("1")).await;
    let request = tokio::spawn(async move { infer(&cfg).await });
    tokio::time::timeout(Duration::from_secs(4), async {
        while count.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    request.abort();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(count.load(Ordering::SeqCst), 1);
    server.abort();
}
