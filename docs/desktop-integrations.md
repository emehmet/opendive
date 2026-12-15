# Try OpenDive 0.6.0-1

[Windows x64](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155/artifacts/16936680352) · [macOS Universal](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155/artifacts/16935381185) · [Build and test logs](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155) · [Türkçe](desktop-integrations.tr.md)

These are unsigned Tauri test builds. They share the stable app identity, so use a disposable machine or VM. GitHub may require sign-in to download artifacts. On Windows, extract the archive and choose one installer, EXE or MSI. Keep private information off screen. Start in Guide Mode.

## Use your ChatGPT plan

Install the [official Codex CLI](https://developers.openai.com/codex/cli/) under the same desktop user as OpenDive. On Windows, use a native Windows installation. We tested CLI discovery and signed-out handling with version 0.177.4. Live responses from a paid plan still need testing.

```sh
npm install -g @openai/codex@0.177.4
codex login
codex login status
```

Select **Sign in with ChatGPT**. Check that the last command prints `Logged in using ChatGPT`. Restart OpenDive, right-click the orb and choose **Settings → ChatGPT → Check sign-in**. Leave the model at `auto` and save. Shift-click the orb to type a request. To stop a task, use Ctrl+Shift+X on Windows or Cmd+Shift+X on macOS.

Codex receives the task, recent context, UI information and a screenshot. Each planning step starts a temporary CLI process. OpenDive checks the sign-in type and accepts plan responses. Account eligibility and usage limits apply. Voice services are configured separately. For a custom install, set `OPENDIVE_CODEX_BIN` to a trusted absolute executable path. Windows requires the actual `codex.exe`.

## Check decision routing

Choose **Fastest (Instant)** and leave custom instructions blank. Watch the diagnostic entry for the first step.

| Route | Example | Result |
|---|---|---|
| `local` | “Click Next” with one enabled matching button | The model call is skipped. Guide Mode marks the target. Autonomous Mode can also scroll locally. |
| `decider` | “Click Next” when the button says “Next page” | An optional second model from the same provider selects a control. An autonomous click requires approval and a fresh target check. |
| `planner` | “Explain this page” | The main model handles the request. Invalid choices and timeouts also return here. |

Leave the quick model field empty to use local matching alone before the main planner. A configured second model may receive the screen and add up to 1.6 seconds before fallback.

## Connect a local MCP client

In **Settings → MCP**, choose **Enable for session**. Use **Copy URL** and **Copy token** to configure Streamable HTTP with Bearer authentication in a trusted local client. Clear the clipboard afterwards. Every session uses a fresh local URL and token. Keep the endpoint on loopback. An MCP connection by itself does not grant access to any consumer model subscription.

- `opendive_status` returns mode, stage and step.
- `opendive_stop` cancels pending approval and stops the task.
- `opendive_run_task` requests local approval to start a task in the current mode. Poll status to track progress.
- `opendive_observe` requests fresh approval for one **full primary display** screenshot. Other windows and notifications may be visible.

An approval expires after 45 seconds. Test rejection before sharing a screenshot. To end a session, stop any active task and choose **Disconnect**.

## Optional clients

The [Swift application and Windows CLI](../native/README.md) are built from source separately. These clients and the companion Python runtime are adapted from [Freefall](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286) under its [MIT license](../native/LICENSE). The native MCP bridge exposes nine tools and has a different permission model. Never run competing desktop controllers at the same time.
