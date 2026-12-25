use crate::agent;
use crate::model_dl;
use crate::state::DebugState;
use crate::telemetry::{compute_summary, data_root_dir, save_session_logs};
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

// Warm Amber Workbench palette
const BG_OBSIDIAN: Color32 = Color32::from_rgb(28, 25, 23);    // #1C1917
const BG_ESPRESSO: Color32 = Color32::from_rgb(41, 37, 36);    // #292524
const BG_CODE: Color32 = Color32::from_rgb(20, 18, 16);        // #141210
const BG_USER: Color32 = Color32::from_rgb(55, 48, 43);
const BG_TOOL: Color32 = Color32::from_rgb(66, 48, 20);
const BORDER_WARM: Color32 = Color32::from_rgb(68, 64, 60);    // #44403C
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
const TEXT_CREAM: Color32 = Color32::from_rgb(245, 245, 244);  // #F5F5F4
const TEXT_MUTED: Color32 = Color32::from_rgb(168, 162, 158);  // #A8A29E
const LED_GREEN: Color32 = Color32::from_rgb(16, 185, 129);    // #10B981
const LED_RED: Color32 = Color32::from_rgb(239, 68, 68);       // #EF4444

pub struct DebugChatApp {
    state: Arc<DebugState>,
    input: String,
    saved_on_exit: bool,
}

impl DebugChatApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: Arc<DebugState>) -> Self {
        apply_theme(&cc.egui_ctx);
        Self {
            state,
            input: String::new(),
            saved_on_exit: false,
        }
    }

    fn save_now(&self, reset: bool) {
        let (url, name, think, mock, steps, chat) = {
            let inner = self.state.inner.lock().unwrap();
            (
                inner.model_url.clone(),
                inner.model_name.clone(),
                inner.enable_thinking,
                inner.mock_studio,
                inner.steps.clone(),
                inner.chat_messages.clone(),
            )
        };
        if steps.is_empty() && reset {
            return;
        }
        match save_session_logs(&self.state.hw, &url, &name, think, mock, &steps, &chat) {
            Ok((txt, _json)) => {
                let mut inner = self.state.inner.lock().unwrap();
                inner.last_saved_log = Some(format!("Saved: {}", txt.file_name().unwrap_or_default().to_string_lossy()));
                if reset {
                    inner.steps.clear();
                    inner.chat_messages.clear();
                }
            }
            Err(e) => {
                let mut inner = self.state.inner.lock().unwrap();
                inner.last_saved_log = Some(format!("Save error: {e}"));
            }
        }
    }

    fn send_message(&mut self, text: String) {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let busy = self.state.inner.lock().unwrap().chat_busy;
        if busy {
            return;
        }
        self.state.push_chat("user", trimmed.clone(), None);
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            agent::run_turn(st, trimmed);
        });
    }
}

impl eframe::App for DebugChatApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.saved_on_exit {
            let has_steps = !self.state.inner.lock().unwrap().steps.is_empty();
            if has_steps {
                self.save_now(false);
            }
            model_dl::stop_server(&self.state);
            self.saved_on_exit = true;
        }

        ctx.request_repaint_after(Duration::from_millis(120));

        let (chat, busy, steps, last_saved, model_status, model_name) = {
            let inner = self.state.inner.lock().unwrap();
            (
                inner.chat_messages.clone(),
                inner.chat_busy,
                inner.steps.clone(),
                inner.last_saved_log.clone(),
                inner.model_status.clone(),
                inner.model_name.clone(),
            )
        };
        let summary = compute_summary(&steps);

        // Top controls bar (simplified)
        egui::TopBottomPanel::top("top_controls")
            .frame(
                egui::Frame::new()
                    .fill(BG_ESPRESSO)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Roblox AI Debug")
                            .size(15.0)
                            .strong()
                            .color(ACCENT_AMBER),
                    );
                    ui.add_space(6.0);
                    let ready = model_status
                        .as_deref()
                        .map(|s| s.starts_with("Ready:"))
                        .unwrap_or(false);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        4.0,
                        if ready { LED_GREEN } else { ACCENT_AMBER },
                    );
                    ui.label(
                        RichText::new(format!("{model_name} · Mock Studio"))
                            .font(FontId::monospace(11.0))
                            .color(TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(
                            RichText::new("Save & Reset").strong().color(BG_OBSIDIAN),
                        )
                        .fill(ACCENT_AMBER);
                        if ui.add(btn).clicked() {
                            self.save_now(true);
                        }
                        if ui.button("Open Folder").clicked() {
                            let dir = data_root_dir();
                            let _ = Command::new("explorer").arg(dir).spawn();
                        }
                    });
                });

                ui.add_space(6.0);

                // Live Telemetry Strip: READ / TOKEN / ACCEPT / TOOLS / TRASHED
                let last_step = steps.last();
                let read_tps = last_step.map(|s| s.prompt_tps).unwrap_or(0.0);
                let gen_tps = last_step.map(|s| s.gen_tps).unwrap_or(0.0);
                let accept_str = match summary.overall_acceptance_pct {
                    Some(pct) => format!("{pct:.1}% ({}/{})", summary.total_accepted_tokens, summary.total_draft_tokens),
                    None => "N/A".to_string(),
                };

                egui::Frame::new()
                    .fill(BG_OBSIDIAN)
                    .corner_radius(CornerRadius::same(6))
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM))
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            stat_pill(ui, "READ", &format!("{read_tps:.1} t/s ({} tok)", summary.total_prompt_tokens));
                            ui.separator();
                            stat_pill(ui, "TOKEN", &format!("{gen_tps:.1} t/s ({} tok)", summary.total_completion_tokens));
                            ui.separator();
                            stat_pill(ui, "ACCEPT", &accept_str);
                            ui.separator();
                            stat_pill(ui, "TOOLS", &format!("{}/{}", summary.tool_success_count, summary.total_tool_calls));
                            ui.separator();
                            stat_pill(ui, "TRASHED", &format!("~{} tok", summary.total_worker_trashed_tokens));
                            if let Some(msg) = last_saved.as_deref().or(model_status.as_deref()) {
                                let color = if msg.starts_with("Saved:") || msg.starts_with("Ready:") {
                                    LED_GREEN
                                } else if msg.contains("fail") || msg.contains("error") || msg.contains("Error") || msg.contains("exited") || msg.contains("Timed out") {
                                    LED_RED
                                } else {
                                    ACCENT_AMBER
                                };
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(msg).size(11.0).color(color));
                                });
                            }
                        });
                    });
            });

        // Bottom input bar
        egui::TopBottomPanel::bottom("bottom_input")
            .frame(
                egui::Frame::new()
                    .fill(BG_ESPRESSO)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0_f32, BORDER_WARM)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.input)
                            .hint_text(if busy {
                                "Running..."
                            } else {
                                "Type a prompt, /ping, or /worker <task>..."
                            })
                            .desired_width(ui.available_width() - 74.0),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let send_btn = egui::Button::new(
                        RichText::new("Send").strong().color(BG_OBSIDIAN),
                    )
                    .fill(ACCENT_AMBER);
                    if ui.add_sized([64.0, 26.0], send_btn).clicked() || enter {
                        let txt = std::mem::take(&mut self.input);
                        self.send_message(txt);
                        resp.request_focus();
                    }
                });
            });

        // Central Chat Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_OBSIDIAN)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for msg in &chat {
                            let (bg, border, text_color, font) = match msg.role.as_str() {
                                "user" => (BG_USER, BORDER_WARM, TEXT_CREAM, FontId::proportional(13.5)),
                                "tool" => (BG_TOOL, ACCENT_AMBER, ACCENT_AMBER, FontId::monospace(11.5)),
                                _ => (BG_ESPRESSO, BORDER_WARM, TEXT_CREAM, FontId::proportional(13.5)),
                            };
                            egui::Frame::new()
                                .fill(bg)
                                .corner_radius(CornerRadius::same(6))
                                .stroke(Stroke::new(1.0_f32, border))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if msg.role == "assistant" {
                                        render_markdown(ui, &msg.content);
                                    } else {
                                        ui.label(RichText::new(&msg.content).font(font).color(text_color));
                                    }
                                    if let Some(meta) = &msg.meta {
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(meta)
                                                .font(FontId::monospace(10.5))
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            ui.add_space(6.0);
                        }
                    });
            });
    }
}

fn render_markdown(ui: &mut egui::Ui, text: &str) {
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_lines: Vec<&str> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code {
                in_code = true;
                code_lang = rest.trim().to_string();
                code_lines.clear();
            } else {
                render_code_block(ui, &code_lang, &code_lines.join("\n"));
                in_code = false;
                code_lang.clear();
                code_lines.clear();
            }
            continue;
        }

        if in_code {
            code_lines.push(line);
            continue;
        }

        if trimmed.is_empty() {
            ui.add_space(4.0);
        } else if trimmed == "---" || trimmed == "***" {
            ui.separator();
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h).size(14.0).strong().color(ACCENT_AMBER));
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h).size(15.0).strong().color(ACCENT_AMBER));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h).size(16.0).strong().color(TEXT_CREAM));
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            render_inline_md(ui, &format!("• {item}"));
        } else {
            render_inline_md(ui, line);
        }
    }

    if in_code && !code_lines.is_empty() {
        render_code_block(ui, &code_lang, &code_lines.join("\n"));
    }
}

fn render_code_block(ui: &mut egui::Ui, lang: &str, code: &str) {
    ui.add_space(3.0);
    egui::Frame::new()
        .fill(BG_CODE)
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(1.0_f32, BORDER_WARM))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !lang.is_empty() {
                ui.label(
                    RichText::new(lang.to_uppercase())
                        .font(FontId::monospace(9.5))
                        .strong()
                        .color(ACCENT_AMBER),
                );
                ui.add_space(2.0);
            }
            egui::ScrollArea::horizontal()
                .id_salt(code.len())
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(code)
                            .font(FontId::monospace(12.0))
                            .color(TEXT_CREAM),
                    );
                });
        });
    ui.add_space(3.0);
}

fn render_inline_md(ui: &mut egui::Ui, line: &str) {
    let mut job = egui::text::LayoutJob::default();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    let mut bold = false;
    let mut in_tick = false;
    let mut buf = String::new();

    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, bold: bool, in_tick: bool| {
        if buf.is_empty() {
            return;
        }
        let fmt = if in_tick {
            egui::TextFormat {
                font_id: FontId::monospace(12.0),
                color: ACCENT_AMBER,
                background: BG_CODE,
                ..Default::default()
            }
        } else if bold {
            egui::TextFormat {
                font_id: FontId::proportional(13.5),
                color: Color32::WHITE,
                ..Default::default()
            }
        } else {
            egui::TextFormat {
                font_id: FontId::proportional(13.5),
                color: TEXT_CREAM,
                ..Default::default()
            }
        };
        job.append(buf, 0.0, fmt);
        buf.clear();
    };

    while i < chars.len() {
        if !in_tick && i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            flush(&mut job, &mut buf, bold, in_tick);
            bold = !bold;
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            flush(&mut job, &mut buf, bold, in_tick);
            in_tick = !in_tick;
            i += 1;
            continue;
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut job, &mut buf, bold, in_tick);
    ui.label(job);
}

fn stat_pill(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.0).strong().color(ACCENT_AMBER));
        ui.label(RichText::new(value).font(FontId::monospace(11.0)).color(TEXT_CREAM));
    });
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_OBSIDIAN;
    visuals.panel_fill = BG_OBSIDIAN;
    visuals.selection.bg_fill = ACCENT_AMBER;
    visuals.selection.stroke = Stroke::new(1.0_f32, BG_OBSIDIAN);
    visuals.widgets.inactive.bg_fill = BG_OBSIDIAN;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_WARM);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    ctx.set_visuals(visuals);
}
