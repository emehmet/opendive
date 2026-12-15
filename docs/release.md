## 🌊 Pick up where you left off

Already have Paint or YouTube open? OpenDive checks for a matching window before asking the OS to open it. Voice shortcuts and model actions now share the same launch history.

| Feature | How to try it |
| --- | --- |
| 🪟 Window reuse | Ask to open Paint again while its window is visible. |
| ⏱ Local timing | After three successful observations, OpenDive adjusts its wait limit. Two consecutive misses reset the estimate. |
| 🕙 Clock drawing · experimental | Select the pencil on an empty Windows Paint canvas. Ask for a numbered clock and approve the drawing plan. |
| ⌨️ Text input | Shift-click the dots. Choose **Text only** in Settings to disable voice services. |

🎬 **[Share a Short](https://github.com/hasanyahsitr/opendive/tree/main/extension)** · The optional Chrome / Edge extension shares the current clip link, title, playback time and visible captions for up to two minutes.

### Control and privacy

- New installations start in Guide mode. Review the proposed actions and reasons before approving.
- Emergency stop cancels pending voice input. Long text entry leaves the clipboard alone.
- Settings show the step limit, launch estimates and timings for the last 20 steps. Reset memory clears the timing samples.

<details>
<summary><strong>Test scope and limitations</strong></summary>

Automated checks cover launch reservations, timing persistence, clock geometry, response parsing, cancellation and settings. The browser UI tests use simulated desktop events. These checks do not measure real Paint latency or validate YouTube account navigation.

Window matching uses visible titles. Background tabs, full-video audio analysis, mixed-DPI desktops, macOS window management and signed installers still need work. Community installers may be unsigned. Check the bundled SHA-256 file before installing.

</details>

[🇹🇷 Türkçe kullanım kılavuzu](https://github.com/hasanyahsitr/opendive/blob/main/README.tr.md) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues)
