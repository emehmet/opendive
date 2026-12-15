use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::capture::CaptureFormat;
use crate::coords::MouseSpeed;
use crate::schema::OverlayStyle;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    #[default]
    Gemini,
    OpenAi,
    Anthropic,
    Ollama,
}

impl ProviderKind {
    pub fn key(self) -> &'static str {
        match self {
            ProviderKind::Gemini => "gemini",
            ProviderKind::OpenAi => "openai",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AgentMode {
    #[default]
    Guide,
    Autonomous,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum VoiceEngine {
    #[default]
    WebSpeech,
    Whisper,
    Gemini,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub active_provider: ProviderKind,
    pub models: HashMap<String, String>,
    pub api_keys: HashMap<String, String>,
    pub ollama_base_url: String,
    pub openai_base_url: String,
    pub mode: AgentMode,
    pub mouse_speed: MouseSpeed,
    pub voice_engine: VoiceEngine,
    pub capture_format: CaptureFormat,
    pub language: String,
    pub overlay_style: OverlayStyle,
    pub max_steps: usize,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut models = HashMap::new();
        models.insert("gemini".to_string(), "gemini-2.5-flash".to_string());
        models.insert("openai".to_string(), "gpt-4.1-mini".to_string());
        models.insert("anthropic".to_string(), "claude-sonnet-4-5".to_string());
        models.insert("ollama".to_string(), "qwen2.5vl:7b".to_string());

        Self {
            active_provider: ProviderKind::Gemini,
            models,
            api_keys: HashMap::new(),
            ollama_base_url: "http://127.0.0.1:11434/v1".to_string(),
            openai_base_url: "https://api.openai.com/v1".to_string(),
            mode: AgentMode::Guide,
            mouse_speed: MouseSpeed::Normal,
            voice_engine: VoiceEngine::WebSpeech,
            capture_format: CaptureFormat::Jpeg,
            language: "tr".to_string(),
            overlay_style: OverlayStyle::default_dark(),
            max_steps: 20,
        }
    }
}

impl AppSettings {
    pub fn active_model(&self) -> String {
        self.models
            .get(self.active_provider.key())
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| match self.active_provider {
                ProviderKind::Gemini => "gemini-2.5-flash".to_string(),
                ProviderKind::OpenAi => "gpt-4.1-mini".to_string(),
                ProviderKind::Anthropic => "claude-sonnet-4-5".to_string(),
                ProviderKind::Ollama => "qwen2.5vl:7b".to_string(),
            })
    }

    pub fn api_key_for(&self, provider: ProviderKind) -> String {
        self.api_keys
            .get(provider.key())
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string()
    }
}

pub fn load_settings(path: &Path) -> AppSettings {
    match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<AppSettings>(&raw).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create settings dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write settings: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

pub fn fallback_settings_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("opendive").join("settings.json");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("opendive")
            .join("settings.json");
    }
    PathBuf::from("opendive-settings.json")
}
