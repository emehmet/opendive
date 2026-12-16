#!/bin/sh
# Exercise real mouse input on a private X server, never the user's desktop.
set -eu
cd "$(dirname "$0")/../src-tauri"
cargo test --locked --lib --no-run
env -u DISPLAY -u WAYLAND_DISPLAY -u WAYLAND_SOCKET xvfb-run -a -s '-screen 0 1000x1000x24 -nolisten tcp' sh -c '
  export OD_TEST_DISPLAY="$DISPLAY"
  exec timeout 40s cargo test --locked --lib clock_canvas -- --ignored --nocapture
'
