use rayon::prelude::*;
use std::hint::black_box;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct CpuBenchResult {
    pub fp32_gflops: f64,
    pub int8_matvec_gops: f64,
    pub int8_matvec_bw_gbps: f64,
    pub ram_bandwidth_gbps: f64,
}

pub fn run_cpu_benchmarks(quick: bool) -> CpuBenchResult {
    let gemm_n = if quick { 512 } else { 768 };
    let fp32_gflops = bench_cpu_gemm(gemm_n);

    let mv_iters = if quick { 10 } else { 40 };
    let (int8_matvec_gops, int8_matvec_bw_gbps) = bench_int8_matvec(4096, 4096, mv_iters);

    let ram_iters = if quick { 4 } else { 10 };
    let ram_bandwidth_gbps = bench_ram_triad(64 * 1024 * 1024 / 4, ram_iters);

    CpuBenchResult {
        fp32_gflops,
        int8_matvec_gops,
        int8_matvec_bw_gbps,
        ram_bandwidth_gbps,
    }
}

fn bench_cpu_gemm(n: usize) -> f64 {
    let mut a = vec![0.0f32; n * n];
    let mut b = vec![0.0f32; n * n];
    let mut c = vec![0.0f32; n * n];

    for i in 0..(n * n) {
        a[i] = ((i % 97) as f32 - 48.0) * 0.01;
        b[i] = ((i % 89) as f32 - 44.0) * 0.01;
    }

    // Warmup one row chunk? No, just run timed once or twice
    let start = Instant::now();
    c.par_chunks_mut(n).enumerate().for_each(|(i, c_row)| {
        let a_row = &a[i * n..(i + 1) * n];
        for k in 0..n {
            let aik = a_row[k];
            let b_row = &b[k * n..(k + 1) * n];
            for j in 0..n {
                c_row[j] += aik * b_row[j];
            }
        }
    });
    let elapsed = start.elapsed().as_secs_f64();

    let checksum: f32 = c.iter().step_by(n + 1).sum();
    black_box(checksum);

    let flops = 2.0 * (n as f64).powi(3);
    flops / elapsed / 1e9
}

fn bench_int8_matvec(rows: usize, cols: usize, iters: usize) -> (f64, f64) {
    let weights: Vec<i8> = (0..(rows * cols))
        .map(|i| ((i % 251) as i32 - 125) as i8)
        .collect();
    let scales: Vec<f32> = (0..rows).map(|r| 0.001 + (r % 17) as f32 * 0.0001).collect();
    let x: Vec<f32> = (0..cols).map(|c| ((c % 61) as f32 - 30.0) * 0.01).collect();
    let mut y = vec![0.0f32; rows];

    // Warmup
    y.par_iter_mut().enumerate().for_each(|(r, out)| {
        let row = &weights[r * cols..(r + 1) * cols];
        let mut acc = 0.0f32;
        for c in 0..cols {
            acc += (row[c] as f32) * x[c];
        }
        *out = acc * scales[r];
    });

    let start = Instant::now();
    for _ in 0..iters {
        y.par_iter_mut().enumerate().for_each(|(r, out)| {
            let row = &weights[r * cols..(r + 1) * cols];
            let mut acc = 0.0f32;
            for c in 0..cols {
                acc += (row[c] as f32) * x[c];
            }
            *out = acc * scales[r];
        });
        black_box(&mut y);
    }
    let elapsed = start.elapsed().as_secs_f64();

    let ops = 2.0 * (rows as f64) * (cols as f64) * (iters as f64);
    let gops = ops / elapsed / 1e9;

    // Weight matrix read bytes dominates bandwidth
    let bytes = (rows * cols) as f64 * (iters as f64);
    let bw_gbps = bytes / elapsed / 1e9;

    (gops, bw_gbps)
}

fn bench_ram_triad(len: usize, iters: usize) -> f64 {
    let a = vec![1.23f32; len];
    let b = vec![4.56f32; len];
    let mut c = vec![0.0f32; len];

    // Warmup
    c.par_iter_mut()
        .zip(a.par_iter())
        .zip(b.par_iter())
        .for_each(|((ci, ai), bi)| {
            *ci = *ai + 2.0 * *bi;
        });

    let start = Instant::now();
    for _ in 0..iters {
        c.par_iter_mut()
            .zip(a.par_iter())
            .zip(b.par_iter())
            .for_each(|((ci, ai), bi)| {
                *ci = *ai + 2.0 * *bi;
            });
        black_box(&mut c);
    }
    let elapsed = start.elapsed().as_secs_f64();

    // 3 vectors touched per element (read a, read b, write c)
    let bytes = 3.0 * (len as f64) * 4.0 * (iters as f64);
    bytes / elapsed / 1e9
}
