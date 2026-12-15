import { useCallback, useEffect, useState } from "react";
import { Square } from "lucide-react";
import { getCopy } from "../i18n";
import { invokeCmd, isTauriRuntime, useTauriEvent } from "../hooks/useTauriEvents";
import type { OverlayPublicSettings } from "../types";

export function StopPill() {
  const [language, setLanguage] = useState("tr");
  const t = getCopy(language);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    invokeCmd<OverlayPublicSettings>("get_overlay_settings")
      .then((s) => setLanguage(s.language))
      .catch(() => {});
  }, []);

  const onOverlaySettings = useCallback((s: OverlayPublicSettings) => {
    setLanguage(s.language);
  }, []);

  useTauriEvent<OverlayPublicSettings>(
    "overlay:settings-updated",
    onOverlaySettings
  );

  const handleStop = () => {
    if (isTauriRuntime()) {
      void invokeCmd("emergency_stop").catch(() => {});
    }
  };

  return (
    <div className="w-screen h-screen flex items-center justify-center bg-transparent p-1">
      <button
        type="button"
        onClick={handleStop}
        className="w-full h-full flex items-center justify-center gap-2 rounded-full border border-white/20 bg-[#b91c1c]/95 hover:bg-[#dc2626] active:scale-[0.97] text-white text-xs font-semibold tracking-tight shadow-[0_10px_28px_rgba(0,0,0,0.45)] backdrop-blur-xl transition cursor-pointer"
      >
        <Square className="w-3 h-3 fill-current" />
        <span>{t.stopWithHint}</span>
      </button>
    </div>
  );
}
