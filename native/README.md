# OpenDive Native · Swift for macOS 14+ and experimental Windows client

Optional Swift client and Python runtime adapted from [Freefall](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286), copyright 2026 Freefall contributors, under the [MIT license](LICENSE). The main OpenDive desktop app remains the Tauri build. Choose one client at a time to avoid competing for shortcuts or the pointer.

Use Swift 6, Command Line Tools and Python 3.12. From this directory run `./scripts/install.sh --open` to build and launch `app/build/OpenDiveNative.app`. Keep the checkout and virtual environment in place. Grant screen and accessibility permissions only to the client you intend to use. Start in dry-run or Guide mode.

The native edition has its own app identity, keychain service, support folder and memory. It does not import Tauri or Freefall credentials. The original app updater is disconnected. Build updates from this repository. The original protocol and Swift module names are preserved for compatibility. The native edition uses port 18765 and its own Python backend. The Tauri MCP server is a separate integration.

Run `app/scripts/test.sh` on macOS. For Python tests run `.venv/bin/python -m pip install -e '.[dev]'` and `.venv/bin/python -m pytest tests`.

## Experimental Windows client

This tree includes the shared Python runtime and the [Windows Rust client](clients/windows), adapted from the same MIT revision. It supports private per-app capture, background UI Automation and dry runs. It is a separate command-line client. For a GUI and the ChatGPT subscription option on Windows, use the main OpenDive Tauri app.

From this directory use Python 3.12 and Rust. Run the first three commands in PowerShell, then the last line in a second terminal after starting Notepad. The demo uses a scripted model and dry run. No provider key is needed. For real tasks, configure a supported provider in place of the demo and explicitly choose the desired mode. Do not run two controllers at once.

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e .
.\.venv\Scripts\python.exe -m freefall.cli serve --host 127.0.0.1 --port 18765 --provider fake:demo
cargo run --locked --manifest-path clients/Cargo.toml --bin opendive-windows -- --private notepad --mode dry-run --text "Show available controls"
```

Only connect to a trusted local runtime. Stop with Escape twice or close the terminal. This client defaults to dry run, denies headless confirmation requests and refuses drive mode. Without `--private`, it captures the whole display. Windows tests in this repository use a disposable fixture and a local scripted model.
