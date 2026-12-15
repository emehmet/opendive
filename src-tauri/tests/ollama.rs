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
