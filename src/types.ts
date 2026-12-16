export type ProviderKind =
  | "gemini"
  | "openai"
  | "anthropic"
  | "ollama"
  | "chatgpt";
export type AgentMode = "guide" | "autonomous";
export type MouseSpeed = "slow" | "normal" | "fast" | "ultra";
export type ModelSpeed = "fastest" | "balanced";
export type VoiceEngine = "text" | "auto" | "webspeech" | "whisper" | "gemini";
export type CaptureFormat = "jpeg" | "webp";
export type UiLanguage = "tr" | "en";

export type AgentStatus =
  | "idle"
  | "capturing"
  | "thinking"
  | "awaiting_confirmation"
  | "executing"
  | "error";

export interface AgentSnapshot {
  status: AgentStatus;
  active: boolean;
  step: number;
  detail: string;
}

export interface AgentErrorEvent {
  message: string;
  timestamp_ms: number;
}

export interface AgentReplyEvent {
  text: string;
  speak: boolean;
  timestamp_ms: number;
}

export interface OverlayStyle {
  font_size?: string;
  theme?: string;
  bg_color?: string;
  text_color?: string;
  accent_color?: string;
  opacity?: number;
  position?: string;
  max_width?: number;
}

export interface PublicSettings {
  active_provider: ProviderKind;
  models: Record<string, string>;
  configured_providers: Record<string, boolean>;
  masked_keys: Record<string, string>;
  ollama_base_url: string;
  openai_base_url: string;
  mode: AgentMode;
  mouse_speed: MouseSpeed;
  model_speed: ModelSpeed;
  custom_instructions: string;
  voice_engine: VoiceEngine;
  tts_voice: string;
  capture_format: CaptureFormat;
  language: string;
  overlay_style: OverlayStyle;
  max_steps: number;
  confirm_sensitive_actions: boolean;
  learning_enabled: boolean;
  voice_reply_enabled: boolean;
  hands_free_steering: boolean;
}

export interface SynthesizedSpeech {
  audio_base64: string;
  mime_type: string;
  provider: string;
  model: string;
  voice: string;
}

export interface OverlayPublicSettings {
  mode: AgentMode;
  language: string;
  overlay_style: OverlayStyle;
}

export interface AnnotationPoint {
  x: number;
  y: number;
}

export interface Annotation {
  type: "circle" | "arrow" | "box" | "freehand";
  x: number;
  y: number;
  w?: number;
  h?: number;
  x2?: number;
  y2?: number;
  points?: AnnotationPoint[];
  color?: string;
  label?: string;
}

export type AgentAction =
  | {
      type: "draw_clock";
      x: number;
      y: number;
      radius: number;
      hour: number;
      minute: number;
    }
  | { type: "move"; x: number; y: number }
  | { type: "click"; x: number; y: number; button?: string; label?: string }
  | { type: "double_click"; x: number; y: number; label?: string }
  | { type: "right_click"; x: number; y: number; label?: string }
  | {
      type: "drag_drop";
      from_x: number;
      from_y: number;
      to_x: number;
      to_y: number;
      label?: string;
    }
  | { type: "drag_path"; points: AnnotationPoint[]; label?: string }
  | { type: "click_element"; id: number; button?: string; double?: boolean }
  | { type: "type_text"; text: string; submit?: boolean }
  | { type: "hotkey"; keys: string[] }
  | { type: "scroll"; x?: number; y?: number; dx?: number; dy?: number }
  | { type: "wait"; ms: number }
  | { type: "open_url"; url: string }
  | { type: "launch_app"; app: string }
  | { type: "switch_monitor"; monitor: number }
  | { type: "focus_window"; title: string }
  | { type: "manage_window"; title?: string; op: string; monitor?: number }
  | { type: "run_shell"; command: string; timeout_ms?: number }
  | { type: "system_query"; kind: string; arg?: string }
  | { type: "system_control"; command: string; value?: number }
  | { type: "clipboard_read" }
  | { type: "clipboard_write"; text: string }
  | { type: "set_overlay_style"; style: OverlayStyle }
  | { type: "ask_confirm"; message: string; reason?: string };

export interface StatusEvent {
  status: AgentStatus;
  step: number;
  detail: string;
  active: boolean;
}

export interface TelemetryEvent {
  capture_ms: number;
  ui_tree_ms: number;
  llm_ms: number;
  exec_ms: number;
  payload_kb: number;
  ui_elements: number;
  frame_changed: boolean;
  window_title: string;
}

export interface OverlayRenderEvent {
  annotations: Annotation[];
  overlay_text: string;
  mode: AgentMode;
  active: boolean;
}

export interface ConfirmationRequestEvent {
  id: number;
  run_id: number;
  window_title: string;
  reasons: string[];
  target_control?: string | null;
  matched_keywords: string[];
  actions: AgentAction[];
  overlay_text: string;
}

export interface BridgeStatus {
  port: number;
  url: string;
  token: string;
  connected_clients: number;
  has_dom_snapshot: boolean;
}
