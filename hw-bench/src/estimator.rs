use crate::cpu_bench::CpuBenchResult;
use crate::gpu_bench::GpuBenchResult;
use std::fmt::Write as _;

struct ModelTier {
    name: &'static str,
    params_b: f64,
    notes: &'static str,
}

const TIERS: &[ModelTier] = &[
    ModelTier {
        name: "50M",
        params_b: 0.050,
        notes: "Ultra-fast custom harness router / micro-coder",
    },
    ModelTier {
        name: "135M",
        params_b: 0.135,
        notes: "Great tiny Luau tool-caller / scratch train",
    },
    ModelTier {
        name: "360M",
        params_b: 0.360,
        notes: "Sweet spot for single-harness Roblox agent",
    },
    ModelTier {
        name: "500M",
        params_b: 0.500,
        notes: "Strong fine-tune (e.g. Qwen2.5-0.5B class)",
    },
    ModelTier {
        name: "1.5B",
        params_b: 1.500,
        notes: "Strongest Q4 inference / QLoRA fit in 4 GB",
    },
    ModelTier {
        name: "3B",
        params_b: 3.000,
        notes: "Tight in 4 GB Q4; CPU+GPU offload likely",
    },
];

pub fn format_projection_table(
    out: &mut String,
    title: &str,
    gpu_fp32_gflops: f64,
    gpu_vram_bw_gbps: f64,
    cpu_ram_bw_gbps: f64,
    vram_budget_gb: f64,
) {
    let _ = writeln!(out);
    let _ = writeln!(out, "=== {title} ===");
    let _ = writeln!(
        out,
        "{:<7} {:>9} {:>10} {:>10} {:>11} {:>11} {:>12}",
        "Model", "Q4 VRAM", "Train VRAM", "4GB Fit?", "GPU Inf", "CPU Inf", "GPU Train"
    );
    let _ = writeln!(
        out,
        "{:<7} {:>9} {:>10} {:>10} {:>11} {:>11} {:>12}",
        "Size", "(GB)", "(Full/LoRA)", "", "(Q4 tok/s)", "(Q4 tok/s)", "(tok/s)*"
    );
    let _ = writeln!(out, "{}", "-".repeat(78));

    for t in TIERS {
        let q4_bytes_gb = t.params_b * 0.56;
        let q4_vram_gb = q4_bytes_gb + 0.35; // weights + small KV cache & runtime overhead
        // Full FP32 AdamW ≈ 16 bytes/param; QLoRA ≈ q4 + 0.8 GB activations/adapters
        let qlora_vram_gb = q4_bytes_gb + 0.85 + t.params_b * 0.25;

        let fit_status = if qlora_vram_gb <= vram_budget_gb - 0.3 {
            "Yes"
        } else if q4_vram_gb <= vram_budget_gb - 0.4 {
            "Inf-Only"
        } else if q4_vram_gb <= vram_budget_gb {
            "Tight"
        } else {
            "Offload"
        };

        let gpu_inf_tps = (gpu_vram_bw_gbps * 0.70) / q4_bytes_gb;
        let cpu_inf_tps = (cpu_ram_bw_gbps * 0.65) / q4_bytes_gb;
        // 6 * N FLOPs/token for fwd+bwd, ~35% MFU for small-batch consumer FP32
        let gpu_train_tps = (gpu_fp32_gflops * 0.35) / (6.0 * t.params_b);

        let _ = writeln!(
            out,
            "{:<7} {:>8.2}G {:>9.2}G {:>10} {:>9.1}/s {:>9.1}/s {:>10.0}/s",
            t.name, q4_vram_gb, qlora_vram_gb, fit_status, gpu_inf_tps, cpu_inf_tps, gpu_train_tps
        );
    }

    let _ = writeln!(out, "{}", "-".repeat(78));
    let _ = writeln!(out, "* GPU Train assumes FP32 fwd+bwd (~6N FLOPs/tok, ~35% MFU).");
    let _ = writeln!(
        out,
        "  At 100 tok/s, 1M tokens takes ~2.8 hours. 10M tokens takes ~28 hours."
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "Model notes:");
    for t in TIERS {
        let _ = writeln!(out, "  - {:<5}: {}", t.name, t.notes);
    }
}

pub fn format_all_projections(gpu: Option<&GpuBenchResult>, cpu: &CpuBenchResult) -> String {
    let mut out = String::new();
    if let Some(g) = gpu {
        let best_fp32 = g
            .fp32_gflops_2048
            .unwrap_or(g.fp32_gflops_1024)
            .max(g.fp32_gflops_1024);

        format_projection_table(
            &mut out,
            &format!("Projected Roblox Studio Model Speeds (This PC: {})", g.adapter_name),
            best_fp32,
            g.vram_bandwidth_gbps,
            cpu.ram_bandwidth_gbps,
            4.0, // Compare against the 4 GB VRAM target constraint
        );

        let is_1050ti = g.adapter_name.to_lowercase().contains("1050");
        if !is_1050ti {
            let _ = writeln!(out);
            let _ = writeln!(out, "NOTE: Current GPU is not a GTX 1050 Ti.");
            let _ = writeln!(
                out,
                "      Copy hw-bench.exe to your 1050 Ti + i5-6600 PC for real numbers."
            );
            format_projection_table(
                &mut out,
                "Reference Estimate: GTX 1050 Ti (4 GB) + i5-6600 (DDR4)",
                1850.0, // Typical effective FP32 GFLOPS on Pascal GP107 (no Tensor Cores / no fast FP16)
                95.0,   // Typical effective VRAM BW (112 GB/s theoretical)
                25.0,   // Typical dual-channel DDR4-2133/2400 STREAM triad BW
                4.0,
            );
        }
    } else {
        format_projection_table(
            &mut out,
            "Projected Roblox Studio Model Speeds (CPU-Only Run)",
            0.0,
            0.0,
            cpu.ram_bandwidth_gbps,
            4.0,
        );
    }
    out
}
