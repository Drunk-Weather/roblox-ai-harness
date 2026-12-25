#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod api_help;
mod bridge;
mod server;
mod state;
mod tray;
mod ui;
mod updater;

use eframe::egui;
use state::{is_plugin_installed, AppState, EMBEDDED_PLUGIN_LUA};
use std::env;
use std::sync::Arc;
use ui::HarnessApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--check") {
        let (installed, path) = is_plugin_installed();
        println!("roblox-ai-harness v0.1.0");
        println!("Embedded plugin bytes: {}", EMBEDDED_PLUGIN_LUA.len());
        println!("Studio plugin path: {} (installed: {installed})", path.display());
        return Ok(());
    }

    let state = AppState::new();
    bridge::start_bridge_server(Arc::clone(&state));
    server::start_builtin_server_async(Arc::clone(&state));
    updater::start_update_checker(Arc::clone(&state));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Roblox AI Harness — Warm Amber Workbench")
            .with_inner_size([980.0, 620.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };

    let state_ui = Arc::clone(&state);
    let res = eframe::run_native(
        "Roblox AI Harness",
        options,
        Box::new(move |cc| Ok(Box::new(HarnessApp::new(cc, state_ui)))),
    );
    server::stop_server(&state);
    res
}
