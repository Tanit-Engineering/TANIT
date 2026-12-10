//! System load sampling and smoothing for status bar ring meters (RAM, CPU, GPU).
use std::sync::{Arc, Mutex};
use web_time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemSample {
    pub ram: f32,
    pub cpu: f32,
    pub gpu: f32,
}

impl Default for SystemSample {
    fn default() -> Self {
        Self { ram: 0.0, cpu: 0.0, gpu: 0.0 }
    }
}

pub trait SystemSampler: Send + Sync {
    fn sample(&mut self) -> SystemSample;
}

pub struct FixedSystemSampler {
    pub sample: SystemSample,
}

impl FixedSystemSampler {
    pub fn new(ram: f32, cpu: f32, gpu: f32) -> Self {
        Self { sample: SystemSample { ram, cpu, gpu } }
    }
}

impl SystemSampler for FixedSystemSampler {
    fn sample(&mut self) -> SystemSample {
        self.sample
    }
}

/// Dynamic meter state with exponential smoothing `v = v + (new - v) * 0.4`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterSmoother {
    pub current: SystemSample,
}

impl Default for MeterSmoother {
    fn default() -> Self {
        Self { current: SystemSample::default() }
    }
}

impl MeterSmoother {
    pub fn new(initial: SystemSample) -> Self {
        Self { current: initial }
    }

    pub fn update(&mut self, target: SystemSample) {
        let smooth = |v: f32, target_v: f32| -> f32 {
            let target_v = if target_v.is_finite() { target_v.clamp(0.0, 100.0) } else { 0.0 };
            (v + (target_v - v) * 0.4).clamp(0.0, 100.0)
        };
        self.current.ram = smooth(self.current.ram, target.ram);
        self.current.cpu = smooth(self.current.cpu, target.cpu);
        self.current.gpu = smooth(self.current.gpu, target.gpu);
    }
}

/// Calculates SVG ring dash offset for a percentage 0..100 on a 100 pathLength scale.
/// `offset = 100.0 - val.clamp(0.0, 100.0)`
pub fn ring_dash_offset(value: f32) -> f32 {
    let val = if value.is_finite() { value.clamp(0.0, 100.0) } else { 0.0 };
    100.0 - val
}

/// Threshold colors: >=90 -> error, >=70 -> warning, <70 -> accent.
pub fn threshold_tint(value: f32) -> &'static str {
    if value >= 90.0 {
        "error"
    } else if value >= 70.0 {
        "warning"
    } else {
        "accent"
    }
}

/// Frame time monitor to calculate GPU frame-time pressure (% of frames over 16.7ms).
pub struct FrameTimeTracker {
    history: Vec<(Instant, Duration)>,
}

impl Default for FrameTimeTracker {
    fn default() -> Self {
        Self { history: Vec::with_capacity(120) }
    }
}

impl FrameTimeTracker {
    pub fn record_frame(&mut self, dur: Duration) {
        let now = Instant::now();
        self.history.push((now, dur));
        // Keep last 2 seconds of frames
        self.history.retain(|(ts, _)| now.saturating_duration_since(*ts) <= Duration::from_secs(2));
    }

    pub fn gpu_pressure(&self) -> f32 {
        if self.history.is_empty() {
            return 0.0;
        }
        let threshold = Duration::from_micros(16667); // 16.7 ms
        let slow_frames = self.history.iter().filter(|(_, d)| *d > threshold).count();
        (slow_frames as f32 / self.history.len() as f32 * 100.0).clamp(0.0, 100.0)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct NativeSystemSampler {
    sys: Option<sysinfo::System>,
    pid: sysinfo::Pid,
    gpu_pressure_src: Arc<Mutex<f32>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl NativeSystemSampler {
    pub fn new(gpu_pressure_src: Arc<Mutex<f32>>) -> Self {
        let mut sys = sysinfo::System::new().ok();
        let pid = sysinfo::Pid::from_u32(std::process::id());
        if let Some(sys) = sys.as_mut() {
            sys.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]), false, sysinfo::ProcessRefreshKind::everything());
        }
        Self { sys, pid, gpu_pressure_src }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl SystemSampler for NativeSystemSampler {
    fn sample(&mut self) -> SystemSample {
        let pid = self.pid;
        let mut ram_pct = 0.0;
        let mut cpu_pct = 0.0;
        if let Some(sys) = self.sys.as_mut() {
            sys.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]), false, sysinfo::ProcessRefreshKind::everything());

            let total_ram = sys.total_memory();
            if let Some(proc_) = sys.process(pid) {
                let proc_mem = proc_.memory();
                if total_ram > 0 {
                    ram_pct = (proc_mem as f32 / total_ram as f32 * 100.0).clamp(0.0, 100.0);
                }
                let num_cpus = sys.cpus().len().max(1) as f32;
                cpu_pct = (proc_.cpu_usage() / num_cpus).clamp(0.0, 100.0);
            }
        }

        let gpu_pct = self.gpu_pressure_src.lock().map_or(0.0, |g| *g);

        SystemSample { ram: ram_pct, cpu: cpu_pct, gpu: gpu_pct }
    }
}

#[cfg(target_arch = "wasm32")]
pub struct WasmSystemSampler {
    gpu_pressure_src: Arc<Mutex<f32>>,
}

#[cfg(target_arch = "wasm32")]
impl WasmSystemSampler {
    pub fn new(gpu_pressure_src: Arc<Mutex<f32>>) -> Self {
        Self { gpu_pressure_src }
    }
}

#[cfg(target_arch = "wasm32")]
impl SystemSampler for WasmSystemSampler {
    fn sample(&mut self) -> SystemSample {
        let gpu_pct = self.gpu_pressure_src.lock().map_or(0.0, |g| *g);
        // Process CPU/RAM unavailable directly in WASM sandbox; report 0.0 or heap pressure
        SystemSample { ram: 0.0, cpu: 0.0, gpu: gpu_pct }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_dash_offset_calculates_correctly() {
        assert_eq!(ring_dash_offset(0.0), 100.0);
        assert_eq!(ring_dash_offset(37.0), 63.0);
        assert_eq!(ring_dash_offset(70.0), 30.0);
        assert_eq!(ring_dash_offset(90.0), 10.0);
        assert_eq!(ring_dash_offset(100.0), 0.0);
    }

    #[test]
    fn threshold_tint_returns_correct_tints() {
        assert_eq!(threshold_tint(0.0), "accent");
        assert_eq!(threshold_tint(69.9), "accent");
        assert_eq!(threshold_tint(70.0), "warning");
        assert_eq!(threshold_tint(89.9), "warning");
        assert_eq!(threshold_tint(90.0), "error");
        assert_eq!(threshold_tint(100.0), "error");
    }

    #[test]
    fn smoothing_updates_with_exponential_decay() {
        let mut smoother = MeterSmoother::new(SystemSample { ram: 0.0, cpu: 0.0, gpu: 0.0 });
        let target = SystemSample { ram: 100.0, cpu: 50.0, gpu: 20.0 };
        smoother.update(target);
        assert_eq!(smoother.current.ram, 40.0);
        assert_eq!(smoother.current.cpu, 20.0);
        assert_eq!(smoother.current.gpu, 8.0);

        smoother.update(target);
        assert_eq!(smoother.current.ram, 64.0);
        assert_eq!(smoother.current.cpu, 32.0);
        assert_eq!(smoother.current.gpu, 12.8);
    }
}
