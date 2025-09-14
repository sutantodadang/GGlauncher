use crate::models::*;
use crate::{db::Database, downloader::GameDownloader, legendary_binary::LegendaryClient, wine::WineManager};
use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{mpsc, Mutex, RwLock};

pub struct AppState {
    pub legendary_client: LegendaryClient,
    pub downloader: GameDownloader,
    pub wine_manager: WineManager,
    pub database: Arc<Database>,
    pub download_progress_senders: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<DownloadProgress>>>>,
    pub download_queue_tx: Arc<Mutex<Option<mpsc::UnboundedSender<DownloadRequest>>>>,
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub app_name: String,
    pub install_path: Option<String>,
    pub app_handle: AppHandle,
}

impl AppState {
    pub async fn new(app_handle: AppHandle) -> Result<Self> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not find config directory"))?
            .join("gglauncher");

        let db_path = config_dir.join("database.db");
        let database = Database::new(&db_path).await?;
        let db_arc = Arc::new(database);
        let legendary_client = LegendaryClient::new(Some(db_arc.clone()), app_handle)?;
        let downloader = GameDownloader::new();
        let wine_manager = WineManager::new()?;

        Ok(Self {
            legendary_client,
            downloader,
            wine_manager,
            database: db_arc,
            download_progress_senders: Arc::new(RwLock::new(HashMap::new())),
            download_queue_tx: Arc::new(Mutex::new(None)),
        })
    }

    pub async fn start_download_queue_processor(&self) {
        let (queue_tx, mut queue_rx) = mpsc::unbounded_channel::<DownloadRequest>();
        
        // Store the sender
        {
            let mut queue_tx_guard = self.download_queue_tx.lock().await;
            *queue_tx_guard = Some(queue_tx);
        }

        // Clone what we need for the background processor
        let legendary_client = self.legendary_client.clone();
        let downloader = self.downloader.clone();
        let database = self.database.clone();
        let progress_senders = self.download_progress_senders.clone();

        // Start the background download queue processor
        tokio::spawn(async move {
            println!("🚀 Download queue processor started");
            
            while let Some(request) = queue_rx.recv().await {
                println!("📥 Processing download request for {}", request.app_name);
                
                // Process download request in background
                Self::process_download_request(
                    request,
                    legendary_client.clone(),
                    downloader.clone(),
                    database.clone(),
                    progress_senders.clone(),
                ).await;
            }
            
            println!("🛑 Download queue processor stopped");
        });
    }

    async fn process_download_request(
        request: DownloadRequest,
        legendary_client: LegendaryClient,
        downloader: GameDownloader,
        database: Arc<Database>,
        progress_senders: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<DownloadProgress>>>>,
    ) {
        let app_name = request.app_name.clone();
        let app_handle = request.app_handle.clone();

        // Send initial queued status
        let initial_progress = DownloadProgress {
            app_name: app_name.clone(),
            status: DownloadStatus::Queued,
            bytes_downloaded: 0,
            bytes_total: 0,
            files_completed: 0,
            files_total: 0,
            speed_bytes_per_sec: 0,
            eta_seconds: None,
            current_file: None,
            error_message: None,
        };
        let _ = app_handle.emit("download-progress", &initial_progress);

        // Step 1: Get game information from database to have all identifiers
        let game_info = match database.get_game(&app_name).await {
            Ok(Some(game)) => game,
            Ok(None) => {
                let error_progress = DownloadProgress {
                    app_name: app_name.clone(),
                    status: DownloadStatus::Failed,
                    bytes_downloaded: 0,
                    bytes_total: 0,
                    files_completed: 0,
                    files_total: 0,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                    current_file: None,
                    error_message: Some(format!("Game not found in library: {}", app_name)),
                };
                let _ = app_handle.emit("download-progress", &error_progress);
                eprintln!("Game not found in library: {}", app_name);
                return;
            }
            Err(e) => {
                let error_progress = DownloadProgress {
                    app_name: app_name.clone(),
                    status: DownloadStatus::Failed,
                    bytes_downloaded: 0,
                    bytes_total: 0,
                    files_completed: 0,
                    files_total: 0,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                    current_file: None,
                    error_message: Some(format!("Failed to get game info: {}", e)),
                };
                let _ = app_handle.emit("download-progress", &error_progress);
                eprintln!("Failed to get game info for {}: {}", app_name, e);
                return;
            }
        };

        // Step 2: Get the manifest using all available identifiers (this might take time, but it's in background)
        println!("🎮 Game data for {}: namespace='{}', catalog_item_id='{}', asset_id='{}', label_name='{}'", 
                game_info.app_name, game_info.namespace, game_info.catalog_item_id, game_info.asset_id, game_info.label_name);
        let manifest = match legendary_client.get_install_manifest_with_fallbacks(
            &game_info.namespace,
            &game_info.catalog_item_id,
            &game_info.app_name,
            &game_info.asset_id,
            &game_info.label_name,
        ).await {
            Ok(manifest) => manifest,
            Err(e) => {
                let error_message = if e.to_string().contains("browser-based game") {
                    "This is a browser-based game that cannot be downloaded. Please access it through the Epic Games Store.".to_string()
                } else if e.to_string().contains("not downloadable") {
                    "This content is not downloadable (may be DLC, browser game, or web-based content).".to_string()
                } else if e.to_string().contains("404 Not Found") {
                    "Game installation files not found. This game may not be available for download on your platform or account.".to_string()
                } else {
                    format!("Unable to download this game: {}", e)
                };
                
                let error_progress = DownloadProgress {
                    app_name: app_name.clone(),
                    status: DownloadStatus::Failed,
                    bytes_downloaded: 0,
                    bytes_total: 0,
                    files_completed: 0,
                    files_total: 0,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                    current_file: None,
                    error_message: Some(error_message),
                };
                let _ = app_handle.emit("download-progress", &error_progress);
                eprintln!("Failed to get install manifest for {}: {}", app_name, e);
                return;
            }
        };

        // Step 3: Determine install path
        let install_dir = if let Some(path) = request.install_path {
            PathBuf::from(path)
        } else {
            match dirs::home_dir() {
                Some(home) => home.join("Games").join(&app_name),
                None => {
                    let error_progress = DownloadProgress {
                        app_name: app_name.clone(),
                        status: DownloadStatus::Failed,
                        bytes_downloaded: 0,
                        bytes_total: 0,
                        files_completed: 0,
                        files_total: 0,
                        speed_bytes_per_sec: 0,
                        eta_seconds: None,
                        current_file: None,
                        error_message: Some("Could not find home directory".to_string()),
                    };
                    let _ = app_handle.emit("download-progress", &error_progress);
                    eprintln!("Could not find home directory for {}", app_name);
                    return;
                }
            }
        };

        // Step 4: Set up progress channels
        let (progress_tx, mut progress_rx) = mpsc::unbounded_channel::<DownloadProgress>();
        
        // Store sender for potential cancellation and set up downloader
        {
            let mut senders = progress_senders.write().await;
            senders.insert(app_name.clone(), progress_tx.clone());
            drop(senders);
            
            downloader.set_progress_sender(progress_tx).await;
        }
        
        // Spawn progress listener
        let app_handle_progress = app_handle.clone();
        let app_name_progress = app_name.clone();
        let progress_task = tokio::spawn(async move {
            while let Some(progress) = progress_rx.recv().await {
                // Emit progress to frontend
                let _ = app_handle_progress.emit("download-progress", &progress);
                
                // Log progress for debugging
                if progress.status == DownloadStatus::Downloading && progress.bytes_total > 0 {
                    let percentage = (progress.bytes_downloaded * 100) / progress.bytes_total;
                    if percentage % 10 == 0 { // Log every 10%
                        println!("📦 {} download progress: {}%", app_name_progress, percentage);
                    }
                }
            }
        });

        // Step 5: Start the actual download
        println!("🎮 Starting download for {}", app_name);
        let download_result = downloader.download_game(manifest, install_dir.clone()).await;

        // Step 5: Handle download result
        match download_result {
            Ok(()) => {
                // Mark as installed in database
                if let Err(e) = database.update_game_install_status(
                    &app_name, 
                    true, 
                    Some(&install_dir.to_string_lossy())
                ).await {
                    eprintln!("Failed to update database for {}: {}", app_name, e);
                }
                
                println!("✅ Download completed successfully for {}", app_name);
            }
            Err(e) => {
                // Send error status
                let error_progress = DownloadProgress {
                    app_name: app_name.clone(),
                    status: DownloadStatus::Failed,
                    bytes_downloaded: 0,
                    bytes_total: 0,
                    files_completed: 0,
                    files_total: 0,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                    current_file: None,
                    error_message: Some(e.to_string()),
                };
                let _ = app_handle.emit("download-progress", &error_progress);
                eprintln!("Download failed for {}: {}", app_name, e);
            }
        }

        // Clean up progress listener
        progress_task.abort();
        
        // Remove progress sender
        {
            let mut senders = progress_senders.write().await;
            senders.remove(&app_name);
        }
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
            println!("🔍 Auth status result: is_authenticated={}, username={:?}", 
                auth.is_authenticated, auth.username);
            // Always save the fresh auth status to database (this will update the username)
            if let Err(e) = app_state.database.save_auth_status(&auth).await {
                println!("⚠️ Failed to save auth status to database: {}", e);
            } else {
                println!("💾 Saved auth status to database");
            }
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
pub async fn authenticate_with_json(
    state: State<'_, Arc<Mutex<AppState>>>,
    auth_data: crate::models::AuthJsonData,
) -> Result<AuthStatus, String> {
    println!("🔑 Processing JSON authentication");
    println!("📋 Auth data received: redirect_url={:?}, authorization_code={}", auth_data.redirect_url, auth_data.authorization_code);

    let app_state = state.lock().await;

    match app_state.legendary_client.authenticate_with_json(auth_data).await {
        Ok(auth) => {
            println!("✅ JSON authentication successful for user: {:?}", auth.username);
            // Save to database
            let _ = app_state.database.save_auth_status(&auth).await;
            Ok(auth)
        }
        Err(e) => {
            println!("❌ JSON authentication failed: {}", e);
            Err(format!("JSON authentication failed: {}", e))
        }
    }
}

#[tauri::command]
pub async fn logout(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    match app_state.legendary_client.logout().await {
        Ok(_) => {
            // Clear auth status from database
            let _ = app_state.database.clear_auth_status().await;
            println!("✅ Successfully logged out from Epic Games");
            Ok(())
        }
        Err(e) => Err(format!("Logout failed: {}", e)),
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
        println!("🔄 Fetching games from Epic Games...");
        match app_state.legendary_client.get_games().await {
            Ok(games) => {
                println!("✅ Retrieved {} games from Epic Games", games.len());
                // Save games to database
                for game in &games {
                    let _ = app_state.database.insert_or_update_game(game).await;
                }
                Ok(games)
            }
            Err(e) => {
                println!("❌ Failed to fetch games from Epic Games: {}", e);
                Err(format!("Failed to fetch games from Legendary: {}", e))
            }
        }
    } else {
        // Return cached data from database, but fetch from Legendary if database is empty
        match app_state.database.get_all_games().await {
            Ok(games) => {
                if games.is_empty() {
                    println!("📦 No games in database, fetching from Epic Games...");
                    // Database is empty, fetch from Legendary automatically
                    match app_state.legendary_client.get_games().await {
                        Ok(fresh_games) => {
                            println!("✅ Retrieved {} games from Epic Games", fresh_games.len());
                            // Save games to database
                            for game in &fresh_games {
                                let _ = app_state.database.insert_or_update_game(game).await;
                            }
                            Ok(fresh_games)
                        }
                        Err(e) => {
                            println!("❌ Failed to fetch games from Epic Games: {}", e);
                            Err(format!("No games in database and failed to fetch from Legendary: {}", e))
                        }
                    }
                } else {
                    println!("📚 Loaded {} games from database", games.len());
                    Ok(games)
                }
            }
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
    
    // Get the download queue sender
    let queue_tx = {
        let queue_tx_guard = app_state.download_queue_tx.lock().await;
        queue_tx_guard.clone()
    };
    
    if let Some(sender) = queue_tx {
        // Create download request
        let request = DownloadRequest {
            app_name: app_name.clone(),
            install_path,
            app_handle,
        };
        
        // Send to queue for background processing
        sender.send(request).map_err(|e| {
            format!("Failed to queue download request: {}", e)
        })?;
        
        println!("📦 Queued download request for {}", app_name);
        Ok(())
    } else {
        Err("Download queue is not initialized".to_string())
    }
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
    match app_state.wine_manager.launch_game(&game, &options).await {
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
    let manifest = app_state.legendary_client.get_install_manifest(&game.namespace, &game.catalog_item_id, &app_name).await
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

#[tauri::command]
pub async fn get_game_info(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<Game, String> {
    let app_state = state.lock().await;
    
    app_state.database.get_game(&app_name).await
        .map_err(|e| format!("Database error: {}", e))?
        .ok_or_else(|| format!("Game {} not found", app_name))
}

#[tauri::command]
pub async fn update_game_config(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
    config: crate::wine::GameConfig,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    app_state.wine_manager.configure_game(&app_name, config).await
        .map_err(|e| format!("Failed to update game config: {}", e))
}

#[tauri::command]
pub async fn install_wine_dependencies(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
    dependencies: Vec<String>,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    // Get game from database to determine wine prefix
    let game = app_state.database.get_game(&app_name).await
        .map_err(|e| format!("Database error: {}", e))?
        .ok_or_else(|| format!("Game {} not found", app_name))?;

    let prefix_path = if let Some(prefix) = &game.install_path {
        PathBuf::from(prefix).parent().unwrap_or(&PathBuf::from("/tmp")).join(".wine")
    } else {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".wine_prefixes").join(&app_name)
    };

    app_state.wine_manager.install_dependencies(&prefix_path, &dependencies).await
        .map_err(|e| format!("Failed to install dependencies: {}", e))
}

#[tauri::command]
pub async fn check_wine_status(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<bool, String> {
    let app_state = state.lock().await;
    
    app_state.wine_manager.check_wine_installation().await
        .map_err(|e| format!("Failed to check Wine: {}", e))
}

#[tauri::command]
pub async fn create_game_wine_prefix(
    state: State<'_, Arc<Mutex<AppState>>>,
    app_name: String,
) -> Result<(), String> {
    let app_state = state.lock().await;
    
    let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    let prefix_path = home_dir.join(".wine_prefixes").join(&app_name);
    
    app_state.wine_manager.create_wine_prefix(&prefix_path).await
        .map_err(|e| format!("Failed to create wine prefix: {}", e))
}
