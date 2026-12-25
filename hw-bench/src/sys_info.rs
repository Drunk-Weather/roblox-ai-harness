use sysinfo::System;

#[derive(Debug, Clone)]
pub struct SystemSummary {
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
}

pub fn collect_system_info() -> SystemSummary {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let physical_cores = sys.physical_core_count().unwrap_or(1);
    let logical_cores = sys.cpus().len().max(1);
    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = sys.available_memory() / (1024 * 1024);

    SystemSummary {
        cpu_brand,
        physical_cores,
        logical_cores,
        total_ram_mb,
        available_ram_mb,
    }
}

pub fn enumerate_adapters() -> (wgpu::Instance, Vec<wgpu::Adapter>) {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    let adapters = instance.enumerate_adapters(wgpu::Backends::PRIMARY);
    (instance, adapters)
}

pub fn print_adapters(adapters: &[wgpu::Adapter]) {
    if adapters.is_empty() {
        println!("No GPU compute adapters found (PRIMARY backends).");
        return;
    }
    println!("Available GPU adapters:");
    for (i, adapter) in adapters.iter().enumerate() {
        let info = adapter.get_info();
        println!(
            "  [{i}] {} | Backend: {:?} | Type: {:?} | Driver: {}",
            info.name, info.backend, info.device_type, info.driver_info
        );
    }
}

pub fn select_adapter(adapters: &[wgpu::Adapter], requested: Option<usize>) -> Option<(usize, &wgpu::Adapter)> {
    if adapters.is_empty() {
        return None;
    }
    if let Some(idx) = requested {
        return adapters.get(idx).map(|a| (idx, a));
    }

    // Score adapters: DiscreteGpu > IntegratedGpu > VirtualGpu > Cpu > Other
    // Prefer Vulkan over Dx12 on ties.
    adapters
        .iter()
        .enumerate()
        .max_by_key(|(_, a)| {
            let info = a.get_info();
            let type_score = match info.device_type {
                wgpu::DeviceType::DiscreteGpu => 50,
                wgpu::DeviceType::IntegratedGpu => 30,
                wgpu::DeviceType::VirtualGpu => 20,
                wgpu::DeviceType::Cpu => 10,
                wgpu::DeviceType::Other => 5,
            };
            let backend_score = match info.backend {
                wgpu::Backend::Vulkan => 5,
                wgpu::Backend::Metal => 5,
                wgpu::Backend::Dx12 => 4,
                wgpu::Backend::Gl => 2,
                _ => 1,
            };
            type_score + backend_score
        })
}
