use crate::state::{DebugState, ToolResult};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use std::thread;
use std::time::Instant;
use tiny_http::{Header, Method, Response, Server, StatusCode};

#[derive(Deserialize)]
struct PollRequest {
    place_name: Option<String>,
}

pub fn start_bridge_server(state: Arc<DebugState>) {
    let port = state.bridge_port;

    let st4 = Arc::clone(&state);
    let addr4 = format!("127.0.0.1:{port}");
    thread::spawn(move || {
        let Ok(server) = Server::http(&addr4) else {
            return;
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

fn handle_request(state: &Arc<DebugState>, mut request: tiny_http::Request) {
    let method = request.method().clone();
    let url = request.url().to_string();

    match (method, url.as_str()) {
        (Method::Get, "/health") => {
            let _ = request.respond(json_response(200, json!({ "ok": true, "app": "roblox-ai-debug" })));
        }
        (Method::Post, "/studio/poll") => {
            let body = read_body(&mut request);
            let req: PollRequest = serde_json::from_str(&body).unwrap_or(PollRequest { place_name: None });
            let pending = {
                let mut inner = state.inner.lock().unwrap();
                inner.last_studio_poll = Some(Instant::now());
                if let Some(name) = req.place_name {
                    if !name.is_empty() {
                        inner.place_name = name;
                    }
                }
                inner.pending_tool.take()
            };
            let _ = request.respond(json_response(
                200,
                json!({
                    "pending_tool": pending,
                    "chat_version": 0,
                    "busy": false,
                    "model_name": "debug"
                }),
            ));
        }
        (Method::Post, "/studio/tool_result") => {
            let body = read_body(&mut request);
            match serde_json::from_str::<ToolResult>(&body) {
                Ok(res) => {
                    state.deliver_tool_result(res);
                    let _ = request.respond(json_response(200, json!({ "ok": true })));
                }
                Err(e) => {
                    let _ = request.respond(json_response(400, json!({ "ok": false, "error": e.to_string() })));
                }
            }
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
