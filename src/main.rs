#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge_renderer;
mod desktop;
mod input;
mod island_renderer;
mod loading;
mod picture;
mod renderer;
mod settings_window;
mod speaker;
mod thumbnail;
mod tray;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--diagnose") {
        return match desktop::diagnose() {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    let preview = args.iter().any(|a| a == "--preview");
    let seconds = args
        .windows(2)
        .find(|a| a[0] == "--seconds")
        .and_then(|a| a[1].parse().ok());
    let show_settings = args.iter().any(|a| a == "--settings");
    match desktop::run(preview, seconds, show_settings) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("PuwDesk: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
