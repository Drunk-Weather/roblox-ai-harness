use crate::state::{install_studio_plugin, is_plugin_installed, AppState, LogLevel};
use crate::tray::create_tray;
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::TrayIcon;

// Warm Amber Workbench palette
const BG_OBSIDIAN: Color32 = Color32::from_rgb(28, 25, 23);    // #1C1917
const BG_ESPRESSO: Color32 = Color32::from_rgb(41, 37, 36);    // #292524
const BG_TERMINAL: Color32 = Color32::from_rgb(20, 18, 16);    // #141210
const BORDER_WARM: Color32 = Color32::from_rgb(68, 64, 60);    // #44403C
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
const TEXT_CREAM: Color32 = Color32::from_rgb(245, 245, 244);  // #F5F5F4
const TEXT_MUTED: Color32 = Color32::from_rgb(168, 162, 158);  // #A8A29E
const LED_GREEN: Color32 = Color32::from_rgb(16, 185, 129);    // #10B981
const LED_RED: Color32 = Color32::from_rgb(239, 68, 68);       // #EF4444
const TAG_STUDIO: Color32 = Color32::from_rgb(56, 189, 248);   // #38BDF8
const TAG_WORKER: Color32 = Color32::from_rgb(251, 146, 60);   // #FB923C

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogFilter {
    All,
    Worker,
    Tool,
    Model,
    Err,
}

pub struct HarnessApp {
    state: Arc<AppState>,
    _tray: Option<TrayIcon>,
    log_filter: LogFilter,
    install_toast: Option<(String, Instant)>,
}

impl HarnessApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: Arc<AppState>) -> Self {
        apply_warm_amber_theme(&cc.egui_ctx);
        let tray = create_tray(Arc::clone(&state), cc.egui_ctx.clone());
        Self {
            state,
            _tray: tray,
            log_filter: LogFilter::All,
            install_toast: None,
        }
    }
}

impl eframe::App for HarnessApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Minimize to system tray instead of exiting when clicking X
        if ctx.input(|i| i.viewport().close_requested()) && !self.state.really_quit.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.state.push_log(LogLevel::Info, "Minimized to system tray");
        }

        ctx.request_repaint_after(Duration::from_millis(250));

        let connected = self.state.is_studio_connected();
        let bridge_running = self.state.bridge_running.load(Ordering::Relaxed);
        let (plugin_installed, _) = is_plugin_installed();

        let (place_name, tool_count, last_tool, active_worker, available_update, model_name, last_tps, logs_snapshot) = {
            let inner = self.state.inner.lock().unwrap();
            (
                inner.place_name.clone(),
                inner.tool_calls_count,
                inner.last_tool.clone(),
                inner.active_worker_task.clone(),
                inner.available_update.clone(),
                inner.model_name.clone(),
                inner.last_tps,
                inner.logs.iter().cloned().collect::<Vec<_>>(),
            )
        };

        // Top Header Bar
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(BG_ESPRESSO)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Roblox AI Harness")
                            .size(18.0)
                            .strong()
                            .color(TEXT_CREAM),
                    );
                    ui.add_space(12.0);

                    // Studio LED Badge
                    let led_color = if connected { LED_GREEN } else { LED_RED };
                    let led_text = if connected {
                        "Studio Connected"
                    } else {
                        "Waiting for Studio"
                    };
                    egui::Frame::new()
                        .fill(BG_OBSIDIAN)
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                                ui.painter().circle_filled(rect.center(), 4.5, led_color);
                                ui.label(RichText::new(led_text).size(12.0).color(TEXT_CREAM));
                            });
                        });

                    ui.add_space(8.0);
                    // Model Telemetry Pill
                    egui::Frame::new()
                        .fill(BG_OBSIDIAN)
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Model: {model_name} · {last_tps:.1} tok/s"))
                                    .size(12.0)
                                    .color(ACCENT_AMBER),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((tag, url)) = &available_update {
                            let upd = egui::Button::new(
                                RichText::new(format!("Update {tag}")).strong().color(BG_OBSIDIAN),
                            )
                            .fill(LED_GREEN);
                            if ui.add(upd).clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(url));
                            }
                            ui.add_space(6.0);
                        }
                        if ui
                            .button(RichText::new("Hide to Tray").color(TEXT_CREAM))
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        }
                        ui.add_space(6.0);
                        let install_label = if plugin_installed {
                            "Update Studio Plugin"
                        } else {
                            "Install Studio Plugin"
                        };
                        let btn = egui::Button::new(
                            RichText::new(install_label)
                                .strong()
                                .color(BG_OBSIDIAN),
                        )
                        .fill(ACCENT_AMBER);
                        if ui.add(btn).clicked() {
                            match install_studio_plugin(&self.state) {
                                Ok(_) => {
                                    self.install_toast = Some((
                                        "Installed RobloxAIHarness.lua — restart Roblox Studio (and allow HTTP in Manage Plugins if prompted).".to_string(),
                                        Instant::now(),
                                    ));
                                }
                                Err(e) => {
                                    self.state.push_log(LogLevel::Error, e.clone());
                                    self.install_toast = Some((format!("Install failed: {e}"), Instant::now()));
                                }
                            }
                        }
                    });
                });
            });

        // Main Central Dashboard + Live Logs
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_OBSIDIAN)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                if let Some((msg, at)) = &self.install_toast {
                    if at.elapsed() < Duration::from_secs(6) {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(20, 50, 38))
                            .corner_radius(CornerRadius::same(6))
                            .stroke(Stroke::new(1.0_f32, LED_GREEN))
                            .inner_margin(egui::Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(msg).size(12.0).color(TEXT_CREAM));
                            });
                        ui.add_space(10.0);
                    } else {
                        self.install_toast = None;
                    }
                }

                // 4 Instrumentation Cards
                ui.columns(4, |cols| {
                    // Card 1: Connected Place
                    card_frame(&mut cols[0], "CONNECTED PLACE", |ui| {
                        ui.label(
                            RichText::new(&place_name)
                                .size(15.0)
                                .strong()
                                .color(TEXT_CREAM),
                        );
                        ui.label(
                            RichText::new(if plugin_installed {
                                "Plugin installed in Studio"
                            } else {
                                "Plugin not installed yet"
                            })
                            .size(11.0)
                            .color(if plugin_installed { LED_GREEN } else { ACCENT_AMBER }),
                        );
                    });

                    // Card 2: Tool Calls
                    card_frame(&mut cols[1], "TOOL CALLS", |ui| {
                        ui.label(
                            RichText::new(format!("{tool_count}"))
                                .size(20.0)
                                .strong()
                                .color(ACCENT_AMBER),
                        );
                        if let Some(task) = &active_worker {
                            ui.label(
                                RichText::new(format!("Worker: {task}"))
                                    .size(11.0)
                                    .color(TAG_WORKER),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("Last: {last_tool}"))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });

                    // Card 3: Bridge Server
                    card_frame(&mut cols[2], "BRIDGE PORT", |ui| {
                        ui.label(
                            RichText::new(format!("localhost:{}", self.state.bridge_port))
                                .font(FontId::monospace(13.0))
                                .color(TEXT_CREAM),
                        );
                        let toggle_text = if bridge_running {
                            "Running · Click to Pause"
                        } else {
                            "Paused · Click to Start"
                        };
                        let toggle_color = if bridge_running { LED_GREEN } else { LED_RED };
                        if ui
                            .button(RichText::new(toggle_text).size(11.0).color(toggle_color))
                            .clicked()
                        {
                            let next = !bridge_running;
                            self.state.bridge_running.store(next, Ordering::Relaxed);
                            self.state.push_log(
                                LogLevel::Info,
                                if next {
                                    "Bridge server resumed"
                                } else {
                                    "Bridge server paused"
                                },
                            );
                        }
                    });

                    // Card 4: Model Endpoint
                    card_frame(&mut cols[3], "MODEL ENDPOINT", |ui| {
                        if let Ok(mut inner) = self.state.inner.lock() {
                            ui.add(
                                egui::TextEdit::singleline(&mut inner.model_url)
                                    .font(FontId::monospace(11.0))
                                    .desired_width(f32::INFINITY),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Name:").size(11.0).color(TEXT_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut inner.model_name)
                                        .font(FontId::monospace(11.0))
                                        .desired_width(82.0),
                                );
                                ui.checkbox(&mut inner.enable_thinking, "Think");
                                ui.checkbox(&mut inner.record_jsonl, "JSONL");
                            });
                        }
                    });
                });

                ui.add_space(14.0);

                // Live Logs Panel
                egui::Frame::new()
                    .fill(BG_ESPRESSO)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("LIVE LOGS")
                                    .size(12.0)
                                    .strong()
                                    .color(ACCENT_AMBER),
                            );
                            ui.add_space(12.0);
                            for (filter, label) in [
                                (LogFilter::All, "All"),
                                (LogFilter::Worker, "Worker"),
                                (LogFilter::Tool, "Tool"),
                                (LogFilter::Model, "Model"),
                                (LogFilter::Err, "Err"),
                            ] {
                                let selected = self.log_filter == filter;
                                if ui.selectable_label(selected, label).clicked() {
                                    self.log_filter = filter;
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Clear").clicked() {
                                    if let Ok(mut inner) = self.state.inner.lock() {
                                        inner.logs.clear();
                                    }
                                }
                                ui.label(
                                    RichText::new("Chat lives inside Roblox Studio's AI Harness dock panel")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                        });

                        ui.add_space(6.0);

                        egui::Frame::new()
                            .fill(BG_TERMINAL)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                let avail = ui.available_height();
                                egui::ScrollArea::vertical()
                                    .max_height(avail)
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        for entry in &logs_snapshot {
                                            let show = match self.log_filter {
                                                LogFilter::All => true,
                                                LogFilter::Worker => entry.level == LogLevel::Worker,
                                                LogFilter::Tool => entry.level == LogLevel::Tool,
                                                LogFilter::Model => entry.level == LogLevel::Model,
                                                LogFilter::Err => entry.level == LogLevel::Error,
                                            };
                                            if !show {
                                                continue;
                                            }
                                            let (tag, tag_color) = match entry.level {
                                                LogLevel::Info => ("[INFO]", TEXT_MUTED),
                                                LogLevel::Studio => ("[STUDIO]", TAG_STUDIO),
                                                LogLevel::Tool => ("[TOOL]", ACCENT_AMBER),
                                                LogLevel::Worker => ("[WORKER]", TAG_WORKER),
                                                LogLevel::Model => ("[MODEL]", LED_GREEN),
                                                LogLevel::Error => ("[ERR]", LED_RED),
                                            };
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(&entry.timestamp)
                                                        .font(FontId::monospace(12.0))
                                                        .color(Color32::from_rgb(120, 113, 108)),
                                                );
                                                ui.label(
                                                    RichText::new(tag)
                                                        .font(FontId::monospace(12.0))
                                                        .strong()
                                                        .color(tag_color),
                                                );
                                                ui.label(
                                                    RichText::new(&entry.message)
                                                        .font(FontId::monospace(12.0))
                                                        .color(TEXT_CREAM),
                                                );
                                            });
                                        }
                                    });
                            });
                    });
            });
    }
}

fn card_frame(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(BG_ESPRESSO)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_height(74.0);
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(10.0).strong().color(TEXT_MUTED));
            ui.add_space(4.0);
            add_contents(ui);
        });
}

fn apply_warm_amber_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_OBSIDIAN;
    visuals.panel_fill = BG_OBSIDIAN;
    visuals.extreme_bg_color = BG_TERMINAL;
    visuals.selection.bg_fill = ACCENT_AMBER;
    visuals.selection.stroke = Stroke::new(1.0_f32, BG_OBSIDIAN);
    visuals.widgets.inactive.bg_fill = BG_OBSIDIAN;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_WARM);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 50, 46);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    ctx.set_visuals(visuals);
}
