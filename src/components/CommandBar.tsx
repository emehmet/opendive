import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Square, Volume2, X } from "lucide-react";
import { getCopy } from "../i18n";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import { useVoiceInput } from "../hooks/useVoiceInput";
import { useVoiceOutput } from "../hooks/useVoiceOutput";
import type {
  AgentErrorEvent,
  AgentReplyEvent,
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
  mode: "autonomous",
  mouse_speed: "normal",
  voice_engine: "auto",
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
  max_steps: 25,
  confirm_sensitive_actions: false,
  voice_reply_enabled: true,
  hands_free_steering: true,
};

export function CommandBar() {
  const [settings, setSettings] = useState<PublicSettings>(DEFAULT_SETTINGS);
  const [status, setStatus] = useState<AgentStatus>("idle");
  const [active, setActive] = useState(false);
  const [phaseDetail, setPhaseDetail] = useState("");
  const [replyText, setReplyText] = useState("");
  const [confirmation, setConfirmation] =
    useState<ConfirmationRequestEvent | null>(null);
  const [errorText, setErrorText] = useState<string | null>(null);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const activeRef = useRef(false);
  activeRef.current = active;
  const confirmationRef = useRef<ConfirmationRequestEvent | null>(null);
  confirmationRef.current = confirmation;
  const lastEscRef = useRef<number>(0);
  const dragRef = useRef<{ x: number; y: number; dragged: boolean } | null>(
    null
  );

  const t = getCopy(settings.language);
  const { speaking, speak, stopSpeaking } = useVoiceOutput(settings.language);
  const speakingRef = useRef(speaking);
  speakingRef.current = speaking;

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

  const submitVoiceCommand = useCallback(
    async (raw: string) => {
      const prompt = raw.trim();
      if (!prompt || !isTauriRuntime()) return;
      setErrorText(null);
      setConfirmation(null);

      if (activeRef.current) {
        setPhaseDetail(
          settingsRef.current.language === "en"
            ? "Steering..."
            : "Yönlendiriliyor..."
        );
        await invokeCmd("steer_agent", { prompt, source: "voice" }).catch(
          (err) => {
            setErrorText(err instanceof Error ? err.message : String(err));
          }
        );
      } else {
        setReplyText("");
        setActive(true);
        setStatus("capturing");
        setPhaseDetail(t.statusLabels.capturing);
        await invokeCmd<boolean>("submit_prompt", {
          prompt,
          source: "voice",
        }).catch((err) => {
          setActive(false);
          setStatus("error");
          setPhaseDetail("");
          setErrorText(err instanceof Error ? err.message : String(err));
        });
      }
    },
    [t.statusLabels.capturing]
  );

  const hasCloudVoiceKey = Boolean(
    settings.configured_providers.gemini || settings.configured_providers.openai
  );

  const {
    listening,
    transcribing,
    interimText,
    voiceError,
    audioLevel,
    bands,
    toggleVoice,
  } = useVoiceInput({
    voiceEngine: settings.voice_engine,
    language: settings.language,
    hasCloudVoiceKey,
    bargeInEnabled: active && settings.hands_free_steering && hasCloudVoiceKey,
    bargeInBlocked: speaking || Boolean(confirmation),
    onTranscriptReady: (transcript) => {
      void submitVoiceCommand(transcript);
    },
    onBeforeStart: () => {
      stopSpeaking();
      setErrorText(null);
    },
  });

  const toggleVoiceRef = useRef(toggleVoice);
  toggleVoiceRef.current = toggleVoice;

  const hasUnderlayCard = Boolean(
    confirmation ||
      errorText ||
      listening ||
      transcribing ||
      active ||
      replyText
  );

  const isLongReply = Boolean(replyText && replyText.length > 90 && !active);

  // Resize transparent host window smoothly while keeping the orb horizontally centered
  useEffect(() => {
    if (!isTauriRuntime()) return;
    if (hasUnderlayCard) {
      const width = isLongReply ? 430 : 368;
      const height = confirmation ? 228 : isLongReply ? 320 : 210;
      void invokeCmd("resize_command_bar", {
        width,
        height,
      }).catch(() => {});
    } else {
      void invokeCmd("resize_command_bar", {
        width: 120,
        height: 120,
      }).catch(() => {});
    }
  }, [hasUnderlayCard, confirmation, isLongReply]);

  // Auto-clear transient errors after 8s
  useEffect(() => {
    if (!errorText) return;
    const timer = setTimeout(() => setErrorText(null), 8000);
    return () => clearTimeout(timer);
  }, [errorText]);

  // Surface voice errors neatly beneath orb
  useEffect(() => {
    if (voiceError) {
      setErrorText(voiceError);
    }
  }, [voiceError]);

  // Keep long detailed answers visible 25s (short answers 12s) after speech finishes
  useEffect(() => {
    if (!replyText || active || speaking || listening || transcribing) return;
    const stayMs = replyText.length > 90 ? 25000 : 12000;
    const timer = setTimeout(() => setReplyText(""), stayMs);
    return () => clearTimeout(timer);
  }, [replyText, active, speaking, listening, transcribing]);

  const handleStop = useCallback(async () => {
    stopSpeaking();
    setConfirmation(null);
    setActive(false);
    setStatus("idle");
    setPhaseDetail("");
    if (isTauriRuntime()) {
      await invokeCmd("emergency_stop").catch(() => {});
    }
  }, [stopSpeaking]);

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

  const onSettingsUpdated = useCallback((s: PublicSettings) => {
    setSettings(s);
  }, []);

  const onToggleVoiceShortcut = useCallback(() => {
    if (speakingRef.current) {
      stopSpeaking();
    }
    toggleVoiceRef.current();
  }, [stopSpeaking]);

  const onStatus = useCallback((ev: StatusEvent) => {
    setStatus(ev.status);
    setActive(ev.active);
    setPhaseDetail(ev.detail ?? "");
    if (!ev.active && ev.status === "idle") {
      setConfirmation(null);
    }
  }, []);

  const onAgentReply = useCallback(
    (ev: AgentReplyEvent) => {
      if (ev.text?.trim()) {
        setReplyText(ev.text.trim());
        if (ev.speak && settingsRef.current.voice_reply_enabled) {
          speak(ev.text.trim());
        }
      }
    },
    [speak]
  );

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
    stopSpeaking();
    setActive(false);
    setStatus("idle");
    setPhaseDetail("");
    setConfirmation(null);
  }, [stopSpeaking]);

  const onAgentError = useCallback((ev: AgentErrorEvent) => {
    setErrorText(ev.message);
  }, []);

  useTauriEvent<PublicSettings>("settings:updated", onSettingsUpdated);
  useTauriEvent<void>("command-bar:toggle-voice", onToggleVoiceShortcut);
  useTauriEvent<StatusEvent>("agent:status", onStatus);
  useTauriEvent<AgentReplyEvent>("agent:reply", onAgentReply);
  useTauriEvent<ConfirmationRequestEvent>(
    "agent:confirmation-required",
    onConfirmationRequired
  );
  useTauriEvent<void>("agent:confirmation-cleared", onConfirmationCleared);
  useTauriEvent<unknown>("agent:stopped", onStopped);
  useTauriEvent<AgentErrorEvent>("agent:error", onAgentError);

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

  const handleOrbPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    dragRef.current = { x: e.clientX, y: e.clientY, dragged: false };
  };

  const handleOrbPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.dragged) return;
    if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
      drag.dragged = true;
      dragRef.current = null;
      if (isTauriRuntime()) {
        void getCurrentWindow().startDragging().catch(() => {});
      }
    }
  };

  const handleOrbPointerUp = () => {
    const drag = dragRef.current;
    dragRef.current = null;
    if (drag && !drag.dragged) {
      if (speaking && !listening) {
        stopSpeaking();
      }
      toggleVoice();
    }
  };

  const isWorking = active || transcribing;
  const bubbleText = listening
    ? interimText || (active ? t.voiceSteering : t.voiceListening)
    : transcribing
      ? t.voiceTranscribing
      : active
        ? phaseDetail || t.statusLabels[status]
        : replyText;

  const confirmSummary = confirmation
    ? confirmation.reasons[0] ||
      confirmation.overlay_text ||
      confirmation.matched_keywords.join(", ") ||
      t.confirmTitle
    : "";

  const accentBorder = listening
    ? "border-sky-400/75 shadow-[0_0_28px_rgba(56,189,248,0.42),0_12px_32px_rgba(0,0,0,0.62)]"
    : speaking
      ? "border-blue-300/65 shadow-[0_0_24px_rgba(96,165,250,0.34),0_12px_32px_rgba(0,0,0,0.62)]"
      : isWorking
        ? "border-white/35 shadow-[0_0_24px_rgba(255,255,255,0.22),0_12px_32px_rgba(0,0,0,0.62)]"
        : "border-white/20 hover:border-white/40 shadow-[0_12px_32px_rgba(0,0,0,0.58)]";

  return (
    <div className="w-full h-full flex flex-col items-center justify-start pt-0.5 px-2 bg-transparent text-[#f5f5f7] select-none">
      {/* Floating Skydive / Dots Voice Orb + Concentric Acoustic Waves */}
      <div className="relative w-[106px] h-[106px] flex items-center justify-center shrink-0">
        {/* Reactive microphone sound waves around orb */}
        {listening && (
          <>
            <span
              style={{
                transform: `scale(${1 + audioLevel * 0.42})`,
                opacity: 0.35 + audioLevel * 0.45,
              }}
              className="pointer-events-none absolute w-[64px] h-[64px] rounded-full border border-sky-400/70 transition-transform duration-75"
            />
            <span
              style={{
                transform: `scale(${1.15 + audioLevel * 0.65})`,
                opacity: 0.2 + audioLevel * 0.38,
              }}
              className="pointer-events-none absolute w-[64px] h-[64px] rounded-full border border-sky-300/50 transition-transform duration-75"
            />
            <span
              style={{
                transform: `scale(${1.32 + audioLevel * 0.85})`,
                opacity: 0.1 + audioLevel * 0.25,
              }}
              className="pointer-events-none absolute w-[64px] h-[64px] rounded-full border border-white/30 transition-transform duration-75"
            />
          </>
        )}

        {/* Expanding concentric ripples while thinking/executing or speaking TTS */}
        {!listening && (speaking || isWorking) && (
          <>
            <span
              className={`pointer-events-none absolute w-[58px] h-[58px] rounded-full border opendive-sound-ring ${
                speaking ? "border-sky-300/60" : "border-white/35"
              }`}
            />
            <span
              style={{ animationDelay: "720ms" }}
              className={`pointer-events-none absolute w-[58px] h-[58px] rounded-full border opendive-sound-ring ${
                speaking ? "border-blue-400/45" : "border-white/25"
              }`}
            />
          </>
        )}

        {/* Main 58x58 Dots Orb */}
        <div
          role="button"
          tabIndex={0}
          title={t.orbTooltip}
          onPointerDown={handleOrbPointerDown}
          onPointerMove={handleOrbPointerMove}
          onPointerUp={handleOrbPointerUp}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              toggleVoice();
            }
          }}
          onContextMenu={(e) => {
            e.preventDefault();
            if (isTauriRuntime()) {
              void invokeCmd("open_settings_window").catch(() => {});
            }
          }}
          className={`relative w-[58px] h-[58px] rounded-full bg-[#131317]/92 backdrop-blur-2xl border flex items-center justify-center cursor-pointer transition-all duration-150 active:scale-95 ${accentBorder}`}
        >
          {/* Subtle rotating luminous rim while working */}
          {isWorking && !listening && (
            <span className="pointer-events-none absolute inset-[-2px] rounded-full border border-transparent border-t-sky-300/80 border-r-white/40 opendive-orb-spin" />
          )}

          {/* 4 Signature Dots -> Reactive Acoustic Bars */}
          {listening ? (
            <div className="pointer-events-none flex items-center gap-[4px] h-7">
              {bands.map((val, idx) => (
                <span
                  key={idx}
                  style={{ height: `${Math.round(6 + val * 22)}px` }}
                  className="w-[3.5px] rounded-full bg-gradient-to-b from-white to-sky-300 transition-[height] duration-75"
                />
              ))}
            </div>
          ) : speaking ? (
            <div className="pointer-events-none flex items-center gap-[4px] h-6">
              {[0, 140, 280, 90].map((delay, idx) => (
                <span
                  key={idx}
                  style={{ animationDelay: `${delay}ms` }}
                  className="w-[3.5px] h-4 rounded-full bg-sky-200 opendive-dot-speak"
                />
              ))}
            </div>
          ) : isWorking ? (
            <div className="pointer-events-none flex items-center gap-[4px] h-6">
              {[0, 130, 260, 90].map((delay, idx) => (
                <span
                  key={idx}
                  style={{ animationDelay: `${delay}ms` }}
                  className="w-[3.5px] h-3.5 rounded-full bg-white/90 opendive-wave-bar"
                />
              ))}
            </div>
          ) : (
            <div className="pointer-events-none flex items-center gap-[4.5px]">
              {[0, 180, 360, 540].map((delay, idx) => (
                <span
                  key={idx}
                  style={{ animationDelay: `${delay}ms` }}
                  className="w-[4.5px] h-[4.5px] rounded-full bg-white/90 opendive-dot-breathe"
                />
              ))}
            </div>
          )}

          {/* Tucked crimson Stop chip during active autonomous run */}
          {active && (
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation();
                void handleStop();
              }}
              aria-label={t.stop}
              title={t.stop}
              className="absolute -bottom-1 -right-1 w-[22px] h-[22px] rounded-full bg-[#e11d48] hover:bg-[#be123c] border border-[#131317] text-white flex items-center justify-center shadow-[0_2px_10px_rgba(225,29,72,0.55)] transition"
            >
              <Square className="w-2.5 h-2.5 fill-current" />
            </button>
          )}
        </div>
      </div>

      {/* Directly Below-Orb Compact Confirmation Strip (only if user opted in) */}
      {confirmation && (
        <div className="w-[336px] mt-1 rounded-2xl bg-[#16161a]/95 border border-amber-400/35 backdrop-blur-2xl px-3 py-2 shadow-[0_12px_28px_rgba(0,0,0,0.6)] flex items-center justify-between gap-2 opendive-fade-in">
          <div className="min-w-0 flex-1">
            <p className="text-[11px] font-medium text-amber-200 line-clamp-2">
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
              className="px-2.5 py-1 rounded-full bg-emerald-400 hover:bg-emerald-300 text-[#09120d] text-[11px] font-semibold transition"
            >
              {t.approve}
            </button>
          </div>
        </div>
      )}

      {/* Error Strip beneath orb */}
      {!confirmation && errorText && (
        <div className="w-[336px] mt-1 rounded-2xl bg-[#271217]/95 border border-rose-500/35 backdrop-blur-xl px-3 py-1.5 shadow-lg flex items-center justify-between gap-2 opendive-fade-in">
          <span className="text-[11px] text-rose-200 max-h-[84px] overflow-y-auto opendive-scroll">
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

      {/* Under-Orb Spoken/Written Reply or Live Listening/Status Caption */}
      {!confirmation && !errorText && bubbleText && (
        <div className="max-w-[404px] mt-1 rounded-2xl bg-[#151519]/92 border border-white/[0.13] backdrop-blur-2xl px-3.5 py-2 shadow-[0_12px_28px_rgba(0,0,0,0.55)] flex items-start gap-2 opendive-fade-in">
          {speaking && !active && !listening && (
            <Volume2 className="w-3.5 h-3.5 text-sky-300 shrink-0 mt-0.5 animate-pulse" />
          )}
          <p className="text-[12px] leading-snug text-white/92 max-h-[190px] overflow-y-auto opendive-scroll whitespace-pre-wrap break-words">
            {bubbleText}
          </p>
          {!active && !listening && !transcribing && (
            <button
              type="button"
              onClick={() => {
                stopSpeaking();
                setReplyText("");
              }}
              aria-label={t.close}
              className="text-white/40 hover:text-white shrink-0 mt-0.5"
            >
              <X className="w-3 h-3" />
            </button>
          )}
        </div>
      )}
    </div>
  );
}
