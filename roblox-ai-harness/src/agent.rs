use crate::api_help;
use crate::state::{AppState, LogLevel};
use serde_json::{json, Value};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAIN_SYSTEM_PROMPT: &str = "You are a concise Roblox Studio AI planner connected to the user's open place. Answer questions and inspect the game using read-only tools. Whenever the user wants to create, edit, delete, or run Luau code, call `run_worker` directly without redundant searches. Briefly report the worker's result back to the user.";

const WORKER_SYSTEM_PROMPT: &str = "You are a focused Roblox Studio builder worker running in a temporary context. Inspect as needed, execute the assigned task using the 13 Studio tools with minimal clean Luau, verify your changes, and finish with a short 2-4 line summary of exact paths created/edited and any errors.";

fn read_only_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "get_tree",
                "description": "List the Roblox Studio Explorer hierarchy.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "root": { "type": "string", "description": "Slash path to start from (empty for game root)." },
                        "max_depth": { "type": "integer", "description": "Max folder depth (default 3)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_script",
                "description": "Read a script's source code with line numbers.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Slash path e.g. ServerScriptService/RoundManager." },
                        "start_line": { "type": "integer", "description": "Optional start line (1-based, default 1)." },
                        "end_line": { "type": "integer", "description": "Optional end line (default 250)." }
                    },
                    "required": ["path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "search_scripts",
                "description": "Case-insensitive text search across all scripts in the place.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Search text." }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_properties",
                "description": "Read ClassName, common properties, and attributes of an Instance.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_selection",
                "description": "List the currently selected Instances in Roblox Studio.",
                "parameters": { "type": "object", "properties": {} }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_console_output",
                "description": "Read recent Studio Output console messages.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Number of recent lines (default 30)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "api_help",
                "description": "Instant offline Roblox Luau API quick-reference (e.g. leaderstats, DataStoreService, TweenService, RemoteEvent, ScreenGui, task). Pass empty query to list topics.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "API/service name or keyword." }
                    }
                }
            }
        }),
    ]
}

pub fn main_tool_schemas() -> Value {
    let mut tools = read_only_tool_schemas();
    tools.push(json!({
        "type": "function",
        "function": {
            "name": "run_worker",
            "description": "Launch a temporary background worker session with full edit tools to perform a build/edit task. The worker context is trashed when done and returns only a short summary to keep this chat clean.",
            "parameters": {
                "type": "object",
                "properties": {
                    "task": { "type": "string", "description": "Clear, complete build/edit instruction for the worker." },
                    "context": { "type": "string", "description": "Optional brief context (paths, script names, constraints)." }
                },
                "required": ["task"]
            }
        }
    }));
    Value::Array(tools)
}

pub fn worker_tool_schemas() -> Value {
    let mut tools = read_only_tool_schemas();
    tools.extend(vec![
        json!({
            "type": "function",
            "function": {
                "name": "write_script",
                "description": "Create or overwrite a Luau script.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Slash path e.g. ServerScriptService/Leaderboard." },
                        "class_name": { "type": "string", "description": "Script, LocalScript, or ModuleScript." },
                        "source": { "type": "string", "description": "Full Luau source code." }
                    },
                    "required": ["path", "source"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "edit_script",
                "description": "Replace exact text inside an existing script.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "find": { "type": "string", "description": "Exact literal text to find." },
                        "replace": { "type": "string", "description": "Replacement text." }
                    },
                    "required": ["path", "find", "replace"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_instance",
                "description": "Create a new Instance under a parent path.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "parent": { "type": "string", "description": "Parent path e.g. Workspace." },
                        "class_name": { "type": "string", "description": "Roblox ClassName e.g. Part, Folder, Frame." },
                        "name": { "type": "string" },
                        "properties": { "type": "object", "description": "Optional properties map." }
                    },
                    "required": ["parent", "class_name", "name"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "set_properties",
                "description": "Set properties on an existing Instance (supports Color [r,g,b], Vector3 [x,y,z], UDim2 [xs,xo,ys,yo], Enum strings).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "properties": { "type": "object" }
                    },
                    "required": ["path", "properties"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "move_or_clone",
                "description": "Move or clone an Instance to a new parent.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "new_parent": { "type": "string" },
                        "clone": { "type": "boolean" },
                        "new_name": { "type": "string" }
                    },
                    "required": ["path", "new_parent"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "delete_instance",
                "description": "Destroy an Instance at the given path.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "run_luau",
                "description": "Execute a Studio Luau snippet for bulk edits or geometry generation.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "code": { "type": "string" }
                    },
                    "required": ["code"]
                }
            }
        }),
    ]);
    Value::Array(tools)
}

pub fn run_turn(state: Arc<AppState>, user_text: String) {
    if let Ok(mut inner) = state.inner.lock() {
        inner.chat_busy = true;
        inner.chat_version += 1;
    }

    let trimmed = user_text.trim();
    if trimmed == "/ping" {
        let connected = state.is_studio_connected();
        state.push_chat(
            "assistant",
            if connected {
                "Pong! Harness v1.0 (Main + Worker) is active and connected to Roblox Studio."
            } else {
                "Pong! Harness v1.0 (Main + Worker) is running."
            },
        );
    } else if trimmed == "/tree" {
        run_direct_tool(&state, "get_tree", json!({ "root": "", "max_depth": 3 }));
    } else if trimmed == "/selection" {
        run_direct_tool(&state, "get_selection", json!({}));
    } else if trimmed == "/logs" {
        run_direct_tool(&state, "get_console_output", json!({ "limit": 30 }));
    } else if let Some(task) = trimmed.strip_prefix("/worker ") {
        let task = task.trim().to_string();
        if !task.is_empty() {
            let (model_url, model_name, record_jsonl, enable_thinking) = read_model_config(&state);
            let summary = run_worker_session(
                &state,
                &task,
                "",
                &model_url,
                &model_name,
                enable_thinking,
                record_jsonl,
            );
            state.push_chat("assistant", summary);
        }
    } else {
        run_main_loop(&state);
    }

    if let Ok(mut inner) = state.inner.lock() {
        inner.chat_busy = false;
        inner.chat_version += 1;
    }
}

fn read_model_config(state: &Arc<AppState>) -> (String, String, bool, bool) {
    let inner = state.inner.lock().unwrap();
    (
        inner.model_url.clone(),
        inner.model_name.clone(),
        inner.record_jsonl,
        inner.enable_thinking,
    )
}

fn run_direct_tool(state: &Arc<AppState>, tool: &str, args: Value) {
    state.push_chat("tool", format!("[TOOL] {tool}"));
    match state.dispatch_tool(tool, args, Duration::from_secs(15)) {
        Ok(res) => {
            if res.ok {
                let body = if res.result.is_empty() {
                    "(empty)".to_string()
                } else {
                    res.result
                };
                state.push_chat("assistant", body);
            } else {
                state.push_chat("assistant", format!("Error: {}", res.error));
            }
        }
        Err(e) => {
            state.push_chat("assistant", format!("Error: {e}"));
        }
    }
}

fn call_model(
    state: &Arc<AppState>,
    model_url: &str,
    model_name: &str,
    enable_thinking: bool,
    tools: &Value,
    messages: &[Value],
) -> Result<(Value, String), String> {
    let is_ollama_native = model_url.trim_end_matches('/').ends_with("/api/chat");

    let payload = if is_ollama_native {
        json!({
            "model": model_name,
            "stream": false,
            "think": enable_thinking,
            "options": {
                "temperature": 0.2,
                "num_predict": 1024
            },
            "tools": tools,
            "messages": messages
        })
    } else {
        json!({
            "model": model_name,
            "temperature": 0.2,
            "max_tokens": 1024,
            "tools": tools,
            "tool_choice": "auto",
            "messages": messages
        })
    };

    let start = Instant::now();
    let resp = ureq::post(model_url)
        .timeout(Duration::from_secs(60))
        .send_json(payload)
        .map_err(|e| format!("Could not reach model server at {model_url}: {e}"))?;

    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let data: Value = resp
        .into_json()
        .map_err(|e| format!("Invalid model JSON: {e}"))?;

    let msg_obj = if is_ollama_native {
        data.get("message").cloned().unwrap_or(json!({}))
    } else {
        data.pointer("/choices/0/message")
            .cloned()
            .unwrap_or(json!({}))
    };

    let content = msg_obj
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let (eval_tokens, tps) = if is_ollama_native {
        let count = data.get("eval_count").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let dur_s = data
            .get("eval_duration")
            .and_then(|v| v.as_f64())
            .map(|ns| ns / 1e9)
            .unwrap_or(elapsed)
            .max(0.001);
        if count > 0.0 {
            (count, count / dur_s)
        } else {
            let est = (content.len() as f64 / 4.0).max(1.0);
            (est, est / elapsed)
        }
    } else {
        let count = data
            .pointer("/usage/completion_tokens")
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| (content.len() as f64 / 4.0).max(1.0));
        (count, count / elapsed)
    };

    if let Ok(mut inner) = state.inner.lock() {
        inner.last_tps = tps;
    }
    state.push_log(LogLevel::Model, format!("{tps:.1} tok/s ({eval_tokens:.0} tok)"));

    Ok((msg_obj, content))
}

fn run_main_loop(state: &Arc<AppState>) {
    let (model_url, model_name, record_jsonl, enable_thinking) = read_model_config(state);
    let history: Vec<Value> = {
        let inner = state.inner.lock().unwrap();
        inner
            .chat_messages
            .iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| json!({ "role": m.role, "content": m.content }))
            .collect()
    };

    let tools = main_tool_schemas();
    let mut messages = vec![json!({ "role": "system", "content": MAIN_SYSTEM_PROMPT })];
    messages.extend(history);
    let mut last_call_sig: Option<String> = None;

    for _step in 0..16 {
        let (msg_obj, content) = match call_model(
            state,
            &model_url,
            &model_name,
            enable_thinking,
            &tools,
            &messages,
        ) {
            Ok(v) => v,
            Err(e) => {
                state.push_log(LogLevel::Error, e.clone());
                state.push_chat(
                    "assistant",
                    format!(
                        "{e}\n\nMake sure Ollama is running (or point Model Endpoint to your llama-server / DFlash2 server), or test Studio with /ping, /tree, /selection, /logs."
                    ),
                );
                return;
            }
        };

        let native_calls = extract_native_tool_calls(&msg_obj);
        if !native_calls.is_empty() {
            messages.push(msg_obj.clone());
            for (call_id, tool_name, tool_args) in native_calls {
                let sig = format!("{tool_name}:{}", tool_args);
                let tool_out = if last_call_sig.as_deref() == Some(sig.as_str()) {
                    format!("DUPLICATE CALL: You already called {tool_name} with those exact arguments. Proceed to the next step, call run_worker, or give your final answer.")
                } else if tool_name == "run_worker" {
                    last_call_sig = Some(sig);
                    let task = tool_args
                        .get("task")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let ctx = tool_args
                        .get("context")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    run_worker_session(
                        state,
                        &task,
                        &ctx,
                        &model_url,
                        &model_name,
                        enable_thinking,
                        record_jsonl,
                    )
                } else if tool_name == "api_help" {
                    last_call_sig = Some(sig);
                    let q = tool_args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                    state.push_chat("tool", format!("[API] {q}"));
                    api_help::lookup(q)
                } else {
                    last_call_sig = Some(sig);
                    state.push_chat("tool", format!("[TOOL] {tool_name}"));
                    match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                        Ok(res) if res.ok => res.result,
                        Ok(res) => format!("ERROR: {}", res.error),
                        Err(e) => format!("ERROR: {e}"),
                    }
                };

                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "name": tool_name,
                    "content": tool_out
                }));
            }
            continue;
        }

        if let Some((tool_name, tool_args)) = parse_tool_call(&content) {
            messages.push(json!({ "role": "assistant", "content": content }));
            let tool_out = if tool_name == "run_worker" {
                let task = tool_args
                    .get("task")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let ctx = tool_args
                    .get("context")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                run_worker_session(
                    state,
                    &task,
                    &ctx,
                    &model_url,
                    &model_name,
                    enable_thinking,
                    record_jsonl,
                )
            } else {
                state.push_chat("tool", format!("[TOOL] {tool_name}"));
                match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                    Ok(res) if res.ok => res.result,
                    Ok(res) => format!("ERROR: {}", res.error),
                    Err(e) => format!("ERROR: {e}"),
                }
            };
            messages.push(json!({
                "role": "user",
                "content": format!("<tool_result>{tool_out}</tool_result>")
            }));
            continue;
        }

        messages.push(json!({ "role": "assistant", "content": content }));
        state.push_chat("assistant", content);
        if record_jsonl {
            append_trajectory("main", &model_name, enable_thinking, &tools, &messages);
        }
        return;
    }

    state.push_chat("assistant", "Reached max main-thread steps (16).");
}

fn run_worker_session(
    state: &Arc<AppState>,
    task: &str,
    context: &str,
    model_url: &str,
    model_name: &str,
    enable_thinking: bool,
    record_jsonl: bool,
) -> String {
    let short_task = shorten(task, 54);
    if let Ok(mut inner) = state.inner.lock() {
        inner.active_worker_task = Some(short_task.clone());
    }
    state.push_log(LogLevel::Worker, format!("Starting: {short_task}"));
    state.push_chat("tool", format!("[WORKER] {short_task}"));

    let brief = if context.trim().is_empty() {
        format!("Task: {task}")
    } else {
        format!("Task: {task}\nContext: {context}")
    };

    let worker_tools = worker_tool_schemas();
    let mut worker_messages = vec![
        json!({ "role": "system", "content": WORKER_SYSTEM_PROMPT }),
        json!({ "role": "user", "content": brief }),
    ];

    let mut tools_used: usize = 0;
    let mut final_summary = String::new();
    let mut last_call_sig: Option<String> = None;

    for _step in 0..20 {
        let (msg_obj, content) = match call_model(
            state,
            model_url,
            model_name,
            enable_thinking,
            &worker_tools,
            &worker_messages,
        ) {
            Ok(v) => v,
            Err(e) => {
                final_summary = format!("Worker failed: {e}");
                break;
            }
        };

        let native_calls = extract_native_tool_calls(&msg_obj);
        if !native_calls.is_empty() {
            worker_messages.push(msg_obj.clone());
            for (call_id, tool_name, tool_args) in native_calls {
                tools_used += 1;
                let sig = format!("{tool_name}:{}", tool_args);
                state.push_chat("tool", format!("[TOOL] {tool_name}"));
                let tool_out = if last_call_sig.as_deref() == Some(sig.as_str()) {
                    format!("DUPLICATE CALL: You already called {tool_name} with those exact arguments. Move to the next step or finish with a short summary.")
                } else if tool_name == "api_help" {
                    last_call_sig = Some(sig);
                    let q = tool_args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                    api_help::lookup(q)
                } else {
                    last_call_sig = Some(sig);
                    match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                        Ok(res) if res.ok => res.result,
                        Ok(res) => format!("ERROR: {}", res.error),
                        Err(e) => format!("ERROR: {e}"),
                    }
                };
                worker_messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "name": tool_name,
                    "content": tool_out
                }));
            }
            continue;
        }

        if let Some((tool_name, tool_args)) = parse_tool_call(&content) {
            tools_used += 1;
            worker_messages.push(json!({ "role": "assistant", "content": content }));
            state.push_chat("tool", format!("[TOOL] {tool_name}"));
            let tool_out = match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                Ok(res) if res.ok => res.result,
                Ok(res) => format!("ERROR: {}", res.error),
                Err(e) => format!("ERROR: {e}"),
            };
            worker_messages.push(json!({
                "role": "user",
                "content": format!("<tool_result>{tool_out}</tool_result>")
            }));
            continue;
        }

        worker_messages.push(json!({ "role": "assistant", "content": content }));
        final_summary = content;
        break;
    }

    if final_summary.is_empty() {
        final_summary = format!("Worker finished after {tools_used} tool call(s) (max steps reached).");
    }

    if record_jsonl {
        append_trajectory(
            "worker",
            model_name,
            enable_thinking,
            &worker_tools,
            &worker_messages,
        );
    }

    let trashed_chars: usize = worker_messages
        .iter()
        .map(|m| m.to_string().len())
        .sum();
    let trashed_tok = (trashed_chars / 4).max(1);
    drop(worker_messages);

    if let Ok(mut inner) = state.inner.lock() {
        inner.active_worker_task = None;
    }
    state.push_log(
        LogLevel::Worker,
        format!("Done ({tools_used} tools, trashed ~{trashed_tok} tok worker context)"),
    );
    state.push_chat("tool", format!("[WORKER] Done ({tools_used} tools)"));

    shorten(&final_summary, 4000)
}

fn shorten(s: &str, max_chars: usize) -> String {
    let clean = s.trim();
    if clean.chars().count() <= max_chars {
        clean.to_string()
    } else {
        let truncated: String = clean.chars().take(max_chars).collect();
        format!("{truncated}...")
    }
}

fn extract_native_tool_calls(msg_obj: &Value) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    let Some(calls) = msg_obj.get("tool_calls").and_then(|v| v.as_array()) else {
        return out;
    };
    for (idx, call) in calls.iter().enumerate() {
        let Some(func) = call.get("function") else {
            continue;
        };
        let Some(name) = func.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let call_id = call
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("call_{idx}"));

        let args = match func.get("arguments") {
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
            _ => json!({}),
        };
        out.push((call_id, name.to_string(), args));
    }
    out
}

fn parse_tool_call(text: &str) -> Option<(String, Value)> {
    let start_tag = "<tool_call>";
    let end_tag = "</tool_call>";
    if let Some(s) = text.find(start_tag) {
        let rest = &text[s + start_tag.len()..];
        if let Some(e) = rest.find(end_tag) {
            if let Some(parsed) = try_parse_tool_json(&rest[..e]) {
                return Some(parsed);
            }
        }
    }

    if let Some(s) = text.find("```") {
        let after_open = &text[s + 3..];
        let after_lang = if let Some(nl) = after_open.find('\n') {
            &after_open[nl + 1..]
        } else {
            after_open
        };
        if let Some(e) = after_lang.find("```") {
            if let Some(parsed) = try_parse_tool_json(&after_lang[..e]) {
                return Some(parsed);
            }
        }
    }

    let first = text.find('{')?;
    let last = text.rfind('}')?;
    if last > first {
        return try_parse_tool_json(&text[first..=last]);
    }
    None
}

fn try_parse_tool_json(raw_in: &str) -> Option<(String, Value)> {
    let mut raw = raw_in.trim();
    if let Some(stripped) = raw.strip_prefix("```json") {
        raw = stripped.trim();
    } else if let Some(stripped) = raw.strip_prefix("```") {
        raw = stripped.trim();
    }
    if let Some(stripped) = raw.strip_suffix("```") {
        raw = stripped.trim();
    }
    let v: Value = serde_json::from_str(raw).ok()?;
    let tool = v.get("tool")?.as_str()?.to_string();
    let args = v.get("args")?.clone();
    if !args.is_object() {
        return None;
    }
    Some((tool, args))
}

fn append_trajectory(
    agent_role: &str,
    model_name: &str,
    think: bool,
    tools: &Value,
    messages: &[Value],
) {
    let Some(base) = env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
        return;
    };
    let dir = base.join("trajectories");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("harness_v1.jsonl");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let line = json!({
            "harness_version": "1.0",
            "agent_role": agent_role,
            "model": model_name,
            "think": think,
            "tools": tools,
            "messages": messages
        });
        let _ = writeln!(file, "{line}");
    }
}
