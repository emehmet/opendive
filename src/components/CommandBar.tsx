import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowUp,
  ChevronUp,
  CornerDownLeft,
  Eraser,
  GripVertical,
  Mic,
  MicOff,
  SlidersHorizontal,
  Square,
  X,
} from "lucide-react";
import { getCopy } from "../i18n";
import { isTauriRuntime, invokeCmd, useTauriEvent } from "../hooks/useTauriEvents";
import { useVoiceInput } from "../hooks/useVoiceInput";
import type {
  AgentMessageEvent,
  AgentMode,
  AgentSnapshot,
  AgentStatus,
  BridgeStatus,
  KillSwitchStatus,
  MouseSpeed,
  ProviderKind,
  PublicSettings,
  StatusEvent,
  TelemetryEvent,
} from "../types";
import { SettingsModal } from "./SettingsModal";

const DEFAULT_SETTINGS: PublicSettings = {
  active_provider: "gemini",
  models: {
    gemini: "gemini-2.5-flash",
    openai: "gpt-4.1-mini",
    anthropic: "claude-sonnet-4-5",
    ollama: "qwen2.5vl:7b",
  },
  configured_providers: {},
  masked_keys: {},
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
    bg_color: "rgba(22, 22, 24, 0.90)",
    text_color: "#f5f5f7",
    accent_color: "#60a5fa",
    opacity: 0.94,
    position: "bottom-center",
    max_width: 580,
  },
  max_steps: 20,
};

export function CommandBar() {
  const [settings, setSettings] = useState<PublicSettings>(DEFAULT_SETTINGS);
  const [status, setStatus] = useState<AgentStatus>("idle");
  const [active, setActive] = useState(false);
  const [step, setStep] = useState(0);
  const [input, setInput] = useState("");
  const [messages, setMessages] = useState<AgentMessageEvent[]>([]);
  const [telemetry, setTelemetry] = useState<TelemetryEvent | null>(null);
  const [bridgeStatus, setBridgeStatus] = useState<BridgeStatus | null>(null);
  const [killSwitch, setKillSwitch] = useState<KillSwitchStatus | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [collapsed, setCollapsed] = useState(false);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const logEndRef = useRef<HTMLDivElement | null>(null);
  const lastEscRef = useRef<number>(0);

  const t = getCopy(settings.language);
  const isExpanded = showSettings || (!collapsed && (messages.length > 0 || active));

  // Dynamically resize Spotlight window to match 1-to-1 Skydive compact pill vs expanded drawer
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const targetHeight = showSettings ? 520 : isExpanded ? 380 : 84;
    void invokeCmd("resize_command_bar", {
      width: 660,
      height: targetHeight,
    }).catch(() => {});
  }, [isExpanded, showSettings]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<PublicSettings>("get_settings")
      .then(setSettings)
      .catch(() => {});
    invokeCmd<BridgeStatus>("get_bridge_status")
      .then(setBridgeStatus)
      .catch(() => {});
    invokeCmd<KillSwitchStatus>("get_kill_switch_status")
      .then(setKillSwitch)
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
  }, []);

  const onMessage = useCallback((ev: AgentMessageEvent) => {
    setCollapsed(false);
    setMessages((prev) => [...prev.slice(-60), ev]);
  }, []);

  const onTelemetry = useCallback((ev: TelemetryEvent) => {
    setTelemetry(ev);
  }, []);

  const onSettingsUpdated = useCallback((updated: PublicSettings) => {
    setSettings(updated);
  }, []);

  const onKillSwitchUpdated = useCallback((ks: KillSwitchStatus) => {
    setKillSwitch(ks);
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
  useTauriEvent<PublicSettings>("settings:updated", onSettingsUpdated);
  useTauriEvent<KillSwitchStatus>("agent:kill-switch-status", onKillSwitchUpdated);
  useTauriEvent<void>("command-bar:focus", onFocusBar);
  useTauriEvent<unknown>("agent:stopped", onStopped);

  const dispatchPrompt = useCallback(
    async (rawText: string, source: "text" | "voice") => {
      const trimmed = rawText.trim();
      if (!trimmed) return;
      setCollapsed(false);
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

  const handleToggleMode = async () => {
    const nextMode: AgentMode =
      settings.mode === "guide" ? "autonomous" : "guide";
    setSettings((prev) => ({ ...prev, mode: nextMode }));
    if (isTauriRuntime()) {
      await invokeCmd("set_mode", { mode: nextMode }).catch(() => {});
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

  const handleSaveSettings = async (updated: PublicSettings) => {
    if (isTauriRuntime()) {
      const saved = await invokeCmd<PublicSettings>("save_settings_cmd", {
        settings: updated,
      });
      setSettings(saved);
    } else {
      setSettings(updated);
    }
  };

  const handleSetApiKey = async (provider: ProviderKind, apiKey: string) => {
    if (isTauriRuntime()) {
      const saved = await invokeCmd<PublicSettings>("set_api_key", {
        provider,
        apiKey,
      });
      setSettings(saved);
    }
  };

  const handleDeleteApiKey = async (provider: ProviderKind) => {
    if (isTauriRuntime()) {
      const saved = await invokeCmd<PublicSettings>("delete_api_key", {
        provider,
      });
      setSettings(saved);
    }
  };

  const handlePreviewOverlay = async (style: PublicSettings["overlay_style"]) => {
    if (isTauriRuntime()) {
      await invokeCmd("preview_overlay_style", {
        style,
        language: settings.language,
      });
    }
  };

  const handleClear = async () => {
    setMessages([]);
    setCollapsed(false);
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

  const showHotkeyWarn =
    killSwitch !== null &&
    (!killSwitch.global_abort_shortcut_ok || (active && !killSwitch.double_esc_ok));

  return (
    <div className="h-screen w-screen p-2 flex items-start justify-center bg-transparent">
      <div
        className={`w-full flex flex-col border border-white/[0.11] bg-[#161618]/92 backdrop-blur-2xl text-[#f5f5f7] shadow-[0_18px_52px_rgba(0,0,0,0.62)] transition-all duration-200 overflow-hidden ${
          isExpanded ? "h-full rounded-[22px]" : "h-[64px] rounded-full"
        }`}
      >
        {/* Primary Skydive Floating Pill Input Row */}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void dispatchPrompt(input, "text");
          }}
          className="h-[64px] shrink-0 flex items-center gap-2 px-3"
        >
          {/* Subtle drag grip + monochrome Skydive aperture */}
          <div
            data-tauri-drag-region
            className="flex items-center gap-1.5 pl-1 pr-1.5 py-2 cursor-move text-white/35 hover:text-white/65 transition"
            title="OpenDive"
          >
            <GripVertical className="w-3.5 h-3.5 pointer-events-none" />
            <span
              className={`w-2.5 h-2.5 rounded-full pointer-events-none transition ${
                status === "error"
                  ? "bg-rose-400"
                  : active
                    ? "bg-amber-300 animate-pulse"
                    : "bg-white/85"
              }`}
            />
          </div>

          <input
            ref={inputRef}
            value={listening && interimText ? interimText : input}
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
            className="flex-1 min-w-0 bg-transparent text-[14px] text-[#f5f5f7] placeholder:text-white/35 focus:outline-none"
            autoFocus
          />

          {/* Compact inline controls */}
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={toggleVoice}
              title={listening ? t.voiceListening : t.voiceBadge}
              className={`w-8 h-8 rounded-full flex items-center justify-center transition ${
                listening
                  ? "bg-rose-500 text-white animate-pulse"
                  : transcribing
                    ? "bg-white/20 text-white animate-pulse"
                    : "bg-white/[0.06] text-white/65 hover:text-white hover:bg-white/[0.12]"
              }`}
            >
              {listening ? (
                <MicOff className="w-3.5 h-3.5" />
              ) : (
                <Mic className="w-3.5 h-3.5" />
              )}
            </button>

            <button
              type="button"
              onClick={() => void handleToggleMode()}
              title={
                settings.mode === "guide"
                  ? t.guideTooltip
                  : t.autonomousTooltip
              }
              className="flex items-center gap-1.5 px-2.5 h-8 rounded-full border border-white/[0.1] bg-white/[0.05] hover:bg-white/[0.1] text-[11px] font-medium text-white/85 transition"
            >
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  settings.mode === "guide" ? "bg-sky-400" : "bg-amber-400"
                }`}
              />
              {settings.mode === "guide" ? t.guideMode : t.autonomousMode}
            </button>

            <button
              type="button"
              onClick={() => setShowSettings((s) => !s)}
              title={t.settings}
              className={`w-8 h-8 rounded-full flex items-center justify-center transition ${
                showSettings
                  ? "bg-white text-[#111113]"
                  : "bg-white/[0.06] text-white/65 hover:text-white hover:bg-white/[0.12]"
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
            </button>

            {active && (
              <button
                type="button"
                onClick={() => void handleEmergencyStop()}
                title={t.stop}
                className="w-8 h-8 rounded-full bg-[#dc2626] hover:bg-[#ef4444] text-white flex items-center justify-center transition shadow-sm"
              >
                <Square className="w-3 h-3 fill-current" />
              </button>
            )}

            <button
              type="submit"
              disabled={!input.trim()}
              title={active ? t.steer : t.run}
              className={`w-8 h-8 rounded-full flex items-center justify-center transition disabled:opacity-25 ${
                active
                  ? "bg-amber-300 text-[#111113] hover:bg-amber-200"
                  : "bg-white text-[#111113] hover:bg-white/90"
              }`}
            >
              {active ? (
                <CornerDownLeft className="w-3.5 h-3.5 stroke-[2.4]" />
              ) : (
                <ArrowUp className="w-4 h-4 stroke-[2.4]" />
              )}
            </button>
          </div>
        </form>

        {voiceError && !isExpanded && (
          <div className="px-4 pb-1 text-[10px] text-rose-400 truncate">
            {t.voiceError}: {voiceError}
          </div>
        )}

        {/* Expanded Panel: Settings OR Clean Conversation Stream */}
        {showSettings ? (
          <div className="flex-1 flex flex-col border-t border-white/[0.08] overflow-hidden">
            <SettingsModal
              settings={settings}
              bridgeStatus={bridgeStatus}
              onSave={handleSaveSettings}
              onSetApiKey={handleSetApiKey}
              onDeleteApiKey={handleDeleteApiKey}
              onPreviewOverlay={handlePreviewOverlay}
              onClose={() => setShowSettings(false)}
            />
          </div>
        ) : (
          isExpanded && (
            <div className="flex-1 flex flex-col border-t border-white/[0.08] overflow-hidden">
              {/* Minimal Sub-toolbar */}
              <div className="flex items-center justify-between px-4 py-1.5 border-b border-white/[0.06] text-[11px] text-white/50">
                <div className="flex items-center gap-2 truncate">
                  <span className="font-medium text-white/75">
                    {activeModel}
                  </span>
                  <span>·</span>
                  <span>
                    {t.statusLabels[status]}
                    {step > 0 ? ` #${step}` : ""}
                  </span>
                  {telemetry && (
                    <span className="hidden sm:inline text-white/35">
                      · {telemetry.capture_ms}ms / {telemetry.llm_ms}ms
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  <div className="flex items-center rounded-full bg-white/[0.04] p-0.5 border border-white/[0.06]">
                    {(["slow", "normal", "ultra"] as MouseSpeed[]).map((spd) => (
                      <button
                        key={spd}
                        type="button"
                        onClick={() => void handleSpeedChange(spd)}
                        className={`px-2 py-0.5 rounded-full text-[10px] transition ${
                          settings.mouse_speed === spd
                            ? "bg-white/[0.15] text-white"
                            : "text-white/45 hover:text-white/80"
                        }`}
                      >
                        {spd === "slow"
                          ? t.speedSlow
                          : spd === "normal"
                            ? t.speedNormal
                            : t.speedUltra}
                      </button>
                    ))}
                  </div>

                  <button
                    type="button"
                    onClick={() => void handleLanguageToggle()}
                    className="px-2 py-0.5 rounded-full text-[10px] font-medium text-white/55 hover:text-white hover:bg-white/[0.08] transition"
                  >
                    {settings.language.toUpperCase()}
                  </button>

                  <button
                    type="button"
                    onClick={() => void handleClear()}
                    title={t.clearSession}
                    className="p-1 rounded-full text-white/45 hover:text-white hover:bg-white/[0.08] transition"
                  >
                    <Eraser className="w-3 h-3" />
                  </button>

                  <button
                    type="button"
                    onClick={() => setCollapsed(true)}
                    title={t.collapse}
                    className="p-1 rounded-full text-white/45 hover:text-white hover:bg-white/[0.08] transition"
                  >
                    <ChevronUp className="w-3.5 h-3.5" />
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      isTauriRuntime() && void invokeCmd("hide_command_bar")
                    }
                    title={t.hide}
                    className="p-1 rounded-full text-white/45 hover:text-white hover:bg-white/[0.08] transition"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              {showHotkeyWarn && (
                <div className="flex items-center gap-1.5 px-4 py-1.5 bg-amber-500/10 border-b border-amber-400/20 text-[10px] text-amber-200/90">
                  <AlertTriangle className="w-3 h-3 shrink-0" />
                  <span>{t.killSwitchWarn}</span>
                </div>
              )}

              {/* Scrollable Messages */}
              <div className="flex-1 overflow-y-auto opendive-scroll px-4 py-3 space-y-2.5">
                {messages.map((m, idx) => (
                  <div
                    key={`${m.timestamp_ms}-${idx}`}
                    className={`flex flex-col ${
                      m.role === "user" ? "items-end" : "items-start"
                    }`}
                  >
                    <div
                      className={`max-w-[86%] rounded-2xl px-3.5 py-2 text-[12.5px] leading-relaxed ${
                        m.role === "user"
                          ? "bg-white/[0.11] text-white"
                          : m.role === "error"
                            ? "bg-rose-500/15 border border-rose-400/30 text-rose-200"
                            : m.role === "system"
                              ? "bg-white/[0.04] text-white/65"
                              : "bg-white/[0.05] text-[#f5f5f7]"
                      }`}
                    >
                      {(m.steered || m.source === "voice" || m.actions_summary.length > 0) && (
                        <div className="flex flex-wrap items-center gap-1.5 mb-1 text-[10px] text-white/45">
                          {m.source === "voice" && <span>· {t.voiceBadge}</span>}
                          {m.steered && (
                            <span className="text-amber-300">{t.steeredBadge}</span>
                          )}
                          {m.actions_summary.length > 0 && (
                            <span className="font-mono text-white/55">
                              {m.actions_summary.join(" → ")}
                            </span>
                          )}
                        </div>
                      )}
                      <p className="whitespace-pre-wrap">{m.text}</p>
                    </div>
                  </div>
                ))}
                <div ref={logEndRef} />
              </div>
            </div>
          )
        )}
      </div>
    </div>
  );
}
