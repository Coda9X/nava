use crate::window_manager::{create_main_window, toggle_main_window};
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
                let _ = create_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
