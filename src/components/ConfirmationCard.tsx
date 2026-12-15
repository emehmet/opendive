import { forwardRef } from "react";
import { AlertTriangle, Check, X } from "lucide-react";
import { getCopy } from "../i18n";
import type { ConfirmationRequestEvent } from "../types";

interface ConfirmationCardProps {
  request: ConfirmationRequestEvent;
  language: string;
  onApprove: () => void;
  onCancel: () => void;
}

export const ConfirmationCard = forwardRef<HTMLDivElement, ConfirmationCardProps>(
  function ConfirmationCard({ request, language, onApprove, onCancel }, ref) {
    const t = getCopy(language);

    return (
      <div className="fixed inset-0 z-50 flex items-center justify-center pointer-events-none p-4">
        <div
          ref={ref}
          className="pointer-events-auto opendive-fade-in w-full max-w-md rounded-2xl border border-amber-400/70 bg-slate-950/95 backdrop-blur-2xl text-slate-100 shadow-[0_25px_80px_rgba(0,0,0,0.8)] p-5 space-y-3.5"
        >
          <div className="flex items-start gap-3">
            <div className="w-10 h-10 rounded-xl bg-amber-500/20 border border-amber-400/50 flex items-center justify-center shrink-0">
              <AlertTriangle className="w-5 h-5 text-amber-300" />
            </div>
            <div className="space-y-1">
              <h3 className="text-sm font-bold text-amber-200">
                {t.confirmTitle}
              </h3>
              <p className="text-xs text-slate-300">{t.confirmSubtitle}</p>
            </div>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-900/90 p-3 space-y-1.5 text-xs">
            {request.reasons.map((reason, idx) => (
              <p key={idx} className="text-amber-100 font-medium">
                • {reason}
              </p>
            ))}
            {request.matched_keywords.length > 0 && (
              <div className="flex flex-wrap gap-1 pt-1">
                {request.matched_keywords.map((kw) => (
                  <span
                    key={kw}
                    className="px-1.5 py-0.5 rounded bg-rose-500/20 border border-rose-400/40 text-rose-200 text-[10px] font-mono"
                  >
                    {kw}
                  </span>
                ))}
              </div>
            )}
            {request.actions.length > 0 && (
              <p className="text-[11px] text-slate-400 font-mono pt-1">
                {request.actions.map((a) => a.type).join(" → ")}
              </p>
            )}
          </div>

          <div className="flex items-center justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onCancel}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl border border-slate-700 bg-slate-800/80 hover:bg-slate-700 text-slate-200 text-xs font-semibold transition"
            >
              <X className="w-3.5 h-3.5" />
              {t.cancel}
            </button>
            <button
              type="button"
              onClick={onApprove}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold transition shadow-md shadow-emerald-500/25"
            >
              <Check className="w-3.5 h-3.5 stroke-[2.5]" />
              {t.approve}
            </button>
          </div>
        </div>
      </div>
    );
  }
);
