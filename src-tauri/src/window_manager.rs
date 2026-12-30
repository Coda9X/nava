use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW_LABEL: &str = "main";
const DEFAULT_WIDTH: f64 = 1060.0;
const DEFAULT_HEIGHT: f64 = 670.0;
const MIN_WIDTH: f64 = 760.0;
const MIN_HEIGHT: f64 = 520.0;

pub fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    let hardened = crate::is_hardened_for_app(app);
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        crate::apply_hardening(&window, hardened);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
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

    crate::apply_hardening(&window, hardened);
    Ok(())
}

pub fn destroy_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.destroy()?;
    }
    Ok(())
}

pub fn toggle_main_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
        destroy_main_window(app)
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
