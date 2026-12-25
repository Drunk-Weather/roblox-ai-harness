use chrono::Local;
use serde::{Deserialize, Serialize};
use std::env;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;
use sysinfo::System;

pub fn data_root_dir() -> PathBuf {
    if let Some(profile) = env::var_os("USERPROFILE") {
        let dir = PathBuf::from(profile).join("Documents").join("RobloxAIDebug");
        if fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    let fallback = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = fallback.join("RobloxAIDebug");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn sessions_dir() -> PathBuf {
    let dir = data_root_dir().join("sessions");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn logs_dir() -> PathBuf {
    let dir = data_root_dir().join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn server_dir() -> PathBuf {
    let dir = data_root_dir().join("server");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn models_dir() -> PathBuf {
    let dir = data_root_dir().join("models");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn append_app_log(line: &str) {
    let path = logs_dir().join("app.log");
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{ts}] {line}");
    }
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub gpu_info: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallMetric {
    pub tool: String,
    pub ok: bool,
    pub duration_ms: u64,
    pub result_chars: usize,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepMetric {
    pub step_index: usize,
    pub timestamp: String,
    pub agent_role: String,
    pub prompt_tokens: u64,
    pub prompt_ms: f64,
    pub prompt_tps: f64,
    pub completion_tokens: u64,
    pub gen_ms: f64,
    pub gen_tps: f64,
    pub total_ms: f64,
    pub draft_tokens: Option<u64>,
    pub accepted_tokens: Option<u64>,
    pub acceptance_pct: Option<f64>,
    pub tool_calls: Vec<ToolCallMetric>,
    pub worker_trashed_tokens: Option<usize>,
    pub content_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebugChatEntry {
    pub role: String,
    pub content: String,
    pub meta: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub total_steps: usize,
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub avg_prompt_tps: f64,
    pub avg_gen_tps: f64,
    pub total_draft_tokens: u64,
    pub total_accepted_tokens: u64,
    pub overall_acceptance_pct: Option<f64>,
    pub total_tool_calls: usize,
    pub tool_success_count: usize,
    pub total_worker_trashed_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionExport {
    pub harness_version: String,
    pub saved_at: String,
    pub model_url: String,
    pub model_name: String,
    pub think: bool,
    pub mock_studio: bool,
    pub hardware: HardwareInfo,
    pub summary: SessionSummary,
    pub steps: Vec<StepMetric>,
    pub chat: Vec<DebugChatEntry>,
}

pub fn collect_hardware_info() -> HardwareInfo {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());
    let physical_cores = sys.physical_core_count().unwrap_or(1);
    let logical_cores = sys.cpus().len().max(1);
    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = sys.available_memory() / (1024 * 1024);
    let gpu_info = query_nvidia_smi();

    HardwareInfo {
        cpu_brand,
        physical_cores,
        logical_cores,
        total_ram_mb,
        available_ram_mb,
        gpu_info,
    }
}

fn query_nvidia_smi() -> String {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=name,memory.used,memory.total,driver_version",
        "--format=csv,noheader",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                "Unknown / empty nvidia-smi".to_string()
            } else {
                s
            }
        }
        _ => "Unknown / no nvidia-smi".to_string(),
    }
}

pub fn compute_summary(steps: &[StepMetric]) -> SessionSummary {
    let total_steps = steps.len();
    let total_prompt_tokens: u64 = steps.iter().map(|s| s.prompt_tokens).sum();
    let total_completion_tokens: u64 = steps.iter().map(|s| s.completion_tokens).sum();
    let total_prompt_s: f64 = steps.iter().map(|s| s.prompt_ms).sum::<f64>() / 1000.0;
    let total_gen_s: f64 = steps.iter().map(|s| s.gen_ms).sum::<f64>() / 1000.0;

    let avg_prompt_tps = if total_prompt_s > 0.0 {
        total_prompt_tokens as f64 / total_prompt_s
    } else {
        0.0
    };
    let avg_gen_tps = if total_gen_s > 0.0 {
        total_completion_tokens as f64 / total_gen_s
    } else {
        0.0
    };

    let total_draft_tokens: u64 = steps.iter().filter_map(|s| s.draft_tokens).sum();
    let total_accepted_tokens: u64 = steps.iter().filter_map(|s| s.accepted_tokens).sum();
    let overall_acceptance_pct = if total_draft_tokens > 0 {
        Some((total_accepted_tokens as f64 / total_draft_tokens as f64) * 100.0)
    } else {
        None
    };

    let mut total_tool_calls = 0usize;
    let mut tool_success_count = 0usize;
    for s in steps {
        total_tool_calls += s.tool_calls.len();
        tool_success_count += s.tool_calls.iter().filter(|t| t.ok).count();
    }

    let total_worker_trashed_tokens: usize = steps
        .iter()
        .filter_map(|s| s.worker_trashed_tokens)
        .sum();

    SessionSummary {
        total_steps,
        total_prompt_tokens,
        total_completion_tokens,
        avg_prompt_tps,
        avg_gen_tps,
        total_draft_tokens,
        total_accepted_tokens,
        overall_acceptance_pct,
        total_tool_calls,
        tool_success_count,
        total_worker_trashed_tokens,
    }
}

pub fn save_session_logs(
    hw: &HardwareInfo,
    model_url: &str,
    model_name: &str,
    think: bool,
    mock_studio: bool,
    steps: &[StepMetric],
    chat: &[DebugChatEntry],
) -> Result<(PathBuf, PathBuf), String> {
    let dir = sessions_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create sessions dir: {e}"))?;

    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let txt_path = dir.join(format!("session-{stamp}.txt"));
    let json_path = dir.join(format!("session-{stamp}.json"));

    let summary = compute_summary(steps);
    let export = SessionExport {
        harness_version: "1.0-debug".to_string(),
        saved_at: Local::now().to_rfc3339(),
        model_url: model_url.to_string(),
        model_name: model_name.to_string(),
        think,
        mock_studio,
        hardware: hw.clone(),
        summary: summary.clone(),
        steps: steps.to_vec(),
        chat: chat.to_vec(),
    };

    let json_str = serde_json::to_string_pretty(&export)
        .map_err(|e| format!("Failed to serialize JSON log: {e}"))?;
    fs::write(&json_path, json_str).map_err(|e| format!("Failed to write JSON log: {e}"))?;

    let mut report = String::new();
    let _ = writeln!(report, "==================================================================");
    let _ = writeln!(report, "  Roblox AI Debug Harness — Session Telemetry Report");
    let _ = writeln!(report, "==================================================================");
    let _ = writeln!(report, "Saved At:    {}", export.saved_at);
    let _ = writeln!(report, "Model URL:   {model_url}");
    let _ = writeln!(report, "Model Name:  {model_name} (think={think}, mock_studio={mock_studio})");
    let _ = writeln!(report);
    let _ = writeln!(report, "Hardware:");
    let _ = writeln!(report, "  CPU:       {} ({}C/{}T)", hw.cpu_brand, hw.physical_cores, hw.logical_cores);
    let _ = writeln!(report, "  RAM:       {} MB total / {} MB avail", hw.total_ram_mb, hw.available_ram_mb);
    let _ = writeln!(report, "  GPU:       {}", hw.gpu_info);
    let _ = writeln!(report);
    let _ = writeln!(report, "Session Summary:");
    let _ = writeln!(report, "  Steps:             {}", summary.total_steps);
    let _ = writeln!(
        report,
        "  Read (Prompt):     {} tok total | avg {:.1} tok/s",
        summary.total_prompt_tokens, summary.avg_prompt_tps
    );
    let _ = writeln!(
        report,
        "  Token (Decode):    {} tok total | avg {:.1} tok/s",
        summary.total_completion_tokens, summary.avg_gen_tps
    );
    match summary.overall_acceptance_pct {
        Some(pct) => {
            let _ = writeln!(
                report,
                "  Draft Acceptance:  {pct:.1}% ({}/{} accepted)",
                summary.total_accepted_tokens, summary.total_draft_tokens
            );
        }
        None => {
            let _ = writeln!(report, "  Draft Acceptance:  N/A (no drafter/DFlash2 timings returned)");
        }
    }
    let _ = writeln!(
        report,
        "  Tool Calls:        {}/{} succeeded",
        summary.tool_success_count, summary.total_tool_calls
    );
    let _ = writeln!(
        report,
        "  Worker Trashed:    ~{} tok saved from main context",
        summary.total_worker_trashed_tokens
    );

    let _ = writeln!(report);
    let _ = writeln!(
        report,
        "{:<4} {:<7} {:>8} {:>9} {:>8} {:>9} {:>8} {:>8} {}",
        "#", "Role", "ReadTok", "Read t/s", "GenTok", "Gen t/s", "Accept", "TotalMs", "Tools"
    );
    let _ = writeln!(report, "{}", "-".repeat(80));
    for s in steps {
        let acc = s
            .acceptance_pct
            .map(|p| format!("{p:.0}%"))
            .unwrap_or_else(|| "N/A".to_string());
        let tool_list = if s.tool_calls.is_empty() {
            "-".to_string()
        } else {
            s.tool_calls
                .iter()
                .map(|t| format!("{}({})", t.tool, if t.ok { "ok" } else { "err" }))
                .collect::<Vec<_>>()
                .join(",")
        };
        let _ = writeln!(
            report,
            "{:<4} {:<7} {:>8} {:>9.1} {:>8} {:>9.1} {:>8} {:>7.0}ms {}",
            s.step_index,
            s.agent_role,
            s.prompt_tokens,
            s.prompt_tps,
            s.completion_tokens,
            s.gen_tps,
            acc,
            s.total_ms,
            tool_list
        );
    }

    let _ = writeln!(report);
    let _ = writeln!(report, "Transcript:");
    for msg in chat {
        let meta = msg.meta.as_deref().unwrap_or("");
        if meta.is_empty() {
            let _ = writeln!(report, "[{}] {}", msg.role.to_uppercase(), msg.content);
        } else {
            let _ = writeln!(report, "[{}] {}  ({})", msg.role.to_uppercase(), msg.content, meta);
        }
    }

    fs::write(&txt_path, report).map_err(|e| format!("Failed to write TXT log: {e}"))?;
    append_app_log(&format!("Saved session log: {}", txt_path.display()));
    Ok((txt_path, json_path))
}
