![OpenDive — a floating voice control and an analog clock on a drawing canvas](docs/opendive.svg)

<p align="center">
  <a href="README.tr.md"><strong>🇹🇷 Türkçe</strong></a> ·
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><strong>Download</strong></a> ·
  <a href="docs/release.md">Next release</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

**OpenDive is a voice and text assistant for Windows and macOS.** Ask it to point out the next click, or give it control of the mouse and keyboard. Choose a vision model and bring your own API key, or connect to Ollama.

| 🧭 Guide · default | 🖱️ Autonomous · opt in | ⏹ Stop |
| --- | --- | --- |
| Follow hints on your screen. You make the clicks. | OpenDive acts on your request. Review sensitive actions before approving. | Press **Ctrl + Shift + X** on Windows or **⌘ + Shift + X** on Mac. |

## Try it in a minute

1. **Install** the latest [Windows installer or macOS disk image](https://github.com/hasanyahsitr/opendive/releases). Check the published SHA-256 sum. Community builds may be unsigned. On Mac, allow Screen Recording and Accessibility for desktop control.
2. **Right-click the floating dots** to open Settings. Choose Gemini, OpenAI, Anthropic or Ollama. Save your key or configure a running local vision model.
3. **Click the dots** to talk, or **Shift-click** to type in 0.5.0. Grant microphone access only if you want voice input.

> [!TIP]
> Start in Guide mode with “Show me where to change the font size.” When you want OpenDive to act, switch to Autonomous in the tray menu.

<details>
<summary><strong>📷 See the floating dots and Settings · Turkish UI</strong></summary>

![📷 See the floating dots and Settings · Turkish UI](docs/settings-tr.png)

</details>

## 🌊 What’s new in 0.5.0

| Try saying | What happens |
| --- | --- |
| **“Open YouTube”** | Checks visible window titles first. Repeated requests for the same target share a launch record. |
| **“Open Paint”** | Reuses a matching window. A known app can learn how long it usually takes to appear on your device. |
| **“Draw a numbered clock showing 10:10”** | In Windows Paint, start with a blank canvas and the pencil selected. Review the drawing action. OpenDive calculates the face, numbers and hands locally. Experimental. |

🎬 **[Share one Short with Chrome or Edge](extension/README.md)** · Optional extension. Send the current clip link, player time and visible captions for up to two minutes. Switch tabs or click **Stop sharing** to end the session.

**What counts as an open page?** A browser title can identify a visible YouTube page. Hidden tabs and the identity of a specific Short need additional evidence. Supply the video link when several clips could match. Screen observations alone cannot establish what the full video sounds like.

[Read the release notes and test scope →](docs/release.md)

<details>
<summary><strong>⌨️ Controls and voice options</strong></summary>

| Action | Windows | macOS |
| --- | --- | --- |
| Toggle voice | Ctrl + Shift + Space | ⌘ + Shift + Space |
| Type a command | Shift-click the dots | Shift-click the dots |
| Emergency stop | Ctrl + Shift + X | ⌘ + Shift + X |
| Settings | Right-click the dots | Right-click the dots |

If the voice shortcut is taken, try Alt + Shift + Space or the tray menu. Text only disables voice input and speech synthesis. Automatic voice may use a saved Gemini or OpenAI key even when another provider handles vision. Web Speech may use a remote service.

</details>

<details>
<summary><strong>🔐 What leaves my computer?</strong></summary>

The selected vision service receives screenshots, prompts, recent context and interface text. Approved tool results may also reach the model. Partial text masking cannot hide sensitive pixels. Close private windows first. Cloud providers may charge for usage.

For local inference, use a local Ollama endpoint (default `http://127.0.0.1:11434/v1`), a downloaded vision model and **Text only**. Opening websites or running approved tools may still access the network.

Keys use the OS keyring. Launch learning is enabled by default. It saves built-in app/site categories, timing estimates and counts in `learning-v1.json`. Turn it off in Settings or clear the data with **Reset memory**. It cannot grant permissions or change model weights. Settings also shows timings for the last 20 steps in memory.

</details>

<details>
<summary><strong>🛠 Build, test and explore the code</strong></summary>
<a id="development"></a>

Install [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/), Node.js 22+ and stable Rust.

```sh
npm ci
npm run tauri dev
```

```sh
node --test tests/shorts.test.mjs
npm run typecheck
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For browser UI checks, run `npm run dev`, then `python tests/ui_smoke.py` in another terminal with Python Playwright and Chromium installed.

[Task loop](src-tauri/src/agent.rs) · [Window reuse](src-tauri/src/launch.rs) · [Clock geometry](src-tauri/src/clock.rs) · [Action policy](src-tauri/src/safety.rs) · [Providers](src-tauri/src/providers.rs)

Linux is useful for development and automated checks. Desktop automation coverage varies by OS. See [open validation work](docs/release.md) before testing on a real desktop.

</details>

[MIT license](LICENSE) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues) · [Contributing](CONTRIBUTING.md)
