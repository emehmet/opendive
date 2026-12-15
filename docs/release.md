## OpenDive 0.5.0

If you ask OpenDive to open Paint twice, you should end up back at your drawing. The same window check now runs for voice commands and model actions. Once OpenDive has requested an app, it won’t launch it again during that task.

### Changes you can try

- **Type a command.** Hold Shift and click the four dots. Choose **Text only** in Settings to turn off speech recognition and spoken replies.
- **Check a slow task.** Settings now shows timing for the last 20 steps. After three successful launches of a known app, OpenDive adjusts how long it waits for the window. Two consecutive misses reset the estimate.
- **Stop mid-sentence.** A late transcription from a cancelled recording no longer starts a new task. Long text entry also leaves the clipboard alone.

### Experimental tools

**Windows Paint** · Select the pencil on a blank canvas and ask for a numbered clock. Check the drawing area before approving. OpenDive calculates the strokes locally without saving a temporary file.

**Chrome and Edge** · The [optional Shorts extension](https://github.com/hasanyahsitr/opendive/tree/main/extension) shares one visible clip’s link, title, playback time and on-screen captions. It stops after two minutes or when you switch tabs. It doesn’t capture audio or search your account.

### Installation

Download the **x64 setup.exe** or **MSI** on Windows, or the **universal.dmg** on macOS. The installers are unsigned. Verify the SHA-256 checksum before opening the file.

New installations start in Guide Mode. To let OpenDive use the mouse and keyboard, select Autonomous Mode in the tray. Stop with **Ctrl + Shift + X** on Windows or **⌘ + Shift + X** on Mac.

[Turkish guide](https://github.com/hasanyahsitr/opendive/blob/main/README.tr.md) · [Test scope](https://github.com/hasanyahsitr/opendive/blob/main/docs/test-raporu.tr.md) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues)
