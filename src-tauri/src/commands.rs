use crate::models::*;
use crate::{db::Database, downloader::GameDownloader, legendary::LegendaryClient, wine::WineManager};
use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tokio::sync::{mpsc, Mutex, RwLock};

pub struct AppState {
    pub legendary_client: LegendaryClient,
    pub downloader: GameDownloader,
    pub wine_manager: WineManager,
    pub database: Database,
    pub download_progress_senders: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<DownloadProgress>>>>,
}

impl AppState {
    pub async fn new() -> Result<Self> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not find config directory"))?
            .join("gglauncher");

        let db_path = config_dir.join("database.db");
        let database = Database::new(&db_path).await?;

        let legendary_client = LegendaryClient::new();
        let downloader = GameDownloader::new();
        let wine_manager = WineManager::new()?;

        Ok(Self {
            legendary_client,
            downloader,
            wine_manager,
            database,
            download_progress_senders: Arc::new(RwLock::new(HashMap::new())),
        })
    }
}

#[tauri::command]
pub async fn check_auth_status(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<AuthStatus, String> {
    let app_state = state.lock().await;
    
    // First check local database
    if let Ok(Some(auth)) = app_state.database.get_auth_status().await {
        if auth.is_authenticated {
            // Verify with Legendary if token is still valid
            match app_state.legendary_client.check_auth().await {
                Ok(legendary_auth) => {
                    if legendary_auth.is_authenticated {
                        return Ok(legendary_auth);
                    }
                }
                Err(_) => {
                    // Token might be expired, continue with fresh check
                }
            }
        }
    }

    // Check with Legendary directly
    match app_state.legendary_client.check_auth().await {
        Ok(auth) => {
            // Save to database
            let _ = app_state.database.save_auth_status(&auth).await;
            Ok(auth)
        }
        Err(e) => Err(format!("Failed to check authentication: {}", e)),
    }
}

#[tauri::command]
pub async fn authenticate(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<AuthStatus, String> {
    let app_state = state.lock().await;
    
    match app_state.legendary_client.authenticate().await {
        Ok(auth) => {
            // Save to database
            let _ = app_state.database.save_auth_status(&auth).await;
            Ok(auth)
        }
        Err(e) => Err(format!("Authentication failed: {}", e)),
    }
}

#[tauri::command]
pub async fn get_games(
    state: State<'_, Arc<Mutex<AppState>>>,
    refresh_from_legendary: Option<bool>,
) -> Result<Vec<Game>, String> {
    let app_state = state.lock().await;
    
    if refresh_from_legendary.unwrap_or(false) {
        // Fetch fresh data from Legendary
        match app_state.legendary_client.get_games().await {
            Ok(games) => {
                // Save games to database
                for game in &games {
                    let _ = app_state.database.insert_or_update_game(game).await;
                }
                Ok(games)
            }
            Err(e) => Err(format!("Failed to fetch games from Legendary: {}", e)),
        }
    } else {
        // Return cached data from database
        match app_state.database.get_all_games().await {
            Ok(games) => Ok(games),
            Err(e) => Err(format!("Failed to get games from database: {}", e)),
        }
    }
}

#[tauri::command]
pub async fn get_installed_games(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<Vec<Game>, String> {
    let app_state = state.lock().await;
    
    // Get both from Legendary and database
    let legendary_games = app_state.legendary_client.get_installed_games().await
        .unwrap_or_default();
    
    // Update database with Legendary data
    for game in &legendary_games {
        let _ = app_state.database.insert_or_update_game(game).await;
    }
    
    // Return from database (source of truth)
    match app_state.database.get_installed_games().await {
        Ok(games) => Ok(games),
        Err(e) => Err(format!("Failed to get installed games: {}", e)),
    }
}

#[tauri::command]
pub async fn start_download(
    app_handle: AppHandle,
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
    install_path: Option<String>,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    // Get install manifest from Legendary
    let manifest = app_state.legendary_client.get_install_manifest(&app_name).await
        .map_err(|e| format!("Failed to get install manifest: {}", e))?;

    // Determine install path
    let install_dir = if let Some(path) = install_path {
        PathBuf::from(path)
    } else {
        let games_dir = dirs::home_dir()
            .ok_or_else(|| "Could not find home directory".to_string())?
            .join("Games")
            .join(&app_name);
        games_dir
    };

    // Create progress channel
    let (progress_tx, mut progress_rx) = mpsc::unbounded_channel::<DownloadProgress>();
    
    // Store sender for potential cancellation
    {
        let mut senders = app_state.download_progress_senders.write().await;
        senders.insert(app_name.clone(), progress_tx.clone());
    }

    // Set up downloader progress sender
    app_state.downloader.set_progress_sender(progress_tx).await;

    let app_handle_clone = app_handle.clone();
    let app_name_clone = app_name.clone();
    
    // Spawn progress listener
    tokio::spawn(async move {
        while let Some(progress) = progress_rx.recv().await {
            // Emit progress to frontend
            let _ = app_handle_clone.emit("download-progress", &progress);
            
            // Save progress to database (optional, for persistence)
            // Note: In a real implementation, you might want to save less frequently
        }
    });

    let downloader = &app_state.downloader;
    let database = &app_state.database;
    let manifest_clone = manifest.clone();
    let install_dir_clone = install_dir.clone();
    let app_name_for_task = app_name.clone();
    let db_clone = database;

    // Start download in background
    tokio::spawn(async move {
        match downloader.download_game(manifest_clone, install_dir_clone).await {
            Ok(()) => {
                // Mark as installed in database
                let _ = db_clone.update_game_install_status(&app_name_for_task, true, Some(&install_dir.to_string_lossy())).await;
            }
            Err(e) => {
                eprintln!("Download failed for {}: {}", app_name_for_task, e);
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn pause_download(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    app_state.downloader.pause_download(&app_name).await
        .map_err(|e| format!("Failed to pause download: {}", e))
}

#[tauri::command]
pub async fn resume_download(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    app_state.downloader.resume_download(&app_name).await
        .map_err(|e| format!("Failed to resume download: {}", e))
}

#[tauri::command]
pub async fn cancel_download(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    // Remove progress sender
    {
        let mut senders = app_state.download_progress_senders.write().await;
        senders.remove(&app_name);
    }
    
    app_state.downloader.cancel_download(&app_name).await
        .map_err(|e| format!("Failed to cancel download: {}", e))
}

#[tauri::command]
pub async fn launch_game(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
    launch_options: Option<LaunchOptions>,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    // Get game info from database
    let game = app_state.database.get_game(&app_name).await
        .map_err(|e| format!("Database error: {}", e))?
        .ok_or_else(|| format!("Game {} not found", app_name))?;

    if !game.installed {
        return Err("Game is not installed".to_string());
    }

    // Use provided launch options or create default ones
    let options = launch_options.unwrap_or_else(|| LaunchOptions {
        app_name: app_name.clone(),
        wine_prefix: None,
        proton_version: None,
        additional_args: vec![],
        environment_vars: std::collections::HashMap::new(),
        working_directory: game.install_path.clone(),
    });

    // Launch the game
    match app_state.wine_manager.launch_game(options).await {
        Ok(mut child) => {
            // Optionally monitor the game process
            tokio::spawn(async move {
                let _ = child.wait().await;
                println!("Game {} has exited", app_name);
            });
            Ok(())
        }
        Err(e) => Err(format!("Failed to launch game: {}", e)),
    }
}

#[tauri::command]
pub async fn get_wine_versions(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<Vec<String>, String> {
    let app_state = state.lock().await;
    
    // Check if Wine is installed
    let wine_installed = app_state.wine_manager.check_wine_installation().await
        .unwrap_or(false);

    if !wine_installed {
        return Ok(vec![]);
    }

    // Get Proton versions
    match app_state.wine_manager.get_proton_versions().await {
        Ok(versions) => Ok(versions),
        Err(_) => Ok(vec!["System Wine".to_string()]), // Fallback to system Wine
    }
}

#[tauri::command]
pub async fn verify_game(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<bool, String> {
    let app_state = state.lock().await;
    
    // Get game from database
    let game = app_state.database.get_game(&app_name).await
        .map_err(|e| format!("Database error: {}", e))?
        .ok_or_else(|| format!("Game {} not found", app_name))?;

    if !game.installed || game.install_path.is_none() {
        return Err("Game is not installed".to_string());
    }

    // Get manifest for verification
    let manifest = app_state.legendary_client.get_install_manifest(&app_name).await
        .map_err(|e| format!("Failed to get manifest: {}", e))?;

    let install_path = PathBuf::from(game.install_path.unwrap());
    
    // Verify installation using downloader's verification logic
    match app_state.downloader.verify_installation(&manifest, &install_path).await {
        Ok(()) => Ok(true),
        Err(_) => Ok(false),
    }
}

#[tauri::command]
pub async fn uninstall_game(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    // Get game from database
    let game = app_state.database.get_game(&app_name).await
        .map_err(|e| format!("Database error: {}", e))?
        .ok_or_else(|| format!("Game {} not found", app_name))?;

    if !game.installed || game.install_path.is_none() {
        return Err("Game is not installed".to_string());
    }

    let install_path = PathBuf::from(game.install_path.unwrap());
    
    // Remove game files
    match tokio::fs::remove_dir_all(&install_path).await {
        Ok(()) => {
            // Update database
            app_state.database.update_game_install_status(&app_name, false, None).await
                .map_err(|e| format!("Failed to update database: {}", e))?;
            Ok(())
        }
        Err(e) => Err(format!("Failed to remove game files: {}", e)),
    }
}
