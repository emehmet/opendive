![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><b>Download for Windows &amp; macOS</b></a>
  &nbsp; · &nbsp; <a href="README.tr.md">Türkçe</a>
  &nbsp; · &nbsp; <a href="docs/release.md">Release notes</a>
  &nbsp; · &nbsp; <a href="CONTRIBUTING.md">Contribute</a>
</p>

> **Testing 0.6.0-1** · [Windows & macOS test builds](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155) · [Setup](docs/desktop-integrations.md) · [Optional native clients](native/README.md)
>
> Try ChatGPT through the official Codex CLI, connect a local MCP client or let OpenDive handle simple clicks and scrolling without a model call. These builds share the stable app identity. Use an isolated machine for testing. The download above is the stable release.

**OpenDive is an open-source desktop assistant for Windows and macOS.** Speak or type a request to switch between windows, find a file, fill out a form or get help with a setting in the app you’re using.

**Guide Mode** highlights the next step on your screen. **Autonomous Mode** uses the mouse and keyboard. You can change the instructions or stop the task while it runs.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-en.png">
  <img alt="Guide Mode points to the Spoken Replies checkbox in OpenDive Settings." src="docs/guide-en.gif" width="100%">
</picture>

<sub>“How do I mute the voice?” &nbsp;·&nbsp; Guide Mode in OpenDive Settings, shown with a scripted response.</sub>

## What we built into OpenDive

OpenAI’s Skydive inspired the project. OpenDive is an independent desktop app built with Rust, Tauri and React, released under the [MIT license](LICENSE).

- **Model choice** · Bring an API key for OpenAI, Claude or Gemini, or run a local vision model with Ollama.
- **Window reuse** · OpenDive looks for an existing window before starting an app and suppresses repeat launches within a task. With learning enabled, it adjusts the wait for each recognized app after three successful launches on your machine.
- **Step timings** · Settings breaks down the last 20 steps by screen capture, accessibility lookup, model response and execution. You can see which part of a slow task took the most time.

## Performance

### Where does a faster pointer help?

Changing the pointer speed from **Normal** to **Ultra** cut the median time for a single click by **59%**. Filling three fields and submitting the form took **64% less time**.

![Median time on Normal and Ultra, respectively. Button click 150 and 61 ms. Form submission 629 and 225 ms.](docs/benchmarks/speed-en.svg)

We ran each task 20 times per setting on a virtual Linux desktop. Timing starts with the input sequence and ends when the test app confirms the result. Speech recognition, model decisions and network latency are outside this measurement.

### Everyday tasks on Windows

| Task | Median time |
| --- | ---: |
| Read a cached 2 KiB text file | 0.58 ms |
| Restore a minimized window and verify focus | 12.8 ms |
| List 20 files in a folder | 377 ms |
| Rank running processes by memory use | 380 ms |
| List installed programs | 873 ms |
| Read CPU, memory, drive and OS information | 1.71 s |

We measured each action 20 times on a GitHub-hosted Windows machine. The five system queries took **72.6 seconds across 105 calls** including warm-ups. The window test verified that the same window returned to the foreground every time. These are tool execution times, excluding voice and model latency.

[Method and raw data](docs/benchmarks/README.md) · [Release notes](docs/release.md) · [Windows timing tests](src-tauri/src/desktop_timing.rs)

## Getting started

1. [Install OpenDive](https://github.com/hasanyahsitr/opendive/releases/latest). Choose the **x64 setup.exe** for Windows or the **universal.dmg** for Mac. Builds are unsigned. Check the download against `SHA256SUMS.txt`.
2. Right-click the **four dots** and open **Settings**. Save your own Gemini, OpenAI or Anthropic API key. For local use, select Ollama with a vision model.
3. Click the dots to speak. To type, hold <kbd>Shift</kbd> and click. New installations start in Guide Mode.

**To stop a task**, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Mac.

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
