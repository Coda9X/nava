use crate::window_manager::{create_main_window, resume_and_show_main_window, toggle_main_window, MAIN_WINDOW_LABEL};
use crate::AppState;
use std::sync::atomic::Ordering;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "nava-tray";
const MENU_SHOW_HIDE_ID: &str = "show_hide";
const MENU_QUIT_ID: &str = "quit";

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_hide = MenuItemBuilder::with_id(MENU_SHOW_HIDE_ID, "Show / Hide").build(app)?;
    let quit = MenuItemBuilder::with_id(MENU_QUIT_ID, "Quit").build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&show_hide)
        .separator()
        .item(&quit)
        .build()?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("Nava")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW_HIDE_ID => {
                let _ = toggle_main_window(app);
            }
            MENU_QUIT_ID => {
                let state = app.state::<AppState>();
                state.quitting.store(true, Ordering::SeqCst);
                if let Ok(mut mic_guard) = state.mic.lock() {
                    if mic_guard.is_recording() {
                        mic_guard.stop();
                    }
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
                    let _ = resume_and_show_main_window(app);
                } else {
                    let _ = create_main_window(app);
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
