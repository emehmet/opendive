import { useCallback, useEffect, useState } from "react";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import type {
  AgentMode,
  Annotation,
  OverlayPublicSettings,
  OverlayRenderEvent,
  OverlayStyle,
} from "../types";
import { OverlayCanvas } from "./OverlayCanvas";
import { OverlayCaptionCard } from "./OverlayCaptionCard";

export function OverlayView() {
  const [annotations, setAnnotations] = useState<Annotation[]>([]);
  const [overlayText, setOverlayText] = useState("");
  const [mode, setMode] = useState<AgentMode>("autonomous");
  const [language, setLanguage] = useState("tr");
  const [overlayStyle, setOverlayStyle] = useState<OverlayStyle>({
    font_size: "md",
    theme: "dark",
    accent_color: "#60a5fa",
    position: "bottom-center",
    opacity: 0.94,
  });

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
  }, []);

  const onStopped = useCallback(() => {
    setAnnotations([]);
    setOverlayText("");
  }, []);

  useTauriEvent<OverlayRenderEvent>("overlay:render", onOverlayRender);
  useTauriEvent<OverlayStyle>("overlay:style-updated", onStyleUpdated);
  useTauriEvent<OverlayPublicSettings>(
    "overlay:settings-updated",
    onOverlaySettings
  );
  useTauriEvent<void>("overlay:clear", onClear);
  useTauriEvent<unknown>("agent:stopped", onStopped);

  return (
    <div className="fixed inset-0 pointer-events-none bg-transparent overflow-hidden">
      {mode === "guide" && annotations.length > 0 && (
        <OverlayCanvas
          annotations={annotations}
          accentColor={overlayStyle.accent_color ?? "#60a5fa"}
        />
      )}

      {mode === "guide" && (
        <OverlayCaptionCard
          text={overlayText}
          styleConfig={overlayStyle}
          mode={mode}
          language={language}
        />
      )}
    </div>
  );
}
