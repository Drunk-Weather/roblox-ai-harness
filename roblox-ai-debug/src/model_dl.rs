use crate::state::DebugState;
use crate::telemetry::{append_app_log, logs_dir, models_dir, server_dir};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const FALLBACK_TAG: &str = "b13712";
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

fn has_nvidia_gpu() -> bool {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args(["--query-gpu=name", "--format=csv,noheader"]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd.output()
        .map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
        .unwrap_or(false)
}

fn set_status(state: &DebugState, msg: impl Into<String>) {
    if let Ok(mut inner) = state.inner.lock() {
        inner.model_status = Some(msg.into());
    }
}

pub fn ensure_model_async(state: Arc<DebugState>) {
    {
        let mut inner = state.inner.lock().unwrap();
        if inner.model_pulling {
            return;
        }
        inner.model_pulling = true;
        inner.model_status = Some("Checking built-in server & model...".to_string());
    }

    thread::spawn(move || {
        let res = run_setup(&state);
        let mut inner = state.inner.lock().unwrap();
        inner.model_pulling = false;
        match res {
            Ok(msg) => {
                append_app_log(&msg);
                inner.model_status = Some(msg);
            }
            Err(err) => {
                append_app_log(&format!("Setup error: {err}"));
                inner.model_status = Some(format!("Setup error: {err}"));
            }
        }
    });
}

pub fn stop_server(state: &DebugState) {
    if let Ok(mut inner) = state.inner.lock() {
        if let Some(mut child) = inner.server_child.take() {
            append_app_log("Stopping built-in llama-server...");
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn run_setup(state: &Arc<DebugState>) -> Result<String, String> {
    // 1. Reuse if already running on localhost:8080
    if is_server_healthy() {
        return Ok("Ready: llama-server (already running)".to_string());
    }

    // 2. Ensure llama-server.exe exists (CUDA 12.4 on NVIDIA GPUs, Vulkan on AMD/Intel)
    let use_cuda = has_nvidia_gpu();
    let backend_name = if use_cuda { "CUDA" } else { "Vulkan" };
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
                append_app_log(&format!("NVIDIA GPU detected — downloading CUDA llama-server from {cuda_url}"));
                let cuda_zip = srv_dir.join("llama-cuda.zip");
                download_file(state, "Downloading llama-server (CUDA)", &cuda_url, &cuda_zip)?;
                set_status(state, "Extracting llama-server (CUDA)...");
                extract_zip(&cuda_zip, &srv_dir)?;
                let _ = fs::remove_file(&cuda_zip);

                let cudart_zip = srv_dir.join("cudart.zip");
                download_file(state, "Downloading CUDA runtime", &cudart_url, &cudart_zip)?;
                set_status(state, "Extracting CUDA runtime...");
                extract_zip(&cudart_zip, &srv_dir)?;
                let _ = fs::remove_file(&cudart_zip);
            } else {
                let zip_url = resolve_latest_vulkan_zip_url().unwrap_or_else(|| FALLBACK_VULKAN_ZIP_URL.to_string());
                append_app_log(&format!("Downloading Vulkan llama-server from {zip_url}"));
                let zip_path = srv_dir.join("llama-vulkan.zip");
                download_file(state, "Downloading llama-server (Vulkan)", &zip_url, &zip_path)?;
                set_status(state, "Extracting llama-server (Vulkan)...");
                extract_zip(&zip_path, &srv_dir)?;
                let _ = fs::remove_file(&zip_path);
            }
            find_llama_server(&srv_dir)
                .ok_or_else(|| "llama-server.exe not found after extracting archive".to_string())?
        }
    };

    // 3. Ensure GGUF model exists in Documents\RobloxAIDebug\models
    let mdl_path = models_dir().join(DEFAULT_GGUF_FILENAME);
    let needs_model = match fs::metadata(&mdl_path) {
        Ok(meta) => meta.len() < 100 * 1024 * 1024,
        Err(_) => true,
    };
    if needs_model {
        append_app_log(&format!("Downloading model {DEFAULT_GGUF_FILENAME} from {DEFAULT_GGUF_URL}"));
        download_file(state, "Downloading LFM3-1.7B", DEFAULT_GGUF_URL, &mdl_path)?;
    }

    // 4. Launch llama-server.exe hidden
    set_status(state, format!("Starting llama-server ({backend_name})..."));
    let log_file = logs_dir().join("llama-server.log");
    let stdout = File::create(&log_file).map_err(|e| format!("Create server log failed: {e}"))?;
    let stderr = stdout
        .try_clone()
        .map_err(|e| format!("Clone server log failed: {e}"))?;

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

    let lora_opt = find_lora_adapter(&models_dir());
    let lora_tag = if let Some(lora_path) = &lora_opt {
        let name = lora_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        append_app_log(&format!("Auto-detected LoRA adapter: {}", lora_path.display()));
        args.push("--lora".to_string());
        args.push(lora_path.to_string_lossy().to_string());
        format!(" + LoRA {name}")
    } else {
        String::new()
    };

    let mut cmd = Command::new(&exe_path);
    cmd.args(&args)
    .current_dir(exe_path.parent().unwrap_or(&srv_dir))
    .stdout(Stdio::from(stdout))
    .stderr(Stdio::from(stderr));

    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch llama-server.exe: {e}"))?;

    {
        let mut inner = state.inner.lock().unwrap();
        inner.server_child = Some(child);
    }

    // 5. Wait for /health
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(90) {
        if is_server_healthy() {
            return Ok(format!("Ready: {DEFAULT_GGUF_FILENAME}{lora_tag} ({backend_name})"));
        }
        // Bail early if child exited
        let exited = {
            let mut inner = state.inner.lock().unwrap();
            if let Some(child) = inner.server_child.as_mut() {
                matches!(child.try_wait(), Ok(Some(_)))
            } else {
                false
            }
        };
        if exited {
            return Err("llama-server exited early — check logs\\llama-server.log".to_string());
        }
        thread::sleep(Duration::from_millis(400));
    }

    Err("Timed out waiting for llama-server — check logs\\llama-server.log".to_string())
}

fn is_server_healthy() -> bool {
    let url = format!("http://127.0.0.1:{SERVER_PORT}/health");
    ureq::get(&url)
        .timeout(Duration::from_secs(2))
        .call()
        .map(|r| r.status() == 200)
        .unwrap_or(false)
}

fn resolve_latest_cuda_zip_urls() -> Option<(String, String)> {
    let resp = ureq::get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
        .set("User-Agent", "roblox-ai-debug")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let rels: Value = resp.into_json().ok()?;
    for rel in rels.as_array()? {
        let mut llama_url: Option<String> = None;
        let mut cudart_url: Option<String> = None;
        if let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) {
            for asset in assets {
                let name = asset.get("name").and_then(|s| s.as_str()).unwrap_or("");
                let url = asset.get("browser_download_url").and_then(|s| s.as_str()).unwrap_or("");
                if name.contains("bin-win-cuda-12.4-x64.zip") && name.starts_with("llama-") {
                    llama_url = Some(url.to_string());
                } else if name.contains("cudart-llama-bin-win-cuda-12.4-x64.zip") {
                    cudart_url = Some(url.to_string());
                }
            }
        }
        if let (Some(l), Some(c)) = (llama_url, cudart_url) {
            return Some((l, c));
        }
    }
    let _ = FALLBACK_TAG;
    None
}

fn resolve_latest_vulkan_zip_url() -> Option<String> {
    let resp = ureq::get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
        .set("User-Agent", "roblox-ai-debug")
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let rels: Value = resp.into_json().ok()?;
    for rel in rels.as_array()? {
        if let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) {
            for asset in assets {
                let name = asset.get("name").and_then(|s| s.as_str()).unwrap_or("");
                if name.contains("bin-win-vulkan-x64.zip") {
                    if let Some(url) = asset.get("browser_download_url").and_then(|s| s.as_str()) {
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
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if name.ends_with(".gguf") && name.contains("lora") {
                    let mtime = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH);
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
        for entry in entries.flatten() {
            let p = entry.path();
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

fn download_file(state: &DebugState, label: &str, url: &str, dest: &Path) -> Result<(), String> {
    let part = dest.with_extension("part");
    let resp = ureq::get(url)
        .set("User-Agent", "roblox-ai-debug")
        .timeout(Duration::from_secs(3600))
        .call()
        .map_err(|e| format!("Download failed ({url}): {e}"))?;

    let total: u64 = resp
        .header("Content-Length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let mut file = File::create(&part).map_err(|e| format!("Create temp file failed: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_ui = Instant::now();

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Read stream failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Write failed: {e}"))?;
        downloaded += n as u64;

        if last_ui.elapsed() >= Duration::from_millis(200) {
            last_ui = Instant::now();
            if total > 0 {
                let pct = (downloaded as f64 / total as f64) * 100.0;
                let d_mb = downloaded as f64 / (1024.0 * 1024.0);
                let t_mb = total as f64 / (1024.0 * 1024.0);
                set_status(state, format!("{label}: {pct:.0}% ({d_mb:.0}/{t_mb:.0} MB)"));
            } else {
                let d_mb = downloaded as f64 / (1024.0 * 1024.0);
                set_status(state, format!("{label}: {d_mb:.0} MB"));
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

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run PowerShell Expand-Archive: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Extract failed: {stderr}"));
    }
    Ok(())
}
