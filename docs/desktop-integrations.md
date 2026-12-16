# Set up OpenDive 0.6.2

[Windows EXE](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.2/OpenDive_0.6.2_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.2/OpenDive_0.6.2_x64_en-US.msi) · [macOS Universal](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.2/OpenDive_0.6.2_universal.dmg) · [SHA-256](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.2/SHA256SUMS.txt) · [Türkçe](desktop-integrations.tr.md)

Quit OpenDive before upgrading. Choose either installer on Windows or open the DMG on macOS. These builds are unsigned and have no Apple notarization. Check your download against the SHA-256 manifest. Keep private information off screen and start in Guide Mode.

## Try Paint on Windows

1. Choose Autonomous Mode. Leave custom instructions empty to try the local drawing path.
2. Select a dark pencil or brush on a blank white Paint canvas. OpenDive reuses the open window.
3. Say “Open Paint and draw a numbered clock.” The default time is 10:10. To specify a time, type “Draw a clock showing 14:45 in Paint.”

Drawing stops if focus changes. If OpenDive cannot verify the strokes, it will not redraw. Use **Ctrl + Shift + X** to stop immediately.

Searches in recognized search fields can proceed automatically. System commands, sensitive file access, payments and uncertain targets may require approval. Check the impact and target window on the card. Decline unexpected system commands.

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

In Autonomous Mode with custom instructions blank, exact clicks and simple scrolls work locally at both speeds. Choose **Fastest (Instant)** to enable the optional second model. Watch the diagnostic entry for the first step.

| Route | Example | Result |
|---|---|---|
| `local` | “Click Next” with one enabled matching button | The model call is skipped. Guide Mode marks the target. Autonomous Mode can also scroll locally. |
| `decider` | “Click Next” when the button says “Next page” | An optional second model from the same provider selects a control. An autonomous click requires approval and a fresh target check. |
| `learned` | A previously approved suggestion uniquely matches a button in this session and window | Re-locate it, ask for fresh approval and check again before clicking. |
| `planner` | “Explain this page” | The main model handles the request. Invalid choices and timeouts also return here. |

Leave the quick model field empty to use local matching alone before the main planner. A configured second model may receive the screen and add up to 1.6 seconds before fallback.

## What OpenDive learns

- **On device** it keeps timings and counts for known launches and five interaction types. After three visible responses the wait limit adapts for that interaction type. Two consecutive misses reset the estimate.
- **In memory** it can remember up to 64 approved ambiguous quick-model choices that produced a visible response. Session keys are derived from the window title, request and control details. OpenDive looks up the control again and asks for fresh approval on each use.
- **Settings** lets you disable learning or clear both kinds of records with **Reset Memory**. The learning file contains no screenshots, typed text or command history. Your provider’s policies apply to tasks and screen data sent to the planner.

A visible change is a signal. Animations can trigger it. For multi-step tasks the planner also inspects the next screen. The model weights stay unchanged.

## Connect a local MCP client

In **Settings → MCP**, choose **Enable for session**. Use **Copy URL** and **Copy token** to configure Streamable HTTP with Bearer authentication in a trusted local client. Clear the clipboard afterwards. Every session uses a fresh local URL and token. Keep the endpoint on loopback. An MCP connection by itself does not grant access to any consumer model subscription.

- `opendive_status` returns mode, stage and step.
- `opendive_stop` cancels pending approval and stops the task.
- `opendive_run_task` requests local approval to start a task in the current mode. Poll status to track progress.
- `opendive_observe` requests fresh approval for one **full primary display** screenshot. Other windows and notifications may be visible.

An approval expires after 45 seconds. Test rejection before sharing a screenshot. To end a session, stop any active task and choose **Disconnect**.

## Optional clients

The [Swift application and Windows CLI](../native/README.md) are built from source separately. These clients and the companion Python runtime are adapted from [Freefall](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286) under its [MIT license](../native/LICENSE). The native MCP bridge exposes nine tools and has a different permission model. Never run competing desktop controllers at the same time.
