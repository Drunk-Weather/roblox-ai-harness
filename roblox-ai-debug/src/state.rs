use crate::telemetry::{collect_hardware_info, DebugChatEntry, HardwareInfo, StepMetric};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const DEFAULT_BRIDGE_PORT: u16 = 28842;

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
    pub last_studio_poll: Option<Instant>,
    pub place_name: String,

    pub model_url: String,
    pub model_name: String,
    pub enable_thinking: bool,
    pub mock_studio: bool,

    pub chat_messages: Vec<DebugChatEntry>,
    pub chat_busy: bool,
    pub steps: Vec<StepMetric>,
    pub last_saved_log: Option<String>,
    pub model_status: Option<String>,
    pub model_pulling: bool,
    pub server_child: Option<Child>,

    pub pending_tool: Option<PendingToolCall>,
    pub tool_waiter: Option<(u64, mpsc::Sender<ToolResult>)>,

    pub mock_scripts: HashMap<String, String>,
    pub mock_parts: Vec<String>,
}

pub struct DebugState {
    pub hw: HardwareInfo,
    pub bridge_port: u16,
    next_tool_id: AtomicU64,
    pub inner: Mutex<InnerState>,
}

impl DebugState {
    pub fn new() -> Arc<Self> {
        let mut mock_scripts = HashMap::new();
        mock_scripts.insert(
            "ServerScriptService/RoundManager".to_string(),
            "local Players = game:GetService(\"Players\")\nprint(\"RoundManager ready\")\n"
                .to_string(),
        );

        Arc::new(Self {
            hw: collect_hardware_info(),
            bridge_port: DEFAULT_BRIDGE_PORT,
            next_tool_id: AtomicU64::new(1),
            inner: Mutex::new(InnerState {
                last_studio_poll: None,
                place_name: "MockPlace".to_string(),

                model_url: "http://127.0.0.1:8080/v1/chat/completions".to_string(),
                model_name: "LFM3-1.7B-Q4_K_M".to_string(),
                enable_thinking: false,
                mock_studio: true,

                chat_messages: vec![DebugChatEntry {
                    role: "assistant".to_string(),
                    content: "Debug chat ready! On startup this app downloads llama-server (Vulkan) + LFM3-1.7B-Q4_K_M.gguf into Documents\\RobloxAIDebug and runs the server locally — no Ollama needed.".to_string(),
                    meta: None,
                }],
                chat_busy: false,
                steps: Vec::new(),
                last_saved_log: None,
                model_status: Some("Starting built-in server setup...".to_string()),
                model_pulling: false,
                server_child: None,

                pending_tool: None,
                tool_waiter: None,

                mock_scripts,
                mock_parts: vec!["Baseplate".to_string(), "SpawnLocation".to_string()],
            }),
        })
    }

    pub fn push_chat(&self, role: impl Into<String>, content: impl Into<String>, meta: Option<String>) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.chat_messages.push(DebugChatEntry {
                role: role.into(),
                content: content.into(),
                meta,
            });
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
        let use_mock = {
            let inner = self.inner.lock().map_err(|_| "State lock poisoned")?;
            inner.mock_studio || !self.is_studio_connected()
        };

        if use_mock {
            return Ok(self.run_mock_tool(tool, &args));
        }

        let id = self.next_tool_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        {
            let mut inner = self.inner.lock().map_err(|_| "State lock poisoned")?;
            inner.pending_tool = Some(PendingToolCall {
                id,
                tool: tool.to_string(),
                args,
            });
            inner.tool_waiter = Some((id, tx));
        }

        match rx.recv_timeout(timeout) {
            Ok(res) => Ok(res),
            Err(_) => {
                if let Ok(mut inner) = self.inner.lock() {
                    if inner.tool_waiter.as_ref().map(|(wid, _)| *wid) == Some(id) {
                        inner.tool_waiter = None;
                    }
                    if inner.pending_tool.as_ref().map(|pt| pt.id) == Some(id) {
                        inner.pending_tool = None;
                    }
                }
                Err(format!("Tool '{tool}' timed out waiting for Studio."))
            }
        }
    }

    fn run_mock_tool(&self, tool: &str, args: &Value) -> ToolResult {
        let mut inner = self.inner.lock().unwrap();
        let (ok, msg) = match tool {
            "get_tree" => {
                let mut lines = vec!["Workspace [Workspace]".to_string()];
                for p in &inner.mock_parts {
                    lines.push(format!("  {p} [Part]"));
                }
                lines.push("ServerScriptService [ServerScriptService]".to_string());
                for k in inner.mock_scripts.keys() {
                    if let Some(name) = k.strip_prefix("ServerScriptService/") {
                        lines.push(format!("  {name} [Script]"));
                    }
                }
                (true, lines.join("\n"))
            }
            "search_scripts" => {
                let q = args
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let mut hits = Vec::new();
                for (path, src) in &inner.mock_scripts {
                    for (idx, line) in src.lines().enumerate() {
                        if line.to_lowercase().contains(&q) {
                            hits.push(format!("{path}:{}: {line}", idx + 1));
                        }
                    }
                }
                if hits.is_empty() {
                    (true, format!("(no matches for '{q}')"))
                } else {
                    (true, hits.join("\n"))
                }
            }
            "read_script" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
                match inner.mock_scripts.get(path) {
                    Some(src) => (true, src.clone()),
                    None => (false, format!("Not found: {path}")),
                }
            }
            "write_script" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("ServerScriptService/Script");
                let src = args.get("source").and_then(|v| v.as_str()).unwrap_or("");
                let len = src.len();
                let check = check_luau_basic(src);
                inner.mock_scripts.insert(path.to_string(), src.to_string());
                (true, format!("Wrote {len} chars to {path} ({check})"))
            }
            "edit_script" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let find = args.get("find").and_then(|v| v.as_str()).unwrap_or("");
                let replace = args.get("replace").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(src) = inner.mock_scripts.get_mut(path) {
                    if src.contains(find) {
                        *src = src.replacen(find, replace, 1);
                        let check = check_luau_basic(src);
                        (true, format!("Edited {path} ({check})"))
                    } else {
                        (false, format!("Text not found in {path}"))
                    }
                } else {
                    (false, format!("Not found: {path}"))
                }
            }
            "create_instance" => {
                let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("Part");
                let cls = args.get("class_name").and_then(|v| v.as_str()).unwrap_or("Part");
                inner.mock_parts.push(name.to_string());
                (true, format!("Created Workspace/{name} [{cls}]"))
            }
            "get_properties" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("Workspace/Part");
                (true, format!("ClassName: Part\nPath: {path}\nAnchored: true\nSize: 4, 1, 2"))
            }
            "set_properties" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("Workspace/Part");
                (true, format!("Updated properties on {path}"))
            }
            "move_or_clone" => {
                let new_parent = args.get("new_parent").and_then(|v| v.as_str()).unwrap_or("Workspace");
                (true, format!("Moved/cloned to {new_parent}"))
            }
            "delete_instance" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
                (true, format!("Deleted {path}"))
            }
            "run_luau" => (true, "OK".to_string()),
            "get_selection" => (true, "(nothing selected)".to_string()),
            "get_console_output" => (true, "[MessageOutput] Mock Studio ready".to_string()),
            other => (false, format!("Unknown tool: {other}")),
        };

        ToolResult {
            id: 0,
            ok,
            result: if ok { msg.clone() } else { String::new() },
            error: if ok { String::new() } else { msg },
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

fn check_luau_basic(source: &str) -> String {
    let mut paren = 0i32;
    let mut brace = 0i32;
    let mut bracket = 0i32;
    let mut in_str: Option<char> = None;
    let mut escaped = false;

    for line in source.lines() {
        let code = line.split("--").next().unwrap_or("");
        for ch in code.chars() {
            if let Some(q) = in_str {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    in_str = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => in_str = Some(ch),
                '(' => paren += 1,
                ')' => paren -= 1,
                '{' => brace += 1,
                '}' => brace -= 1,
                '[' => bracket += 1,
                ']' => bracket -= 1,
                _ => {}
            }
        }
    }

    if in_str.is_some() {
        return "SYNTAX ERROR: unclosed string literal".to_string();
    }
    if paren != 0 {
        return "SYNTAX ERROR: unbalanced parentheses".to_string();
    }
    if brace != 0 {
        return "SYNTAX ERROR: unbalanced braces".to_string();
    }
    if bracket != 0 {
        return "SYNTAX ERROR: unbalanced brackets".to_string();
    }

    let mut ends_needed = 0i32;
    for word in source.split(|c: char| !c.is_alphanumeric() && c != '_') {
        match word {
            "function" | "then" | "do" => ends_needed += 1,
            "end" => ends_needed -= 1,
            _ => {}
        }
    }
    if ends_needed != 0 {
        return format!("SYNTAX ERROR: unbalanced block keywords (net {ends_needed:+})");
    }

    let mut hints = Vec::new();
    if source.contains(" wait(") || source.starts_with("wait(") {
        hints.push("prefer task.wait()");
    }
    if source.contains(" spawn(") || source.starts_with("spawn(") {
        hints.push("prefer task.spawn()");
    }
    if hints.is_empty() {
        "syntax OK".to_string()
    } else {
        format!("syntax OK (note: {})", hints.join(", "))
    }
}
