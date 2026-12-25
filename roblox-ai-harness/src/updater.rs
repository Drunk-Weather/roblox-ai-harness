use crate::state::{AppState, LogLevel};
use serde_json::Value;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const APP_VERSION: &str = "0.1.0";
pub const GITHUB_REPO: &str = "Drunk-Weather/roblox-ai-harness";

pub fn start_update_checker(state: Arc<AppState>) {
    thread::spawn(move || {
        loop {
            check_once(&state);
            thread::sleep(Duration::from_secs(60));
        }
    });
}

fn check_once(state: &Arc<AppState>) {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let resp = match ureq::get(&url)
        .set("User-Agent", "roblox-ai-harness")
        .timeout(Duration::from_secs(8))
        .call()
    {
        Ok(r) => r,
        Err(_) => return, // Quietly ignore when no release published yet or offline
    };

    let Ok(data) = resp.into_json::<Value>() else {
        return;
    };
    let Some(tag) = data.get("tag_name").and_then(|v| v.as_str()) else {
        return;
    };
    let remote = tag.trim_start_matches('v');
    if remote != APP_VERSION && !remote.is_empty() {
        let html_url = data
            .get("html_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("https://github.com/{GITHUB_REPO}/releases"));
        let mut inner = state.inner.lock().unwrap();
        let first_time = inner.available_update.is_none();
        inner.available_update = Some((tag.to_string(), html_url));
        drop(inner);
        if first_time {
            state.push_log(LogLevel::Info, format!("Update available on GitHub: {tag}"));
        }
    }
}
