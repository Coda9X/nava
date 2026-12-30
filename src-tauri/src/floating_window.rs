use crate::config::FloatingBarConfig;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const FLOATING_WINDOW_LABEL: &str = "floating";

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn preset_dimensions(size: &str) -> (f64, f64) {
    match size {
        "compact" => (430.0, 46.0),
        "large" => (550.0, 56.0),
        _ => (490.0, 50.0),
    }
}

pub fn clamp_position_to_monitors(
    x: Option<i32>,
    y: Option<i32>,
    width: i32,
    height: i32,
    monitors: &[MonitorRect],
) -> (i32, i32) {
    let Some(first) = monitors.first() else {
        return (x.unwrap_or(120), y.unwrap_or(120));
    };

    let target_x = x.unwrap_or(first.x + (first.width as i32 - width) / 2);
    let target_y = y.unwrap_or(first.y + first.height as i32 - height - 80);

    let chosen = monitors
        .iter()
        .find(|m| {
            let right = m.x + m.width as i32;
            let bottom = m.y + m.height as i32;
            target_x >= m.x && target_x < right && target_y >= m.y && target_y < bottom
        })
        .unwrap_or(first);

    let max_x = (chosen.x + chosen.width as i32 - width).max(chosen.x);
    let max_y = (chosen.y + chosen.height as i32 - height).max(chosen.y);
    let clamped_x = target_x.clamp(chosen.x, max_x);
    let clamped_y = target_y.clamp(chosen.y, max_y);
    (clamped_x, clamped_y)
}

#[cfg(target_os = "windows")]
fn apply_no_activate_style(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    if let Ok(hwnd) = window.hwnd() {
        let raw_hwnd = hwnd.0;
        unsafe {
            let current = GetWindowLongPtrW(raw_hwnd, GWL_EXSTYLE);
            let next = current | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize);
            SetWindowLongPtrW(raw_hwnd, GWL_EXSTYLE, next);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_no_activate_style(_window: &tauri::WebviewWindow) {}

fn collect_monitors(app: &AppHandle) -> Vec<MonitorRect> {
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let pos = m.position();
            let size = m.size();
            MonitorRect {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect()
}

pub fn create_floating_window(app: &AppHandle, cfg: &FloatingBarConfig) -> tauri::Result<()> {
    let (width, height) = preset_dimensions(&cfg.size);
    let monitors = collect_monitors(app);
    let (x, y) = clamp_position_to_monitors(cfg.x, cfg.y, width as i32, height as i32, &monitors);

    if let Some(existing) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        let _ = existing.set_size(PhysicalSize::new(width as u32, height as u32));
        let _ = existing.set_position(PhysicalPosition::new(x, y));
        let _ = existing.show();
        apply_no_activate_style(&existing);
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        app,
        FLOATING_WINDOW_LABEL,
        WebviewUrl::App("floating/index.html".into()),
    )
    .title("Nava Bar")
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .inner_size(width, height)
    .position(x as f64, y as f64)
    .build()?;

    apply_no_activate_style(&window);
    Ok(())
}

pub fn reveal_floating_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        apply_no_activate_style(&window);
        window.show()?;
    }
    Ok(())
}

pub fn destroy_floating_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        window.destroy()?;
    }
    Ok(())
}

pub fn update_floating_geometry(app: &AppHandle, cfg: &FloatingBarConfig) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        let (width, height) = preset_dimensions(&cfg.size);
        let monitors = collect_monitors(app);
        let (x, y) =
            clamp_position_to_monitors(cfg.x, cfg.y, width as i32, height as i32, &monitors);
        let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
        let _ = window.set_position(PhysicalPosition::new(x, y));
        apply_no_activate_style(&window);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_offscreen_position_after_monitor_disconnect() {
        let monitors = vec![MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];
        let (x, y) = clamp_position_to_monitors(Some(2800), Some(1500), 620, 58, &monitors);
        assert!(x >= 0 && x <= 1920 - 620);
        assert!(y >= 0 && y <= 1080 - 58);

        let (neg_x, neg_y) = clamp_position_to_monitors(Some(-500), Some(-200), 620, 58, &monitors);
        assert_eq!(neg_x, 0);
        assert_eq!(neg_y, 0);
    }
}
