use std::mem::size_of;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::state::SharedState;

const gpu_query_timeout: Duration = Duration::from_secs(2);
const gpu_query_poll: Duration = Duration::from_millis(20);

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CapabilityMetricDto {
    pub available: bool,
    pub value: Option<f32>,
    pub error: Option<String>,
}

impl CapabilityMetricDto {
    fn value(value: f32) -> Self {

        Self { available: true, value: Some(value), error: None }

    }

    fn unavailable(error: impl Into<String>) -> Self {

        Self { available: false, value: None, error: Some(error.into()) }

    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SystemTelemetryDto {
    pub system_cpu: CapabilityMetricDto,
    pub process_cpu: CapabilityMetricDto,
    pub roblox_cpu: CapabilityMetricDto,

    pub ram: CapabilityMetricDto,
    pub process_memory_mb: CapabilityMetricDto,

    pub gpu: CapabilityMetricDto,
    pub gpu_memory_mb: CapabilityMetricDto,
    pub temperature_c: CapabilityMetricDto,
}

#[derive(Default)]
struct Sampler {
    system: Option<(u64, u64, u64)>,
    process: Option<(u64, u64, Instant)>,
    roblox: Option<(u32, u64, u64, u64, Instant)>,

    gpu: Option<(Instant, CapabilityMetricDto, CapabilityMetricDto, CapabilityMetricDto)>,
}

impl Sampler {
    fn sample(&mut self, state: &SharedState, target_pid: Option<u32>) -> SystemTelemetryDto {

        let system_cpu = self.sample_system_cpu();
        let process_cpu = self.sample_process_cpu();
        let (ram, process_memory_mb) = sample_memory();
        let roblox_cpu = self.sample_roblox_cpu(target_pid);
        let (gpu, gpu_memory_mb, temperature_c) = self.sample_gpu(state);

        SystemTelemetryDto {
            system_cpu,
            process_cpu,
            roblox_cpu,

            ram,
            process_memory_mb,

            gpu,
            gpu_memory_mb,
            temperature_c,
        }

    }

    fn sample_system_cpu(&mut self) -> CapabilityMetricDto {

        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return CapabilityMetricDto::unavailable("System CPU telemetry failed");
        }

        let current = (filetime(idle), filetime(kernel), filetime(user));
        let Some(previous) = self.system.replace(current) else {
            return CapabilityMetricDto::unavailable("System CPU telemetry is warming up");
        };

        let idle_delta = current.0.saturating_sub(previous.0);
        let total_delta = current.1.saturating_sub(previous.1).saturating_add(current.2.saturating_sub(previous.2));
        if total_delta == 0 {
            return CapabilityMetricDto::unavailable("System CPU sample interval is empty");
        }

        CapabilityMetricDto::value(
            ((total_delta.saturating_sub(idle_delta)) as f64 / total_delta as f64 * 100.0) as f32,
        )

    }

    fn sample_process_cpu(&mut self) -> CapabilityMetricDto {

        let process = unsafe { GetCurrentProcess() };
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) }.is_err() {
            return CapabilityMetricDto::unavailable("A7omic CPU telemetry failed");
        }

        let current = (filetime(kernel), filetime(user), Instant::now());
        let Some(previous) = self.process.replace(current) else {
            return CapabilityMetricDto::unavailable("A7omic CPU telemetry is warming up");
        };

        let used_100ns = current.0.saturating_sub(previous.0).saturating_add(current.1.saturating_sub(previous.1));
        let elapsed = current.2.duration_since(previous.2).as_secs_f32().max(0.001);
        let logical = std::thread::available_parallelism().map(|value| value.get()).unwrap_or(1) as f32;

        CapabilityMetricDto::value((used_100ns as f32 / 10_000_000.0) / elapsed * 100.0 / logical)

    }

    fn sample_roblox_cpu(&mut self, target_pid: Option<u32>) -> CapabilityMetricDto {

        let Some(target_pid) = target_pid else {

            self.roblox = None;
            return CapabilityMetricDto::unavailable("No verified Roblox process is attached");

        };
        let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, target_pid) }) else {

            self.roblox = None;
            return CapabilityMetricDto::unavailable("Roblox CPU telemetry could not open the verified process");

        };

        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let result = unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) };
        let _ = unsafe { CloseHandle(process) };

        if result.is_err() {

            self.roblox = None;
            return CapabilityMetricDto::unavailable("Roblox CPU telemetry failed");

        }

        let current = (target_pid, filetime(created), filetime(kernel), filetime(user), Instant::now());
        let Some(previous) = self.roblox.replace(current) else {
            return CapabilityMetricDto::unavailable("Roblox CPU telemetry is warming up");
        };
        if previous.0 != current.0 || previous.1 != current.1 {
            return CapabilityMetricDto::unavailable("Roblox CPU telemetry is warming up");
        }

        let used_100ns = current.2.saturating_sub(previous.2).saturating_add(current.3.saturating_sub(previous.3));
        let elapsed = current.4.duration_since(previous.4).as_secs_f32().max(0.001);
        let logical = std::thread::available_parallelism().map(|value| value.get()).unwrap_or(1) as f32;

        CapabilityMetricDto::value((used_100ns as f32 / 10_000_000.0) / elapsed * 100.0 / logical)

    }

    fn sample_gpu(&mut self, state: &SharedState) -> (CapabilityMetricDto, CapabilityMetricDto, CapabilityMetricDto) {

        if let Some((sampled_at, gpu, memory, temperature)) = &self.gpu
            && sampled_at.elapsed() < Duration::from_secs(5)
        {
            return (gpu.clone(), memory.clone(), temperature.clone());
        }

        let unavailable = || CapabilityMetricDto::unavailable("GPU telemetry adapter is unavailable");

        let result = Command::new("nvidia-smi.exe")
            .args([
                "--query-gpu=utilization.gpu,memory.used,temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut child| {

                let deadline = Instant::now() + gpu_query_timeout;
                loop {

                    if state.is_cancelled() || Instant::now() >= deadline {

                        stop_gpu_query(&mut child);
                        return Err(std::io::Error::other("GPU telemetry command timed out or was cancelled"));

                    }

                    match child.try_wait() {

                        Ok(Some(_)) => return child.wait_with_output(),
                        Ok(None) => thread::park_timeout(gpu_query_poll),
                        Err(error) => {

                            stop_gpu_query(&mut child);
                            return Err(error);

                        }

                    }

                }

            });
        let Ok(output) = result else {

            let value = (unavailable(), unavailable(), unavailable());
            self.gpu = Some((Instant::now(), value.0.clone(), value.1.clone(), value.2.clone()));
            return value;

        };

        let row = String::from_utf8_lossy(&output.stdout);
        let values = row.lines().next().unwrap_or_default().split(',').map(str::trim).collect::<Vec<_>>();

        let metric = |index: usize, label: &str| {
            values
                .get(index)
                .and_then(|value| value.parse::<f32>().ok())
                .map(CapabilityMetricDto::value)
                .unwrap_or_else(|| {
                    CapabilityMetricDto::unavailable(format!("{label} telemetry is unavailable"))
                })
        };

        let value = (metric(0, "GPU"), metric(1, "GPU memory"), metric(2, "GPU temperature"));
        self.gpu = Some((Instant::now(), value.0.clone(), value.1.clone(), value.2.clone()));
        value

    }
}

fn stop_gpu_query(child: &mut Child) {

    let _ = child.kill();
    let _ = child.try_wait();

}

pub(super) fn start(state: SharedState, snapshot: Arc<RwLock<SystemTelemetryDto>>) -> JoinHandle<()> {

    thread::Builder::new()
        .name("fatomic-system-telemetry".to_string())
        .spawn(move || {

            let mut sampler = Sampler::default();
            while !state.is_cancelled() {

                let target_pid = state.read(|current| current.target_pid);
                *snapshot.write() = sampler.sample(&state, target_pid);

                let interval = state.read(|current| current.settings.application.performance.sample_interval_ms);
                let deadline = Instant::now() + Duration::from_millis(interval);
                while !state.is_cancelled() {

                    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                        break;
                    };
                    thread::park_timeout(remaining);

                }

            }

        })
        .expect("failed to start system telemetry worker")

}

fn sample_memory() -> (CapabilityMetricDto, CapabilityMetricDto) {

    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let ram = if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() {
        CapabilityMetricDto::value(memory.dwMemoryLoad as f32)
    } else {
        CapabilityMetricDto::unavailable("System memory telemetry failed")
    };

    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let process_memory = if unsafe {
        GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size_of::<PROCESS_MEMORY_COUNTERS>() as u32)
    }
    .is_ok()
    {
        CapabilityMetricDto::value(counters.WorkingSetSize as f32 / (1024.0 * 1024.0))
    } else {
        CapabilityMetricDto::unavailable("A7omic memory telemetry failed")
    };

    (ram, process_memory)

}

fn filetime(value: FILETIME) -> u64 {

    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)

}
