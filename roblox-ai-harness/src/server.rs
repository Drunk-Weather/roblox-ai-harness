use crate::state::{AppState, LogLevel};
use serde_json::Value;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const FALLBACK_VULKAN_ZIP_URL: &str =
    "https://github.com/ggml-org/llama.cpp/releases/download/b13712/llama-b13712-bin-win-vulkan-x64.zip";
const FALLBACK_CUDA_ZIP_URL: &str =
    "https://github.com/ggml-org/llama.cpp/releases/download/b13712/llama-b13712-bin-win-cuda-12.4-x64.zip";
const FALLBACK_CUDART_ZIP_URL: &str =
    "https://github.com/ggml-org/llama.cpp/releases/download/b13712/cudart-llama-bin-win-cuda-12.4-x64.zip";
const DEFAULT_GGUF_FILENAME: &str = "LFM3-1.7B-Q4_K_M.gguf";
const DEFAULT_GGUF_URL: &str =
    "https://huggingface.co/LiquidAI/LFM3-1.7B-GGUF/resolve/main/LFM3-1.7B-Q4_K_M.gguf";
const SERVER_PORT: u16 = 8080;

pub fn data_root_dir() -> PathBuf {
    if let Some(profile) = env::var_os("USERPROFILE") {
        let dir = PathBuf::from(profile).join("Documents").join("RobloxAIDebug");
        if fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    let dir = PathBuf::from("RobloxAIDebug");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn server_dir() -> PathBuf {
    let dir = data_root_dir().join("server");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn models_dir() -> PathBuf {
    let dir = data_root_dir().join("models");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn logs_dir() -> PathBuf {
    let dir = data_root_dir().join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn has_nvidia_gpu() -> bool {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args(["--query-gpu=name", "--format=csv,noheader"]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd.output()
        .map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
        .unwrap_or(false)
}

pub fn start_builtin_server_async(state: Arc<AppState>) {
    thread::spawn(move || {
        match run_setup(&state) {
            Ok(msg) => state.push_log(LogLevel::Model, msg),
            Err(err) => state.push_log(LogLevel::Error, format!("Built-in server error: {err}")),
        }
    });
}

pub fn stop_server(state: &AppState) {
    if let Ok(mut inner) = state.inner.lock() {
        if let Some(mut child) = inner.server_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn run_setup(state: &Arc<AppState>) -> Result<String, String> {
    if is_server_healthy() {
        return Ok("Built-in llama-server already running on :8080".to_string());
    }

    let use_cuda = has_nvidia_gpu();
    let backend = if use_cuda { "CUDA" } else { "Vulkan" };
    let srv_dir = if use_cuda {
        let d = server_dir().join("cuda");
        let _ = fs::create_dir_all(&d);
        d
    } else {
        server_dir()
    };

    let exe_path = match find_llama_server(&srv_dir) {
        Some(p) => p,
        None => {
            if use_cuda {
                let (cuda_url, cudart_url) = resolve_latest_cuda_zip_urls()
                    .unwrap_or_else(|| (FALLBACK_CUDA_ZIP_URL.to_string(), FALLBACK_CUDART_ZIP_URL.to_string()));
                state.push_log(LogLevel::Info, "Downloading llama-server (CUDA 12.4)...");
                let z1 = srv_dir.join("llama-cuda.zip");
                download_file(state, "llama-server CUDA", &cuda_url, &z1)?;
                extract_zip(&z1, &srv_dir)?;
                let _ = fs::remove_file(&z1);
                let z2 = srv_dir.join("cudart.zip");
                download_file(state, "CUDA runtime", &cudart_url, &z2)?;
                extract_zip(&z2, &srv_dir)?;
                let _ = fs::remove_file(&z2);
            } else {
                let zip_url = resolve_latest_vulkan_zip_url()
                    .unwrap_or_else(|| FALLBACK_VULKAN_ZIP_URL.to_string());
                state.push_log(LogLevel::Info, "Downloading llama-server (Vulkan)...");
                let z = srv_dir.join("llama-vulkan.zip");
                download_file(state, "llama-server Vulkan", &zip_url, &z)?;
                extract_zip(&z, &srv_dir)?;
                let _ = fs::remove_file(&z);
            }
            find_llama_server(&srv_dir)
                .ok_or_else(|| "llama-server.exe not found after extract".to_string())?
        }
    };

    let mdl_path = models_dir().join(DEFAULT_GGUF_FILENAME);
    if fs::metadata(&mdl_path).map(|m| m.len() < 100 * 1024 * 1024).unwrap_or(true) {
        state.push_log(LogLevel::Info, format!("Downloading {DEFAULT_GGUF_FILENAME}..."));
        download_file(state, "LFM3-1.7B-Q4_K_M", DEFAULT_GGUF_URL, &mdl_path)?;
    }

    let log_file = logs_dir().join("llama-server.log");
    let stdout = File::create(&log_file).map_err(|e| format!("Log create failed: {e}"))?;
    let stderr = stdout.try_clone().map_err(|e| format!("Log clone failed: {e}"))?;

    let mut args = vec![
        "-m".to_string(),
        mdl_path.to_string_lossy().to_string(),
        "-fa".to_string(),
        "on".to_string(),
        "--host".to_string(),
        "127.0.0.1".to_string(),
        "--port".to_string(),
        SERVER_PORT.to_string(),
        "-ngl".to_string(),
        "99".to_string(),
        "-c".to_string(),
        "32768".to_string(),
        "-ctk".to_string(),
        "q8_0".to_string(),
        "-ctv".to_string(),
        "q8_0".to_string(),
        "--jinja".to_string(),
    ];

    let lora_tag = if let Some(lora_path) = find_lora_adapter(&models_dir()) {
        let name = lora_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        args.push("--lora".to_string());
        args.push(lora_path.to_string_lossy().to_string());
        format!(" + LoRA {name}")
    } else {
        String::new()
    };

    state.push_log(LogLevel::Info, format!("Starting built-in llama-server ({backend}){lora_tag}..."));
    let mut cmd = Command::new(&exe_path);
    cmd.args(&args)
        .current_dir(exe_path.parent().unwrap_or(&srv_dir))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);

    let child = cmd.spawn().map_err(|e| format!("Spawn failed: {e}"))?;
    state.inner.lock().unwrap().server_child = Some(child);

    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(90) {
        if is_server_healthy() {
            return Ok(format!("Ready: {DEFAULT_GGUF_FILENAME}{lora_tag} ({backend})"));
        }
        let exited = {
            let mut inner = state.inner.lock().unwrap();
            inner
                .server_child
                .as_mut()
                .map(|c| matches!(c.try_wait(), Ok(Some(_))))
                .unwrap_or(false)
        };
        if exited {
            return Err("llama-server exited early — check Documents\\RobloxAIDebug\\logs\\llama-server.log".to_string());
        }
        thread::sleep(Duration::from_millis(400));
    }
    Err("Timed out waiting for llama-server".to_string())
}

fn is_server_healthy() -> bool {
    ureq::get(&format!("http://127.0.0.1:{SERVER_PORT}/health"))
        .timeout(Duration::from_secs(2))
        .call()
        .map(|r| r.status() == 200)
        .unwrap_or(false)
}

fn resolve_latest_cuda_zip_urls() -> Option<(String, String)> {
    let resp = ureq::get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
        .set("User-Agent", "roblox-ai-harness")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let rels: Value = resp.into_json().ok()?;
    for rel in rels.as_array()? {
        let (mut l, mut c) = (None, None);
        if let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) {
            for a in assets {
                let name = a.get("name").and_then(|s| s.as_str()).unwrap_or("");
                let url = a.get("browser_download_url").and_then(|s| s.as_str()).unwrap_or("");
                if name.contains("bin-win-cuda-12.4-x64.zip") && name.starts_with("llama-") {
                    l = Some(url.to_string());
                } else if name.contains("cudart-llama-bin-win-cuda-12.4-x64.zip") {
                    c = Some(url.to_string());
                }
            }
        }
        if let (Some(l), Some(c)) = (l, c) {
            return Some((l, c));
        }
    }
    None
}

fn resolve_latest_vulkan_zip_url() -> Option<String> {
    let resp = ureq::get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
        .set("User-Agent", "roblox-ai-harness")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let rels: Value = resp.into_json().ok()?;
    for rel in rels.as_array()? {
        if let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) {
            for a in assets {
                let name = a.get("name").and_then(|s| s.as_str()).unwrap_or("");
                if name.contains("bin-win-vulkan-x64.zip") {
                    if let Some(url) = a.get("browser_download_url").and_then(|s| s.as_str()) {
                        return Some(url.to_string());
                    }
                }
            }
        }
    }
    None
}

fn find_lora_adapter(dir: &Path) -> Option<PathBuf> {
    let mut matches: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                if n.ends_with(".gguf") && n.contains("lora") {
                    let mtime = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    matches.push((mtime, p));
                }
            }
        }
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    matches.into_iter().next().map(|(_, p)| p)
}

fn find_llama_server(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("llama-server.exe");
    if direct.exists() {
        return Some(direct);
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let nested = p.join("llama-server.exe");
                if nested.exists() {
                    return Some(nested);
                }
            }
        }
    }
    None
}

fn download_file(state: &AppState, label: &str, url: &str, dest: &Path) -> Result<(), String> {
    let part = dest.with_extension("part");
    let resp = ureq::get(url)
        .set("User-Agent", "roblox-ai-harness")
        .timeout(Duration::from_secs(3600))
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let total: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = File::create(&part).map_err(|e| format!("Temp file failed: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    let mut last_pct = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Read failed: {e}"))?;
        if n == 0 { break; }
        file.write_all(&buf[..n]).map_err(|e| format!("Write failed: {e}"))?;
        done += n as u64;
        if total > 0 {
            let pct = done * 100 / total;
            if pct >= last_pct + 20 {
                last_pct = pct;
                state.push_log(LogLevel::Info, format!("Downloading {label}: {pct}%"));
            }
        }
    }
    file.flush().map_err(|e| format!("Flush failed: {e}"))?;
    drop(file);
    fs::rename(&part, dest).map_err(|e| format!("Rename failed: {e}"))?;
    Ok(())
}

fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let script = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        zip_path.to_string_lossy().replace('\'', "''"),
        dest_dir.to_string_lossy().replace('\'', "''")
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd.output().map_err(|e| format!("Expand-Archive failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(())
}
