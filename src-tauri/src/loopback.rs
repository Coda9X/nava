use cpal::traits::HostTrait;
use serde::{Deserialize, Serialize};

pub const MIN_PROCESS_LOOPBACK_BUILD: u32 = 20348;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopbackCapabilities {
    pub windows_build: u32,
    pub desktop_supported: bool,
    pub per_window_supported: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowTargetInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub process_name: String,
    pub title: String,
}

pub fn detect_windows_build() -> u32 {
    #[cfg(target_os = "windows")]
    {
        let version = sysinfo::System::os_version().unwrap_or_default();
        let digits: String = version
            .rsplit('.')
            .next()
            .unwrap_or("")
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if let Ok(num) = digits.parse::<u32>() {
            if num >= 10000 {
                return num;
            }
        }
        let all_nums: Vec<u32> = version
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|p| p.parse::<u32>().ok())
            .collect();
        if let Some(last_big) = all_nums.into_iter().rev().find(|n| *n >= 10000) {
            return last_big;
        }
        0
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

pub fn capabilities() -> LoopbackCapabilities {
    let build = detect_windows_build();
    let desktop_supported = cfg!(target_os = "windows");
    let per_window_supported = cfg!(target_os = "windows") && build >= MIN_PROCESS_LOOPBACK_BUILD;
    let notice = if cfg!(target_os = "windows") && !per_window_supported {
        Some(
            "در این نسخه ویندوز، ضبط صدای یک پنجره مشخص پشتیبانی نمی‌شود؛ تنها ضبط کل صدای دسکتاپ (All Desktop) در دسترس است."
                .to_string(),
        )
    } else if !cfg!(target_os = "windows") {
        Some("ضبط صدای دسکتاپ فقط در ویندوز پشتیبانی می‌شود.".to_string())
    } else {
        None
    };

    LoopbackCapabilities {
        windows_build: build,
        desktop_supported,
        per_window_supported,
        notice,
    }
}

pub fn find_default_loopback_device() -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    host.default_output_device()
        .ok_or_else(|| "دستگاه خروجی صوتی برای ضبط صدای دسکتاپ یافت نشد.".to_string())
}

#[cfg(target_os = "windows")]
fn query_process_name(pid: u32) -> String {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if pid == 0 {
        return String::new();
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 || size == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string()
    }
}

#[cfg(target_os = "windows")]
pub fn list_capturable_windows() -> Vec<WindowTargetInfo> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW) != 0 && (ex_style & WS_EX_APPWINDOW) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return 1;
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize]);
        let trimmed = title.trim();
        if trimmed.is_empty() || trimmed == "Nava" || trimmed == "Nava Bar" {
            return 1;
        }
        let process_name = query_process_name(pid);
        let out = &mut *(lparam as *mut Vec<WindowTargetInfo>);
        out.push(WindowTargetInfo {
            hwnd: hwnd as isize,
            pid,
            process_name,
            title: trimmed.to_string(),
        });
        1
    }

    let mut list: Vec<WindowTargetInfo> = Vec::new();
    unsafe {
        let ptr = &mut list as *mut Vec<WindowTargetInfo> as LPARAM;
        EnumWindows(Some(enum_proc), ptr);
    }
    list.sort_by(|a, b| {
        a.process_name
            .to_lowercase()
            .cmp(&b.process_name.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    list
}

#[cfg(not(target_os = "windows"))]
pub fn list_capturable_windows() -> Vec<WindowTargetInfo> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_os_build_capability() {
        let caps = capabilities();
        if caps.per_window_supported {
            assert!(caps.windows_build >= MIN_PROCESS_LOOPBACK_BUILD);
        } else {
            assert!(caps.notice.is_some());
        }
    }

    #[test]
    fn serializes_window_target_info() {
        let info = WindowTargetInfo {
            hwnd: 12345,
            pid: 987,
            process_name: "chrome.exe".to_string(),
            title: "Example Window".to_string(),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"processName\":\"chrome.exe\""));
        assert!(json.contains("\"pid\":987"));
    }
}
