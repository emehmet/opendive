![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64-setup.exe"><b>↓ Windows x64</b></a>
  &nbsp; · &nbsp; <a href="https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_universal.dmg"><b>↓ macOS Universal</b></a>
  &nbsp; · &nbsp; <a href="docs/desktop-integrations.md">Setup</a>
  &nbsp; · &nbsp; <a href="docs/release.md">v0.6.3</a>
  &nbsp; · &nbsp; <a href="README.tr.md">Türkçe</a>
</p>

**OpenDive is an open-source desktop assistant for Windows and macOS.** Speak or type a request to switch between windows, find a file, fill out a form or get help with a setting in the app you’re using.

**Guide Mode** highlights the next step on your screen. **Autonomous Mode** uses the mouse and keyboard. You can change the instructions or stop the task while it runs.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-en.png">
  <img alt="Guide Mode points to the Spoken Replies checkbox in OpenDive Settings." src="docs/guide-en.gif" width="100%">
</picture>

<sub>“How do I mute the voice?” &nbsp;·&nbsp; Guide Mode in OpenDive Settings, shown with a scripted response.</sub>

## 0.6.3 · Fewer round trips and repeated actions

| When this happens | What OpenDive does |
| --- | --- |
| You use a familiar control in an app | Suggests a previously verified match, locates the button again and asks for approval. |
| A task keeps switching between the same screens | Withholds the repeated step and asks the planner for another approach. Stops if the cycle persists. |
| You say “Click the second photo” | Orders visible photos exposed by the app. A local match skips the vision request. If several photos match without an ordinal, it asks which one you mean. |
| The model service is busy | Shows the stage and elapsed time while waiting. Retries eligible HTTP 502, 503 and 504 responses once. |

[Report a bug](https://github.com/hasanyahsitr/opendive/issues/new?template=bug_report.md) · [How learning works](docs/desktop-integrations.md#what-opendive-learns)

### 0.6.2 · What changed on screen?

After a click, typing, scroll, drag or key press, OpenDive checks for a visible response. In multi-step tasks the planner gets that feedback alongside the next screenshot. A repeat guard helps prevent duplicate input when nothing appears to happen.

| Before | After |
|:---:|:---:|
| <img width="246" src="docs/clock-before.png" alt="Missing face and digits reduced to lines"> | <img width="246" src="docs/clock-after.png" alt="Clock with twelve numbers and both hands"> |

<sub>Test canvas that records only the start and end of each drag. To try it in Windows Paint, select a dark pencil or brush on a white canvas and say “Draw a numbered clock in Paint.”</sub>

[Release notes](docs/release.md) · [Decision routing and learning](docs/desktop-integrations.md)

## Getting started

| What would you like to do? | Where to start |
| --- | --- |
| **Use my ChatGPT account** | [Sign in with the official Codex CLI](docs/desktop-integrations.md) and choose Settings → ChatGPT. Your plan’s Codex eligibility and limits apply. |
| **Click a button faster** | In Autonomous Mode with no custom instructions, try “Click Next.” When one enabled button matches exactly, OpenDive can select it without waiting for a model. |
| **Connect a local MCP client** | Choose Settings → MCP → **Enable for session**. You approve each new task and each screenshot separately. |

[Try your first command](docs/desktop-integrations.md) · [Optional Swift and Windows clients](native/README.md) · [Release notes](docs/release.md)

## What we built into OpenDive

OpenAI’s Skydive inspired the project. OpenDive is an independent desktop app built with Rust, Tauri and React, released under the [MIT license](LICENSE).

- **Model choice** · Bring an API key for OpenAI, Claude or Gemini, or run a local vision model with Ollama.
- **Window reuse** · OpenDive looks for an existing window before starting an app and suppresses repeat launches within a task. With learning enabled, it adjusts the wait for each recognized app after three successful launches on your machine.
- **Step timings** · Settings breaks down the last 20 steps by screen capture, accessibility lookup, model response and execution. You can see which part of a slow task took the most time.

## Performance

These benchmarks were recorded on 0.5.0. The [0.6.0 preview report](docs/freefall-inceleme.tr.md) covers a separate run.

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
2. Right-click the **four dots** and open **Settings**. [Sign in with ChatGPT](docs/desktop-integrations.md) or save your own Gemini, OpenAI or Anthropic API key. For local use, select Ollama with a vision model.
3. ChatGPT starts in text mode. With a voice service configured, click the dots to speak. To type, hold <kbd>Shift</kbd> and click. New installations start in Guide Mode.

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

API keys are stored in the OS keyring. With local learning enabled, timings and counts go in `learning-v1.json` and hashes of reapproved control matches in `controls-v1.json`. Disable learning in Settings or choose **Reset Memory** to delete the records.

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
