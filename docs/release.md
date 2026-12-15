## OpenDive 0.5.0

[Windows x64 installer](https://github.com/hasanyahsitr/opendive/releases/download/v0.5.0/OpenDive_0.5.0_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.5.0/OpenDive_0.5.0_x64_en-US.msi) · [macOS Universal](https://github.com/hasanyahsitr/opendive/releases/download/v0.5.0/OpenDive_0.5.0_universal.dmg) · [SHA-256 checksums](https://github.com/hasanyahsitr/opendive/releases/download/v0.5.0/SHA256SUMS.txt)

OpenDive now checks for an open window before launching an app. Voice shortcuts and model actions share the same check. If a window is still loading, a repeated request in the same task won’t open another copy.

### Changes to everyday use

- **Work without a microphone.** Shift-click the four dots to type a command. Choose **Text only** in Settings to turn off speech recognition and spoken replies.
- **See where the time went.** Settings shows screen capture, accessibility lookup, model response and execution times for the last 20 recorded steps.
- **Adjust to your computer.** With launch learning on, OpenDive uses three successful launches to set a wait time for each recognized app. Two consecutive misses reset that estimate. Clear the saved timings with **Reset Memory**.
- **Stop mid-sentence.** A late transcription from a cancelled recording no longer starts a task. Typing long text also leaves your clipboard alone.

[See desktop timings, test conditions and raw measurements](https://github.com/hasanyahsitr/opendive/tree/main/docs/benchmarks).

### Experimental tools

**Windows Paint** · Select the pencil on a blank canvas and ask for a numbered clock. Check the drawing area before approving. OpenDive calculates the strokes locally without saving a temporary file.

**Chrome and Edge** · The [optional Shorts extension](https://github.com/hasanyahsitr/opendive/tree/main/extension) shares one visible clip’s link, title, playback time and on-screen captions. It stops after two minutes or when you switch tabs. It doesn’t capture audio or search your account.

### First launch

The installers are unsigned. Check the SHA-256 digest against the linked file before opening your download. New installations start in Guide Mode. To let OpenDive use the mouse and keyboard, select Autonomous Mode in the tray. Stop with **Ctrl + Shift + X** on Windows or **⌘ + Shift + X** on Mac.

[Turkish guide](https://github.com/hasanyahsitr/opendive/blob/main/README.tr.md) · [Test scope](https://github.com/hasanyahsitr/opendive/blob/main/docs/test-raporu.tr.md) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues)
