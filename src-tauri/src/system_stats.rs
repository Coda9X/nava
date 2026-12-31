use crate::window_manager::MAIN_WINDOW_LABEL;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;
use sysinfo::{get_current_pid, Pid, ProcessesToUpdate, System};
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

/// Walks a `(pid -> parent_pid)` map and returns the root PID plus all descendant PIDs.
/// Used to sum `nava.exe` together with its `msedgewebview2.exe` child subprocesses so
/// the reported RAM matches Windows Task Manager's app group total.
pub fn collect_descendant_pids(root_pid: u32, parents: &HashMap<u32, Option<u32>>) -> HashSet<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, &parent_opt) in parents {
        if let Some(parent) = parent_opt {
            children.entry(parent).or_default().push(pid);
        }
    }

    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    visited.insert(root_pid);
    queue.push_back(root_pid);

    while let Some(current) = queue.pop_front() {
        if let Some(kids) = children.get(&current) {
            for &kid in kids {
                if visited.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }
    visited
}

#[cfg(target_os = "windows")]
fn read_private_memory_bytes(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut counters = std::mem::zeroed::<PROCESS_MEMORY_COUNTERS_EX>();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = K32GetProcessMemoryInfo(
            handle,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        );
        CloseHandle(handle);
        if ok != 0 {
            Some(counters.PrivateUsage as u64)
        } else {
            None
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn read_private_memory_bytes(_pid: u32) -> Option<u64> {
    None
}

fn collect_process_tree_stats(sys: &mut System, root_pid: Pid, cpu_count: usize) -> SystemStats {
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut parents: HashMap<u32, Option<u32>> = HashMap::with_capacity(sys.processes().len());
    for (p, proc_info) in sys.processes() {
        parents.insert(p.as_u32(), proc_info.parent().map(|pp| pp.as_u32()));
    }
    let tree = collect_descendant_pids(root_pid.as_u32(), &parents);

    let mut total_cpu = 0.0f32;
    let mut total_bytes = 0u64;
    for pid_u32 in tree {
        if let Some(process) = sys.process(Pid::from_u32(pid_u32)) {
            total_cpu += process.cpu_usage();
            // Prefer PrivateUsage (excludes shared OS/WebView2 DLL working set)
            // so the Dashboard matches Windows Task Manager's primary Memory column.
            let mem_bytes = read_private_memory_bytes(pid_u32).unwrap_or_else(|| process.memory());
            total_bytes = total_bytes.saturating_add(mem_bytes);
        }
    }

    let normalized_cpu = (total_cpu / cpu_count.max(1) as f32).clamp(0.0, 100.0);
    let rounded_cpu = (normalized_cpu * 10.0).round() / 10.0;
    let memory_mb = total_bytes as f64 / (1024.0 * 1024.0);
    let rounded_ram = (memory_mb * 10.0).round() / 10.0;

    SystemStats {
        cpu_usage: rounded_cpu,
        ram_mb: rounded_ram,
        pid: root_pid.as_u32(),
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
    collect_process_tree_stats(&mut sys, pid, cpu_count)
}

pub fn start_stats_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(pid) = get_current_pid() else {
            return;
        };
        let mut sys = System::new();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let cpu_count = sys.cpus().len().max(1);
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let mut ticker = interval(Duration::from_millis(STATS_INTERVAL_MS));
        const IDLE_UNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

        loop {
            ticker.tick().await;
            let state = app.state::<crate::AppState>();
            let is_recording = state
                .mic
                .lock()
                .map(|m| m.is_recording())
                .unwrap_or(false);
            let model_loaded = state
                .asr_engine
                .lock()
                .map(|e| e.is_loaded())
                .unwrap_or(false);

            // Auto-unload TinyASR model after 60s of inactivity (only when mic is off).
            if !is_recording && model_loaded {
                if let Ok(mut engine) = state.asr_engine.lock() {
                    if engine.maybe_unload_idle(IDLE_UNLOAD_TIMEOUT) {
                        #[cfg(debug_assertions)]
                        eprintln!("[nava-memory] unloaded idle TinyASR model after 60s");
                    }
                }
            }

            let main_visible = app
                .get_webview_window(MAIN_WINDOW_LABEL)
                .map(|w| w.is_visible().unwrap_or(false))
                .unwrap_or(false);

            let memory_limit_mb = state
                .config
                .lock()
                .map(|c| c.memory_limit_mb as f64)
                .unwrap_or(512.0);

            if main_visible || (!is_recording && model_loaded) {
                let stats = collect_process_tree_stats(&mut sys, pid, cpu_count);
                // Enforce configured RAM target limit by unloading cached model when idle.
                if !is_recording && stats.ram_mb > memory_limit_mb {
                    if let Ok(mut engine) = state.asr_engine.lock() {
                        if engine.is_loaded() {
                            engine.clear_cache();
                            #[cfg(debug_assertions)]
                            eprintln!(
                                "[nava-memory] unloaded TinyASR model: {:.1} MB > limit {:.0} MB",
                                stats.ram_mb, memory_limit_mb
                            );
                        }
                    }
                }
                if main_visible {
                    let _ = app.emit_to(MAIN_WINDOW_LABEL, SYSTEM_STATS_EVENT, stats);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_full_descendant_process_tree() {
        let mut parents = HashMap::new();
        parents.insert(100, None);
        parents.insert(200, Some(100)); // msedgewebview2 root
        parents.insert(201, Some(200)); // renderer
        parents.insert(202, Some(200)); // gpu
        parents.insert(999, Some(1));   // unrelated process

        let tree = collect_descendant_pids(100, &parents);
        assert!(tree.contains(&100));
        assert!(tree.contains(&200));
        assert!(tree.contains(&201));
        assert!(tree.contains(&202));
        assert!(!tree.contains(&999));
        assert_eq!(tree.len(), 4);
    }
}
