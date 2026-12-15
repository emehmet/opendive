import type { CSSProperties } from "react";
import type { AgentMode, OverlayStyle } from "../types";

interface OverlayCaptionCardProps {
  text: string;
  styleConfig: OverlayStyle;
  mode: AgentMode;
  language: string;
}

const FONT_SIZE_MAP: Record<string, string> = {
  sm: "13px",
  md: "15px",
  lg: "19px",
  xl: "24px",
};

function resolveThemeColors(style: OverlayStyle) {
  const theme = (style.theme ?? "dark").toLowerCase();
  if (theme === "light") {
    return {
      bg:
        style.bg_color && !style.bg_color.includes("22, 22, 24")
          ? style.bg_color
          : "rgba(250, 250, 252, 0.94)",
      text:
        style.text_color && style.text_color !== "#f5f5f7"
          ? style.text_color
          : "#111113",
      accent: style.accent_color ?? "#2563eb",
      border: "rgba(0, 0, 0, 0.12)",
    };
  }
  if (theme === "high-contrast") {
    return {
      bg: "#000000",
      text: "#fde047",
      accent: "#60a5fa",
      border: "#fde047",
    };
  }
  if (theme === "glass") {
    return {
      bg: "rgba(22, 22, 24, 0.62)",
      text: style.text_color ?? "#f5f5f7",
      accent: style.accent_color ?? "#60a5fa",
      border: "rgba(255, 255, 255, 0.16)",
    };
  }
  return {
    bg: style.bg_color ?? "rgba(22, 22, 24, 0.90)",
    text: style.text_color ?? "#f5f5f7",
    accent: style.accent_color ?? "#60a5fa",
    border: "rgba(255, 255, 255, 0.12)",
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
    maxWidth: `${styleConfig.max_width ?? 580}px`,
    fontSize,
  };

  const badgeLabel =
    mode === "guide"
      ? language === "en"
        ? "Guide"
        : "Rehber"
      : language === "en"
        ? "Auto"
        : "Otonom";

  return (
    <div
      style={cardStyle}
      className={`pointer-events-none fixed z-30 ${posClass} opendive-fade-in rounded-2xl border backdrop-blur-2xl px-4 py-2.5 shadow-[0_14px_40px_rgba(0,0,0,0.45)]`}
    >
      <div className="flex items-center gap-2.5">
        <span className="flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-white/[0.08] text-[10px] font-medium tracking-wide shrink-0">
          <span
            style={{ backgroundColor: colors.accent }}
            className="w-1.5 h-1.5 rounded-full"
          />
          {badgeLabel}
        </span>
        <p className="font-normal leading-snug">{text}</p>
      </div>
    </div>
  );
}
