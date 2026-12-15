import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowUp, CornerDownLeft, Mic, MicOff, Square, X } from "lucide-react";
import { getCopy } from "../i18n";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import { useVoiceInput } from "../hooks/useVoiceInput";
import type {
  AgentErrorEvent,
  AgentSnapshot,
  AgentStatus,
  ConfirmationRequestEvent,
  PublicSettings,
  StatusEvent,
} from "../types";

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
  const [phaseDetail, setPhaseDetail] = useState("");
  const [input, setInput] = useState("");
  const [confirmation, setConfirmation] =
    useState<ConfirmationRequestEvent | null>(null);
  const [errorText, setErrorText] = useState<string | null>(null);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const activeRef = useRef(false);
  activeRef.current = active;
  const confirmationRef = useRef<ConfirmationRequestEvent | null>(null);
  confirmationRef.current = confirmation;
  const lastEscRef = useRef<number>(0);

  const t = getCopy(settings.language);

  // Compact top pill height adapts only when inline confirmation or transient error strip opens
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const targetHeight = confirmation ? 136 : errorText ? 102 : 68;
    void invokeCmd("resize_command_bar", {
      width: 456,
      height: targetHeight,
    }).catch(() => {});
  }, [confirmation, errorText]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<PublicSettings>("get_settings")
      .then(setSettings)
      .catch(() => {});
    invokeCmd<AgentSnapshot>("get_agent_snapshot")
      .then((snap) => {
        setStatus(snap.status);
        setActive(snap.active);
        setPhaseDetail(snap.detail ?? "");
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!errorText) return;
    const timer = setTimeout(() => setErrorText(null), 7000);
    return () => clearTimeout(timer);
  }, [errorText]);

  const submitText = useCallback(
    async (raw: string, source: "text" | "voice") => {
      const prompt = raw.trim();
      if (!prompt || !isTauriRuntime()) return;
      setInput("");
      setErrorText(null);
      setConfirmation(null);

      if (activeRef.current) {
        setPhaseDetail(
          settings.language === "en" ? "Steering..." : "Yönlendiriliyor..."
        );
        await invokeCmd("steer_agent", { prompt, source }).catch((err) => {
          setErrorText(err instanceof Error ? err.message : String(err));
        });
      } else {
        setActive(true);
        setStatus("capturing");
        setPhaseDetail(t.statusLabels.capturing);
        await invokeCmd<boolean>("submit_prompt", { prompt, source }).catch(
          (err) => {
            setActive(false);
            setStatus("error");
            setPhaseDetail("");
            setErrorText(err instanceof Error ? err.message : String(err));
          }
        );
      }
    },
    [settings.language, t.statusLabels.capturing]
  );

  const handleStop = useCallback(async () => {
    setConfirmation(null);
    setActive(false);
    setStatus("idle");
    setPhaseDetail("");
    if (isTauriRuntime()) {
      await invokeCmd("emergency_stop").catch(() => {});
    }
  }, []);

  const handleConfirm = useCallback(async (approved: boolean) => {
    const req = confirmationRef.current;
    if (!req) return;
    setConfirmation(null);
    if (!approved) {
      setActive(false);
      setStatus("idle");
      setPhaseDetail("");
    }
    if (isTauriRuntime()) {
      await invokeCmd("resolve_confirmation", {
        id: req.id,
        approved,
      }).catch(() => {});
    }
  }, []);

  const onTranscriptReady = useCallback(
    (transcript: string) => {
      void submitText(transcript, "voice");
    },
    [submitText]
  );

  const { listening, transcribing, interimText, voiceError, toggleVoice } =
    useVoiceInput({
      voiceEngine: settings.voice_engine,
      language: settings.language,
      onTranscriptReady,
    });

  useEffect(() => {
    if (voiceError) {
      setErrorText(voiceError);
    }
  }, [voiceError]);

  const onSettingsUpdated = useCallback((s: PublicSettings) => {
    setSettings(s);
  }, []);

  const onFocusCommandBar = useCallback(() => {
    setTimeout(() => inputRef.current?.focus(), 20);
  }, []);

  const onStatus = useCallback((ev: StatusEvent) => {
    setStatus(ev.status);
    setActive(ev.active);
    setPhaseDetail(ev.detail ?? "");
    if (!ev.active && ev.status === "idle") {
      setConfirmation(null);
    }
  }, []);

  const onConfirmationRequired = useCallback(
    (ev: ConfirmationRequestEvent) => {
      setConfirmation(ev);
      setErrorText(null);
    },
    []
  );

  const onConfirmationCleared = useCallback(() => {
    setConfirmation(null);
  }, []);

  const onStopped = useCallback(() => {
    setActive(false);
    setStatus("idle");
    setPhaseDetail("");
    setConfirmation(null);
  }, []);

  const onAgentError = useCallback((ev: AgentErrorEvent) => {
    setErrorText(ev.message);
  }, []);

  useTauriEvent<PublicSettings>("settings:updated", onSettingsUpdated);
  useTauriEvent<void>("command-bar:focus", onFocusCommandBar);
  useTauriEvent<StatusEvent>("agent:status", onStatus);
  useTauriEvent<ConfirmationRequestEvent>(
    "agent:confirmation-required",
    onConfirmationRequired
  );
  useTauriEvent<void>("agent:confirmation-cleared", onConfirmationCleared);
  useTauriEvent<unknown>("agent:stopped", onStopped);
  useTauriEvent<AgentErrorEvent>("agent:error", onAgentError);

  // Single Esc clears pending confirmation immediately; double Esc triggers emergency stop
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (confirmationRef.current) {
        e.preventDefault();
        void handleConfirm(false);
        return;
      }
      const now = Date.now();
      if (now - lastEscRef.current < 420 && activeRef.current) {
        e.preventDefault();
        void handleStop();
      }
      lastEscRef.current = now;
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleConfirm, handleStop]);

  const livePhase = phaseDetail || t.statusLabels[status];
  const isWorking = active || listening || transcribing;

  const placeholderText = listening
    ? interimText || t.voiceListening
    : transcribing
      ? t.voiceTranscribing
      : active
        ? livePhase
        : t.inputPlaceholder;

  const waveColorClass = listening
    ? "bg-rose-400"
    : status === "awaiting_confirmation"
      ? "bg-amber-400"
      : status === "executing"
        ? "bg-emerald-400"
        : "bg-white/85";

  const confirmSummary = confirmation
    ? confirmation.reasons[0] ||
      confirmation.overlay_text ||
      confirmation.matched_keywords.join(", ") ||
      t.confirmTitle
    : "";

  return (
    <div className="w-full h-full flex flex-col items-center justify-start pt-1.5 px-2 bg-transparent text-[#f5f5f7] select-none">
      {/* Ultra-minimal Skydive Top Floating Pill (440 x 52px) */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submitText(input, "text");
        }}
        className="w-[440px] h-[52px] rounded-full bg-[#151518]/92 border border-white/[0.13] backdrop-blur-2xl shadow-[0_12px_36px_rgba(0,0,0,0.58)] px-2.5 flex items-center gap-1.5"
      >
        {/* Left Drag Handle + Minimal Idle Dots / Live Waveform */}
        <div
          data-tauri-drag-region
          title="OpenDive"
          className="w-8 h-8 flex items-center justify-center shrink-0 cursor-grab active:cursor-grabbing"
        >
          {isWorking ? (
            <div className="flex items-center gap-[3px] h-4 pointer-events-none">
              <span
                className={`w-[2.5px] h-2.5 rounded-full opendive-wave-bar ${waveColorClass}`}
                style={{ animationDelay: "0ms" }}
              />
              <span
                className={`w-[2.5px] h-4 rounded-full opendive-wave-bar ${waveColorClass}`}
                style={{ animationDelay: "130ms" }}
              />
              <span
                className={`w-[2.5px] h-3 rounded-full opendive-wave-bar ${waveColorClass}`}
                style={{ animationDelay: "260ms" }}
              />
              <span
                className={`w-[2.5px] h-2 rounded-full opendive-wave-bar ${waveColorClass}`}
                style={{ animationDelay: "90ms" }}
              />
            </div>
          ) : (
            <div className="flex items-center gap-[3.5px] pointer-events-none">
              <span className="w-[4px] h-[4px] rounded-full bg-white/55" />
              <span className="w-[4px] h-[4px] rounded-full bg-white/80" />
              <span className="w-[4px] h-[4px] rounded-full bg-white/55" />
            </div>
          )}
        </div>

        {/* Center Single-line Command / Live Phase / Mid-flight Steer Input */}
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onMouseDown={() => {
            if (isTauriRuntime()) {
              void invokeCmd("focus_pill_for_input").catch(() => {});
            }
          }}
          placeholder={placeholderText}
          className={`flex-1 min-w-0 bg-transparent text-[13px] font-normal text-white focus:outline-none px-1 ${
            active || listening || transcribing
              ? "placeholder:text-white/88"
              : "placeholder:text-white/38"
          }`}
        />

        {/* Right Controls: Mic + Send/Steer + Stop (only when active) */}
        <div className="flex items-center gap-1 shrink-0">
          <button
            type="button"
            disabled={transcribing}
            onClick={() => void toggleVoice()}
            aria-label="Voice"
            className={`w-8 h-8 rounded-full flex items-center justify-center transition ${
              listening
                ? "bg-white text-[#111113] shadow-[0_0_12px_rgba(255,255,255,0.4)]"
                : "text-white/60 hover:text-white hover:bg-white/[0.09]"
            }`}
          >
            {listening ? (
              <MicOff className="w-3.5 h-3.5" />
            ) : (
              <Mic className="w-3.5 h-3.5" />
            )}
          </button>

          <button
            type="submit"
            disabled={!input.trim()}
            aria-label={active ? t.steer : t.run}
            className={`w-8 h-8 rounded-full flex items-center justify-center transition ${
              input.trim()
                ? "bg-white text-[#111113] hover:bg-white/90"
                : "bg-white/[0.06] text-white/30 cursor-default"
            }`}
          >
            {active ? (
              <CornerDownLeft className="w-3.5 h-3.5" />
            ) : (
              <ArrowUp className="w-3.5 h-3.5" />
            )}
          </button>

          {active && (
            <button
              type="button"
              onClick={() => void handleStop()}
              aria-label={t.stop}
              title={t.stop}
              className="w-8 h-8 rounded-full bg-[#e11d48] hover:bg-[#be123c] text-white flex items-center justify-center transition shadow-[0_0_12px_rgba(225,29,72,0.45)]"
            >
              <Square className="w-3 h-3 fill-current" />
            </button>
          )}
        </div>
      </form>

      {/* Inline 1-2 line Confirmation Strip directly beneath the top pill */}
      {confirmation && (
        <div className="w-[440px] mt-1.5 rounded-2xl bg-[#16161a]/96 border border-amber-400/35 backdrop-blur-2xl px-3 py-2 shadow-[0_12px_28px_rgba(0,0,0,0.6)] flex items-center justify-between gap-2.5 opendive-fade-in">
          <div className="min-w-0 flex-1">
            <p className="text-[11px] font-medium text-amber-200 truncate">
              {confirmSummary}
            </p>
            {confirmation.window_title && (
              <p className="text-[10px] text-white/45 truncate">
                {t.targetWindow}: {confirmation.window_title}
              </p>
            )}
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => void handleConfirm(false)}
              className="px-2.5 py-1 rounded-full bg-white/[0.08] hover:bg-white/[0.16] text-[11px] text-white/85 transition"
            >
              {t.cancel}
            </button>
            <button
              type="button"
              onClick={() => void handleConfirm(true)}
              className="px-3 py-1 rounded-full bg-emerald-400 hover:bg-emerald-300 text-[#09120d] text-[11px] font-semibold transition"
            >
              {t.approve}
            </button>
          </div>
        </div>
      )}

      {/* Compact 1-line Transient Error Strip (auto-clears after 7s) */}
      {!confirmation && errorText && (
        <div className="w-[440px] mt-1.5 rounded-xl bg-[#271217]/95 border border-rose-500/35 backdrop-blur-xl px-3 py-1.5 shadow-lg flex items-center justify-between gap-2 opendive-fade-in">
          <span className="text-[11px] text-rose-200 truncate">
            {errorText}
          </span>
          <button
            type="button"
            onClick={() => setErrorText(null)}
            className="text-rose-200/70 hover:text-white shrink-0"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
