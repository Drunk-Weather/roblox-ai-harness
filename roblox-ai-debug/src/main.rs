#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod api_help;
mod bridge;
mod model_dl;
mod state;
mod telemetry;
mod ui;

use eframe::egui;
use state::DebugState;
use std::env;
use std::sync::Arc;
use ui::DebugChatApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let root_dir = telemetry::data_root_dir();
    let _ = telemetry::sessions_dir();
    let _ = telemetry::logs_dir();

    if args.iter().any(|a| a == "--check") {
        let hw = telemetry::collect_hardware_info();
        println!("roblox-ai-debug v0.1.0");
        println!("Data folder: {}", root_dir.display());
        println!("CPU: {} ({}C/{}T)", hw.cpu_brand, hw.physical_cores, hw.logical_cores);
        println!("RAM: {} MB total / {} MB available", hw.total_ram_mb, hw.available_ram_mb);
        println!("GPU: {}", hw.gpu_info);
        return Ok(());
    }

    telemetry::append_app_log("Starting roblox-ai-debug v0.1.0");
    let state = DebugState::new();
    model_dl::ensure_model_async(Arc::clone(&state));
    bridge::start_bridge_server(Arc::clone(&state));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Roblox AI Debug — Telemetry Chat")
            .with_inner_size([860.0, 680.0])
            .with_min_inner_size([680.0, 500.0]),
        ..Default::default()
    };

    let state_ui = Arc::clone(&state);
    let res = eframe::run_native(
        "Roblox AI Debug",
        options,
        Box::new(move |cc| Ok(Box::new(DebugChatApp::new(cc, state_ui)))),
    );
    model_dl::stop_server(&state);
    res
}
