# OpenDive 🌊

**An open-source, MIT-licensed desktop voice assistant for Windows and macOS — built in Rust + Tauri v2 with full Bring-Your-Own-Key (BYOK) freedom and a minimal floating voice orb inspired by OpenAI Skydive.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS-informational)](#download--installation)
[![Version](https://img.shields.io/badge/Release-v0.4.0-emerald)](#whats-new-in-v040)
[![Built With](https://img.shields.io/badge/Stack-Rust%20%2B%20Tauri%20v2%20%2B%20React-orange)](#architecture)

OpenDive listens to your voice through an always-on-top floating orb, sees your screen cleanly via native OS accessibility + vision models, executes tasks autonomously or guides you step by step, speaks back in human-like neural voices when supported by your API keys, and lets you steer it mid-task just by speaking.

No subscriptions. No vendor lock-in. 100% open source — **looking for contributors to help take it further!**

---

## What's New in v0.4.0

- **Human-Like Neural TTS (BYOK Smart Routing):** Replaces robotic browser/OS `speechSynthesis` with **Gemini 3.8 Neural TTS** (`gemini-3.8-flash-lite-tts` -> `gemini-3.8-flash-tts` -> `gemini-2.5-flash-preview-tts`) or **OpenAI Neural TTS** (`gpt-4o-mini-tts` -> `tts-1`) using your saved API keys.
- **Silent Text-Only Fallback When Provider Has No TTS:** If you run **Anthropic Claude** or local **Ollama** without a Gemini or OpenAI key, OpenDive automatically operates in clean text-only mode beneath the orb — zero robotic speech and zero error popups.
- **Clean Autonomous Desktop (No Blue Overlay Boxes):** Visual overlay boxes, arrows, and highlights render strictly in **Guide Mode**. **Autonomous Mode** keeps your screen completely clear while OpenDive works.
- **Selectable Neural Voices:** Choose `Auto (Natural)` or pick specific Gemini (`Aoede`, `Kore`, `Puck`, `Zephyr`, `Charon`, `Sulafat`) or OpenAI (`coral`, `nova`, `sage`, `alloy`, `ash`) voices right from System Tray Settings.
- **Open-Source Community Ready:** Added [CONTRIBUTING.md](CONTRIBUTING.md), issue/PR templates, and an open roadmap for macOS testing, the Phase 2 browser extension, local VLM tuning, and installer signing.

---

## Core Capabilities

### 1. Minimal Floating Voice Orb + Adaptive VAD & Live Steering
- **Pure Voice Orb UI:** Compact draggable pill on screen (`Ctrl+Shift+Space` / `Cmd+Shift+Space`, or `Alt+Shift+Space` fallback) with organic 3-dot morph and voice-reactive waveform halo.
- **Live Mid-Flight Steering (Barge-In):** Speak while OpenDive is working to interrupt and redirect the active plan immediately without touching the mouse.
- **System Tray Control:** Switch Autonomous/Guide mode, Fastest/Balanced model latency, Voice Replies, Hands-Free Steering, Custom Instructions, and BYOK keys from the tray menu.

### 2. High-Speed Rust Perception & Action Engine
- **Fast Screen Scaling + Set-of-Mark (SoM):** Scales screenshots cleanly in Rust (JPEG/WebP), annotates clickable UI elements internally on the vision frame for higher precision, and detects subtle UI state changes across steps.
- **Hybrid UI Tree:** Windows UI Automation (bounded with a `400ms` hard timeout so apps never stall OpenDive) and macOS `AXUIElement` Accessibility Tree.
- **Native OS Tools + GUI Actions:** Combines pixel/element control (`click_element`, `click`, `drag_path`, `type_text`, `hotkey`, `scroll`) with fast native actions (`open_url`, `launch_app`, `run_shell`, `system_query`, `focus_window`, `switch_monitor`, `manage_window`, `system_control`, `clipboard_read`, `clipboard_write`).

### 3. Security, Privacy & Emergency Stop
- **OS Keyring Storage:** Raw API keys live strictly inside Windows Credential Manager / macOS Keychain via Rust (`SecretStore`) — frontend windows receive only masked hints (`AIza••••9999`).
- **Default-Deny Safety Policy:** Blocks unapproved dangerous commands/hotkeys, validates remote provider URLs for HTTPS, restricts WebSocket bridge origin + uses constant-time token auth (`ws://127.0.0.1:47821`), and enforces strict Tauri CSP + per-window capabilities.
- **Triple Emergency Abort:** Double-tap `Esc`, press `Ctrl+Shift+X` / `Cmd+Shift+X`, or click the crimson Stop button on the orb to halt instantly and release all held keys/mouse buttons.

---

## BYOK Provider & Voice Matrix

| Provider | Vision Agent | Speech-to-Text (STT) | Neural Voice Reply (TTS) | Storage |
| :--- | :--- | :--- | :--- | :--- |
| **Gemini** (`gemini-2.5-flash`, `gemini-3.8-flash`, `gemini-2.5-pro`) | Supported | Built-in Gemini Audio | **Gemini 3.8 Flash-Lite TTS** (`Aoede`, `Kore`, `Puck`, `Zephyr`, `Charon`, `Sulafat`) | OS Keychain / Credential Manager |
| **OpenAI** (`gpt-4.1-mini`, `gpt-4o`, `gpt-4.1`) | Supported | Whisper API | **OpenAI Neural TTS** (`gpt-4o-mini-tts` / `coral`, `nova`, `sage`, `alloy`, `ash`) | OS Keychain / Credential Manager |
| **Anthropic** (`claude-sonnet-4-5`, `claude-3-7-sonnet-latest`) | Supported | Web Speech (or uses saved Gemini/OpenAI key) | **Clean Text-Only Mode** *(or Gemini/OpenAI TTS if saved)* | OS Keychain / Credential Manager |
| **Ollama** (`qwen2.5vl:7b`, `llama3.2-vision:11b`) | Local VLM | Web Speech (or uses saved Gemini/OpenAI key) | **Clean Text-Only Mode** *(or Gemini/OpenAI TTS if saved)* | Local `127.0.0.1` endpoint |

---

## OpenDive vs. OpenAI Skydive

| Feature | OpenDive (`v0.4.0`) | Skydive-Style Assistants |
| :--- | :--- | :--- |
| **License** | **100% Open Source (MIT)** | Closed / Subscription-bound |
| **Providers (BYOK)** | Gemini, OpenAI, Claude, Local Ollama | Single ecosystem |
| **Platforms** | Windows + macOS (Apple Silicon & Intel) | Platform-restricted |
| **Natural Voice TTS** | BYOK Neural TTS + silent text-only fallback | Hosted service only |
| **Overlay Privacy** | Zero boxes in Autonomous Mode; visuals only in Guide Mode | Always-on HUD |
| **Safety Guardrails** | Rust policy engine + OS keyring + double-Esc kill switch | Cloud policy only |

---

## Download & Installation

Grab the latest installers directly from [GitHub Releases](https://github.com/hasanyahsitr/opendive/releases):

- **Windows:** `OpenDive_x.y.z_x64-setup.exe` or `OpenDive_x.y.z_x64_en-US.msi`
- **macOS (Universal — Apple Silicon + Intel):** `OpenDive_x.y.z_universal.dmg`

> [!NOTE]
> Community releases are currently unsigned. On Windows SmartScreen, choose **More info -> Run anyway**. On macOS, open via **Right-click -> Open** (or `xattr -cr /Applications/OpenDive.app`) and grant **Screen Recording**, **Accessibility**, and **Microphone** permissions in System Settings.

### Quick Start
1. Launch **OpenDive**. An icon appears in your system tray / menu bar and the minimal orb floats on screen.
2. Right-click the tray icon -> **Settings** (or right-click the orb).
3. Select your LLM provider and save your local API key (or configure local Ollama).
4. Click the orb or press `Ctrl+Shift+Space` / `Cmd+Shift+Space` and speak!

---

## Architecture

```text
src-tauri/src/
├── lib.rs            # Tray menu, global hotkeys, window permissions, IPC commands
├── agent.rs          # Vision + OS tool agent loop, barge-in coordinator, SoM hints
├── providers.rs      # Gemini 3.8/2.5, OpenAI, Anthropic, Ollama + Neural TTS/STT
├── capture.rs        # High-speed screen capture, scaling, Set-of-Mark badges
├── ui_tree/          # Windows UI Automation (400ms timeout) & macOS AXUIElement
├── system_tools.rs   # Cross-platform queries, launch_app, window & clipboard ops
├── input.rs          # Safe enigo wrapper with cancellable typing & release guards
├── safety.rs         # Default-deny policy engine + confirmation triggers
├── settings.rs       # Keyring SecretStore + masked PublicSettings DTO
└── ws_bridge.rs      # Hardened localhost WS server (127.0.0.1:47821) for Phase 2
```

---

## Local Development & Testing

```bash
# Install frontend dependencies
npm ci

# Run desktop app in development mode (Windows / macOS)
npm run tauri dev

# Verify TypeScript & Vite bundle
npx tsc --noEmit && npm run build

# Verify Rust backend & unit tests (zero warnings)
cd src-tauri
cargo check
cargo test --locked
```

---

## Community Roadmap & Help Wanted

OpenDive is built in public so developers can extend what comes next. Contributions and PRs are especially welcome for:

- [ ] **macOS Live QA:** Real-device testing on Apple Silicon & Intel for `AXUIElement`, Retina HiDPI multi-monitor coordinates, and audio capture.
- [ ] **Phase 2 Chrome/Edge Turbo Extension:** Companion MV3 browser extension connecting to `ws://127.0.0.1:47821` with `x-opendive-token` for direct DOM reading & ultra-fast browser actions.
- [ ] **Local VLM Calibration:** Tighter JSON prompt templates and vision benchmarks for Ollama (`Qwen2.5-VL`, `Qwen3-VL`, `Llama 3.2 Vision`).
- [ ] **Multi-Monitor Edge Cases:** Mixed Windows DPI scaling validation across 3+ screens.
- [ ] **Signed Releases:** Windows Authenticode & Apple Developer ID / notarization automation in [release.yml](.github/workflows/release.yml).

See [CONTRIBUTING.md](CONTRIBUTING.md) to get started!

---

## License

Released under the [MIT License](LICENSE).
