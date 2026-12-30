use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const MAIN_WINDOW_LABEL: &str = "main";
const DEFAULT_WIDTH: f64 = 1060.0;
const DEFAULT_HEIGHT: f64 = 670.0;
const MIN_WIDTH: f64 = 760.0;
const MIN_HEIGHT: f64 = 520.0;

#[cfg(target_os = "windows")]
fn suspend_webview(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
        use webview2_com::TrySuspendCompletedHandler;
        use windows_core::Interface;

        unsafe {
            let controller = webview.controller();
            // Microsoft docs require SetIsVisible(false) BEFORE TrySuspend.
            // Do NOT mix MemoryUsageTargetLevel with TrySuspend/Resume.
            let _ = controller.SetIsVisible(false);
            if let Ok(core) = controller.CoreWebView2() {
                if let Ok(webview3) = core.cast::<ICoreWebView2_3>() {
                    let handler = TrySuspendCompletedHandler::create(Box::new(|hr, is_successful| {
                        #[cfg(debug_assertions)]
                        {
                            eprintln!(
                                "[nava] WebView2 TrySuspend finished: hr={hr:?}, is_successful={is_successful}"
                            );
                        }
                        let _ = (hr, is_successful);
                        Ok(())
                    }));
                    let _ = webview3.TrySuspend(&handler);
                }
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn suspend_webview(_window: &tauri::WebviewWindow) {}

#[cfg(target_os = "windows")]
fn resume_webview(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
        use windows_core::Interface;

        unsafe {
            let controller = webview.controller();
            if let Ok(core) = controller.CoreWebView2() {
                if let Ok(webview3) = core.cast::<ICoreWebView2_3>() {
                    let _ = webview3.Resume();
                }
            }
            let _ = controller.SetIsVisible(true);
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn resume_webview(_window: &tauri::WebviewWindow) {}

pub fn hide_and_suspend_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.hide();
        suspend_webview(&window);
    }
    Ok(())
}

pub fn resume_and_show_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        crate::apply_hardening(&window);
        resume_webview(&window);
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(())
}

pub fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    let hardened = crate::is_hardened_for_app(app);
    if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
        return resume_and_show_main_window(app);
    }

    let window =
        WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, WebviewUrl::App("index.html".into()))
            .title("Nava")
            .decorations(false)
            .transparent(false)
            .resizable(true)
            .devtools(!hardened)
            .inner_size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
            .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
            .center()
            .focused(true)
            .build()?;

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let quitting = app_handle
                .state::<crate::AppState>()
                .quitting
                .load(std::sync::atomic::Ordering::SeqCst);
            if !quitting {
                api.prevent_close();
                let _ = hide_and_suspend_main_window(&app_handle);
            }
        }
    });

    crate::apply_hardening(&window);
    Ok(())
}

#[allow(dead_code)]
pub fn destroy_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.destroy()?;
    }
    Ok(())
}

pub fn toggle_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        if window.is_visible().unwrap_or(false) {
            hide_and_suspend_main_window(app)
        } else {
            resume_and_show_main_window(app)
        }
    } else {
        create_main_window(app)
    }
}

pub fn minimize_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.minimize()?;
    }
    Ok(())
}
