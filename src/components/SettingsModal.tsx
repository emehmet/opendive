import { useState } from "react";
import { Check, Copy, Eye, EyeOff, Shield, Sparkles, X } from "lucide-react";
import type {
  AppSettings,
  BridgeStatus,
  CaptureFormat,
  MouseSpeed,
  ProviderKind,
  VoiceEngine,
} from "../types";
import { getCopy } from "../i18n";

interface SettingsModalProps {
  settings: AppSettings;
  bridgeStatus: BridgeStatus | null;
  onSave: (updated: AppSettings) => Promise<void>;
  onPreviewOverlay: (style: AppSettings["overlay_style"]) => Promise<void>;
  onClose: () => void;
}

const PROVIDER_META: Record<
  ProviderKind,
  { label: string; presets: string[]; needsKey: boolean }
> = {
  gemini: {
    label: "Google Gemini",
    presets: ["gemini-2.5-flash", "gemini-3.8-flash", "gemini-2.5-pro"],
    needsKey: true,
  },
  openai: {
    label: "OpenAI",
    presets: ["gpt-4.1-mini", "gpt-4o", "gpt-4.1"],
    needsKey: true,
  },
  anthropic: {
    label: "Anthropic Claude",
    presets: ["claude-sonnet-4-5", "claude-3-7-sonnet-latest"],
    needsKey: true,
  },
  ollama: {
    label: "Ollama (Local)",
    presets: ["qwen2.5vl:7b", "llama3.2-vision:11b", "llava:latest"],
    needsKey: false,
  },
};

export function SettingsModal({
  settings,
  bridgeStatus,
  onSave,
  onPreviewOverlay,
  onClose,
}: SettingsModalProps) {
  const [draft, setDraft] = useState<AppSettings>(() =>
    structuredClone(settings)
  );
  const [showKey, setShowKey] = useState(false);
  const [copied, setCopied] = useState(false);
  const [saving, setSaving] = useState(false);

  const t = getCopy(draft.language);
  const activeProv = draft.active_provider;
  const meta = PROVIDER_META[activeProv];
  const currentModel = draft.models[activeProv] ?? meta.presets[0];
  const currentKey = draft.api_keys[activeProv] ?? "";

  const setModel = (model: string) => {
    setDraft((prev) => ({
      ...prev,
      models: { ...prev.models, [activeProv]: model },
    }));
  };

  const setKey = (val: string) => {
    setDraft((prev) => ({
      ...prev,
      api_keys: { ...prev.api_keys, [activeProv]: val },
    }));
  };

  const handleCopyToken = async () => {
    if (!bridgeStatus?.token) return;
    await navigator.clipboard.writeText(bridgeStatus.token);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 backdrop-blur-sm p-3">
      <div className="w-full max-h-full overflow-y-auto rounded-2xl border border-slate-700/70 bg-slate-900/95 text-slate-100 shadow-2xl p-4 space-y-4">
        <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-cyan-400" />
            <h2 className="text-sm font-semibold tracking-tight">
              OpenDive — {t.settings} (BYOK)
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Provider cards */}
        <div className="space-y-2">
          <label className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
            {t.provider}
          </label>
          <div className="grid grid-cols-4 gap-1.5">
            {(Object.keys(PROVIDER_META) as ProviderKind[]).map((prov) => (
              <button
                key={prov}
                type="button"
                onClick={() =>
                  setDraft((prev) => ({ ...prev, active_provider: prov }))
                }
                className={`px-2 py-2 rounded-xl text-xs font-medium border transition text-center ${
                  activeProv === prov
                    ? "border-cyan-400/80 bg-cyan-500/15 text-cyan-200"
                    : "border-slate-700/60 bg-slate-800/50 text-slate-300 hover:border-slate-600"
                }`}
              >
                {PROVIDER_META[prov].label}
              </button>
            ))}
          </div>
        </div>

        {/* Model + API key */}
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div className="space-y-1.5">
            <label className="text-[11px] font-medium text-slate-300">
              {t.model}
            </label>
            <input
              value={currentModel}
              onChange={(e) => setModel(e.target.value)}
              className="w-full rounded-lg border border-slate-700 bg-slate-950/80 px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-cyan-400"
            />
            <div className="flex flex-wrap gap-1">
              {meta.presets.map((preset) => (
                <button
                  key={preset}
                  type="button"
                  onClick={() => setModel(preset)}
                  className={`px-2 py-0.5 rounded-md text-[10px] border transition ${
                    currentModel === preset
                      ? "border-cyan-400/60 bg-cyan-500/20 text-cyan-200"
                      : "border-slate-700 bg-slate-800/60 text-slate-400 hover:text-slate-200"
                  }`}
                >
                  {preset}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-[11px] font-medium text-slate-300">
              {t.apiKey}
            </label>
            <div className="relative flex items-center">
              <input
                type={showKey ? "text" : "password"}
                value={currentKey}
                onChange={(e) => setKey(e.target.value)}
                placeholder={
                  meta.needsKey ? "sk-... / AIza..." : "Optional for Ollama"
                }
                className="w-full rounded-lg border border-slate-700 bg-slate-950/80 pl-2.5 pr-8 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-cyan-400"
              />
              <button
                type="button"
                onClick={() => setShowKey((s) => !s)}
                className="absolute right-2 text-slate-400 hover:text-slate-200"
              >
                {showKey ? (
                  <EyeOff className="w-3.5 h-3.5" />
                ) : (
                  <Eye className="w-3.5 h-3.5" />
                )}
              </button>
            </div>
            <p className="flex items-center gap-1 text-[10px] text-emerald-300/90">
              <Shield className="w-3 h-3 shrink-0" />
              {t.byokNotice}
            </p>
          </div>
        </div>

        {/* Custom Base URLs */}
        {(activeProv === "ollama" || activeProv === "openai") && (
          <div className="space-y-1">
            <label className="text-[11px] font-medium text-slate-300">
              {activeProv === "ollama" ? t.ollamaUrl : t.openaiUrl}
            </label>
            <input
              value={
                activeProv === "ollama"
                  ? draft.ollama_base_url
                  : draft.openai_base_url
              }
              onChange={(e) => {
                const val = e.target.value;
                setDraft((prev) =>
                  activeProv === "ollama"
                    ? { ...prev, ollama_base_url: val }
                    : { ...prev, openai_base_url: val }
                );
              }}
              className="w-full rounded-lg border border-slate-700 bg-slate-950/80 px-2.5 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-cyan-400"
            />
          </div>
        )}

        {/* Voice, Mouse Speed, Capture Format */}
        <div className="grid grid-cols-3 gap-2.5">
          <div className="space-y-1">
            <label className="text-[11px] font-medium text-slate-300">
              {t.voiceEngine}
            </label>
            <select
              value={draft.voice_engine}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  voice_engine: e.target.value as VoiceEngine,
                }))
              }
              className="w-full rounded-lg border border-slate-700 bg-slate-950/80 px-2 py-1.5 text-xs text-slate-100"
            >
              <option value="webspeech">Web Speech API</option>
              <option value="whisper">OpenAI Whisper</option>
              <option value="gemini">Gemini Audio</option>
            </select>
          </div>

          <div className="space-y-1">
            <label className="text-[11px] font-medium text-slate-300">
              {t.speed}
            </label>
            <select
              value={draft.mouse_speed}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  mouse_speed: e.target.value as MouseSpeed,
                }))
              }
              className="w-full rounded-lg border border-slate-700 bg-slate-950/80 px-2 py-1.5 text-xs text-slate-100"
            >
              <option value="slow">{t.speedSlow}</option>
              <option value="normal">{t.speedNormal}</option>
              <option value="ultra">{t.speedUltra}</option>
            </select>
          </div>

          <div className="space-y-1">
            <label className="text-[11px] font-medium text-slate-300">
              {t.captureFormat}
            </label>
            <select
              value={draft.capture_format}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  capture_format: e.target.value as CaptureFormat,
                }))
              }
              className="w-full rounded-lg border border-slate-700 bg-slate-950/80 px-2 py-1.5 text-xs text-slate-100"
            >
              <option value="jpeg">JPEG (Fastest)</option>
              <option value="webp">WebP</option>
            </select>
          </div>
        </div>

        {/* Overlay Style Controls */}
        <div className="rounded-xl border border-slate-800 bg-slate-950/50 p-3 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              {t.overlayTheme}
            </span>
            <button
              type="button"
              onClick={() => void onPreviewOverlay(draft.overlay_style)}
              className="text-[11px] font-medium text-cyan-300 hover:text-cyan-200 underline"
            >
              {t.testOverlay}
            </button>
          </div>

          <div className="grid grid-cols-3 gap-2">
            <div className="space-y-1">
              <label className="text-[10px] text-slate-400">{t.overlayTheme}</label>
              <select
                value={draft.overlay_style.theme ?? "dark"}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    overlay_style: {
                      ...prev.overlay_style,
                      theme: e.target.value,
                    },
                  }))
                }
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-2 py-1 text-xs"
              >
                <option value="dark">Dark</option>
                <option value="glass">Glass</option>
                <option value="light">Light</option>
                <option value="high-contrast">High Contrast</option>
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-[10px] text-slate-400">{t.fontSize}</label>
              <select
                value={draft.overlay_style.font_size ?? "md"}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    overlay_style: {
                      ...prev.overlay_style,
                      font_size: e.target.value,
                    },
                  }))
                }
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-2 py-1 text-xs"
              >
                <option value="sm">Small</option>
                <option value="md">Medium</option>
                <option value="lg">Large</option>
                <option value="xl">Extra Large</option>
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-[10px] text-slate-400">{t.position}</label>
              <select
                value={draft.overlay_style.position ?? "bottom-center"}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    overlay_style: {
                      ...prev.overlay_style,
                      position: e.target.value,
                    },
                  }))
                }
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-2 py-1 text-xs"
              >
                <option value="top-left">Top Left</option>
                <option value="top-center">Top Center</option>
                <option value="top-right">Top Right</option>
                <option value="bottom-left">Bottom Left</option>
                <option value="bottom-center">Bottom Center</option>
                <option value="bottom-right">Bottom Right</option>
              </select>
            </div>
          </div>
        </div>

        {/* Phase 2 WebSocket Bridge Info */}
        {bridgeStatus && (
          <div className="flex items-center justify-between gap-2 rounded-xl border border-slate-800 bg-slate-950/60 px-3 py-2 text-[11px]">
            <div className="truncate">
              <span className="font-semibold text-cyan-300">{t.bridgeReady}:</span>{" "}
              <code className="text-slate-300">{bridgeStatus.url}</code>
              <span className="ml-2 text-slate-500">
                ({bridgeStatus.connected_clients} connected)
              </span>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyToken()}
              className="flex items-center gap-1 shrink-0 rounded-lg border border-slate-700 bg-slate-800 px-2 py-1 text-[10px] font-medium hover:border-cyan-400/60 transition"
            >
              {copied ? (
                <>
                  <Check className="w-3 h-3 text-emerald-400" />
                  {t.copied}
                </>
              ) : (
                <>
                  <Copy className="w-3 h-3 text-slate-300" />
                  {t.copyToken}
                </>
              )}
            </button>
          </div>
        )}

        {/* Footer buttons */}
        <div className="flex justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs text-slate-300 hover:bg-slate-800 transition"
          >
            {t.close}
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="px-4 py-1.5 rounded-lg bg-cyan-500 hover:bg-cyan-400 text-slate-950 text-xs font-semibold transition disabled:opacity-50"
          >
            {t.save}
          </button>
        </div>
      </div>
    </div>
  );
}
