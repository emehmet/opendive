#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--mcp-stdio") {
        std::process::exit(opendive_lib::mcp_stdio());
    }
    opendive_lib::run();
}
