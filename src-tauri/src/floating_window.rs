use crate::config::FloatingBarConfig;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const FLOATING_WINDOW_LABEL: &str = "floating";
pub const FLOATING_CONFIG_UPDATED_EVENT: &str = "floating-config-updated";

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn scaled_dimensions(scale_percent: u32) -> (f64, f64) {
    let scale = (scale_percent.clamp(70, 150) as f64) / 100.0;
    let width = (344.0 * scale).round().clamp(241.0, 516.0);
    let height = (50.0 * scale).round().clamp(35.0, 75.0);
    (width, height)
}

pub fn collapsed_handle_dimensions(edge: &str) -> (u32, u32) {
    match edge {
        "top" | "bottom" => (72, 14),
        _ => (16, 60),
    }
}

pub fn snap_to_nearest_edge(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    monitor: MonitorRect,
) -> (i32, i32, &'static str) {
    let left_edge = monitor.x;
    let right_edge = (monitor.x + monitor.width as i32 - width).max(monitor.x);
    let top_edge = monitor.y;
    let bottom_edge = (monitor.y + monitor.height as i32 - height).max(monitor.y);

    let cx = x.clamp(left_edge, right_edge);
    let cy = y.clamp(top_edge, bottom_edge);

    let dist_left = (cx - left_edge).abs();
    let dist_right = (right_edge - cx).abs();
    let dist_top = (cy - top_edge).abs();
    let dist_bottom = (bottom_edge - cy).abs();

    let min_dist = dist_left.min(dist_right).min(dist_top).min(dist_bottom);
    if min_dist == dist_left {
        (left_edge, cy, "left")
    } else if min_dist == dist_right {
        (right_edge, cy, "right")
    } else if min_dist == dist_top {
        (cx, top_edge, "top")
    } else {
        (cx, bottom_edge, "bottom")
    }
}

fn find_monitor_for_point(x: i32, y: i32, monitors: &[MonitorRect]) -> Option<MonitorRect> {
    let first = monitors.first().copied()?;
    monitors
        .iter()
        .copied()
        .find(|m| {
            let right = m.x + m.width as i32;
            let bottom = m.y + m.height as i32;
            x >= m.x && x < right && y >= m.y && y < bottom
        })
        .or(Some(first))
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
    let hardened = crate::is_hardened_for_app(app);
    let (width, height) = scaled_dimensions(cfg.scale_percent);
    let monitors = collect_monitors(app);
    let (mut x, mut y) =
        clamp_position_to_monitors(cfg.x, cfg.y, width as i32, height as i32, &monitors);
    if cfg.mode == "dock" {
        if let Some(monitor) = find_monitor_for_point(x, y, &monitors) {
            let (sx, sy, _) = snap_to_nearest_edge(x, y, width as i32, height as i32, monitor);
            x = sx;
            y = sy;
        }
    }

    if let Some(existing) = app.get_webview_window(FLOATING_WINDOW_LABEL) {
        crate::apply_hardening(&existing);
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
    .devtools(!hardened)
    .additional_browser_args("--renderer-process-limit=1 --js-flags=--max-old-space-size=48 --disable-gpu-shader-disk-cache --disable-extensions --disable-features=TranslateUI,AutofillServerCommunication,MediaRouter")
    .inner_size(width, height)
    .position(x as f64, y as f64)
    .build()?;

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Moved(pos) = event {
            // Do not overwrite saved position while the menu is temporarily expanded.
            let is_expanded = PRE_EXPAND_BOUNDS.lock().ok().map(|g| g.is_some()).unwrap_or(false);
            if is_expanded {
                return;
            }
            let state = app_handle.state::<crate::AppState>();
            if let Ok(mut guard) = state.config.lock() {
                if guard.floating_bar.x != Some(pos.x) || guard.floating_bar.y != Some(pos.y) {
                    guard.floating_bar.x = Some(pos.x);
                    guard.floating_bar.y = Some(pos.y);
                    let _ = crate::config::save_config(&guard);
                }
            };
        }
    });

    crate::apply_hardening(&window);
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
        let (width, height) = scaled_dimensions(cfg.scale_percent);
        let monitors = collect_monitors(app);
        let current_pos = window.outer_position().ok();
        let base_x = cfg.x.or_else(|| current_pos.map(|p| p.x));
        let base_y = cfg.y.or_else(|| current_pos.map(|p| p.y));
        let (mut x, mut y) =
            clamp_position_to_monitors(base_x, base_y, width as i32, height as i32, &monitors);
        if cfg.mode == "dock" {
            if let Some(monitor) = find_monitor_for_point(x, y, &monitors) {
                let (sx, sy, _) = snap_to_nearest_edge(x, y, width as i32, height as i32, monitor);
                x = sx;
                y = sy;
            }
        }
        let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
        let _ = window.set_position(PhysicalPosition::new(x, y));
        apply_no_activate_style(&window);
    }
    Ok(())
}

pub fn snap_window_to_edge(
    app: &AppHandle,
    cfg: &FloatingBarConfig,
) -> Option<(i32, i32, String)> {
    let window = app.get_webview_window(FLOATING_WINDOW_LABEL)?;
    let (width, height) = scaled_dimensions(cfg.scale_percent);
    let pos = window.outer_position().ok()?;
    let monitors = collect_monitors(app);
    let monitor = find_monitor_for_point(pos.x, pos.y, &monitors)?;
    let (sx, sy, edge) = snap_to_nearest_edge(pos.x, pos.y, width as i32, height as i32, monitor);
    let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
    let _ = window.set_position(PhysicalPosition::new(sx, sy));
    apply_no_activate_style(&window);
    Some((sx, sy, edge.to_string()))
}

pub fn set_dock_collapsed_bounds(
    app: &AppHandle,
    cfg: &FloatingBarConfig,
    collapsed: bool,
    edge: Option<&str>,
) -> Option<String> {
    let window = app.get_webview_window(FLOATING_WINDOW_LABEL)?;
    let pos = window.outer_position().ok()?;
    let current_size = window.outer_size().ok()?;
    let monitors = collect_monitors(app);
    let monitor = find_monitor_for_point(pos.x, pos.y, &monitors)?;
    let detected_edge = edge.unwrap_or_else(|| {
        snap_to_nearest_edge(
            pos.x,
            pos.y,
            current_size.width as i32,
            current_size.height as i32,
            monitor,
        )
        .2
    });

    if collapsed {
        let (cw, ch) = collapsed_handle_dimensions(detected_edge);
        let center_x = pos.x + (current_size.width as i32) / 2;
        let center_y = pos.y + (current_size.height as i32) / 2;
        let (nx, ny) = match detected_edge {
            "right" => (
                (monitor.x + monitor.width as i32 - cw as i32).max(monitor.x),
                (center_y - ch as i32 / 2)
                    .clamp(monitor.y, (monitor.y + monitor.height as i32 - ch as i32).max(monitor.y)),
            ),
            "left" => (
                monitor.x,
                (center_y - ch as i32 / 2)
                    .clamp(monitor.y, (monitor.y + monitor.height as i32 - ch as i32).max(monitor.y)),
            ),
            "top" => (
                (center_x - cw as i32 / 2)
                    .clamp(monitor.x, (monitor.x + monitor.width as i32 - cw as i32).max(monitor.x)),
                monitor.y,
            ),
            _ => (
                (center_x - cw as i32 / 2)
                    .clamp(monitor.x, (monitor.x + monitor.width as i32 - cw as i32).max(monitor.x)),
                (monitor.y + monitor.height as i32 - ch as i32).max(monitor.y),
            ),
        };
        let _ = window.set_size(PhysicalSize::new(cw, ch));
        let _ = window.set_position(PhysicalPosition::new(nx, ny));
    } else {
        let (fw, fh) = scaled_dimensions(cfg.scale_percent);
        let fw_u = fw as u32;
        let fh_u = fh as u32;
        let center_x = pos.x + (current_size.width as i32) / 2;
        let center_y = pos.y + (current_size.height as i32) / 2;
        let (nx, ny) = match detected_edge {
            "right" => (
                (monitor.x + monitor.width as i32 - fw_u as i32).max(monitor.x),
                (center_y - fh_u as i32 / 2)
                    .clamp(monitor.y, (monitor.y + monitor.height as i32 - fh_u as i32).max(monitor.y)),
            ),
            "left" => (
                monitor.x,
                (center_y - fh_u as i32 / 2)
                    .clamp(monitor.y, (monitor.y + monitor.height as i32 - fh_u as i32).max(monitor.y)),
            ),
            "top" => (
                (center_x - fw_u as i32 / 2)
                    .clamp(monitor.x, (monitor.x + monitor.width as i32 - fw_u as i32).max(monitor.x)),
                monitor.y,
            ),
            _ => (
                (center_x - fw_u as i32 / 2)
                    .clamp(monitor.x, (monitor.x + monitor.width as i32 - fw_u as i32).max(monitor.x)),
                (monitor.y + monitor.height as i32 - fh_u as i32).max(monitor.y),
            ),
        };
        let _ = window.set_size(PhysicalSize::new(fw_u, fh_u));
        let _ = window.set_position(PhysicalPosition::new(nx, ny));
    }
    apply_no_activate_style(&window);
    Some(detected_edge.to_string())
}

use std::sync::Mutex;

#[cfg(target_os = "windows")]
fn set_window_bounds_atomic(window: &tauri::WebviewWindow, x: i32, y: i32, width: i32, height: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOZORDER,
    };
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            SetWindowPos(
                hwnd.0,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOCOPYBITS,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn set_window_bounds_atomic(window: &tauri::WebviewWindow, x: i32, y: i32, width: i32, height: i32) {
    let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

static PRE_EXPAND_BOUNDS: Mutex<Option<(i32, i32, u32, u32)>> = Mutex::new(None);

pub fn set_menu_expanded_bounds(
    app: &AppHandle,
    cfg: &FloatingBarConfig,
    expanded: bool,
    extra_height: u32,
) -> Option<String> {
    let window = app.get_webview_window(FLOATING_WINDOW_LABEL)?;
    let (base_w, base_h) = scaled_dimensions(cfg.scale_percent);
    let fw_u = base_w as u32;
    let fh_u = base_h as u32;
    let pos = window.outer_position().ok()?;
    let current_size = window.outer_size().ok()?;
    let monitors = collect_monitors(app);
    let monitor = find_monitor_for_point(pos.x, pos.y, &monitors)?;
    let scale_factor = window.scale_factor().unwrap_or(1.0);
    let extra_px = ((extra_height.clamp(32, 320) as f64) * scale_factor).round() as u32;

    if expanded {
        if let Ok(mut guard) = PRE_EXPAND_BOUNDS.lock() {
            if guard.is_none() {
                *guard = Some((pos.x, pos.y, current_size.width, current_size.height));
            }
        }
        let (orig_x, orig_y, _orig_w, orig_h) = PRE_EXPAND_BOUNDS
            .lock()
            .ok()
            .and_then(|g| *g)
            .unwrap_or((pos.x, pos.y, fw_u, fh_u));
        let bar_center_y = orig_y + (orig_h as i32) / 2;
        let monitor_mid_y = monitor.y + (monitor.height as i32) / 2;
        let open_down = bar_center_y < monitor_mid_y;
        let max_allowed_h = (monitor.height as i32 - 16).max(fh_u as i32) as u32;
        let next_h = (fh_u + extra_px).min(max_allowed_h);
        let max_y = (monitor.y + monitor.height as i32 - next_h as i32).max(monitor.y);
        let next_y = if open_down {
            orig_y.clamp(monitor.y, max_y)
        } else {
            (orig_y + orig_h as i32 - next_h as i32).clamp(monitor.y, max_y)
        };
        let max_x = (monitor.x + monitor.width as i32 - fw_u as i32).max(monitor.x);
        let clamped_x = orig_x.clamp(monitor.x, max_x);
        // Single atomic SetWindowPos call avoids double DWM/WebView2 redraws & flicker.
        set_window_bounds_atomic(&window, clamped_x, next_y, fw_u as i32, next_h as i32);
        apply_no_activate_style(&window);
        Some(if open_down { "down" } else { "up" }.to_string())
    } else {
        let saved = PRE_EXPAND_BOUNDS.lock().ok().and_then(|mut g| g.take());
        if let Some((orig_x, orig_y, orig_w, orig_h)) = saved {
            set_window_bounds_atomic(&window, orig_x, orig_y, orig_w as i32, orig_h as i32);
        } else {
            set_window_bounds_atomic(&window, pos.x, pos.y, fw_u as i32, fh_u as i32);
        }
        apply_no_activate_style(&window);
        Some("closed".to_string())
    }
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

    #[test]
    fn snaps_to_nearest_screen_edge() {
        let monitor = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let (lx, _, ledge) = snap_to_nearest_edge(30, 400, 490, 52, monitor);
        assert_eq!(lx, 0);
        assert_eq!(ledge, "left");

        let (rx, _, redge) = snap_to_nearest_edge(1400, 400, 490, 52, monitor);
        assert_eq!(rx, 1920 - 490);
        assert_eq!(redge, "right");

        let (_, ty, tedge) = snap_to_nearest_edge(700, 12, 490, 52, monitor);
        assert_eq!(ty, 0);
        assert_eq!(tedge, "top");

        let (_, by, bedge) = snap_to_nearest_edge(700, 1020, 490, 52, monitor);
        assert_eq!(by, 1080 - 52);
        assert_eq!(bedge, "bottom");
    }

    #[test]
    fn scales_dimensions_within_bounds() {
        let (w_min, h_min) = scaled_dimensions(10);
        assert_eq!((w_min, h_min), (241.0, 35.0));

        let (w_mid, h_mid) = scaled_dimensions(100);
        assert_eq!((w_mid, h_mid), (344.0, 50.0));

        let (w_max, h_max) = scaled_dimensions(300);
        assert_eq!((w_max, h_max), (516.0, 75.0));
    }
}
