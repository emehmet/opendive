# OpenDive

<p align="center">
  <strong>Open-source, MIT-licensed, ultra-fast AI desktop assistant with real-time transparent screen overlays, mid-flight steering, and Bring-Your-Own-Key (BYOK) freedom on Windows &amp; macOS.</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-22d3ee.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Built%20with-Tauri%20v2%20%2B%20Rust-f97316.svg" alt="Tauri v2 + Rust" />
  <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS-38bdf8.svg" alt="Windows and macOS" />
  <img src="https://img.shields.io/badge/BYOK-Gemini%20%7C%20OpenAI%20%7C%20Claude%20%7C%20Ollama-10b981.svg" alt="BYOK Multi-Provider" />
</p>

---

## Demo Preview

> **Demo GIF Placeholder** — Drop a screen recording at `docs/demo.gif` to showcase Guide Mode overlays, mid-flight voice/text steering, and Autonomous Mode action batching.

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  [docs/demo.gif]  Floating Spotlight Bar + Transparent Screen Overlay   │
│  • Ctrl+Shift+Space / Cmd+Shift+Space toggles Command Bar               │
│  • Animated target circles, vector arrows, boxes, freehand & cursor     │
│  • Instant Guide Mode ↔ Autonomous Mode & Mid-Flight Steering           │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## OpenDive vs. OpenAI Skydive

| Capability | OpenDive (Phase 1) | OpenAI Skydive |
| :--- | :--- | :--- |
| **License & Source** | **MIT Open Source** — fully auditable Rust + React codebase | Proprietary / closed-source |
| **Desktop Platforms** | **Windows 10/11 & macOS 12+** (native `.msi`/`.exe` & `.dmg`) | macOS-first / limited rollout |
| **Model & Pricing** | **BYOK + Local Ollama** — zero subscription lock-in | Tied to ChatGPT subscription |
| **Supported AI Models** | Gemini (`2.5-flash` / `3.8-flash`), OpenAI, Anthropic Claude, Ollama | OpenAI models only |
| **HUD Architecture** | Minimal Top Capsule + System Tray Settings + Click-Through Fullscreen Overlay | Floating bar + Screen overlay |
| **Mid-Flight Steering** | **Live cancel & pivot** via text or voice mid-action | Supported |
| **Voice & Text** | Seamless single-session switch (Web Speech, Whisper, Gemini Audio) | Voice + text |
| **Screen Perception** | **Hybrid:** `xcap` 1280px JPEG q70 (`<150KB`) + **400ms bounded UIA / AXUIElement** | Vision + OS tree |
| **Action Batching** | Sequential multi-action execution (`actions: [...]`) + native `open_url` in Rust | Action batching |
| **Guide vs. Autonomous** | Hard-enforced **Guide Mode** (zero mouse hijack) + **Autonomous Mode** | Guide + Autonomous |
| **Sensitive Action Lock** | Inline confirmation strip beneath the pill for risky actions, hotkeys & `ask_confirm` | Confirmation prompts |
| **Emergency Kill-Switch** | **Triple kill-switch:** Double `Esc`, `Ctrl/Cmd+Shift+X`, Integrated Capsule `Stop` button | Interrupt control |
| **Custom Overlay Themes** | Natural-language live styling (`set_overlay_style` / `overlay_style`) | Fixed overlay UI |
| **Browser Turbo Bridge** | Built-in `ws://127.0.0.1:47821` (random token) ready for Phase 2 Extension | Built-in browser hook |

---

## Architecture (Tauri v2 + Rust)

```text
┌──────────────────────────────────────────────────────────────────┐
│                 React 19 + TypeScript + Tailwind v4              │
│  ┌─────────────────────────┐   ┌──────────────────────────────┐  │
│  │  Top Floating Capsule   │   │  Transparent Overlay Window  │  │
│  │  • Skydive Compact Pill │   │  • Click-through AlwaysOnTop │  │
│  │  • Live Phase & Wave UI │   │  • Target Circle/Arrow/Box   │  │
│  │  • Inline Confirm Strip │   │  • Freehand & Live Trail     │  │
│  │  • Tray Settings Window │   │  • Customizable Caption Card │  │
│  └────────────┬────────────┘   └──────────────▲───────────────┘  │
└───────────────┼───────────────────────────────┼──────────────────┘
                │ Tauri IPC Commands            │ Tauri Events
┌───────────────▼───────────────────────────────┴──────────────────┐
│                         Rust Core Engine                         │
│  • capture.rs   : xcap -> 1280px JPEG q70 (<150KB) + frame diff  │
│  • ui_tree/     : Bounded 400ms Windows UIA / macOS AXUIElement  │
│  • providers.rs : Pooled HTTP + Gemini thinkingBudget=0 (fast)   │
│  • safety.rs    : Key/target/hotkey policy + safe http/https URL │
│  • input.rs     : enigo smooth interpolation + Batch + open_url  │
│  • agent.rs     : Tokio async loop + Steering + No-Activate guard│
│  • ws_bridge.rs : ws://127.0.0.1:47821 (header/origin auth)      │
└──────────────────────────────────────────────────────────────────┘
```

---

## Security, Privacy & Emergency Kill-Switch

- **OS Keychain BYOK Storage:** API keys are stored strictly on-device inside **Windows Credential Manager** / **macOS Keychain** via `keyring` (never exposed to overlay/IPC events). Non-secret preferences live in your OS app config directory with `0600` permissions on Unix.
- **Hard-Enforced Guide Mode:** When **Guide Mode** (`Rehber Modu`) is active, the Rust backend drops all OS mouse and keyboard input actions before executing any step—only visual overlay drawings and style updates are permitted.
- **Sensitive Action Lock & Focus Guard:** Before executing any batch in Autonomous Mode, `safety.rs` validates target apps, risky keywords (`send`, `delete`, `remove`, `pay`, `purchase`, `submit`, `format`, etc.), dangerous hotkeys (`Win+R`, `Alt+F4`, `Cmd+Q`, `Shift+Delete`), and `http`/`https`-only `open_url` calls, pausing cleanly on an inline **Approve / Cancel** bar without stealing target window focus (`WS_EX_NOACTIVATE` + capture exclusion).
- **Triple Emergency Kill-Switch:**
  1. **Double `Esc`** (press `Escape` twice within 450ms anywhere during an active run)
  2. **Global Hotkey** (`Ctrl+Shift+X` / `Cmd+Shift+X`)
  3. **Crimson Stop Button** integrated directly into the floating top capsule (with single `Esc` to dismiss confirmations cleanly)

---

## Supported BYOK Providers

| Provider | Recommended Models | Notes |
| :--- | :--- | :--- |
| **Google Gemini** | `gemini-2.5-flash`, `gemini-3.8-flash` | Ultra-low latency vision + native JSON mode + Gemini Audio transcription |
| **OpenAI** | `gpt-4.1-mini`, `gpt-4o` | Vision + Whisper (`whisper-1`) voice transcription |
| **Anthropic** | `claude-sonnet-4-5` | High-precision multi-step desktop reasoning |
| **Ollama (Local)** | `qwen2.5vl:7b`, `llama3.2-vision:11b` | 100% offline privacy via `http://127.0.0.1:11434/v1` |

---

## Local Development (Windows & macOS)

### Prerequisites
- [Node.js 22+](https://nodejs.org/)
- [Rust stable toolchain](https://rustup.rs/)
- **Windows:** WebView2 Runtime (preinstalled on Windows 10/11) + Visual Studio Build Tools (C++ workload)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`), plus **Screen Recording** and **Accessibility** permissions for the app/terminal in *System Settings → Privacy & Security*.

### Run Locally
```bash
git clone https://github.com/hasanyahsitr/opendive.git
cd opendive
npm install
npm run tauri dev
```

### Build Production Installers Locally
```bash
npm run tauri build
```
- **Windows output:** `src-tauri/target/release/bundle/nsis/*.exe` & `msi/*.msi`
- **macOS output:** `src-tauri/target/release/bundle/dmg/*.dmg`

---

## Automated GitHub Releases

Push a version tag (`v*`) to trigger `.github/workflows/release.yml`, which verifies TypeScript, Vite, and Rust unit tests on Ubuntu and then builds & publishes **Windows (`.msi` / `.exe`)** and **macOS (`.dmg`)** installers automatically to GitHub Releases:

```bash
git tag v0.1.0
git push origin v0.1.0
```

---

## License

Released under the [MIT License](LICENSE).
