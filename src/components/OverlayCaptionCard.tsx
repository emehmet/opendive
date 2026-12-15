import type { CSSProperties } from "react";
import { Compass } from "lucide-react";
import type { AgentMode, OverlayStyle } from "../types";

interface OverlayCaptionCardProps {
  text: string;
  styleConfig: OverlayStyle;
  mode: AgentMode;
  language: string;
}

const FONT_SIZE_MAP: Record<string, string> = {
  sm: "13px",
  md: "16px",
  lg: "20px",
  xl: "25px",
};

function resolveThemeColors(style: OverlayStyle) {
  const theme = (style.theme ?? "dark").toLowerCase();
  if (theme === "light") {
    return {
      bg: style.bg_color && !style.bg_color.includes("10, 15, 28") ? style.bg_color : "rgba(248, 250, 252, 0.94)",
      text: style.text_color && style.text_color !== "#f1f5f9" ? style.text_color : "#0f172a",
      accent: style.accent_color ?? "#0284c7",
      border: "rgba(15, 23, 42, 0.14)",
    };
  }
  if (theme === "high-contrast") {
    return {
      bg: "#000000",
      text: "#fde047",
      accent: "#38bdf8",
      border: "#fde047",
    };
  }
  if (theme === "glass") {
    return {
      bg: "rgba(15, 23, 42, 0.58)",
      text: style.text_color ?? "#f8fafc",
      accent: style.accent_color ?? "#22d3ee",
      border: "rgba(148, 163, 184, 0.35)",
    };
  }
  return {
    bg: style.bg_color ?? "rgba(10, 15, 28, 0.90)",
    text: style.text_color ?? "#f1f5f9",
    accent: style.accent_color ?? "#22d3ee",
    border: "rgba(56, 189, 248, 0.35)",
  };
}

function resolvePositionClass(pos?: string): string {
  switch ((pos ?? "bottom-center").toLowerCase()) {
    case "top-left":
      return "top-6 left-6";
    case "top-center":
      return "top-6 left-1/2 -translate-x-1/2";
    case "top-right":
      return "top-16 right-6";
    case "bottom-left":
      return "bottom-6 left-6";
    case "bottom-right":
      return "bottom-6 right-6";
    default:
      return "bottom-7 left-1/2 -translate-x-1/2";
  }
}

export function OverlayCaptionCard({
  text,
  styleConfig,
  mode,
  language,
}: OverlayCaptionCardProps) {
  if (!text.trim()) return null;

  const colors = resolveThemeColors(styleConfig);
  const posClass = resolvePositionClass(styleConfig.position);
  const rawFont = styleConfig.font_size ?? "md";
  const fontSize = FONT_SIZE_MAP[rawFont.toLowerCase()] ?? rawFont;

  const cardStyle: CSSProperties = {
    backgroundColor: colors.bg,
    color: colors.text,
    borderColor: colors.border,
    opacity: styleConfig.opacity ?? 0.94,
    maxWidth: `${styleConfig.max_width ?? 620}px`,
    fontSize,
  };

  const badgeLabel =
    mode === "guide"
      ? language === "en"
        ? "Guide"
        : "Rehber"
      : language === "en"
        ? "Autonomous"
        : "Otonom";

  return (
    <div
      style={cardStyle}
      className={`pointer-events-none fixed z-30 ${posClass} opendive-fade-in rounded-2xl border backdrop-blur-xl px-4 py-3 shadow-[0_14px_45px_rgba(0,0,0,0.45)]`}
    >
      <div className="flex items-start gap-2.5">
        <div
          style={{ backgroundColor: `${colors.accent}22`, color: colors.accent }}
          className="mt-0.5 px-2 py-0.5 rounded-md text-[11px] font-bold uppercase tracking-wider shrink-0 flex items-center gap-1"
        >
          <Compass className="w-3 h-3" />
          {badgeLabel}
        </div>
        <p className="font-medium leading-snug">{text}</p>
      </div>
    </div>
  );
}
