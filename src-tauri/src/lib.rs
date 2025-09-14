use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::Manager;

mod models;
mod legendary_binary;
mod downloader;
mod wine;
mod db;
mod commands;

use commands::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            #[cfg(target_os = "windows")]
            {
                use tauri::WindowEvent;
                let window = app.get_webview_window("main").unwrap();
                window.on_window_event(move |event| {
                    if let WindowEvent::Destroyed = event {
                        // Explicit cleanup for Windows Chrome webview issues
                        std::process::exit(0);
                    }
                });
            }

            // Initialize app state
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                match commands::AppState::new(app_handle.clone()).await {
                    Ok(state) => {
                        // Set app handle for downloader
                        state.downloader.set_app_handle(app_handle.clone()).await;
                        
                        // Start the download queue processor
                        state.start_download_queue_processor().await;
                        
                        app_handle.manage(Arc::new(Mutex::new(state)));
                        println!("✅ App state initialized with background download queue");
                    }
                    Err(e) => {
                        eprintln!("Failed to initialize app state: {}", e);
                        std::process::exit(1);
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(target_os = "windows")]
            match event {
                tauri::WindowEvent::CloseRequested { .. } => {
                    // Clean shutdown to prevent Chrome webview errors
                    window.app_handle().exit(0);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            check_auth_status,
            authenticate,
            authenticate_with_json,
            logout,
            get_games,
            get_installed_games,
            start_download,
            pause_download,
            resume_download,
            cancel_download,
            launch_game,
            get_wine_versions,
            verify_game,
            uninstall_game,
            get_game_info,
            update_game_config,
            install_wine_dependencies,
            check_wine_status,
            create_game_wine_prefix
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
