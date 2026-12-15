# Contributing to OpenDive

Thank you for helping build **OpenDive** — a fast, transparent, BYOK open-source desktop voice assistant for Windows and macOS inspired by OpenAI Skydive.

All contributions are licensed under the **MIT License**.

---

## Architecture at a Glance

```text
opendive/
├── src-tauri/src/
│   ├── lib.rs            # Window lifecycle, tray menu, global hotkeys, Tauri IPC
│   ├── agent.rs          # Vision + OS tool agent loop, live barge-in steering, SoM hints
│   ├── launch.rs         # Window reuse, duplicate suppression and local timings
│   ├── clock.rs          # Numbered clock geometry
│   ├── providers.rs      # Gemini 3.8/2.5, OpenAI, Anthropic, Ollama LLM + Neural TTS & STT
│   ├── capture.rs        # High-speed screen capture, JPEG/WebP scaling, Set-of-Mark badges
│   ├── ui_tree/          # Windows UI Automation (hard timeout) & macOS AXUIElement
│   ├── system_tools.rs   # Windows/macOS native queries, app launcher, clipboard & window ops
│   ├── safety.rs         # Default-deny policy for destructive shells/hotkeys + confirm gates
│   ├── settings.rs       # Keyring secret storage + public DTO separation
│   └── ws_bridge.rs      # Localhost WebSocket bridge (127.0.0.1:47821) for browser extension
└── src/
    ├── components/
    │   ├── CommandBar.tsx     # Minimal floating voice orb + reply pill + inline confirmation
    │   ├── OverlayView.tsx    # Guide-Mode transparent click-through annotation layer
    │   └── SettingsWindow.tsx # System-tray BYOK settings UI
    └── hooks/
        ├── useVoiceInput.ts   # Adaptive Web Audio VAD + barge-in speech capture
        └── useVoiceOutput.ts  # Neural BYOK TTS playback (quiet text-only when unavailable)
```

---

## High-Priority Open Source Areas

If you are looking for high-impact ways to contribute, these areas need community hands right now:

1. **macOS Live Testing & Permissions Polish (`src-tauri/src/ui_tree/macos.rs`, `src-tauri/src/input.rs`)**
   - Test Retina multi-monitor coordinate mapping, Screen Recording / Accessibility prompts, and `AXUIElement` extraction speed on real Apple Silicon and Intel Macs.
2. **Chrome / Edge [Shorts extension](extension/README.md)**
   - Test the read-only active tab connection, navigation changes, caption availability and disconnects. Use synthetic fixtures with `node --test tests/shorts.test.mjs`.
3. **Local VLM & Ollama Prompt Tuning (`src-tauri/src/providers.rs`)**
   - Improve action reliability and JSON adherence on local vision models (`Qwen2.5-VL`, `Llama 3.2 Vision`, `Qwen3-VL`).
4. **Signed Builds & Notarization (`.github/workflows/release.yml`)**
   - Optional CI hooks for Windows Authenticode and macOS Developer ID signing + notarization.

---

## Local Development Setup

### Prerequisites
- **Node.js 20+** and **npm**
- **Rust stable** (`rustup`)
- Platform build dependencies for Tauri v2:
  - **Windows**: Visual Studio C++ Build Tools & WebView2
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Linux**: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`

### Run in Dev Mode

```bash
npm ci
npm run tauri dev
```

### Verification Checks (Required Before Opening a PR)

Make sure all frontend checks and Rust tests pass with **zero compiler warnings**:

```bash
npx tsc --noEmit
npm run build
cd src-tauri
cargo check
cargo test --locked
```

---

## Pull Request Guidelines

- Keep PRs focused and well-scoped.
- Never place API keys, tokens, or personal data in source files, tests, or logs.
- Keep `PublicSettings` free of raw secret keys (secrets live strictly in `SecretStore` / OS keyring in Rust).
- Preserve clean desktop behavior in **Autonomous Mode** (overlay highlight boxes belong only in **Guide Mode**).
- Add unit tests in Rust (`#[cfg(test)]`) for new action parsers, safety rules, or provider adapters.
