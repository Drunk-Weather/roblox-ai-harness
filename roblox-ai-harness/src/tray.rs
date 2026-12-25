use crate::state::{install_studio_plugin, AppState, LogLevel};
use eframe::egui;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub fn create_tray(state: Arc<AppState>, ctx: egui::Context) -> Option<TrayIcon> {
    let menu = Menu::new();
    let item_show = MenuItem::new("Show Dashboard", true, None);
    let item_install = MenuItem::new("Install / Update Studio Plugin", true, None);
    let item_quit = MenuItem::new("Quit", true, None);

    let _ = menu.append(&item_show);
    let _ = menu.append(&item_install);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_quit);

    let id_show = item_show.id().clone();
    let id_install = item_install.id().clone();
    let id_quit = item_quit.id().clone();

    let icon = build_amber_icon();
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Roblox AI Harness (Warm Amber)")
        .with_icon(icon)
        .build()
        .ok()?;

    let menu_rx = MenuEvent::receiver().clone();
    let tray_rx = TrayIconEvent::receiver().clone();
    let state_m = Arc::clone(&state);
    let ctx_m = ctx.clone();

    thread::spawn(move || loop {
        if let Ok(ev) = menu_rx.try_recv() {
            if ev.id == id_show {
                ctx_m.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx_m.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx_m.request_repaint();
            } else if ev.id == id_install {
                if let Err(e) = install_studio_plugin(&state_m) {
                    state_m.push_log(LogLevel::Error, e);
                }
                ctx_m.request_repaint();
            } else if ev.id == id_quit {
                state_m.really_quit.store(true, Ordering::Relaxed);
                ctx_m.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx_m.request_repaint();
                break;
            }
        }
        if let Ok(ev) = tray_rx.try_recv() {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left, ..
            } = ev
            {
                ctx_m.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx_m.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx_m.request_repaint();
            }
        }
        thread::sleep(std::time::Duration::from_millis(80));
    });

    Some(tray)
}

fn build_amber_icon() -> Icon {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let in_border = x >= 2 && x < size - 2 && y >= 2 && y < size - 2;
            let in_amber = x >= 9 && x < size - 9 && y >= 9 && y < size - 9;
            if in_amber {
                // Warm amber #F59E0B
                rgba[idx] = 245;
                rgba[idx + 1] = 158;
                rgba[idx + 2] = 11;
                rgba[idx + 3] = 255;
            } else if in_border {
                // Warm obsidian #1C1917
                rgba[idx] = 28;
                rgba[idx + 1] = 25;
                rgba[idx + 2] = 23;
                rgba[idx + 3] = 255;
            } else {
                // Subtle amber outer rim
                rgba[idx] = 68;
                rgba[idx + 1] = 64;
                rgba[idx + 2] = 60;
                rgba[idx + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("valid 32x32 RGBA icon")
}
