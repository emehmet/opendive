import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { OctagonX } from "lucide-react";
import { getCopy } from "../i18n";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import type {
  AgentMode,
  Annotation,
  AppSettings,
  ConfirmationRequestEvent,
  CursorClickEvent,
  CursorMoveEvent,
  LogicalRect,
  OverlayRenderEvent,
  OverlayStyle,
  StatusEvent,
} from "../types";
import { ConfirmationCard } from "./ConfirmationCard";
import { OverlayCanvas, type ClickRipple, type TrailPoint } from "./OverlayCanvas";
import { OverlayCaptionCard } from "./OverlayCaptionCard";

export function OverlayView() {
  const [annotations, setAnnotations] = useState<Annotation[]>([]);
  const [overlayText, setOverlayText] = useState("");
  const [mode, setMode] = useState<AgentMode>("guide");
  const [agentActive, setAgentActive] = useState(false);
  const [language, setLanguage] = useState("tr");
  const [overlayStyle, setOverlayStyle] = useState<OverlayStyle>({
    font_size: "md",
    theme: "dark",
    accent_color: "#22d3ee",
    position: "bottom-center",
    opacity: 0.92,
  });
  const [confirmation, setConfirmation] =
    useState<ConfirmationRequestEvent | null>(null);
  const [trail, setTrail] = useState<TrailPoint[]>([]);
  const [ripples, setRipples] = useState<ClickRipple[]>([]);

  const stopBtnRef = useRef<HTMLButtonElement | null>(null);
  const confirmRef = useRef<HTMLDivElement | null>(null);
  const seqRef = useRef(1);

  const t = getCopy(language);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<AppSettings>("get_settings")
      .then((s) => {
        setOverlayStyle(s.overlay_style);
        setMode(s.mode);
        setLanguage(s.language);
      })
      .catch(() => {});
  }, []);

  const syncInteractiveRects = useCallback(() => {
    if (!isTauriRuntime()) return;
    const rects: LogicalRect[] = [];
    for (const el of [stopBtnRef.current, confirmRef.current]) {
      if (!el) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 1 && r.height > 1) {
        rects.push({
          x: r.left,
          y: r.top,
          width: r.width,
          height: r.height,
        });
      }
    }
    void invokeCmd("update_overlay_interactive_rects", { rects }).catch(
      () => {}
    );
  }, []);

  const showStopButton =
    agentActive ||
    annotations.length > 0 ||
    overlayText.trim().length > 0 ||
    confirmation !== null;

  useLayoutEffect(() => {
    syncInteractiveRects();
    const ro = new ResizeObserver(() => syncInteractiveRects());
    if (stopBtnRef.current) ro.observe(stopBtnRef.current);
    if (confirmRef.current) ro.observe(confirmRef.current);
    window.addEventListener("resize", syncInteractiveRects);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", syncInteractiveRects);
    };
  }, [showStopButton, confirmation, syncInteractiveRects]);

  // Decay old live mouse trail points smoothly
  useEffect(() => {
    if (trail.length === 0) return;
    const timer = setInterval(() => {
      const cutoff = Date.now() - 850;
      setTrail((prev) => prev.filter((p) => p.ts >= cutoff));
    }, 100);
    return () => clearInterval(timer);
  }, [trail.length]);

  const onOverlayRender = useCallback((ev: OverlayRenderEvent) => {
    setAnnotations(ev.annotations ?? []);
    setOverlayText(ev.overlay_text ?? "");
    setMode(ev.mode);
  }, []);

  const onStyleUpdated = useCallback((style: OverlayStyle) => {
    setOverlayStyle(style);
  }, []);

  const onSettingsUpdated = useCallback((s: AppSettings) => {
    setOverlayStyle(s.overlay_style);
    setMode(s.mode);
    setLanguage(s.language);
  }, []);

  const onStatus = useCallback((ev: StatusEvent) => {
    setAgentActive(ev.active);
    if (!ev.active && ev.status === "idle") {
      setConfirmation(null);
    }
  }, []);

  const onConfirmationReq = useCallback((ev: ConfirmationRequestEvent) => {
    setConfirmation(ev);
  }, []);

  const onClear = useCallback(() => {
    setAnnotations([]);
    setOverlayText("");
    setConfirmation(null);
    setTrail([]);
    setRipples([]);
  }, []);

  const onStopped = useCallback(() => {
    setAgentActive(false);
    setAnnotations([]);
    setOverlayText("");
    setConfirmation(null);
    setTrail([]);
  }, []);

  const onCursorMove = useCallback((ev: CursorMoveEvent) => {
    const id = seqRef.current++;
    setTrail((prev) => [...prev.slice(-22), { ...ev, id, ts: Date.now() }]);
  }, []);

  const onCursorClick = useCallback((ev: CursorClickEvent) => {
    const id = seqRef.current++;
    setRipples((prev) => [...prev, { ...ev, id }]);
    setTimeout(() => {
      setRipples((prev) => prev.filter((r) => r.id !== id));
    }, 700);
  }, []);

  useTauriEvent<OverlayRenderEvent>("overlay:render", onOverlayRender);
  useTauriEvent<OverlayStyle>("overlay:style-updated", onStyleUpdated);
  useTauriEvent<AppSettings>("settings:updated", onSettingsUpdated);
  useTauriEvent<StatusEvent>("agent:status", onStatus);
  useTauriEvent<ConfirmationRequestEvent>(
    "agent:confirmation-required",
    onConfirmationReq
  );
  useTauriEvent<void>("overlay:clear", onClear);
  useTauriEvent<unknown>("agent:stopped", onStopped);
  useTauriEvent<CursorMoveEvent>("cursor:move", onCursorMove);
  useTauriEvent<CursorClickEvent>("cursor:click", onCursorClick);

  const handleStop = async () => {
    onStopped();
    if (isTauriRuntime()) {
      await invokeCmd("emergency_stop").catch(() => {});
    }
  };

  const handleConfirm = async (approved: boolean) => {
    if (!confirmation) return;
    const reqId = confirmation.id;
    setConfirmation(null);
    if (isTauriRuntime()) {
      await invokeCmd("resolve_confirmation", { id: reqId, approved }).catch(
        () => {}
      );
    }
  };

  return (
    <div className="fixed inset-0 pointer-events-none bg-transparent overflow-hidden">
      <OverlayCanvas
        annotations={annotations}
        trail={trail}
        ripples={ripples}
        accentColor={overlayStyle.accent_color ?? "#22d3ee"}
      />

      <OverlayCaptionCard
        text={overlayText}
        styleConfig={overlayStyle}
        mode={mode}
        language={language}
      />

      {confirmation && (
        <ConfirmationCard
          ref={confirmRef}
          request={confirmation}
          language={language}
          onApprove={() => void handleConfirm(true)}
          onCancel={() => void handleConfirm(false)}
        />
      )}

      {showStopButton && (
        <button
          ref={stopBtnRef}
          type="button"
          onClick={() => void handleStop()}
          className="pointer-events-auto fixed top-4 right-4 z-50 flex items-center gap-2 rounded-full border border-rose-400/80 bg-rose-600/95 hover:bg-rose-500 text-white px-3.5 py-2 text-xs font-bold shadow-[0_8px_30px_rgba(225,29,72,0.55)] backdrop-blur-md transition active:scale-95"
        >
          <OctagonX className="w-4 h-4" />
          {t.stopWithHint}
        </button>
      )}
    </div>
  );
}
