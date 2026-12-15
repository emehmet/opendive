export type ProviderKind = "gemini" | "openai" | "anthropic" | "ollama";
export type AgentMode = "guide" | "autonomous";
export type MouseSpeed = "slow" | "normal" | "ultra";
export type VoiceEngine = "webspeech" | "whisper" | "gemini";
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
}

export interface KillSwitchStatus {
  toggle_shortcut_ok: boolean;
  global_abort_shortcut_ok: boolean;
  double_esc_ok: boolean;
  stop_pill_ready: boolean;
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
  voice_engine: VoiceEngine;
  capture_format: CaptureFormat;
  language: string;
  overlay_style: OverlayStyle;
  max_steps: number;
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
  | { type: "type_text"; text: string; submit?: boolean }
  | { type: "hotkey"; keys: string[] }
  | { type: "scroll"; x?: number; y?: number; dx?: number; dy?: number }
  | { type: "wait"; ms: number }
  | { type: "set_overlay_style"; style: OverlayStyle }
  | { type: "ask_confirm"; message: string; reason?: string };

export interface StatusEvent {
  status: AgentStatus;
  step: number;
  detail: string;
  active: boolean;
}

export interface AgentMessageEvent {
  role: "user" | "assistant" | "system" | "error" | string;
  text: string;
  source: string;
  steered: boolean;
  thought?: string;
  actions_summary: string[];
  timestamp_ms: number;
}

export interface TelemetryEvent {
  capture_ms: number;
  ui_tree_ms: number;
  llm_ms: number;
  ui_elements: number;
  frame_changed: boolean;
  diff_score: number;
  window_title: string;
  permission_warning?: string;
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
  matched_keywords: string[];
  actions: AgentAction[];
  overlay_text: string;
}

export interface CursorMoveEvent {
  x: number;
  y: number;
}

export interface CursorClickEvent {
  x: number;
  y: number;
  button: string;
}

export interface BridgeStatus {
  port: number;
  url: string;
  token: string;
  connected_clients: number;
  has_dom_snapshot: boolean;
}
