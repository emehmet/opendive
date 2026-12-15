import { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  Bot,
  Compass,
  Eraser,
  Globe,
  Mic,
  MicOff,
  Navigation,
  Send,
  Settings,
  Square,
  X,
  Zap,
} from "lucide-react";
import { getCopy } from "../i18n";
import { isTauriRuntime, invokeCmd, useTauriEvent } from "../hooks/useTauriEvents";
import { useVoiceInput } from "../hooks/useVoiceInput";
import type {
  AgentMessageEvent,
  AgentMode,
  AgentSnapshot,
  AgentStatus,
  AppSettings,
  BridgeStatus,
  MouseSpeed,
  StatusEvent,
  TelemetryEvent,
} from "../types";
import { SettingsModal } from "./SettingsModal";

const DEFAULT_SETTINGS: AppSettings = {
  active_provider: "gemini",
  models: {
    gemini: "gemini-2.5-flash",
    openai: "gpt-4.1-mini",
    anthropic: "claude-sonnet-4-5",
    ollama: "qwen2.5vl:7b",
  },
  api_keys: {},
  ollama_base_url: "http://127.0.0.1:11434/v1",
  openai_base_url: "https://api.openai.com/v1",
  mode: "guide",
  mouse_speed: "normal",
  voice_engine: "webspeech",
  capture_format: "jpeg",
  language: "tr",
  overlay_style: {
    font_size: "md",
    theme: "dark",
    bg_color: "rgba(10, 15, 28, 0.88)",
    text_color: "#f1f5f9",
    accent_color: "#22d3ee",
    opacity: 0.92,
    position: "bottom-center",
    max_width: 620,
  },
  max_steps: 20,
};

export function CommandBar() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [status, setStatus] = useState<AgentStatus>("idle");
  const [active, setActive] = useState(false);
  const [step, setStep] = useState(0);
  const [statusDetail, setStatusDetail] = useState("");
  const [input, setInput] = useState("");
  const [messages, setMessages] = useState<AgentMessageEvent[]>([]);
  const [telemetry, setTelemetry] = useState<TelemetryEvent | null>(null);
  const [bridgeStatus, setBridgeStatus] = useState<BridgeStatus | null>(null);
  const [showSettings, setShowSettings] = useState(false);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const logEndRef = useRef<HTMLDivElement | null>(null);
  const lastEscRef = useRef<number>(0);

  const t = getCopy(settings.language);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<AppSettings>("get_settings")
      .then(setSettings)
      .catch(() => {});
    invokeCmd<BridgeStatus>("get_bridge_status")
      .then(setBridgeStatus)
      .catch(() => {});
    invokeCmd<AgentSnapshot>("get_agent_snapshot")
      .then((snap) => {
        setStatus(snap.status);
        setActive(snap.active);
        setStep(snap.step);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    logEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length]);

  const onStatus = useCallback((ev: StatusEvent) => {
    setStatus(ev.status);
    setActive(ev.active);
    setStep(ev.step);
    setStatusDetail(ev.detail);
  }, []);

  const onMessage = useCallback((ev: AgentMessageEvent) => {
    setMessages((prev) => [...prev.slice(-60), ev]);
  }, []);

  const onTelemetry = useCallback((ev: TelemetryEvent) => {
    setTelemetry(ev);
  }, []);

  const onSettingsUpdated = useCallback((updated: AppSettings) => {
    setSettings(updated);
  }, []);

  const onFocusBar = useCallback(() => {
    inputRef.current?.focus();
  }, []);

  const onStopped = useCallback(() => {
    setActive(false);
    setStatus("idle");
    setStep(0);
  }, []);

  useTauriEvent<StatusEvent>("agent:status", onStatus);
  useTauriEvent<AgentMessageEvent>("agent:message", onMessage);
  useTauriEvent<TelemetryEvent>("agent:telemetry", onTelemetry);
  useTauriEvent<AppSettings>("settings:updated", onSettingsUpdated);
  useTauriEvent<void>("command-bar:focus", onFocusBar);
  useTauriEvent<unknown>("agent:stopped", onStopped);

  const dispatchPrompt = useCallback(
    async (rawText: string, source: "text" | "voice") => {
      const trimmed = rawText.trim();
      if (!trimmed) return;
      if (source === "text") {
        setInput("");
      }
      if (!isTauriRuntime()) return;
      try {
        await invokeCmd<boolean>("submit_prompt", {
          prompt: trimmed,
          source,
        });
      } catch (err) {
        setMessages((prev) => [
          ...prev,
          {
            role: "error",
            text: err instanceof Error ? err.message : String(err),
            source: "ui",
            steered: false,
            actions_summary: [],
            timestamp_ms: Date.now(),
          },
        ]);
      }
    },
    []
  );

  const { listening, transcribing, interimText, voiceError, toggleVoice } =
    useVoiceInput({
      voiceEngine: settings.voice_engine,
      language: settings.language,
      onTranscriptReady: (transcript) => {
        void dispatchPrompt(transcript, "voice");
      },
    });

  // Double-Esc triggers emergency stop when active; single Esc when idle hides command bar
  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key !== "Escape") return;
      if (showSettings) {
        setShowSettings(false);
        return;
      }
      const now = Date.now();
      if (active) {
        if (now - lastEscRef.current <= 500) {
          lastEscRef.current = 0;
          if (isTauriRuntime()) {
            void invokeCmd("emergency_stop");
          }
        } else {
          lastEscRef.current = now;
        }
      } else if (isTauriRuntime()) {
        void invokeCmd("hide_command_bar");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [active, showSettings]);

  const handleModeChange = async (mode: AgentMode) => {
    setSettings((prev) => ({ ...prev, mode }));
    if (isTauriRuntime()) {
      await invokeCmd("set_mode", { mode }).catch(() => {});
    }
  };

  const handleSpeedChange = async (speed: MouseSpeed) => {
    setSettings((prev) => ({ ...prev, mouse_speed: speed }));
    if (isTauriRuntime()) {
      await invokeCmd("set_mouse_speed", { speed }).catch(() => {});
    }
  };

  const handleLanguageToggle = async () => {
    const nextLang = settings.language === "tr" ? "en" : "tr";
    const updated = { ...settings, language: nextLang };
    setSettings(updated);
    if (isTauriRuntime()) {
      await invokeCmd("save_settings_cmd", { settings: updated }).catch(() => {});
    }
  };

  const handleSaveSettings = async (updated: AppSettings) => {
    setSettings(updated);
    if (isTauriRuntime()) {
      await invokeCmd("save_settings_cmd", { settings: updated });
    }
  };

  const handlePreviewOverlay = async (style: AppSettings["overlay_style"]) => {
    if (isTauriRuntime()) {
      await invokeCmd("preview_overlay_style", {
        style,
        language: settings.language,
      });
    }
  };

  const handleClear = async () => {
    setMessages([]);
    if (isTauriRuntime()) {
      await invokeCmd("clear_session").catch(() => {});
    }
  };

  const handleEmergencyStop = async () => {
    if (isTauriRuntime()) {
      await invokeCmd("emergency_stop").catch(() => {});
    }
  };

  const activeModel =
    settings.models[settings.active_provider] ?? settings.active_provider;

  return (
    <div className="h-screen w-screen p-2 flex items-center justify-center bg-transparent">
      <div className="relative w-full h-full flex flex-col rounded-2xl border border-slate-700/80 bg-slate-950/90 backdrop-blur-2xl text-slate-100 shadow-[0_20px_70px_rgba(0,0,0,0.65)] overflow-hidden">
        {/* Top Draggable Chrome */}
        <div
          data-tauri-drag-region
          className="flex items-center justify-between gap-2 px-3.5 py-2.5 border-b border-slate-800/80 bg-slate-900/60 cursor-move"
        >
          <div className="flex items-center gap-2 pointer-events-none">
            <div className="w-6 h-6 rounded-lg bg-gradient-to-br from-cyan-400 to-sky-600 flex items-center justify-center shadow-sm shadow-cyan-500/30">
              <Compass className="w-3.5 h-3.5 text-slate-950 stroke-[2.5]" />
            </div>
            <span className="text-xs font-bold tracking-wide text-white">
              OpenDive
            </span>
            <span className="px-1.5 py-0.5 rounded-md bg-slate-800 border border-slate-700/70 text-[10px] font-medium text-cyan-300">
              {settings.active_provider} · {activeModel}
            </span>
          </div>

          <div className="flex items-center gap-1.5">
            {/* Guide / Autonomous Mode Segmented Toggle */}
            <div className="flex rounded-lg bg-slate-900 p-0.5 border border-slate-700/70">
              <button
                type="button"
                title={t.guideTooltip}
                onClick={() => void handleModeChange("guide")}
                className={`flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-medium transition ${
                  settings.mode === "guide"
                    ? "bg-cyan-500/20 text-cyan-200 border border-cyan-400/40"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Navigation className="w-3 h-3" />
                {t.guideMode}
              </button>
              <button
                type="button"
                title={t.autonomousTooltip}
                onClick={() => void handleModeChange("autonomous")}
                className={`flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-medium transition ${
                  settings.mode === "autonomous"
                    ? "bg-amber-500/20 text-amber-200 border border-amber-400/40"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Bot className="w-3 h-3" />
                {t.autonomousMode}
              </button>
            </div>

            <button
              type="button"
              onClick={() => void handleLanguageToggle()}
              title="TR / EN"
              className="flex items-center gap-1 px-2 py-1 rounded-lg border border-slate-700/70 bg-slate-900/70 text-[10px] font-semibold text-slate-300 hover:text-white hover:border-slate-500 transition"
            >
              <Globe className="w-3 h-3 text-cyan-400" />
              {settings.language.toUpperCase()}
            </button>

            <button
              type="button"
              onClick={() => setShowSettings(true)}
              title={t.settings}
              className="p-1.5 rounded-lg border border-slate-700/70 bg-slate-900/70 text-slate-300 hover:text-white hover:border-cyan-400/60 transition"
            >
              <Settings className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              onClick={() => void handleClear()}
              title={t.clearSession}
              className="p-1.5 rounded-lg border border-slate-700/70 bg-slate-900/70 text-slate-300 hover:text-white hover:border-slate-500 transition"
            >
              <Eraser className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              onClick={() =>
                isTauriRuntime() && void invokeCmd("hide_command_bar")
              }
              title={t.hide}
              className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Spotlight Prompt + Voice + Mid-Flight Steer Bar */}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void dispatchPrompt(input, "text");
          }}
          className="px-3.5 py-2.5 border-b border-slate-800/80 bg-slate-900/30"
        >
          <div
            className={`flex items-center gap-2 rounded-xl border px-3 py-2 transition ${
              active
                ? "border-amber-400/60 bg-amber-950/15 shadow-[0_0_24px_rgba(245,158,11,0.12)]"
                : "border-slate-700/80 bg-slate-900/80 focus-within:border-cyan-400/80"
            }`}
          >
            <button
              type="button"
              onClick={toggleVoice}
              title={listening ? t.voiceListening : t.voiceBadge}
              className={`p-2 rounded-lg transition shrink-0 ${
                listening
                  ? "bg-rose-500 text-white animate-pulse"
                  : transcribing
                    ? "bg-cyan-500/20 text-cyan-300 animate-pulse"
                    : "bg-slate-800 text-slate-300 hover:text-cyan-300 hover:bg-slate-700"
              }`}
            >
              {listening ? (
                <MicOff className="w-4 h-4" />
              ) : (
                <Mic className="w-4 h-4" />
              )}
            </button>

            <input
              ref={inputRef}
              value={
                listening && interimText
                  ? interimText
                  : input
              }
              onChange={(e) => setInput(e.target.value)}
              placeholder={
                listening
                  ? t.voiceListening
                  : transcribing
                    ? t.voiceTranscribing
                    : active
                      ? t.steerPlaceholder
                      : t.inputPlaceholder
              }
              className="flex-1 bg-transparent text-sm text-white placeholder:text-slate-500 focus:outline-none"
              autoFocus
            />

            {active && (
              <button
                type="button"
                onClick={() => void handleEmergencyStop()}
                className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold transition shrink-0 shadow-sm shadow-rose-600/30"
              >
                <Square className="w-3 h-3 fill-current" />
                {t.stop}
              </button>
            )}

            <button
              type="submit"
              disabled={!input.trim()}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition shrink-0 disabled:opacity-40 ${
                active
                  ? "bg-amber-400 hover:bg-amber-300 text-slate-950"
                  : "bg-cyan-400 hover:bg-cyan-300 text-slate-950"
              }`}
            >
              {active ? (
                <>
                  <Zap className="w-3.5 h-3.5" />
                  {t.steer}
                </>
              ) : (
                <>
                  <Send className="w-3.5 h-3.5" />
                  {t.run}
                </>
              )}
            </button>
          </div>

          {voiceError && (
            <p className="mt-1.5 text-[11px] text-rose-400">
              {t.voiceError}: {voiceError}
            </p>
          )}
        </form>

        {/* Session Stream */}
        <div className="flex-1 overflow-y-auto px-3.5 py-3 space-y-2.5">
          {messages.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center px-6 py-4 space-y-2">
              <div className="w-10 h-10 rounded-2xl bg-cyan-500/10 border border-cyan-400/30 flex items-center justify-center">
                <Compass className="w-5 h-5 text-cyan-300" />
              </div>
              <p className="text-sm font-semibold text-slate-200">
                {t.emptyTitle}
              </p>
              <p className="text-xs text-slate-400 max-w-md leading-relaxed">
                {t.emptySubtitle}
              </p>
            </div>
          ) : (
            messages.map((m, idx) => (
              <div
                key={`${m.timestamp_ms}-${idx}`}
                className={`rounded-xl px-3 py-2 text-xs border ${
                  m.role === "user"
                    ? m.steered
                      ? "border-amber-500/40 bg-amber-500/10 ml-8"
                      : "border-cyan-500/35 bg-cyan-500/10 ml-8"
                    : m.role === "error"
                      ? "border-rose-500/50 bg-rose-950/40 text-rose-200"
                      : m.role === "system"
                        ? "border-slate-700 bg-slate-900/60 text-slate-300"
                        : "border-slate-800 bg-slate-900/80 mr-6"
                }`}
              >
                <div className="flex items-center gap-1.5 mb-1">
                  <span className="font-semibold text-[10px] uppercase tracking-wider text-slate-400">
                    {m.role === "user" ? "Sen / You" : m.role}
                  </span>
                  {m.source === "voice" && (
                    <span className="px-1.5 py-0.2 rounded bg-purple-500/20 text-purple-200 text-[10px]">
                      {t.voiceBadge}
                    </span>
                  )}
                  {m.steered && (
                    <span className="px-1.5 py-0.2 rounded bg-amber-500/20 text-amber-200 text-[10px] font-medium">
                      {t.steeredBadge}
                    </span>
                  )}
                  {m.actions_summary.length > 0 && (
                    <span className="ml-auto text-[10px] text-cyan-300/90 font-mono">
                      [{m.actions_summary.join(" → ")}]
                    </span>
                  )}
                </div>
                <p className="text-slate-100 leading-relaxed whitespace-pre-wrap">
                  {m.text}
                </p>
                {m.thought && m.thought !== m.text && (
                  <p className="mt-1 text-[10px] text-slate-400 italic">
                    {m.thought}
                  </p>
                )}
              </div>
            ))
          )}
          <div ref={logEndRef} />
        </div>

        {/* Bottom Telemetry + Mouse Speed + Shortcuts Bar */}
        <div className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2 border-t border-slate-800/80 bg-slate-900/65 text-[11px] text-slate-400">
          <div className="flex items-center gap-2">
            <span
              className={`inline-block w-2 h-2 rounded-full ${
                status === "error"
                  ? "bg-rose-500"
                  : active
                    ? "bg-amber-400 animate-pulse"
                    : "bg-emerald-400"
              }`}
            />
            <span className="font-medium text-slate-200">
              {t.statusLabels[status]}
              {step > 0 ? ` #${step}` : ""}
            </span>
            {statusDetail && (
              <span className="hidden sm:inline truncate max-w-[160px] text-slate-500">
                {statusDetail}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            {telemetry && (
              <span className="hidden md:flex items-center gap-1 px-1.5 py-0.5 rounded bg-slate-800/80 text-[10px] text-slate-300">
                <Activity className="w-3 h-3 text-cyan-400" />
                {telemetry.capture_ms}ms · {telemetry.ui_elements} UI ·{" "}
                {telemetry.llm_ms}ms LLM
              </span>
            )}

            {bridgeStatus && (
              <span className="hidden sm:inline px-1.5 py-0.5 rounded bg-slate-800/70 text-[10px] text-slate-400">
                WS:{bridgeStatus.port}
              </span>
            )}

            {/* 3-Speed Mouse Selector */}
            <div className="flex items-center rounded-lg bg-slate-950/70 border border-slate-800 p-0.5">
              {(["slow", "normal", "ultra"] as MouseSpeed[]).map((spd) => {
                const label =
                  spd === "slow"
                    ? t.speedSlow
                    : spd === "normal"
                      ? t.speedNormal
                      : t.speedUltra;
                return (
                  <button
                    key={spd}
                    type="button"
                    onClick={() => void handleSpeedChange(spd)}
                    className={`px-1.5 py-0.5 rounded text-[10px] font-medium transition ${
                      settings.mouse_speed === spd
                        ? "bg-cyan-500/25 text-cyan-200"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
        <div className="px-3.5 pb-1.5 bg-slate-900/65 text-[10px] text-slate-500 flex justify-between">
          <span>{t.shortcutHint}</span>
          {telemetry?.permission_warning && (
            <span className="text-amber-300 truncate max-w-[260px]">
              {telemetry.permission_warning}
            </span>
          )}
        </div>

        {showSettings && (
          <SettingsModal
            settings={settings}
            bridgeStatus={bridgeStatus}
            onSave={handleSaveSettings}
            onPreviewOverlay={handlePreviewOverlay}
            onClose={() => setShowSettings(false)}
          />
        )}
      </div>
    </div>
  );
}
