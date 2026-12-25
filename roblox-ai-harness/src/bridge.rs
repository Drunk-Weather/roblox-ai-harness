use crate::agent;
use crate::state::{AppState, LogLevel, ToolResult};
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Instant;
use tiny_http::{Header, Method, Response, Server, StatusCode};

#[derive(Deserialize)]
struct PollRequest {
    place_name: Option<String>,
    place_id: Option<i64>,
    last_version: Option<u64>,
}

#[derive(Deserialize)]
struct ChatSendRequest {
    text: String,
}

pub fn start_bridge_server(state: Arc<AppState>) {
    let port = state.bridge_port;

    let st4 = Arc::clone(&state);
    let addr4 = format!("127.0.0.1:{port}");
    thread::spawn(move || {
        let server = match Server::http(&addr4) {
            Ok(s) => s,
            Err(e) => {
                st4.push_log(LogLevel::Error, format!("Bridge failed to bind {addr4}: {e}"));
                return;
            }
        };
        for request in server.incoming_requests() {
            handle_request(&st4, request);
        }
    });

    let st6 = Arc::clone(&state);
    let addr6 = format!("[::1]:{port}");
    thread::spawn(move || {
        let Ok(server) = Server::http(&addr6) else {
            return;
        };
        for request in server.incoming_requests() {
            handle_request(&st6, request);
        }
    });
}

fn handle_request(state: &Arc<AppState>, mut request: tiny_http::Request) {
    if !state.bridge_running.load(Ordering::Relaxed) {
        let resp = json_response(503, json!({ "error": "bridge paused" }));
        let _ = request.respond(resp);
        return;
    }

    let method = request.method().clone();
    let url = request.url().to_string();

    match (method, url.as_str()) {
        (Method::Get, "/health") => {
            let resp = json_response(200, json!({ "ok": true, "app": "roblox-ai-harness" }));
            let _ = request.respond(resp);
        }

        (Method::Post, "/studio/poll") => {
            let body = read_body(&mut request);
            let req: PollRequest = serde_json::from_str(&body).unwrap_or(PollRequest {
                place_name: None,
                place_id: None,
                last_version: None,
            });

            let (pending, chat_version, busy, model_name, messages) = {
                let mut inner = state.inner.lock().unwrap();
                let was_connected = inner
                    .last_studio_poll
                    .map(|t| t.elapsed().as_secs() < 4)
                    .unwrap_or(false);
                inner.last_studio_poll = Some(Instant::now());

                if let Some(name) = req.place_name {
                    if !name.is_empty() {
                        inner.place_name = name;
                    }
                }
                if let Some(id) = req.place_id {
                    inner.place_id = id;
                }
                if !was_connected {
                    let pname = inner.place_name.clone();
                    drop(inner);
                    state.push_log(
                        LogLevel::Studio,
                        format!("Studio plugin connected (Place: {pname})"),
                    );
                    inner = state.inner.lock().unwrap();
                }

                let pending = inner.pending_tool.take();
                let include_msgs = req.last_version.unwrap_or(0) != inner.chat_version;
                let msgs = if include_msgs {
                    Some(inner.chat_messages.clone())
                } else {
                    None
                };
                (
                    pending,
                    inner.chat_version,
                    inner.chat_busy,
                    inner.model_name.clone(),
                    msgs,
                )
            };

            let mut payload = json!({
                "pending_tool": pending,
                "chat_version": chat_version,
                "busy": busy,
                "model_name": model_name,
            });
            if let Some(msgs) = messages {
                payload["messages"] = json!(msgs);
            }
            let _ = request.respond(json_response(200, payload));
        }

        (Method::Post, "/studio/tool_result") => {
            let body = read_body(&mut request);
            match serde_json::from_str::<ToolResult>(&body) {
                Ok(res) => {
                    state.deliver_tool_result(res);
                    let _ = request.respond(json_response(200, json!({ "ok": true })));
                }
                Err(e) => {
                    let _ = request.respond(json_response(
                        400,
                        json!({ "ok": false, "error": e.to_string() }),
                    ));
                }
            }
        }

        (Method::Post, "/chat/send") => {
            let body = read_body(&mut request);
            match serde_json::from_str::<ChatSendRequest>(&body) {
                Ok(req) => {
                    let text = req.text.trim().to_string();
                    if !text.is_empty() {
                        let already_busy = {
                            let inner = state.inner.lock().unwrap();
                            inner.chat_busy
                        };
                        if !already_busy {
                            state.push_chat("user", text.clone());
                            let st = Arc::clone(state);
                            thread::spawn(move || {
                                agent::run_turn(st, text);
                            });
                        }
                    }
                    let _ = request.respond(json_response(200, json!({ "ok": true })));
                }
                Err(e) => {
                    let _ = request.respond(json_response(
                        400,
                        json!({ "ok": false, "error": e.to_string() }),
                    ));
                }
            }
        }

        (Method::Post, "/chat/clear") => {
            if let Ok(mut inner) = state.inner.lock() {
                inner.chat_messages.clear();
                inner.chat_version += 1;
            }
            state.push_log(LogLevel::Info, "Studio chat cleared");
            let _ = request.respond(json_response(200, json!({ "ok": true })));
        }

        _ => {
            let _ = request.respond(json_response(404, json!({ "error": "not found" })));
        }
    }
}

fn read_body(req: &mut tiny_http::Request) -> String {
    let mut buf = String::new();
    let _ = req.as_reader().read_to_string(&mut buf);
    buf
}

fn json_response(status: u16, value: serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    let header = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    Response::from_data(body)
        .with_status_code(StatusCode(status))
        .with_header(header)
}
