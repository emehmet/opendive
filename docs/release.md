## OpenDive 0.6.0 · ChatGPT, local MCP and faster clicks

[**Download for Windows**](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.0/OpenDive_0.6.0_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.0/OpenDive_0.6.0_x64_en-US.msi) · [**Download for macOS**](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.0/OpenDive_0.6.0_universal.dmg) · [SHA-256](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.0/SHA256SUMS.txt)

OpenDive can now plan desktop tasks through the official Codex CLI. You can also connect a local MCP client or let OpenDive handle a short command on your device.

| Feature | Try it |
| --- | --- |
| **ChatGPT** | Run `codex login`, choose **Sign in with ChatGPT**, then open **Settings → ChatGPT → Check sign-in**. Start with a typed task. Your plan’s Codex limits apply. Voice services are separate. |
| **Local decisions** | In **Fastest (Instant)** mode with no custom instructions, try “Click Next” or “Aşağı kaydır”. Exact matches can skip the model call. A second model can suggest a control for approval. After 1.6 seconds without a usable answer, the main planner takes over. |
| **MCP** | Enable a session in Settings. The local client can read task status and stop work. Starting a task or sharing a full screenshot requires fresh approval each time. |

### Before you start

Quit the previous version, choose one installer and check its checksum. Builds are unsigned. New installations start in Guide Mode. Shift-click the dots to type. Stop a task with **Ctrl + Shift + X** on Windows or **⌘ + Shift + X** on Mac.

Your selected model can receive screenshots and task context. Close private windows first. The Codex integration was tested with the official signed-out CLI and a simulated plan response. Live paid-account requests remain unverified. MCP does not transfer other chat subscriptions.

The [optional native clients](https://github.com/hasanyahsitr/opendive/tree/v0.6.0/native) are separate source builds adapted from [Freefall](https://github.com/walidboulanouar/freefall) under the [MIT license](https://github.com/hasanyahsitr/opendive/blob/v0.6.0/native/LICENSE). The installers above contain the Tauri application.

### Türkçe · İlk kullanım

[Windows kurucusunu indirin](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.0/OpenDive_0.6.0_x64-setup.exe). ChatGPT için resmî Codex CLI ile giriş yapıp **Ayarlar → ChatGPT → Oturumu kontrol et** seçeneğini kullanın. Shift tuşuna basarak dört noktaya tıklayın ve ilk görevi yazın. **En Hızlı** modunda tek bir düğmeyle eşleşen komutlar yerel olarak işlenebilir. MCP varsayılan olarak kapalıdır.

[Setup guide](https://github.com/hasanyahsitr/opendive/blob/v0.6.0/docs/desktop-integrations.md) · [Türkçe kurulum](https://github.com/hasanyahsitr/opendive/blob/v0.6.0/docs/desktop-integrations.tr.md) · [All changes](https://github.com/hasanyahsitr/opendive/compare/v0.5.0...v0.6.0) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues)
