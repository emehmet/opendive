# Set up OpenDive 0.6.3

[Windows EXE](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64_en-US.msi) · [macOS Universal](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_universal.dmg) · [SHA-256](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/SHA256SUMS.txt) · [Türkçe](desktop-integrations.tr.md)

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
| `photo` | “Click the second photo” | Orders accessible photos and rechecks the selected target. |
| `clarify` / `page-error` | Multiple candidates or a recognizable 503 page title | Responds without clicking. |
| `learned` | The same app, window title and request yield a unique match for a previous choice | Relocates the control and asks for approval. |
| `planner` | “Explain this page” | The main model handles the request. Invalid choices and timeouts also return here. |

Leave the quick model field empty to use local matching alone before the main planner. A configured second model may receive the screen and add up to 1.6 seconds before fallback.

## What OpenDive learns

- **Response times** adapt separately for clicks, typing, scrolling, keys and drags when the app is identified. Three visible reactions activate the estimate. Two consecutive misses reset it.
- **Control suggestions** work with learning enabled in Autonomous Mode and blank custom instructions. A single eligible model-selected button followed by a visible change can create a temporary suggestion. OpenDive looks for a unique control in the same app, window title and request. Approve a repeat suggestion and a second visible response can promote it to a saved match for an identified app. Each suggestion needs fresh approval.
- **Local storage** holds up to 128 control matches using salted hashes. Learning files exclude screenshots, coordinates and plain command text. Turn learning off in Settings or choose **Reset Memory** to delete the records.

Animations can trigger a visual change. The model weights stay unchanged. If accessibility information is insufficient the vision model may receive the task and screen under your provider’s data policy.

## Reporting a delay or a 503

Note the stage, elapsed time and error code in the orb. A page, vision service and transcription service can fail independently. [Report a bug](https://github.com/hasanyahsitr/opendive/issues/new?template=bug_report.md) without keys, private data or sensitive screenshots.

## Direct tools for an MCP client that thinks for itself (macOS)

These tools call no model. The client names controls or gives points, and OpenDive presses, draws and types. Set `"direct_tools": true` in `~/Library/Application Support/io.opendive.desktop/settings.json`, restart OpenDive, then add the server:

```sh
claude mcp add --scope user opendive-hands -- /Applications/OpenDive.app/Contents/MacOS/opendive --mcp-stdio
```

- `look` returns the title, control names and displayed text of one application's front window.
- `do` runs up to 60 steps in one call: `press` by name, `click`, `drag`, `type_ring`, `type`, `key`, `scroll` and waits.

Limits: the setting is off by default. There is no network port, only a socket in your private OpenDive folder. You approve each application once per OpenDive session, and risky steps every time. Terminals, code editors, password managers, System Settings, Claude and OpenDive itself are refused. There are no shell, file or clipboard tools. Pressing **Esc twice** quickly, or **Cmd+Shift+X**, ends the running call and withdraws every approval. Double Esc works during a call and for 30 seconds after the last one; at other times Esc keeps its normal meaning.

## Connect a local MCP client

In **Settings → MCP**, choose **Enable for session**. Use **Copy URL** and **Copy token** to configure Streamable HTTP with Bearer authentication in a trusted local client. Clear the clipboard afterwards. Every session uses a fresh local URL and token. Keep the endpoint on loopback. An MCP connection by itself does not grant access to any consumer model subscription.

- `opendive_status` returns mode, stage and step.
- `opendive_stop` cancels pending approval and stops the task.
- `opendive_run_task` requests local approval to start a task in the current mode. Poll status to track progress.
- `opendive_observe` requests fresh approval for one **full primary display** screenshot. Other windows and notifications may be visible.

An approval expires after 45 seconds. Test rejection before sharing a screenshot. To end a session, stop any active task and choose **Disconnect**.

## Optional clients

The [Swift application and Windows CLI](../native/README.md) are built from source separately. These clients and the companion Python runtime are adapted from [Freefall](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286) under its [MIT license](../native/LICENSE). The native MCP bridge exposes nine tools and has a different permission model. Never run competing desktop controllers at the same time.
