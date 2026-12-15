# OpenDive Native for macOS 14+

Optional Swift client and Python runtime adapted from [Freefall](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286), copyright 2026 Freefall contributors, under the [MIT license](LICENSE). The main OpenDive desktop app remains the Tauri build. Choose one client at a time to avoid competing for shortcuts or the pointer.

Use Swift 6, Command Line Tools and Python 3.12. From this directory run `./scripts/install.sh --open` to build and launch `app/build/OpenDiveNative.app`. Keep the checkout and virtual environment in place. Grant screen and accessibility permissions only to the client you intend to use. Start in dry-run or Guide mode.

The native edition has its own app identity, keychain service, support folder and memory. It does not import Tauri or Freefall credentials. The original app updater is disconnected. Build updates from this repository. The original protocol and Swift module names are preserved for compatibility. The native edition uses port 18765 and its own Python backend. The Tauri MCP server is a separate integration.

Run `app/scripts/test.sh` on macOS. For Python tests run `.venv/bin/python -m pip install -e '.[dev]'` and `.venv/bin/python -m pytest tests`.
