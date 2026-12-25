use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const EMBEDDED_PLUGIN_LUA: &str = include_str!("../plugin/RobloxAIHarness.lua");
pub const PLUGIN_FILENAME: &str = "RobloxAIHarness.lua";
pub const DEFAULT_BRIDGE_PORT: u16 = 28842;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Studio,
    Tool,
    Worker,
    Model,
    Error,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingToolCall {
    pub id: u64,
    pub tool: String,
    pub args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub id: u64,
    pub ok: bool,
    pub result: String,
    pub error: String,
}

pub struct InnerState {
    pub logs: VecDeque<LogEntry>,
    pub last_studio_poll: Option<Instant>,
    pub place_name: String,
    pub place_id: i64,
    pub tool_calls_count: u64,
    pub last_tool: String,

    pub model_url: String,
    pub model_name: String,
    pub last_tps: f64,
    pub record_jsonl: bool,
    pub enable_thinking: bool,

    pub chat_messages: Vec<ChatMessage>,
    pub chat_busy: bool,
    pub chat_version: u64,

    pub pending_tool: Option<PendingToolCall>,
    pub tool_waiter: Option<(u64, mpsc::Sender<ToolResult>)>,
    pub active_worker_task: Option<String>,
    pub available_update: Option<(String, String)>,
    pub server_child: Option<Child>,
}

pub struct AppState {
    pub bridge_running: AtomicBool,
    pub bridge_port: u16,
    pub really_quit: AtomicBool,
    next_tool_id: AtomicU64,
    pub inner: Mutex<InnerState>,
}

impl AppState {
    pub fn new() -> Arc<Self> {
        let state = Arc::new(Self {
            bridge_running: AtomicBool::new(true),
            bridge_port: DEFAULT_BRIDGE_PORT,
            really_quit: AtomicBool::new(false),
            next_tool_id: AtomicU64::new(1),
            inner: Mutex::new(InnerState {
                logs: VecDeque::with_capacity(1000),
                last_studio_poll: None,
                place_name: "None".to_string(),
                place_id: 0,
                tool_calls_count: 0,
                last_tool: "-".to_string(),

                model_url: "http://127.0.0.1:8080/v1/chat/completions".to_string(),
                model_name: "LFM3-1.7B-Q4_K_M".to_string(),
                last_tps: 0.0,
                record_jsonl: true,
                enable_thinking: false,

                chat_messages: vec![ChatMessage {
                    role: "assistant".to_string(),
                    content: "Warm Amber Harness connected! Try /ping, /tree, /selection, or start a local model server on :8080.".to_string(),
                }],
                chat_busy: false,
                chat_version: 1,

                pending_tool: None,
                tool_waiter: None,
                active_worker_task: None,
                available_update: None,
                server_child: None,
            }),
        });

        state.push_log(
            LogLevel::Info,
            format!("Harness started. Bridge listening on http://localhost:{DEFAULT_BRIDGE_PORT}"),
        );
        state
    }

    pub fn push_log(&self, level: LogLevel, message: impl Into<String>) {
        let ts = Local::now().format("%H:%M:%S").to_string();
        let entry = LogEntry {
            timestamp: ts,
            level,
            message: message.into(),
        };
        if let Ok(mut inner) = self.inner.lock() {
            if inner.logs.len() >= 1000 {
                inner.logs.pop_front();
            }
            inner.logs.push_back(entry);
        }
    }

    pub fn push_chat(&self, role: impl Into<String>, content: impl Into<String>) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.chat_messages.push(ChatMessage {
                role: role.into(),
                content: content.into(),
            });
            inner.chat_version += 1;
        }
    }

    pub fn is_studio_connected(&self) -> bool {
        if let Ok(inner) = self.inner.lock() {
            inner
                .last_studio_poll
                .map(|t| t.elapsed() < Duration::from_secs(4))
                .unwrap_or(false)
        } else {
            false
        }
    }

    pub fn dispatch_tool(&self, tool: &str, args: Value, timeout: Duration) -> Result<ToolResult, String> {
        if !self.is_studio_connected() {
            return Err("Roblox Studio is not connected yet.".to_string());
        }
        let id = self.next_tool_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        {
            let mut inner = self.inner.lock().map_err(|_| "State lock poisoned")?;
            inner.pending_tool = Some(PendingToolCall {
                id,
                tool: tool.to_string(),
                args: args.clone(),
            });
            inner.tool_waiter = Some((id, tx));
            inner.tool_calls_count += 1;
            inner.last_tool = tool.to_string();
        }
        self.push_log(LogLevel::Tool, format!("{tool} {}", compact_json(&args)));

        match rx.recv_timeout(timeout) {
            Ok(res) => {
                if res.ok {
                    self.push_log(LogLevel::Tool, format!("{tool} -> OK"));
                } else {
                    self.push_log(LogLevel::Error, format!("{tool} -> ERR: {}", res.error));
                }
                Ok(res)
            }
            Err(_) => {
                if let Ok(mut inner) = self.inner.lock() {
                    if inner.tool_waiter.as_ref().map(|(wid, _)| *wid) == Some(id) {
                        inner.tool_waiter = None;
                    }
                    if inner.pending_tool.as_ref().map(|pt| pt.id) == Some(id) {
                        inner.pending_tool = None;
                    }
                }
                Err(format!("Tool '{tool}' timed out waiting for Roblox Studio."))
            }
        }
    }

    pub fn deliver_tool_result(&self, result: ToolResult) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some((wid, tx)) = inner.tool_waiter.take() {
                if wid == result.id {
                    let _ = tx.send(result);
                } else {
                    inner.tool_waiter = Some((wid, tx));
                }
            }
        }
    }
}

pub fn plugin_target_path() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("Roblox").join("Plugins").join(PLUGIN_FILENAME))
}

pub fn is_plugin_installed() -> (bool, PathBuf) {
    let path = plugin_target_path().unwrap_or_else(|| PathBuf::from(PLUGIN_FILENAME));
    (path.exists(), path)
}

pub fn install_studio_plugin(state: &AppState) -> Result<PathBuf, String> {
    let target = plugin_target_path()
        .ok_or_else(|| "LOCALAPPDATA environment variable is not set.".to_string())?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create Plugins directory {}: {e}", parent.display()))?;
    }
    fs::write(&target, EMBEDDED_PLUGIN_LUA)
        .map_err(|e| format!("Failed to write plugin {}: {e}", target.display()))?;
    state.push_log(
        LogLevel::Studio,
        format!("Installed Studio plugin to {}", target.display()),
    );
    Ok(target)
}

fn compact_json(v: &Value) -> String {
    let s = serde_json::to_string(v).unwrap_or_default();
    if s.len() > 80 {
        format!("{}...", &s[..80])
    } else {
        s
    }
}
