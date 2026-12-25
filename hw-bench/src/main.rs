mod cpu_bench;
mod estimator;
mod gpu_bench;
mod sys_info;

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};

fn print_help() {
    println!("hw-bench — Portable GPU/CPU/RAM benchmark for small AI models");
    println!();
    println!("Usage:");
    println!("  hw-bench.exe [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --quick            Run fewer iterations for a fast check");
    println!("  --list-adapters    List detected GPU adapters and exit");
    println!("  --adapter <INDEX>  Select a specific GPU adapter by index");
    println!("  --cpu-only         Skip GPU benchmarks");
    println!("  --no-pause         Exit immediately without waiting for Enter");
    println!("  --help             Show this help message");
}

fn tee_line(report: &mut String, line: &str) {
    println!("{line}");
    let _ = writeln!(report, "{line}");
}

fn pause_for_exit() {
    print!("\nPress Enter to exit...");
    let _ = io::stdout().flush();
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut quick = false;
    let mut list_only = false;
    let mut cpu_only = false;
    let mut no_pause = false;
    let mut adapter_idx: Option<usize> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--quick" => quick = true,
            "--list-adapters" => list_only = true,
            "--cpu-only" => cpu_only = true,
            "--no-pause" => no_pause = true,
            "--help" | "-h" => {
                print_help();
                return;
            }
            "--adapter" => {
                i += 1;
                if let Some(val) = args.get(i) {
                    match val.parse::<usize>() {
                        Ok(idx) => adapter_idx = Some(idx),
                        Err(_) => {
                            eprintln!("Invalid adapter index: {val}");
                            std::process::exit(1);
                        }
                    }
                } else {
                    eprintln!("--adapter requires an index");
                    std::process::exit(1);
                }
            }
            other => {
                eprintln!("Unknown argument: {other}");
                print_help();
                std::process::exit(1);
            }
        }
        i += 1;
    }

    let (_instance, adapters) = sys_info::enumerate_adapters();
    if list_only {
        sys_info::print_adapters(&adapters);
        return;
    }

    let mut report = String::new();

    tee_line(&mut report, "==================================================================");
    tee_line(&mut report, "  hw-bench: Small AI Compute Benchmark (Roblox Studio Harness)");
    tee_line(&mut report, "==================================================================");
    if quick {
        tee_line(&mut report, "Mode: --quick (reduced iterations)");
    }

    let sys = sys_info::collect_system_info();
    tee_line(&mut report, "");
    tee_line(&mut report, "System Info:");
    tee_line(&mut report, &format!("  CPU:            {}", sys.cpu_brand));
    tee_line(
        &mut report,
        &format!(
            "  Cores/Threads:  {} physical / {} logical",
            sys.physical_cores, sys.logical_cores
        ),
    );
    tee_line(
        &mut report,
        &format!(
            "  RAM:            {} MB total / {} MB available",
            sys.total_ram_mb, sys.available_ram_mb
        ),
    );

    println!();
    println!("[1/3] Running GPU benchmarks...");
    let _ = io::stdout().flush();

    let gpu_result = if cpu_only {
        tee_line(&mut report, "");
        tee_line(&mut report, "GPU benchmarks skipped (--cpu-only).");
        None
    } else if let Some((idx, adapter)) = sys_info::select_adapter(&adapters, adapter_idx) {
        let info = adapter.get_info();
        tee_line(&mut report, "");
        tee_line(
            &mut report,
            &format!(
                "Selected GPU [{idx}]: {} ({:?}, {:?})",
                info.name, info.backend, info.device_type
            ),
        );
        match gpu_bench::run_gpu_benchmarks(adapter, quick) {
            Ok(res) => {
                tee_line(&mut report, "");
                tee_line(&mut report, "GPU Results:");
                tee_line(
                    &mut report,
                    &format!("  Adapter:          {} ({}, {})", res.adapter_name, res.backend, res.device_type),
                );
                tee_line(
                    &mut report,
                    &format!(
                        "  GEMM Verify:      {}",
                        if res.gemm_verified { "PASS" } else { "FAIL" }
                    ),
                );
                tee_line(
                    &mut report,
                    &format!(
                        "  FP32 GEMM 1024:   {:.1} GFLOPS ({:.2} TFLOPS)",
                        res.fp32_gflops_1024,
                        res.fp32_gflops_1024 / 1000.0
                    ),
                );
                if let Some(g2048) = res.fp32_gflops_2048 {
                    tee_line(
                        &mut report,
                        &format!("  FP32 GEMM 2048:   {:.1} GFLOPS ({:.2} TFLOPS)", g2048, g2048 / 1000.0),
                    );
                }
                tee_line(&mut report, &format!("  VRAM Bandwidth:   {:.1} GB/s", res.vram_bandwidth_gbps));
                tee_line(&mut report, &format!("  PCIe Upload:      {:.2} GB/s", res.pcie_upload_gbps));
                tee_line(&mut report, &format!("  PCIe Download:    {:.2} GB/s", res.pcie_download_gbps));
                tee_line(
                    &mut report,
                    &format!("  Usable VRAM Probe: {} MB (capped at 4096 MB)", res.usable_vram_mb),
                );
                Some(res)
            }
            Err(e) => {
                tee_line(&mut report, &format!("GPU benchmark failed: {e}"));
                None
            }
        }
    } else {
        tee_line(&mut report, "");
        tee_line(&mut report, "No suitable GPU adapter found. Running CPU-only.");
        None
    };

    println!();
    println!("[2/3] Running CPU & RAM benchmarks...");
    let _ = io::stdout().flush();

    let cpu_result = cpu_bench::run_cpu_benchmarks(quick);
    tee_line(&mut report, "");
    tee_line(&mut report, "CPU & RAM Results:");
    tee_line(&mut report, &format!("  CPU FP32 GEMM:    {:.1} GFLOPS", cpu_result.fp32_gflops));
    tee_line(
        &mut report,
        &format!(
            "  Int8 MatVec:      {:.1} GOPS ({:.1} GB/s eff.)",
            cpu_result.int8_matvec_gops, cpu_result.int8_matvec_bw_gbps
        ),
    );
    tee_line(&mut report, &format!("  RAM Triad BW:     {:.1} GB/s", cpu_result.ram_bandwidth_gbps));

    println!();
    println!("[3/3] Calculating model projections...");
    let _ = io::stdout().flush();

    let projections = estimator::format_all_projections(gpu_result.as_ref(), &cpu_result);
    print!("{projections}");
    report.push_str(&projections);

    tee_line(&mut report, "");
    tee_line(
        &mut report,
        "Tip: Copy hw-bench.exe to your GTX 1050 Ti + i5-6600 PC and double-click it.",
    );

    if let Some(report_path) = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("hw-bench-report.txt")))
    {
        match fs::write(&report_path, &report) {
            Ok(()) => println!("\nReport saved to: {}", report_path.display()),
            Err(e) => eprintln!("\nCould not save report to {}: {e}", report_path.display()),
        }
    }

    if !no_pause {
        pause_for_exit();
    }
}
