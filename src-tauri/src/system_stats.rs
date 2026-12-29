use crate::window_manager::MAIN_WINDOW_LABEL;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use sysinfo::{get_current_pid, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};
use tokio::time::interval;

const STATS_INTERVAL_MS: u64 = 1500;
pub const SYSTEM_STATS_EVENT: &str = "system-stats";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu_usage: f32,
    pub ram_mb: f64,
    pub pid: u32,
}

fn collect_process_stats(sys: &mut System, pid: sysinfo::Pid, cpu_count: usize) -> SystemStats {
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    let (cpu_usage, ram_mb) = match sys.process(pid) {
        Some(process) => {
            let normalized_cpu = (process.cpu_usage() / cpu_count.max(1) as f32).clamp(0.0, 100.0);
            let rounded_cpu = (normalized_cpu * 10.0).round() / 10.0;
            let memory_mb = process.memory() as f64 / (1024.0 * 1024.0);
            let rounded_ram = (memory_mb * 10.0).round() / 10.0;
            (rounded_cpu, rounded_ram)
        }
        None => (0.0, 0.0),
    };

    SystemStats {
        cpu_usage,
        ram_mb,
        pid: pid.as_u32(),
    }
}

pub fn read_current_stats() -> SystemStats {
    let Ok(pid) = get_current_pid() else {
        return SystemStats {
            cpu_usage: 0.0,
            ram_mb: 0.0,
            pid: 0,
        };
    };
    let mut sys = System::new();
    sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
    let cpu_count = sys.cpus().len().max(1);
    collect_process_stats(&mut sys, pid, cpu_count)
}

pub fn start_stats_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(pid) = get_current_pid() else {
            return;
        };
        let mut sys = System::new();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let cpu_count = sys.cpus().len().max(1);
        sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);

        let mut ticker = interval(Duration::from_millis(STATS_INTERVAL_MS));
        loop {
            ticker.tick().await;
            if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
                let stats = collect_process_stats(&mut sys, pid, cpu_count);
                let _ = app.emit_to(MAIN_WINDOW_LABEL, SYSTEM_STATS_EVENT, stats);
            }
        }
    });
}
