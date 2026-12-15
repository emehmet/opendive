![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><b>Download for Windows &amp; macOS</b></a>
  &nbsp; · &nbsp; <a href="README.tr.md">Türkçe</a>
  &nbsp; · &nbsp; <a href="docs/release.md">Release notes</a>
  &nbsp; · &nbsp; <a href="CONTRIBUTING.md">Contribute</a>
</p>

OpenDive is an open-source desktop assistant. Ask where a setting is and it highlights the control in the app you’re using. If you’d like it to do the clicking and typing, switch from **Guide Mode** to **Autonomous Mode** in the tray menu.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-en.png">
  <img alt="Guide Mode points to the Spoken Replies checkbox in OpenDive Settings." src="docs/guide-en.gif" width="100%">
</picture>

<sub>Guide Mode in the OpenDive interface. This demo uses a scripted reply.</sub>

## Getting started

1. [Install OpenDive](https://github.com/hasanyahsitr/opendive/releases/latest). Choose the **x64 setup.exe** for Windows or the **universal.dmg** for Mac. Builds are unsigned. Check the download against `SHA256SUMS.txt`.
2. Right-click the **four dots** and open **Settings**. Choose Gemini, OpenAI or Claude and save your API key. For local use, select Ollama with a vision model.
3. Click the dots to speak. To type, hold <kbd>Shift</kbd> and click. New installations start in Guide Mode.

**To stop a task**, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Mac.

## Working with an open window

Say **“Open Paint”** while you have a drawing in progress. OpenDive looks for a matching window and brings it forward. If Paint is still starting, another request in the same task won’t launch a second copy.

For a YouTube Short, open the clip in Chrome or Edge and use the [optional browser extension](extension/README.md). It shares the current clip’s link, title, playback time and visible captions for up to two minutes. It doesn’t record audio. Switching tabs ends sharing.

<details>
<summary><strong>Shortcuts and permissions</strong></summary>

| | Windows | macOS |
| --- | --- | --- |
| Speak | Ctrl + Shift + Space | ⌘ + Shift + Space |
| Type | Shift-click the dots | Shift-click the dots |
| Stop | Ctrl + Shift + X | ⌘ + Shift + X |

If the voice shortcut is occupied, try Alt + Shift + Space or use the tray menu. Voice input needs microphone access. On macOS, grant Screen Recording for screen analysis and Accessibility for desktop control.

</details>

<details>
<summary><strong>Models, privacy and local use</strong></summary>

OpenDive sends screenshots, interface text, prompts and recent conversation to the vision provider you choose. Approved tool results may be included. Close sensitive windows before starting. API usage may incur charges.

For local inference, run a downloaded vision model in Ollama at `http://127.0.0.1:11434/v1` and select **Text only**. Automatic voice can use saved OpenAI or Gemini keys. Web Speech may use a remote service. Websites and approved tools can access the network independently.

API keys are stored in the OS keyring. With launch learning enabled, OpenDive saves timing estimates and counts for known apps and sites in `learning-v1.json`. Turn learning off in Settings or choose **Reset Memory** to delete the estimates.

</details>

<details>
<summary><strong>Build and test from source</strong></summary>
<a id="development"></a>

Install [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/), Node.js 22 or later and stable Rust.

```sh
npm ci
npm run tauri dev
```

```sh
npm run typecheck
npm run build
node --test tests/shorts.test.mjs
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For browser tests, start `npm run dev` at the repository root and run `python tests/ui_smoke.py` in another terminal with Python Playwright and Chromium installed.

[Task loop](src-tauri/src/agent.rs) · [Window matching](src-tauri/src/launch.rs) · [Clock geometry](src-tauri/src/clock.rs) · [Action policy](src-tauri/src/safety.rs) · [Model providers](src-tauri/src/providers.rs)

</details>

[MIT license](LICENSE) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues) · [Contributing](CONTRIBUTING.md)
