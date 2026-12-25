use bytemuck::{Pod, Zeroable};
use std::time::Instant;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct UniformParams {
    n: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

#[derive(Debug, Clone)]
pub struct GpuBenchResult {
    pub adapter_name: String,
    pub backend: String,
    pub device_type: String,
    pub fp32_gflops_1024: f64,
    pub fp32_gflops_2048: Option<f64>,
    pub vram_bandwidth_gbps: f64,
    pub pcie_upload_gbps: f64,
    pub pcie_download_gbps: f64,
    pub usable_vram_mb: u64,
    pub gemm_verified: bool,
}

pub fn run_gpu_benchmarks(adapter: &wgpu::Adapter, quick: bool) -> Result<GpuBenchResult, String> {
    let info = adapter.get_info();
    let limits = adapter.limits();

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("hw-bench-device"),
            required_features: wgpu::Features::empty(),
            required_limits: limits.clone(),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .map_err(|e| format!("Failed to request GPU device: {e}"))?;

    let gemm_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gemm-shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/gemm.wgsl").into()),
    });

    let bw_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("bandwidth-shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bandwidth.wgsl").into()),
    });

    let iters_1024 = if quick { 4 } else { 10 };
    let (fp32_gflops_1024, gemm_verified) =
        bench_gemm(&device, &queue, &gemm_shader, 1024, iters_1024, true)?;

    let fp32_gflops_2048 = if quick {
        None
    } else {
        let (gflops, _) = bench_gemm(&device, &queue, &gemm_shader, 2048, 5, false)?;
        Some(gflops)
    };

    let bw_iters = if quick { 5 } else { 20 };
    let vram_bandwidth_gbps = bench_vram_bandwidth(&device, &queue, &bw_shader, &limits, bw_iters)?;

    let pcie_iters = if quick { 3 } else { 8 };
    let (pcie_upload_gbps, pcie_download_gbps) = bench_pcie_transfer(&device, &queue, pcie_iters)?;

    let usable_vram_mb = probe_usable_vram_mb(&device);

    Ok(GpuBenchResult {
        adapter_name: info.name,
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        fp32_gflops_1024,
        fp32_gflops_2048,
        vram_bandwidth_gbps,
        pcie_upload_gbps,
        pcie_download_gbps,
        usable_vram_mb,
        gemm_verified,
    })
}

fn bench_gemm(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    shader: &wgpu::ShaderModule,
    n: u32,
    iters: u32,
    verify: bool,
) -> Result<(f64, bool), String> {
    let elem_count = (n as usize) * (n as usize);
    let byte_size = (elem_count * std::mem::size_of::<f32>()) as u64;

    let mut a_data = vec![0.0f32; elem_count];
    let mut b_data = vec![0.0f32; elem_count];
    for i in 0..elem_count {
        a_data[i] = ((i % 97) as f32 - 48.0) * 0.01;
        b_data[i] = ((i % 89) as f32 - 44.0) * 0.01;
    }

    let params = UniformParams {
        n,
        _pad0: 0,
        _pad1: 0,
        _pad2: 0,
    };

    let param_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("gemm-params"),
        contents: bytemuck::bytes_of(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let a_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("gemm-a"),
        contents: bytemuck::cast_slice(&a_data),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let b_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("gemm-b"),
        contents: bytemuck::cast_slice(&b_data),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let c_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gemm-c"),
        size: byte_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("gemm-pipeline"),
        layout: None,
        module: shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let bind_group_layout = pipeline.get_bind_group_layout(0);
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gemm-bg"),
        layout: &bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: param_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: a_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: b_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: c_buf.as_entire_binding(),
            },
        ],
    });

    let dispatch_xy = (n + 15) / 16;

    // Warmup pass
    {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gemm-warmup"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gemm-warmup-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(dispatch_xy, dispatch_xy, 1);
        }
        queue.submit(Some(encoder.finish()));
        device.poll(wgpu::Maintain::Wait);
    }

    // Optional correctness check on 8 spot-checked elements
    let mut verified = true;
    if verify {
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gemm-verify-staging"),
            size: byte_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gemm-verify-copy"),
        });
        encoder.copy_buffer_to_buffer(&c_buf, 0, &staging, 0, byte_size);
        queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| "Verify channel closed".to_string())?
            .map_err(|e| format!("Verify map_async failed: {e}"))?;

        let data = slice.get_mapped_range();
        let out: &[f32] = bytemuck::cast_slice(&data);
        let n_usize = n as usize;
        let coords = [
            (0, 0),
            (0, n_usize - 1),
            (1, 5),
            (17, 33),
            (n_usize / 2, n_usize / 2),
            (n_usize / 3, (2 * n_usize) / 3),
            (n_usize - 2, 13),
            (n_usize - 1, n_usize - 1),
        ];
        for (r, c) in coords {
            let mut expected = 0.0f64;
            for k in 0..n_usize {
                expected += (a_data[r * n_usize + k] as f64) * (b_data[k * n_usize + c] as f64);
            }
            let got = out[r * n_usize + c] as f64;
            let err = (got - expected).abs();
            let tol = 1e-2 + 1e-3 * expected.abs();
            if err > tol {
                verified = false;
                break;
            }
        }
        drop(data);
        staging.unmap();
    }

    // Timed iterations
    let start = Instant::now();
    for _ in 0..iters {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gemm-timed"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gemm-timed-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(dispatch_xy, dispatch_xy, 1);
        }
        queue.submit(Some(encoder.finish()));
        device.poll(wgpu::Maintain::Wait);
    }
    let elapsed = start.elapsed().as_secs_f64();

    let total_flops = 2.0 * (n as f64).powi(3) * (iters as f64);
    let gflops = total_flops / elapsed / 1e9;
    Ok((gflops, verified))
}

fn bench_vram_bandwidth(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    shader: &wgpu::ShaderModule,
    limits: &wgpu::Limits,
    iters: u32,
) -> Result<f64, String> {
    let target_bytes: u64 = 64 * 1024 * 1024;
    let buf_bytes = target_bytes.min(limits.max_storage_buffer_binding_size as u64);
    let vec4_count = (buf_bytes / 16) as u32;
    let actual_bytes = (vec4_count as u64) * 16;

    let params = UniformParams {
        n: vec4_count,
        _pad0: 0,
        _pad1: 0,
        _pad2: 0,
    };

    let param_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bw-params"),
        contents: bytemuck::bytes_of(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let src_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw-src"),
        size: actual_bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let dst_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw-dst"),
        size: actual_bytes,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("bw-pipeline"),
        layout: None,
        module: shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let bind_group_layout = pipeline.get_bind_group_layout(0);
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bw-bg"),
        layout: &bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: param_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: src_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: dst_buf.as_entire_binding(),
            },
        ],
    });

    let dispatch_x = (vec4_count + 255) / 256;

    // Warmup
    {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bw-warmup"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bw-warmup-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(dispatch_x, 1, 1);
        }
        queue.submit(Some(encoder.finish()));
        device.poll(wgpu::Maintain::Wait);
    }

    let start = Instant::now();
    for _ in 0..iters {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bw-timed"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bw-timed-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(dispatch_x, 1, 1);
        }
        queue.submit(Some(encoder.finish()));
        device.poll(wgpu::Maintain::Wait);
    }
    let elapsed = start.elapsed().as_secs_f64();

    // Read src + write dst = 2 * actual_bytes per iteration
    let total_bytes = 2.0 * (actual_bytes as f64) * (iters as f64);
    Ok(total_bytes / elapsed / 1e9)
}

fn bench_pcie_transfer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    iters: u32,
) -> Result<(f64, f64), String> {
    let size_bytes: usize = 64 * 1024 * 1024;
    let host_data = vec![42u8; size_bytes];

    let gpu_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pcie-gpu"),
        size: size_bytes as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let staging_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pcie-staging"),
        size: size_bytes as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // Warmup upload
    queue.write_buffer(&gpu_buf, 0, &host_data);
    device.poll(wgpu::Maintain::Wait);

    // Timed upload
    let up_start = Instant::now();
    for _ in 0..iters {
        queue.write_buffer(&gpu_buf, 0, &host_data);
        device.poll(wgpu::Maintain::Wait);
    }
    let up_elapsed = up_start.elapsed().as_secs_f64();
    let upload_gbps = ((size_bytes as f64) * (iters as f64)) / up_elapsed / 1e9;

    // Timed download
    let down_start = Instant::now();
    for _ in 0..iters {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("pcie-download"),
        });
        encoder.copy_buffer_to_buffer(&gpu_buf, 0, &staging_buf, 0, size_bytes as u64);
        queue.submit(Some(encoder.finish()));

        let slice = staging_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| "PCIe download channel closed".to_string())?
            .map_err(|e| format!("PCIe download map_async failed: {e}"))?;
        let _range = slice.get_mapped_range();
        std::hint::black_box(_range[0]);
        drop(_range);
        staging_buf.unmap();
    }
    let down_elapsed = down_start.elapsed().as_secs_f64();
    let download_gbps = ((size_bytes as f64) * (iters as f64)) / down_elapsed / 1e9;

    Ok((upload_gbps, download_gbps))
}

fn probe_usable_vram_mb(device: &wgpu::Device) -> u64 {
    let chunk_mb: u64 = 128;
    let chunk_bytes = chunk_mb * 1024 * 1024;
    let max_chunks = 32usize; // Cap at 4096 MB to stay safe on desktop GPUs
    let mut buffers = Vec::with_capacity(max_chunks);

    for _ in 0..max_chunks {
        device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vram-probe"),
            size: chunk_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        device.poll(wgpu::Maintain::Wait);
        let err = pollster::block_on(device.pop_error_scope());
        if err.is_some() {
            break;
        }
        buffers.push(buf);
    }

    let allocated_mb = (buffers.len() as u64) * chunk_mb;
    drop(buffers);
    device.poll(wgpu::Maintain::Wait);
    allocated_mb
}
