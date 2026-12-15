import { useCallback, useEffect, useRef, useState } from "react";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import type {
  AgentMode,
  Annotation,
  CursorClickEvent,
  CursorMoveEvent,
  OverlayPublicSettings,
  OverlayRenderEvent,
  OverlayStyle,
} from "../types";
import { OverlayCanvas, type ClickRipple, type TrailPoint } from "./OverlayCanvas";
import { OverlayCaptionCard } from "./OverlayCaptionCard";

export function OverlayView() {
  const [annotations, setAnnotations] = useState<Annotation[]>([]);
  const [overlayText, setOverlayText] = useState("");
  const [mode, setMode] = useState<AgentMode>("guide");
  const [language, setLanguage] = useState("tr");
  const [overlayStyle, setOverlayStyle] = useState<OverlayStyle>({
    font_size: "md",
    theme: "dark",
    accent_color: "#60a5fa",
    position: "bottom-center",
    opacity: 0.94,
  });
  const [trail, setTrail] = useState<TrailPoint[]>([]);
  const [ripples, setRipples] = useState<ClickRipple[]>([]);

  const seqRef = useRef(1);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<OverlayPublicSettings>("get_overlay_settings")
      .then((s) => {
        setOverlayStyle(s.overlay_style);
        setMode(s.mode);
        setLanguage(s.language);
      })
      .catch(() => {});
  }, []);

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

  const onOverlaySettings = useCallback((s: OverlayPublicSettings) => {
    setOverlayStyle(s.overlay_style);
    setMode(s.mode);
    setLanguage(s.language);
  }, []);

  const onClear = useCallback(() => {
    setAnnotations([]);
    setOverlayText("");
    setTrail([]);
    setRipples([]);
  }, []);

  const onStopped = useCallback(() => {
    setAnnotations([]);
    setOverlayText("");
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
  useTauriEvent<OverlayPublicSettings>(
    "overlay:settings-updated",
    onOverlaySettings
  );
  useTauriEvent<void>("overlay:clear", onClear);
  useTauriEvent<unknown>("agent:stopped", onStopped);
  useTauriEvent<CursorMoveEvent>("cursor:move", onCursorMove);
  useTauriEvent<CursorClickEvent>("cursor:click", onCursorClick);

  return (
    <div className="fixed inset-0 pointer-events-none bg-transparent overflow-hidden">
      <OverlayCanvas
        annotations={annotations}
        trail={trail}
        ripples={ripples}
        accentColor={overlayStyle.accent_color ?? "#60a5fa"}
      />

      <OverlayCaptionCard
        text={overlayText}
        styleConfig={overlayStyle}
        mode={mode}
        language={language}
      />
    </div>
  );
}
