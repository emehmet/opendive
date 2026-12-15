import { AlertTriangle, Check, X } from "lucide-react";
import { getCopy } from "../i18n";
import type { AgentAction, ConfirmationRequestEvent } from "../types";

interface ConfirmationCardProps {
  request: ConfirmationRequestEvent;
  language: string;
  onApprove: () => void;
  onCancel: () => void;
}

function describeAction(action: AgentAction): string {
  switch (action.type) {
    case "click":
      return `click (${action.x}, ${action.y})${action.label ? ` · "${action.label}"` : ""}`;
    case "double_click":
      return `double_click (${action.x}, ${action.y})${action.label ? ` · "${action.label}"` : ""}`;
    case "right_click":
      return `right_click (${action.x}, ${action.y})${action.label ? ` · "${action.label}"` : ""}`;
    case "drag_drop":
      return `drag_drop (${action.from_x},${action.from_y}) → (${action.to_x},${action.to_y})`;
    case "type_text":
      return `type_text "${action.text}"${action.submit ? " + Enter" : ""}`;
    case "hotkey":
      return `hotkey [${action.keys.join(" + ")}]`;
    case "scroll":
      return `scroll (dx=${action.dx ?? 0}, dy=${action.dy ?? 0})`;
    case "move":
      return `move (${action.x}, ${action.y})`;
    case "wait":
      return `wait ${action.ms}ms`;
    case "set_overlay_style":
      return "set_overlay_style";
    case "ask_confirm":
      return `ask_confirm "${action.message}"`;
  }
}

export function ConfirmationCard({
  request,
  language,
  onApprove,
  onCancel,
}: ConfirmationCardProps) {
  const t = getCopy(language);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/35 backdrop-blur-[2px] p-4">
      <div className="opendive-fade-in w-full max-w-md rounded-2xl border border-white/[0.16] bg-[#161618]/95 backdrop-blur-2xl text-[#f5f5f7] shadow-[0_24px_75px_rgba(0,0,0,0.75)] p-5 space-y-3.5">
        <div className="flex items-start gap-3">
          <div className="w-9 h-9 rounded-full bg-amber-500/15 border border-amber-400/40 flex items-center justify-center shrink-0">
            <AlertTriangle className="w-4 h-4 text-amber-300" />
          </div>
          <div className="space-y-0.5">
            <h3 className="text-sm font-semibold text-white">
              {t.confirmTitle}
            </h3>
            <p className="text-xs text-white/60">{t.confirmSubtitle}</p>
          </div>
        </div>

        <div className="rounded-xl border border-white/[0.08] bg-black/35 p-3 space-y-2 text-xs">
          {request.window_title && (
            <div className="text-[11px] text-white/55">
              {t.targetWindow}:{" "}
              <span className="font-medium text-white/90">
                {request.window_title}
              </span>
            </div>
          )}

          <div className="space-y-1">
            {request.reasons.map((reason, idx) => (
              <p key={idx} className="text-amber-200/95 font-medium">
                • {reason}
              </p>
            ))}
          </div>

          {request.actions.length > 0 && (
            <div className="pt-1 border-t border-white/[0.08] space-y-0.5 font-mono text-[11px] text-white/75 max-h-28 overflow-y-auto opendive-scroll">
              {request.actions.map((act, idx) => (
                <div key={idx} className="truncate">
                  {idx + 1}. {describeAction(act)}
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="flex items-center justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onCancel}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-full border border-white/[0.14] bg-white/[0.06] hover:bg-white/[0.12] text-white text-xs font-medium transition"
          >
            <X className="w-3.5 h-3.5" />
            {t.cancel}
          </button>
          <button
            type="button"
            onClick={onApprove}
            className="flex items-center gap-1.5 px-4 py-2 rounded-full bg-white hover:bg-white/90 text-[#111113] text-xs font-semibold transition"
          >
            <Check className="w-3.5 h-3.5 stroke-[2.5]" />
            {t.approve}
          </button>
        </div>
      </div>
    </div>
  );
}
