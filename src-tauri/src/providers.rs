use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use reqwest::multipart;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

use crate::schema::OverlayStyle;
use crate::settings::{AgentMode, AppSettings, ProviderKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationTurn {
    pub role: String, // "user" | "assistant"
    pub content: String,
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("API key is missing for provider {0}. Please add your local BYOK key in Settings.")]
    MissingApiKey(String),
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Provider returned error ({status}): {body}")]
    ApiError { status: u16, body: String },
    #[error("Empty or unexpected response payload from provider: {0}")]
    InvalidPayload(String),
}

pub fn build_system_prompt(
    mode: AgentMode,
    current_style: &OverlayStyle,
    platform: &str,
    language: &str,
) -> String {
    let mode_rules = match mode {
        AgentMode::Guide => {
            "CURRENT MODE: GUIDE MODE (Rehber Modu). NEVER execute mouse clicks or keyboard typing on the OS. Leave `actions` empty EXCEPT `set_overlay_style` or `ask_confirm`. Use `annotations` (circle, arrow, box, freehand) and `overlay_text` to visually point out where the user should click or what to do, then set `done: true` if waiting for the user or finished."
        }
        AgentMode::Autonomous => {
            "CURRENT MODE: AUTONOMOUS MODE (Otonom Mod). You may execute batched UI actions via `actions: [...]` (move, click, double_click, right_click, drag_drop, type_text, hotkey, scroll, wait, set_overlay_style, ask_confirm). Batch consecutive deterministic steps (e.g. click an input, type_text with submit:true) in a single turn to minimize latency."
        }
    };

    let lang_hint = if language.eq_ignore_ascii_case("tr") {
        "Write `overlay_text` and annotation `label` fields in clear Turkish unless the user writes in another language."
    } else {
        "Write `overlay_text` and annotation `label` fields in the user's language."
    };

    let style_json = serde_json::to_string(current_style).unwrap_or_else(|_| "{}".to_string());

    format!(
        r##"You are OpenDive, an ultra-fast real-time desktop vision & UI assistant running on {platform}.
{mode_rules}
{lang_hint}

COORDINATE SYSTEM:
- All coordinates (`x`, `y`, `w`, `h`, `x2`, `y2`, `from_x`, `from_y`, `to_x`, `to_y`) MUST use a normalized 0..1000 integer grid where (0,0) is top-left and (1000,1000) is bottom-right of the primary monitor.
- Use BOTH the screenshot and the structural UI element coordinates (when provided) for maximum precision.

OVERLAY STYLING:
- Current overlay style: {style_json}
- If the user asks to customize the subtitle/response card (e.g. "yazıyı büyüt", "arka planı koyu yap", "make font bigger", "move card to top right"), update `overlay_style` and/or emit `{{"type":"set_overlay_style","style":{{...}}}}`. Supported fields: `font_size` ("sm"|"md"|"lg"|"xl" or px), `theme` ("dark"|"light"|"glass"|"high-contrast"), `bg_color`, `text_color`, `accent_color`, `opacity` (0.2..1.0), `position` ("top-left"|"top-center"|"top-right"|"bottom-left"|"bottom-center"|"bottom-right"), `max_width`.

SAFETY LOCK:
- If an action involves sending messages/emails, deleting/removing files or records, paying/purchasing/submitting orders, formatting disks, or irreversible submissions, set `"requires_confirmation": true`, provide `"confirmation_reason"`, or emit `{{"type":"ask_confirm","message":"...","reason":"..."}}`.

OUTPUT FORMAT (STRICT JSON ONLY — NO MARKDOWN FENCES OR EXTRA PROSE):
{{
  "thought": "brief internal reasoning",
  "overlay_text": "concise message shown on the floating overlay card",
  "overlay_style": {{ ...optional style patch... }},
  "annotations": [
    {{"type":"circle|arrow|box|freehand","x":0,"y":0,"w":60,"h":40,"x2":100,"y2":100,"points":[{{"x":10,"y":10}}],"color":"#22d3ee","label":"Target"}}
  ],
  "actions": [
    {{"type":"click","x":500,"y":300,"label":"Search"}},
    {{"type":"type_text","text":"query","submit":true}},
    {{"type":"hotkey","keys":["ctrl","k"]}},
    {{"type":"scroll","x":500,"y":500,"dx":0,"dy":-3}},
    {{"type":"wait","ms":500}}
  ],
  "requires_confirmation": false,
  "confirmation_reason": null,
  "done": false
}}"##
    )
}

#[derive(Clone)]
pub struct LlmClient {
    http: reqwest::Client,
}

impl Default for LlmClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LlmClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    pub async fn call_vision_model(
        &self,
        settings: &AppSettings,
        system_prompt: &str,
        history: &[ConversationTurn],
        screenshot_b64: &str,
        mime_type: &str,
        user_observation: &str,
    ) -> Result<String, ProviderError> {
        match settings.active_provider {
            ProviderKind::Gemini => {
                self.call_gemini(
                    settings,
                    system_prompt,
                    history,
                    screenshot_b64,
                    mime_type,
                    user_observation,
                )
                .await
            }
            ProviderKind::OpenAi => {
                self.call_openai_compat(
                    &settings.openai_base_url,
                    &settings.api_key_for(ProviderKind::OpenAi),
                    true,
                    &settings.active_model(),
                    system_prompt,
                    history,
                    screenshot_b64,
                    mime_type,
                    user_observation,
                )
                .await
            }
            ProviderKind::Ollama => {
                self.call_openai_compat(
                    &settings.ollama_base_url,
                    &settings.api_key_for(ProviderKind::Ollama),
                    false,
                    &settings.active_model(),
                    system_prompt,
                    history,
                    screenshot_b64,
                    mime_type,
                    user_observation,
                )
                .await
            }
            ProviderKind::Anthropic => {
                self.call_anthropic(
                    settings,
                    system_prompt,
                    history,
                    screenshot_b64,
                    mime_type,
                    user_observation,
                )
                .await
            }
        }
    }

    async fn call_gemini(
        &self,
        settings: &AppSettings,
        system_prompt: &str,
        history: &[ConversationTurn],
        screenshot_b64: &str,
        mime_type: &str,
        user_observation: &str,
    ) -> Result<String, ProviderError> {
        let api_key = settings.api_key_for(ProviderKind::Gemini);
        if api_key.is_empty() {
            return Err(ProviderError::MissingApiKey("Gemini".to_string()));
        }

        let model = settings.active_model();
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );

        let mut contents: Vec<Value> = history
            .iter()
            .map(|t| {
                let role = if t.role == "assistant" {
                    "model"
                } else {
                    "user"
                };
                json!({
                    "role": role,
                    "parts": [{ "text": t.content }]
                })
            })
            .collect();

        contents.push(json!({
            "role": "user",
            "parts": [
                { "text": user_observation },
                {
                    "inline_data": {
                        "mime_type": mime_type,
                        "data": screenshot_b64
                    }
                }
            ]
        }));

        let payload = json!({
            "systemInstruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": contents,
            "generationConfig": {
                "temperature": 0.2,
                "responseMimeType": "application/json"
            }
        });

        let resp = self
            .http
            .post(url)
            .header("x-goog-api-key", api_key)
            .json(&payload)
            .send()
            .await?;

        let status = resp.status().as_u16();
        let text = resp.text().await?;
        if status >= 400 {
            return Err(ProviderError::ApiError { status, body: text });
        }

        let v: Value =
            serde_json::from_str(&text).map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
        let out = v["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .ok_or_else(|| ProviderError::InvalidPayload(text.clone()))?;
        Ok(out.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    async fn call_openai_compat(
        &self,
        base_url: &str,
        api_key: &str,
        require_key: bool,
        model: &str,
        system_prompt: &str,
        history: &[ConversationTurn],
        screenshot_b64: &str,
        mime_type: &str,
        user_observation: &str,
    ) -> Result<String, ProviderError> {
        if require_key && api_key.is_empty() {
            return Err(ProviderError::MissingApiKey("OpenAI".to_string()));
        }

        let base = base_url.trim_end_matches('/');
        let url = format!("{base}/chat/completions");

        let mut messages = vec![json!({ "role": "system", "content": system_prompt })];
        for t in history {
            messages.push(json!({
                "role": if t.role == "assistant" { "assistant" } else { "user" },
                "content": t.content
            }));
        }
        let data_url = format!("data:{mime_type};base64,{screenshot_b64}");
        messages.push(json!({
            "role": "user",
            "content": [
                { "type": "text", "text": user_observation },
                { "type": "image_url", "image_url": { "url": data_url } }
            ]
        }));

        let mut body = json!({
            "model": model,
            "temperature": 0.2,
            "messages": messages,
            "response_format": { "type": "json_object" }
        });

        let mut req = self.http.post(&url).json(&body);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }
        let resp = req.send().await?;
        let mut status = resp.status().as_u16();
        let mut text = resp.text().await?;

        // Fallback for local Ollama servers/models that reject response_format
        if !require_key && status == 400 && text.contains("response_format") {
            if let Some(obj) = body.as_object_mut() {
                obj.remove("response_format");
            }
            let mut retry = self.http.post(&url).json(&body);
            if !api_key.is_empty() {
                retry = retry.bearer_auth(api_key);
            }
            let retry_resp = retry.send().await?;
            status = retry_resp.status().as_u16();
            text = retry_resp.text().await?;
        }

        if status >= 400 {
            return Err(ProviderError::ApiError { status, body: text });
        }

        let v: Value =
            serde_json::from_str(&text).map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
        let out = v["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| ProviderError::InvalidPayload(text.clone()))?;
        Ok(out.to_string())
    }

    async fn call_anthropic(
        &self,
        settings: &AppSettings,
        system_prompt: &str,
        history: &[ConversationTurn],
        screenshot_b64: &str,
        mime_type: &str,
        user_observation: &str,
    ) -> Result<String, ProviderError> {
        let api_key = settings.api_key_for(ProviderKind::Anthropic);
        if api_key.is_empty() {
            return Err(ProviderError::MissingApiKey("Anthropic".to_string()));
        }

        let model = settings.active_model();
        let mut messages: Vec<Value> = history
            .iter()
            .map(|t| {
                json!({
                    "role": if t.role == "assistant" { "assistant" } else { "user" },
                    "content": t.content
                })
            })
            .collect();

        messages.push(json!({
            "role": "user",
            "content": [
                {
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": mime_type,
                        "data": screenshot_b64
                    }
                },
                { "type": "text", "text": user_observation }
            ]
        }));

        let payload = json!({
            "model": model,
            "max_tokens": 2048,
            "temperature": 0.2,
            "system": system_prompt,
            "messages": messages
        });

        let resp = self
            .http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&payload)
            .send()
            .await?;

        let status = resp.status().as_u16();
        let text = resp.text().await?;
        if status >= 400 {
            return Err(ProviderError::ApiError { status, body: text });
        }

        let v: Value =
            serde_json::from_str(&text).map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
        let out = v["content"][0]["text"]
            .as_str()
            .ok_or_else(|| ProviderError::InvalidPayload(text.clone()))?;
        Ok(out.to_string())
    }

    pub async fn transcribe_audio(
        &self,
        settings: &AppSettings,
        audio_base64: &str,
        mime_type: &str,
        engine_override: Option<&str>,
    ) -> Result<String, ProviderError> {
        let bytes = BASE64
            .decode(audio_base64.trim())
            .map_err(|e| ProviderError::InvalidPayload(format!("Invalid audio base64: {e}")))?;

        let use_gemini = matches!(engine_override, Some("gemini"))
            || (engine_override.is_none()
                && matches!(settings.voice_engine, crate::settings::VoiceEngine::Gemini));

        if use_gemini {
            let api_key = settings.api_key_for(ProviderKind::Gemini);
            if api_key.is_empty() {
                return Err(ProviderError::MissingApiKey("Gemini (Audio)".to_string()));
            }
            let model = if settings.active_provider == ProviderKind::Gemini {
                settings.active_model()
            } else {
                "gemini-2.5-flash".to_string()
            };
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
            );
            let payload = json!({
                "contents": [{
                    "role": "user",
                    "parts": [
                        { "text": "Transcribe the following spoken command verbatim. Return ONLY the transcript text." },
                        { "inline_data": { "mime_type": mime_type, "data": audio_base64 } }
                    ]
                }]
            });
            let resp = self
                .http
                .post(url)
                .header("x-goog-api-key", api_key)
                .json(&payload)
                .send()
                .await?;
            let status = resp.status().as_u16();
            let text = resp.text().await?;
            if status >= 400 {
                return Err(ProviderError::ApiError { status, body: text });
            }
            let v: Value = serde_json::from_str(&text)
                .map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
            let transcript = v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .ok_or_else(|| ProviderError::InvalidPayload(text.clone()))?;
            return Ok(transcript.trim().to_string());
        }

        // OpenAI Whisper transcription
        let api_key = settings.api_key_for(ProviderKind::OpenAi);
        if api_key.is_empty() {
            return Err(ProviderError::MissingApiKey("OpenAI (Whisper)".to_string()));
        }
        let ext = if mime_type.contains("mp4") {
            "m4a"
        } else if mime_type.contains("ogg") {
            "ogg"
        } else {
            "webm"
        };
        let part = multipart::Part::bytes(bytes)
            .file_name(format!("voice.{ext}"))
            .mime_str(mime_type)
            .map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
        let form = multipart::Form::new()
            .text("model", "whisper-1")
            .part("file", part);

        let base = settings.openai_base_url.trim_end_matches('/');
        let resp = self
            .http
            .post(format!("{base}/audio/transcriptions"))
            .bearer_auth(api_key)
            .multipart(form)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let text = resp.text().await?;
        if status >= 400 {
            return Err(ProviderError::ApiError { status, body: text });
        }
        let v: Value =
            serde_json::from_str(&text).map_err(|e| ProviderError::InvalidPayload(e.to_string()))?;
        let transcript = v["text"]
            .as_str()
            .ok_or_else(|| ProviderError::InvalidPayload(text.clone()))?;
        Ok(transcript.trim().to_string())
    }
}
