use crate::api_help;
use crate::state::DebugState;
use crate::telemetry::{StepMetric, ToolCallMetric};
use chrono::Local;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAIN_SYSTEM_PROMPT: &str = "You are a concise Roblox Studio AI planner connected to the user's open place. Answer questions and inspect the game using read-only tools. Whenever the user wants to create, edit, delete, or run Luau code, delegate the full task to `run_worker` with a clear task description and relevant context. Briefly report the worker's result back to the user.";

const WORKER_SYSTEM_PROMPT: &str = "You are a focused Roblox Studio builder worker running in a temporary context. Inspect as needed, execute the assigned task using the 13 Studio tools with minimal clean Luau, verify your changes, and finish with a short 2-4 line summary of exact paths created/edited and any errors.";

fn read_only_tool_schemas() -> Vec<Value> {
    vec![
        json!({ "type": "function", "function": { "name": "get_tree", "description": "List Explorer hierarchy.", "parameters": { "type": "object", "properties": { "root": { "type": "string" }, "max_depth": { "type": "integer" } } } } }),
        json!({ "type": "function", "function": { "name": "read_script", "description": "Read a script with line numbers.", "parameters": { "type": "object", "properties": { "path": { "type": "string" }, "start_line": { "type": "integer" }, "end_line": { "type": "integer" } }, "required": ["path"] } } }),
        json!({ "type": "function", "function": { "name": "search_scripts", "description": "Search across all scripts.", "parameters": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] } } }),
        json!({ "type": "function", "function": { "name": "get_properties", "description": "Read properties of an Instance.", "parameters": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] } } }),
        json!({ "type": "function", "function": { "name": "get_selection", "description": "List selected Instances.", "parameters": { "type": "object", "properties": {} } } }),
        json!({ "type": "function", "function": { "name": "get_console_output", "description": "Read recent Studio console messages.", "parameters": { "type": "object", "properties": { "limit": { "type": "integer" } } } } }),
        json!({ "type": "function", "function": { "name": "api_help", "description": "Instant offline Roblox Luau API quick-reference.", "parameters": { "type": "object", "properties": { "query": { "type": "string" } } } } }),
    ]
}

fn main_tool_schemas() -> Value {
    let mut tools = read_only_tool_schemas();
    tools.push(json!({
        "type": "function",
        "function": {
            "name": "run_worker",
            "description": "Launch a temporary background worker with full edit tools to perform a build/edit task. Trashes worker context when done.",
            "parameters": {
                "type": "object",
                "properties": {
                    "task": { "type": "string" },
                    "context": { "type": "string" }
                },
                "required": ["task"]
            }
        }
    }));
    Value::Array(tools)
}

fn worker_tool_schemas() -> Value {
    let mut tools = read_only_tool_schemas();
    tools.extend(vec![
        json!({ "type": "function", "function": { "name": "write_script", "description": "Create or overwrite a Luau script.", "parameters": { "type": "object", "properties": { "path": { "type": "string" }, "class_name": { "type": "string" }, "source": { "type": "string" } }, "required": ["path", "source"] } } }),
        json!({ "type": "function", "function": { "name": "edit_script", "description": "Replace exact literal text in a script.", "parameters": { "type": "object", "properties": { "path": { "type": "string" }, "find": { "type": "string" }, "replace": { "type": "string" } }, "required": ["path", "find", "replace"] } } }),
        json!({ "type": "function", "function": { "name": "create_instance", "description": "Create a new Instance.", "parameters": { "type": "object", "properties": { "parent": { "type": "string" }, "class_name": { "type": "string" }, "name": { "type": "string" }, "properties": { "type": "object" } }, "required": ["parent", "class_name", "name"] } } }),
        json!({ "type": "function", "function": { "name": "set_properties", "description": "Set properties on an Instance.", "parameters": { "type": "object", "properties": { "path": { "type": "string" }, "properties": { "type": "object" } }, "required": ["path", "properties"] } } }),
        json!({ "type": "function", "function": { "name": "move_or_clone", "description": "Move or clone an Instance.", "parameters": { "type": "object", "properties": { "path": { "type": "string" }, "new_parent": { "type": "string" }, "clone": { "type": "boolean" }, "new_name": { "type": "string" } }, "required": ["path", "new_parent"] } } }),
        json!({ "type": "function", "function": { "name": "delete_instance", "description": "Destroy an Instance.", "parameters": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] } } }),
        json!({ "type": "function", "function": { "name": "run_luau", "description": "Execute a Studio Luau snippet.", "parameters": { "type": "object", "properties": { "code": { "type": "string" } }, "required": ["code"] } } }),
    ]);
    Value::Array(tools)
}

pub fn run_turn(state: Arc<DebugState>, user_text: String) {
    if let Ok(mut inner) = state.inner.lock() {
        inner.chat_busy = true;
    }

    let trimmed = user_text.trim();
    if trimmed == "/ping" {
        let mode = {
            let inner = state.inner.lock().unwrap();
            if inner.mock_studio || !state.is_studio_connected() {
                "Mock Studio"
            } else {
                "Real Studio"
            }
        };
        state.push_chat("assistant", format!("Pong! Debug harness active ({mode})."), None);
    } else if let Some(task) = trimmed.strip_prefix("/worker ") {
        let (url, name, think) = read_cfg(&state);
        let summary = run_worker(&state, task.trim(), "", &url, &name, think);
        state.push_chat("assistant", summary, None);
    } else {
        run_main_loop(&state);
    }

    if let Ok(mut inner) = state.inner.lock() {
        inner.chat_busy = false;
    }
}

fn read_cfg(state: &Arc<DebugState>) -> (String, String, bool) {
    let inner = state.inner.lock().unwrap();
    (inner.model_url.clone(), inner.model_name.clone(), inner.enable_thinking)
}

fn call_model_with_metrics(
    _state: &Arc<DebugState>,
    role: &str,
    model_url: &str,
    model_name: &str,
    enable_thinking: bool,
    tools: &Value,
    messages: &[Value],
) -> Result<(Value, String, StepMetric), String> {
    let is_ollama = model_url.trim_end_matches('/').ends_with("/api/chat");
    let max_out: u64 = if role == "worker" { 30720 } else { 4096 };

    let payload = if is_ollama {
        json!({
            "model": model_name,
            "stream": false,
            "think": enable_thinking,
            "options": { "temperature": 0.2, "num_predict": max_out, "num_ctx": 32768 },
            "tools": tools,
            "messages": messages
        })
    } else {
        json!({
            "model": model_name,
            "temperature": 0.2,
            "max_tokens": max_out,
            "tools": tools,
            "tool_choice": "auto",
            "chat_template_kwargs": { "enable_thinking": enable_thinking },
            "messages": messages
        })
    };

    let start = Instant::now();
    let resp = ureq::post(model_url)
        .timeout(Duration::from_secs(90))
        .send_json(payload)
        .map_err(|e| format!("Could not reach {model_url}: {e}"))?;
    let total_ms = start.elapsed().as_secs_f64() * 1000.0;

    let data: Value = resp
        .into_json()
        .map_err(|e| format!("Invalid model JSON: {e}"))?;

    let msg_obj = if is_ollama {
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

    let (prompt_tokens, prompt_ms, prompt_tps, completion_tokens, gen_ms, gen_tps, draft_tokens, accepted_tokens) =
        if is_ollama {
            let p_tok = data.get("prompt_eval_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let p_ms = data
                .get("prompt_eval_duration")
                .and_then(|v| v.as_f64())
                .map(|ns| ns / 1e6)
                .unwrap_or(0.0);
            let p_tps = if p_ms > 0.0 {
                p_tok as f64 / (p_ms / 1000.0)
            } else {
                0.0
            };

            let g_tok = data.get("eval_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let g_ms = data
                .get("eval_duration")
                .and_then(|v| v.as_f64())
                .map(|ns| ns / 1e6)
                .unwrap_or(total_ms);
            let g_tps = if g_ms > 0.0 {
                g_tok as f64 / (g_ms / 1000.0)
            } else {
                0.0
            };

            (p_tok, p_ms, p_tps, g_tok, g_ms, g_tps, None, None)
        } else {
            // OpenAI / llama-server (including speculative decoding / DFlash2 timings!)
            let p_tok = data
                .pointer("/timings/prompt_n")
                .or_else(|| data.pointer("/usage/prompt_tokens"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let p_ms = data
                .pointer("/timings/prompt_ms")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let p_tps = data
                .pointer("/timings/prompt_per_second")
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| if p_ms > 0.0 { p_tok as f64 / (p_ms / 1000.0) } else { 0.0 });

            let g_tok = data
                .pointer("/timings/predicted_n")
                .or_else(|| data.pointer("/usage/completion_tokens"))
                .and_then(|v| v.as_u64())
                .unwrap_or_else(|| (content.len() as u64 / 4).max(1));
            let g_ms = data
                .pointer("/timings/predicted_ms")
                .and_then(|v| v.as_f64())
                .unwrap_or(total_ms);
            let g_tps = data
                .pointer("/timings/predicted_per_second")
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| if g_ms > 0.0 { g_tok as f64 / (g_ms / 1000.0) } else { 0.0 });

            let draft = data
                .pointer("/timings/draft_n")
                .or_else(|| data.pointer("/usage/draft_tokens"))
                .and_then(|v| v.as_u64());
            let accepted = data
                .pointer("/timings/draft_n_accepted")
                .or_else(|| data.pointer("/usage/accepted_tokens"))
                .and_then(|v| v.as_u64());

            (p_tok, p_ms, p_tps, g_tok, g_ms, g_tps, draft, accepted)
        };

    let acceptance_pct = match (draft_tokens, accepted_tokens) {
        (Some(d), Some(a)) if d > 0 => Some((a as f64 / d as f64) * 100.0),
        _ => None,
    };

    let step_index = 0usize; // Assigned atomically when pushed to inner.steps

    let metric = StepMetric {
        step_index,
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        agent_role: role.to_string(),
        prompt_tokens,
        prompt_ms,
        prompt_tps,
        completion_tokens,
        gen_ms,
        gen_tps,
        total_ms,
        draft_tokens,
        accepted_tokens,
        acceptance_pct,
        tool_calls: Vec::new(),
        worker_trashed_tokens: None,
        content_preview: shorten(&content, 120),
    };

    Ok((msg_obj, content, metric))
}

fn format_step_meta(m: &StepMetric) -> String {
    let acc = m
        .acceptance_pct
        .map(|p| format!("{p:.0}%"))
        .unwrap_or_else(|| "N/A".to_string());
    format!(
        "read: {} tok @ {:.1} tok/s | token: {} tok @ {:.1} tok/s | accept: {} | {:.0} ms",
        m.prompt_tokens, m.prompt_tps, m.completion_tokens, m.gen_tps, acc, m.total_ms
    )
}

fn run_main_loop(state: &Arc<DebugState>) {
    let (model_url, model_name, enable_thinking) = read_cfg(state);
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
        let (msg_obj, content, mut metric) = match call_model_with_metrics(
            state,
            "main",
            &model_url,
            &model_name,
            enable_thinking,
            &tools,
            &messages,
        ) {
            Ok(v) => v,
            Err(e) => {
                state.push_chat("assistant", format!("Model error: {e}"), None);
                return;
            }
        };

        let meta_str = format_step_meta(&metric);
        let calls = extract_native_tool_calls(&msg_obj);
        if !calls.is_empty() {
            messages.push(msg_obj.clone());
            for (call_id, tool_name, tool_args) in calls {
                let sig = format!("{tool_name}:{}", tool_args);
                let t_start = Instant::now();
                let (ok, out_str, err_str) = if last_call_sig.as_deref() == Some(sig.as_str()) {
                    (
                        false,
                        String::new(),
                        format!(
                            "DUPLICATE CALL: You already called {tool_name} with the same arguments. Do not repeat it — proceed to the next step or give your final answer."
                        ),
                    )
                } else if tool_name == "run_worker" {
                    last_call_sig = Some(sig);
                    let task = tool_args.get("task").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let ctx = tool_args.get("context").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let s = run_worker(state, &task, &ctx, &model_url, &model_name, enable_thinking);
                    (true, s, String::new())
                } else if tool_name == "api_help" {
                    last_call_sig = Some(sig);
                    let q = tool_args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                    (true, api_help::lookup(q), String::new())
                } else {
                    last_call_sig = Some(sig);
                    match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                        Ok(res) => (res.ok, res.result, res.error),
                        Err(e) => (false, String::new(), e),
                    }
                };
                let dur = t_start.elapsed().as_millis() as u64;
                let dur_label = if dur == 0 { "<1 ms".to_string() } else { format!("{dur} ms") };
                if tool_name != "run_worker" {
                    state.push_chat("tool", format!("[TOOL] {tool_name} ({dur_label})"), None);
                }
                metric.tool_calls.push(ToolCallMetric {
                    tool: tool_name.clone(),
                    ok,
                    duration_ms: dur,
                    result_chars: out_str.len(),
                    error: err_str.clone(),
                });
                let tool_content = if ok { out_str } else { format!("ERROR: {err_str}") };
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "name": tool_name,
                    "content": tool_content
                }));
            }
            push_step(state, metric);
            continue;
        }

        push_step(state, metric);
        state.push_chat("assistant", content, Some(meta_str));
        return;
    }

    state.push_chat("assistant", "Reached max main-thread steps (16).", None);
}

fn run_worker(
    state: &Arc<DebugState>,
    task: &str,
    context: &str,
    model_url: &str,
    model_name: &str,
    enable_thinking: bool,
) -> String {
    let short_task = shorten(task, 50);
    state.push_chat("tool", format!("[WORKER] {short_task}"), None);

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

    let mut tools_used = 0usize;
    let mut final_summary = String::new();
    let mut last_call_sig: Option<String> = None;

    for _step in 0..20 {
        let (msg_obj, content, mut metric) = match call_model_with_metrics(
            state,
            "worker",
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

        let calls = extract_native_tool_calls(&msg_obj);
        if !calls.is_empty() {
            worker_messages.push(msg_obj.clone());
            for (call_id, tool_name, tool_args) in calls {
                tools_used += 1;
                let sig = format!("{tool_name}:{}", tool_args);
                let t_start = Instant::now();
                let (ok, out_str, err_str) = if last_call_sig.as_deref() == Some(sig.as_str()) {
                    (
                        false,
                        String::new(),
                        format!(
                            "DUPLICATE CALL: You already called {tool_name} with the same arguments. Move to the next step or finish with a short summary."
                        ),
                    )
                } else if tool_name == "api_help" {
                    last_call_sig = Some(sig);
                    let q = tool_args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                    (true, api_help::lookup(q), String::new())
                } else {
                    last_call_sig = Some(sig);
                    match state.dispatch_tool(&tool_name, tool_args, Duration::from_secs(15)) {
                        Ok(res) => (res.ok, res.result, res.error),
                        Err(e) => (false, String::new(), e),
                    }
                };
                let dur = t_start.elapsed().as_millis() as u64;
                let dur_label = if dur == 0 { "<1 ms".to_string() } else { format!("{dur} ms") };
                state.push_chat("tool", format!("[WORKER TOOL] {tool_name} ({dur_label})"), None);
                metric.tool_calls.push(ToolCallMetric {
                    tool: tool_name.clone(),
                    ok,
                    duration_ms: dur,
                    result_chars: out_str.len(),
                    error: err_str.clone(),
                });
                let tool_content = if ok { out_str } else { format!("ERROR: {err_str}") };
                worker_messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "name": tool_name,
                    "content": tool_content
                }));
            }
            push_step(state, metric);
            continue;
        }

        worker_messages.push(json!({ "role": "assistant", "content": content }));
        let trashed_tok = (worker_messages.iter().map(|m| m.to_string().len()).sum::<usize>() / 4).max(1);
        metric.worker_trashed_tokens = Some(trashed_tok);
        push_step(state, metric);
        final_summary = content;
        break;
    }

    if final_summary.is_empty() {
        final_summary = format!("Worker done ({tools_used} tools).");
    }

    state.push_chat("tool", format!("[WORKER] Done ({tools_used} tools)"), None);
    shorten(&final_summary, 4000)
}

fn extract_native_tool_calls(msg_obj: &Value) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    let Some(calls) = msg_obj.get("tool_calls").and_then(|v| v.as_array()) else {
        return out;
    };
    for (idx, call) in calls.iter().enumerate() {
        let Some(func) = call.get("function") else { continue };
        let Some(name) = func.get("name").and_then(|v| v.as_str()) else { continue };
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

fn push_step(state: &DebugState, mut metric: StepMetric) {
    if let Ok(mut inner) = state.inner.lock() {
        metric.step_index = inner.steps.len() + 1;
        inner.steps.push(metric);
    }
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
