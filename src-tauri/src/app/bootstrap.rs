use std::path::PathBuf;
use std::sync::Arc;

use crate::app::clock::{SystemClock, UuidV7Source};
use crate::app::state::AppState;

/// Private application data folder. On Windows this is `%LOCALAPPDATA%\Kivo`.
pub fn default_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("Kivo");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("Kivo");
        }
    }
    std::env::temp_dir().join("Kivo")
}

/// Starts the desktop process. One process owns one active workspace writer.
pub fn run() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    let state = AppState::new(
        default_data_dir(),
        Arc::new(SystemClock),
        Arc::new(UuidV7Source),
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            crate::platform::windows::focus_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            crate::commands::workspace::boot_offline,
            crate::commands::workspace::choose_root,
            crate::commands::workspace::workspace_list,
            crate::commands::workspace::workspace_create,
            crate::commands::workspace::workspace_switch,
            crate::commands::workspace::workspace_relink,
            crate::commands::workspace::workspace_retry,
            crate::commands::projects::topic_list,
            crate::commands::projects::topic_save,
            crate::commands::projects::topic_trash,
            crate::commands::projects::topic_restore,
            crate::commands::projects::project_list,
            crate::commands::projects::project_get,
            crate::commands::projects::project_save,
            crate::commands::projects::project_archive,
            crate::commands::projects::project_trash,
            crate::commands::projects::project_restore,
            crate::commands::projects::project_list_trash,
            crate::commands::projects::project_touch,
            crate::commands::settings::settings_get,
            crate::commands::settings::settings_set,
            crate::commands::settings::diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kivo");
}
