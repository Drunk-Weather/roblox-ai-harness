# Roblox AI Harness

A single-`.exe` **Warm Amber Workbench** AI harness for **Roblox Studio** designed to run locally on a **4 GB VRAM GPU** (tested on GTX 1050 Ti 4 GB + i5-6600 + 32 GB RAM).

## Components
- **`roblox-ai-harness/`** — Single-`.exe` desktop dashboard with Live Logs, Windows System Tray support, **60s GitHub auto-update checker**, and an embedded auto-installed Studio plugin (`RobloxAIHarness.lua`) featuring:
  - Dockable Warm Amber **Chat Panel** inside Roblox Studio
  - **Markdown rendering** (code/tree cards, bold, headings, inline `` `code` ``)
  - **Clickable `Open <script>` / `Select <folder>` pills** in chat
  - **`@` file/script autocomplete** with full slash paths
  - **Main + Ephemeral Worker (`run_worker`)** architecture to keep main context tiny
  - **13 frozen Roblox Studio tools** with automatic `loadstring` Luau syntax checks inside `write_script` / `edit_script`
- **`roblox-ai-debug/`** — Self-contained chat-only telemetry harness (auto-downloads `llama-server` **CUDA 12.4** on NVIDIA GPUs or **Vulkan** on AMD/Intel + `LFM3-1.7B-Q4_K_M.gguf` into `Documents\RobloxAIDebug\`, built-in Mock Studio, live `READ` / `TOKEN` / `ACCEPT` telemetry, auto-saved session reports).
- **`hw-bench/`** — Standalone GPU/CPU/RAM benchmark for sizing small AI models.
- **`training/`** — Frozen Harness v1.0 LoRA dataset generator (`generate_dataset.py`), seed dataset (`roblox_harness_v1.jsonl`), and Google Colab notebook (`train_lfm3_roblox_colab.ipynb`).
