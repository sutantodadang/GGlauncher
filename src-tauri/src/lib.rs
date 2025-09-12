use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::Manager;

mod models;
mod legendary;
mod downloader;
mod wine;
mod db;
mod commands;

use commands::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Initialize app state
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                match commands::AppState::new().await {
                    Ok(mut state) => {
                        // Set app handle for downloader
                        state.downloader.set_app_handle(app_handle.clone()).await;
                        app_handle.manage(Arc::new(Mutex::new(state)));
                    }
                    Err(e) => {
                        eprintln!("Failed to initialize app state: {}", e);
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_auth_status,
            authenticate,
            get_games,
            get_installed_games,
            start_download,
            pause_download,
            resume_download,
            cancel_download,
            launch_game,
            get_wine_versions,
            verify_game,
            uninstall_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
