#!/bin/sh
# xvfb-run allocates a fresh X server for each test. Never point it at the user's session.
set -eu
cd "$(dirname "$0")/../src-tauri"
cargo test --locked --test form_timing --no-run
env -u DISPLAY -u WAYLAND_DISPLAY -u WAYLAND_SOCKET xvfb-run -a -s '-screen 0 1000x1000x24 -nolisten tcp' sh -c '
  export OD_TEST_DISPLAY="$DISPLAY"
  exec timeout 95s cargo test --locked --test form_timing -- --ignored --nocapture
'
