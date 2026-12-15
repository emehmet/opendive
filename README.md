![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><b>Download for Windows &amp; macOS</b></a>
  &nbsp; · &nbsp; <a href="README.tr.md">Türkçe</a>
  &nbsp; · &nbsp; <a href="docs/release.md">Release notes</a>
  &nbsp; · &nbsp; <a href="CONTRIBUTING.md">Contribute</a>
</p>

**OpenDive is an open-source desktop assistant for Windows and macOS.** Speak or type a request while you work. In **Guide Mode**, OpenDive points to the next step on your screen. In **Autonomous Mode**, it can bring an open window forward, click controls and type for you.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-en.png">
  <img alt="Guide Mode points to the Spoken Replies checkbox in OpenDive Settings." src="docs/guide-en.gif" width="100%">
</picture>

<sub>“How do I mute the voice?” &nbsp;·&nbsp; Guide Mode in OpenDive Settings, shown with a scripted response.</sub>

## What if Paint is already open?

Say “Open Paint” after switching away from a drawing. OpenDive checks the titles of open windows first. When it finds Paint, it brings that window forward. If Paint is still loading, a second request in the same task won’t launch another copy.

With launch learning enabled, OpenDive measures how long each supported app takes to appear on your computer. After three successful launches, it uses those timings to decide how long to wait. You can inspect or clear the estimates in Settings.

<details>
<summary>How we tested repeated requests</summary>

We simulated seven requests for YouTube and three for Paint. When matching windows were already visible, OpenDive made no launch calls. When the windows appeared after a delay, it made one call per target. This test checks the launch logic. It doesn’t measure how fast Paint opens on a particular PC.

[Window matching and tests](src-tauri/src/launch.rs) · [Full test report in Turkish](docs/test-raporu.tr.md)

</details>

## Getting started

1. [Install OpenDive](https://github.com/hasanyahsitr/opendive/releases/latest). Choose the **x64 setup.exe** for Windows or the **universal.dmg** for Mac. Builds are unsigned. Check the download against `SHA256SUMS.txt`.
2. Right-click the **four dots** and open **Settings**. Save your own Gemini, OpenAI or Anthropic API key. For local use, select Ollama with a vision model.
3. Click the dots to speak. To type, hold <kbd>Shift</kbd> and click. New installations start in Guide Mode.

**To stop a task**, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Mac.

## Two things to try

**Draw a clock in Paint** · On Windows, open a blank canvas, select the pencil and switch to Autonomous Mode. Ask “Draw a clock with numbers showing 10:10.” Check the drawing area before approving. OpenDive calculates the strokes locally, without writing a temporary image.

**Ask about a YouTube Short** · In Chrome or Edge, open a Short with captions in another language and [share it with OpenDive](extension/README.md). Ask “Translate the current caption into English.” The extension shares the link, title, playback time and visible captions for up to two minutes. It stops when you switch tabs and never records audio.

Both features are experimental. [See what changed in 0.5.0](docs/release.md).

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
