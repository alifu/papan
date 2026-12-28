// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `papan mcp` serves AI assistants over stdio and opens no window.
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if let Err(error) = papan_lib::mcp::run_stdio() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    papan_lib::run()
}
