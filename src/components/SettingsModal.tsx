import { useState } from "react";
import { Check, Copy, KeyRound, ShieldCheck, Trash2, X } from "lucide-react";
import type {
  BridgeStatus,
  CaptureFormat,
  MouseSpeed,
  ProviderKind,
  PublicSettings,
  VoiceEngine,
} from "../types";
import { getCopy } from "../i18n";

interface SettingsModalProps {
  settings: PublicSettings;
  bridgeStatus: BridgeStatus | null;
  onSave: (updated: PublicSettings) => Promise<void>;
  onSetApiKey: (provider: ProviderKind, apiKey: string) => Promise<void>;
  onDeleteApiKey: (provider: ProviderKind) => Promise<void>;
  onPreviewOverlay: (style: PublicSettings["overlay_style"]) => Promise<void>;
  onClose: () => void;
}

const PROVIDER_META: Record<
  ProviderKind,
  { label: string; presets: string[]; needsKey: boolean }
> = {
  gemini: {
    label: "Gemini",
    presets: ["gemini-2.5-flash", "gemini-3.8-flash", "gemini-2.5-pro"],
    needsKey: true,
  },
  openai: {
    label: "OpenAI",
    presets: ["gpt-4.1-mini", "gpt-4o", "gpt-4.1"],
    needsKey: true,
  },
  anthropic: {
    label: "Claude",
    presets: ["claude-sonnet-4-5", "claude-3-7-sonnet-latest"],
    needsKey: true,
  },
  ollama: {
    label: "Ollama",
    presets: ["qwen2.5vl:7b", "llama3.2-vision:11b", "llava:latest"],
    needsKey: false,
  },
};

export function SettingsModal({
  settings,
  bridgeStatus,
  onSave,
  onSetApiKey,
  onDeleteApiKey,
  onPreviewOverlay,
  onClose,
}: SettingsModalProps) {
  const [draft, setDraft] = useState<PublicSettings>(() =>
    structuredClone(settings)
  );
  const [keyInput, setKeyInput] = useState("");
  const [keyBusy, setKeyBusy] = useState(false);
  const [keyError, setKeyError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const t = getCopy(draft.language);
  const activeProv = draft.active_provider;
  const meta = PROVIDER_META[activeProv];
  const currentModel = draft.models[activeProv] ?? meta.presets[0];
  const isConfigured = settings.configured_providers[activeProv] ?? false;
  const maskedKey = settings.masked_keys[activeProv];

  const setModel = (model: string) => {
    setDraft((prev) => ({
      ...prev,
      models: { ...prev.models, [activeProv]: model },
    }));
  };

  const handleSaveKey = async () => {
    if (!keyInput.trim()) return;
    setKeyBusy(true);
    setKeyError(null);
    try {
      await onSetApiKey(activeProv, keyInput.trim());
      setKeyInput("");
    } catch (err) {
      setKeyError(err instanceof Error ? err.message : String(err));
    } finally {
      setKeyBusy(false);
    }
  };

  const handleRemoveKey = async () => {
    setKeyBusy(true);
    setKeyError(null);
    try {
      await onDeleteApiKey(activeProv);
    } catch (err) {
      setKeyError(err instanceof Error ? err.message : String(err));
    } finally {
      setKeyBusy(false);
    }
  };

  const handleCopyToken = async () => {
    if (!bridgeStatus?.token) return;
    await navigator.clipboard.writeText(bridgeStatus.token);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const handleSave = async () => {
    setSaving(true);
    setSaveError(null);
    try {
      await onSave(draft);
      onClose();
    } catch (err) {
      setSaveError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex-1 overflow-y-auto opendive-scroll px-4 py-3 space-y-3.5 text-[#f5f5f7]">
      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-white/90">
          {t.settings}
        </span>
        <button
          type="button"
          onClick={onClose}
          className="p-1 rounded-full text-white/50 hover:text-white hover:bg-white/[0.08] transition"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Monochrome Skydive Provider Tabs */}
      <div className="grid grid-cols-4 gap-1 p-1 rounded-xl bg-white/[0.04] border border-white/[0.07]">
        {(Object.keys(PROVIDER_META) as ProviderKind[]).map((prov) => (
          <button
            key={prov}
            type="button"
            onClick={() => {
              setKeyInput("");
              setKeyError(null);
              setDraft((prev) => ({ ...prev, active_provider: prov }));
            }}
            className={`px-2 py-1.5 rounded-lg text-[11px] font-medium transition ${
              activeProv === prov
                ? "bg-white text-[#111113] shadow-sm"
                : "text-white/60 hover:text-white hover:bg-white/[0.05]"
            }`}
          >
            {PROVIDER_META[prov].label}
          </button>
        ))}
      </div>

      {/* Model + Keychain Secret Management */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="space-y-1.5">
          <label className="text-[11px] text-white/55">{t.model}</label>
          <input
            value={currentModel}
            onChange={(e) => setModel(e.target.value)}
            className="w-full rounded-xl border border-white/[0.1] bg-black/35 px-3 py-1.5 text-xs text-white focus:outline-none focus:border-white/30"
          />
          <div className="flex flex-wrap gap-1">
            {meta.presets.map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => setModel(preset)}
                className={`px-2 py-0.5 rounded-full text-[10px] border transition ${
                  currentModel === preset
                    ? "border-white/40 bg-white/[0.14] text-white"
                    : "border-white/[0.08] bg-white/[0.03] text-white/55 hover:text-white"
                }`}
              >
                {preset}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between">
            <label className="text-[11px] text-white/55">{t.apiKey}</label>
            <span
              className={`flex items-center gap-1 text-[10px] ${
                isConfigured ? "text-emerald-400" : "text-white/40"
              }`}
            >
              <ShieldCheck className="w-3 h-3" />
              {isConfigured
                ? `${t.keychainStored}${maskedKey ? ` (${maskedKey})` : ""}`
                : t.keychainEmpty}
            </span>
          </div>

          <div className="flex items-center gap-1.5">
            <input
              type="password"
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
              placeholder={
                isConfigured
                  ? "•••••• (replace)"
                  : meta.needsKey
                    ? "sk-... / AIza..."
                    : "Optional"
              }
              className="flex-1 rounded-xl border border-white/[0.1] bg-black/35 px-2.5 py-1.5 text-xs text-white placeholder:text-white/30 focus:outline-none focus:border-white/30"
            />
            <button
              type="button"
              disabled={!keyInput.trim() || keyBusy}
              onClick={() => void handleSaveKey()}
              className="flex items-center gap-1 px-2.5 py-1.5 rounded-xl bg-white text-[#111113] text-[11px] font-semibold disabled:opacity-35 hover:bg-white/90 transition"
            >
              <KeyRound className="w-3 h-3" />
              {t.saveKey}
            </button>
            {isConfigured && (
              <button
                type="button"
                disabled={keyBusy}
                onClick={() => void handleRemoveKey()}
                title={t.removeKey}
                className="p-1.5 rounded-xl border border-white/[0.1] bg-white/[0.04] text-white/60 hover:text-rose-400 transition"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
          <p className="text-[10px] text-white/40">{t.byokNotice}</p>
          {keyError && <p className="text-[10px] text-rose-400">{keyError}</p>}
        </div>
      </div>

      {/* HTTPS / Localhost URLs */}
      {(activeProv === "ollama" || activeProv === "openai") && (
        <div className="space-y-1">
          <label className="text-[11px] text-white/55">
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
            className="w-full rounded-xl border border-white/[0.1] bg-black/35 px-3 py-1.5 text-xs text-white focus:outline-none focus:border-white/30"
          />
        </div>
      )}

      {/* Voice, Speed, Format */}
      <div className="grid grid-cols-3 gap-2">
        <div className="space-y-1">
          <label className="text-[10px] text-white/50">{t.voiceEngine}</label>
          <select
            value={draft.voice_engine}
            onChange={(e) =>
              setDraft((prev) => ({
                ...prev,
                voice_engine: e.target.value as VoiceEngine,
              }))
            }
            className="w-full rounded-xl border border-white/[0.1] bg-[#1e1e21] px-2 py-1.5 text-xs text-white"
          >
            <option value="webspeech">Web Speech</option>
            <option value="whisper">Whisper</option>
            <option value="gemini">Gemini Audio</option>
          </select>
        </div>

        <div className="space-y-1">
          <label className="text-[10px] text-white/50">{t.speed}</label>
          <select
            value={draft.mouse_speed}
            onChange={(e) =>
              setDraft((prev) => ({
                ...prev,
                mouse_speed: e.target.value as MouseSpeed,
              }))
            }
            className="w-full rounded-xl border border-white/[0.1] bg-[#1e1e21] px-2 py-1.5 text-xs text-white"
          >
            <option value="slow">{t.speedSlow}</option>
            <option value="normal">{t.speedNormal}</option>
            <option value="ultra">{t.speedUltra}</option>
          </select>
        </div>

        <div className="space-y-1">
          <label className="text-[10px] text-white/50">{t.captureFormat}</label>
          <select
            value={draft.capture_format}
            onChange={(e) =>
              setDraft((prev) => ({
                ...prev,
                capture_format: e.target.value as CaptureFormat,
              }))
            }
            className="w-full rounded-xl border border-white/[0.1] bg-[#1e1e21] px-2 py-1.5 text-xs text-white"
          >
            <option value="jpeg">JPEG</option>
            <option value="webp">WebP</option>
          </select>
        </div>
      </div>

      {/* Overlay Appearance */}
      <div className="rounded-xl border border-white/[0.08] bg-white/[0.03] p-2.5 space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-white/65">
            {t.overlayTheme}
          </span>
          <button
            type="button"
            onClick={() => void onPreviewOverlay(draft.overlay_style)}
            className="text-[11px] text-white/80 hover:text-white underline"
          >
            {t.testOverlay}
          </button>
        </div>
        <div className="grid grid-cols-3 gap-2">
          <select
            value={draft.overlay_style.theme ?? "dark"}
            onChange={(e) =>
              setDraft((prev) => ({
                ...prev,
                overlay_style: { ...prev.overlay_style, theme: e.target.value },
              }))
            }
            className="rounded-lg border border-white/[0.1] bg-[#1e1e21] px-2 py-1 text-xs text-white"
          >
            <option value="dark">Dark</option>
            <option value="glass">Glass</option>
            <option value="light">Light</option>
            <option value="high-contrast">High Contrast</option>
          </select>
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
            className="rounded-lg border border-white/[0.1] bg-[#1e1e21] px-2 py-1 text-xs text-white"
          >
            <option value="sm">Small</option>
            <option value="md">Medium</option>
            <option value="lg">Large</option>
            <option value="xl">Extra Large</option>
          </select>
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
            className="rounded-lg border border-white/[0.1] bg-[#1e1e21] px-2 py-1 text-xs text-white"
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

      {/* Phase 2 WebSocket Bridge (header-auth token only) */}
      {bridgeStatus && (
        <div className="flex items-center justify-between gap-2 rounded-xl border border-white/[0.08] bg-white/[0.03] px-3 py-2 text-[11px]">
          <div className="truncate text-white/60">
            <span className="font-medium text-white/85">{t.bridgeReady}:</span>{" "}
            <code className="text-white/75">{bridgeStatus.url}</code>
          </div>
          <button
            type="button"
            onClick={() => void handleCopyToken()}
            className="flex items-center gap-1 shrink-0 rounded-lg border border-white/[0.12] bg-white/[0.06] px-2 py-1 text-[10px] hover:bg-white/[0.12] transition"
          >
            {copied ? (
              <>
                <Check className="w-3 h-3 text-emerald-400" />
                {t.copied}
              </>
            ) : (
              <>
                <Copy className="w-3 h-3 text-white/75" />
                {t.copyToken}
              </>
            )}
          </button>
        </div>
      )}

      {saveError && <p className="text-[11px] text-rose-400">{saveError}</p>}

      <div className="flex justify-end gap-2 pt-1">
        <button
          type="button"
          onClick={onClose}
          className="px-3 py-1.5 rounded-full border border-white/[0.12] text-xs text-white/70 hover:bg-white/[0.06] transition"
        >
          {t.close}
        </button>
        <button
          type="button"
          disabled={saving}
          onClick={() => void handleSave()}
          className="px-4 py-1.5 rounded-full bg-white text-[#111113] text-xs font-semibold hover:bg-white/90 transition disabled:opacity-50"
        >
          {t.save}
        </button>
      </div>
    </div>
  );
}
