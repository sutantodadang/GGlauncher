use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::models::*;
use crate::db::Database;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpicTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub account_id: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
struct EpicUserInfo {
    id: String,
    #[serde(rename = "displayName", alias = "display_name", default = "default_display_name")]
    display_name: String,
}

fn default_display_name() -> String {
    "Epic User".to_string()
}

#[derive(Debug, Deserialize)]
struct EpicTokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    token_type: String,
}

#[derive(Clone)]
pub struct LegendaryClient {
    pub client: Arc<Client>,
    pub auth: Arc<Mutex<LegendaryAuth>>,
    pub library: LegendaryLibrary,
    pub manifest: LegendaryManifest,
}

impl LegendaryClient {
    pub fn new(database: Option<Arc<Database>>) -> Result<Self> {
        let client = Arc::new(
            Client::builder()
                .cookie_store(true)
                .user_agent("EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
                .build()?,
        );

        let mut auth = LegendaryAuth::new();
        if let Some(db) = &database {
            auth.set_database(db.clone());
        }
        let auth = Arc::new(Mutex::new(auth));
        let library = LegendaryLibrary::new();
        let manifest = LegendaryManifest::new();

        Ok(Self {
            client,
            auth,
            library,
            manifest,
        })
    }

    pub async fn authenticate(&self) -> Result<AuthStatus> {
        let mut auth = self.auth.lock().await;

        // First try to load saved tokens
        if auth.load_saved_tokens().await? {
            return auth.check_auth_status().await;
        }

        // If no saved tokens or they're invalid, do fresh authentication
        auth.authenticate().await
    }

    pub async fn authenticate_with_json(&self, auth_data: crate::models::AuthJsonData) -> Result<AuthStatus> {
        let mut auth = self.auth.lock().await;
        auth.authenticate_with_json(auth_data).await
    }

    pub async fn check_auth(&self) -> Result<AuthStatus> {
        let mut auth = self.auth.lock().await;

        // Try to load saved tokens if we don't have any
        if !auth.has_tokens() {
            let _ = auth.load_saved_tokens().await;
        }

        auth.check_auth_status().await
    }

    pub async fn get_games(&self) -> Result<Vec<Game>> {
        let auth_guard = self.auth.lock().await;
        if !auth_guard.is_authenticated().await? {
            return Err(anyhow::anyhow!("Not authenticated"));
        }

        let access_token = auth_guard.get_access_token().await?;
        drop(auth_guard);

        self.library.get_owned_games(&access_token).await
    }

    pub async fn get_installed_games(&self) -> Result<Vec<Game>> {
        // For now, return empty list - this would be populated from local database
        // or by scanning installation directories
        Ok(Vec::new())
    }

    pub async fn get_game_manifest(&self, namespace: &str, catalog_item_id: &str, app_name: &str, platform: &str) -> Result<DownloadManifest> {
        let auth_guard = self.auth.lock().await;
        if !auth_guard.is_authenticated().await? {
            return Err(anyhow::anyhow!("Not authenticated"));
        }

        let access_token = auth_guard.get_access_token().await?;
        drop(auth_guard);

        self.manifest.get_manifest(namespace, catalog_item_id, app_name, platform, &access_token).await
    }

    pub async fn get_install_manifest(&self, namespace: &str, catalog_item_id: &str, app_name: &str) -> Result<DownloadManifest> {
        // Default to Windows platform for now
        self.get_game_manifest(namespace, catalog_item_id, app_name, "Windows").await
    }

    pub async fn get_install_manifest_with_fallbacks(
        &self,
        namespace: &str,
        catalog_item_id: &str,
        app_name: &str,
        asset_id: &str,
        label_name: &str,
    ) -> Result<DownloadManifest> {
        let auth_guard = self.auth.lock().await;
        if !auth_guard.is_authenticated().await? {
            return Err(anyhow::anyhow!("Not authenticated"));
        }

        let access_token = auth_guard.get_access_token().await?;
        drop(auth_guard);

        self.manifest.get_manifest_with_fallbacks(
            namespace,
            catalog_item_id,
            app_name,
            asset_id,
            label_name,
            "Windows",
            &access_token,
        ).await
    }

    pub async fn logout(&self) -> Result<()> {
        let mut auth = self.auth.lock().await;
        auth.logout().await
    }
}

// Wrapper struct for calling legendary binary
pub struct LegendaryWrapper;

impl LegendaryWrapper {
    pub fn call_legendary(args: &[&str]) -> Result<String> {
        // Get the directory where the current executable is located
        let exe_path = std::env::current_exe()?;
        let exe_dir = exe_path.parent().unwrap_or(std::path::Path::new("."));
        let legendary_path = exe_dir.join("legendary.exe");

        let output = Command::new(legendary_path)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()?;

        if output.status.success() {
            let stdout = String::from_utf8(output.stdout)?;
            Ok(stdout)
        } else {
            let stderr = String::from_utf8(output.stderr)?;
            Err(anyhow!("Legendary command failed: {}", stderr))
        }
    }

    pub fn call_legendary_interactive(args: &[&str]) -> Result<String> {
        // For interactive commands like auth, we need different stdio handling
        let exe_path = std::env::current_exe()?;
        let exe_dir = exe_path.parent().unwrap_or(std::path::Path::new("."));
        let legendary_path = exe_dir.join("legendary.exe");

        let output = Command::new(legendary_path)
            .args(args)
            .stdin(Stdio::null())  // Don't provide stdin to avoid EOF errors for non-auth commands
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()?;

        if output.status.success() {
            let stdout = String::from_utf8(output.stdout)?;
            Ok(stdout)
        } else {
            let stderr = String::from_utf8(output.stderr)?;
            Err(anyhow!("Legendary command failed: {}", stderr))
        }
    }

    pub fn call_legendary_auth_background(args: &[&str]) -> Result<String> {
        // For authentication commands that run in background without blocking
        let exe_path = std::env::current_exe()?;
        let exe_dir = exe_path.parent().unwrap_or(std::path::Path::new("."));
        let legendary_path = exe_dir.join("legendary.exe");

        // Spawn the process without waiting for completion
        let mut child = Command::new(legendary_path)
            .args(args)
            .stdin(Stdio::null())  // Don't inherit stdin to avoid blocking
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        // Wait for the process to complete (but it will run in background)
        let output = child.wait_with_output()?;

        if output.status.success() {
            let stdout = String::from_utf8(output.stdout)?;
            Ok(stdout)
        } else {
            let stderr = String::from_utf8(output.stderr)?;
            Err(anyhow!("Legendary command failed: {}", stderr))
        }
    }

    pub async fn call_legendary_auth_background_async(args: &[&str]) -> Result<String> {
        // For authentication that runs in background without blocking UI
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        tokio::task::spawn_blocking(move || {
            let args_ref: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            Self::call_legendary_auth_background(&args_ref)
        }).await?
    }

    pub async fn call_legendary_async(args: &[&str]) -> Result<String> {
        // For async operations, we still use blocking calls but wrap them
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        tokio::task::spawn_blocking(move || {
            let args_ref: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            Self::call_legendary(&args_ref)
        }).await?
    }

    pub async fn call_legendary_interactive_async(args: &[&str]) -> Result<String> {
        // For interactive async operations
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        tokio::task::spawn_blocking(move || {
            let args_ref: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            Self::call_legendary_interactive(&args_ref)
        }).await?
    }

    pub async fn call_legendary_auth_async(args: &[&str]) -> Result<String> {
        // For authentication async operations with stdin support
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        tokio::task::spawn_blocking(move || {
            let args_ref: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            Self::call_legendary_auth_background(&args_ref)
        }).await?
    }

    pub async fn call_legendary_with_yes_async(args: &[&str]) -> Result<String> {
        // For commands that need --yes flag to avoid interactive prompts
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        tokio::task::spawn_blocking(move || {
            let mut args_with_yes = vec!["--yes".to_string()];
            args_with_yes.extend(args_vec);
            let args_ref: Vec<&str> = args_with_yes.iter().map(|s| s.as_str()).collect();
            Self::call_legendary_interactive(&args_ref)
        }).await?
    }
}

// Authentication module that uses legendary binary
pub struct LegendaryAuth {
    tokens: Option<EpicTokens>,
    database: Option<Arc<Database>>,
}

impl LegendaryAuth {
    pub fn new() -> Self {
        Self {
            tokens: None,
            database: None,
        }
    }

    pub fn set_database(&mut self, database: Arc<Database>) {
        self.database = Some(database);
    }

    pub async fn load_saved_tokens(&mut self) -> Result<bool> {
        if let Some(db) = &self.database {
            if let Some(tokens) = db.get_epic_tokens().await? {
                // Check if tokens are still valid
                if chrono::Utc::now() < tokens.expires_at {
                    self.tokens = Some(tokens);
                    return Ok(true);
                } else {
                    // Try to refresh expired tokens
                    self.tokens = Some(tokens);
                    if self.refresh_tokens().await.is_ok() {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    pub async fn authenticate(&mut self) -> Result<AuthStatus> {
        // First check if already authenticated
        if let Ok(status) = self.check_auth_status().await {
            if status.is_authenticated {
                println!("✅ Already authenticated with Epic Games");
                return Ok(status);
            }
        }

        println!("🚀 Starting Epic Games authentication via legendary...");
        println!("🌐 Opening browser for Epic Games login...");

        // Use legendary's auth with --disable-webview to open external browser
        // This should not block and will open the browser immediately
        match LegendaryWrapper::call_legendary_auth_background_async(&["auth", "--disable-webview"]).await {
            Ok(output) => {
                println!("✅ Legendary authentication completed");
                // Parse the output to extract user info
                self.parse_auth_output(&output).await
            }
            Err(e) => {
                println!("❌ Legendary web auth failed: {}", e);
                println!("🔄 Trying authentication without webview flag...");

                // Fallback: Try without the --disable-webview flag
                match LegendaryWrapper::call_legendary_auth_background_async(&["auth"]).await {
                    Ok(output) => {
                        println!("✅ Legendary authentication successful");
                        self.parse_auth_output(&output).await
                    }
                    Err(e2) => {
                        println!("❌ All authentication methods failed:");
                        println!("   - Web auth with --disable-webview: {}", e);
                        println!("   - Web auth without flag: {}", e2);
                        println!("");
                        println!("📝 The authentication process opened your browser.");
                        println!("   Please complete the login in your browser, then use the JSON method.");
                        println!("   If you don't see a browser window, try the JSON authentication method instead.");
                        Err(anyhow!("Authentication initiated. Please complete login in browser and use JSON method."))
                    }
                }
            }
        }
    }

    pub async fn authenticate_with_json(&mut self, auth_data: crate::models::AuthJsonData) -> Result<AuthStatus> {
        println!("🔑 Starting Epic Games authentication with JSON...");
        println!("📋 Authorization Code: {}", auth_data.authorization_code);
        println!("🔗 Redirect URL: {:?}", auth_data.redirect_url);

        // Use legendary's auth command with authorization code
        let auth_args = ["auth", "--code", &auth_data.authorization_code];

        match LegendaryWrapper::call_legendary_async(&auth_args).await {
            Ok(output) => {
                println!("✅ Legendary JSON authentication completed");
                println!("📄 Auth output: {}", output);
                // Parse the output to extract user info
                self.parse_auth_output(&output).await
            }
            Err(e) => {
                println!("❌ Legendary JSON auth failed: {}", e);

                // Check for specific error cases and provide better error messages
                let error_str = e.to_string();
                if error_str.contains("authorization_code_not_found") {
                    Err(anyhow!("Authorization code has expired or was already used. Please get a new code from Epic Games login."))
                } else if error_str.contains("InvalidCredentials") {
                    Err(anyhow!("Invalid authorization code. Please check the code and try again."))
                } else if error_str.contains("authorization_code") && error_str.contains("expired") {
                    Err(anyhow!("Authorization code has expired. Please get a fresh code from Epic Games login."))
                } else {
                    Err(anyhow!("Authentication failed: {}", error_str))
                }
            }
        }
    }

    async fn parse_auth_output(&mut self, _output: &str) -> Result<AuthStatus> {
        // Try to get user info from legendary status command
        match LegendaryWrapper::call_legendary_async(&["status"]).await {
            Ok(status_output) => {
                // Debug: print the raw output to see what we're getting
                println!("🔍 Legendary status output:\n{}", status_output);
                
                // Parse the user info
                let username = self.extract_username_from_status(&status_output);
                println!("👤 Extracted username: '{}'", username);
                let expires_at = chrono::Utc::now() + chrono::Duration::hours(8); // Assume 8 hours validity

                let epic_tokens = EpicTokens {
                    access_token: "placeholder".to_string(), // We'll get this from legendary when needed
                    refresh_token: "placeholder".to_string(),
                    expires_at,
                    account_id: "placeholder".to_string(),
                    display_name: username.clone(),
                };

                self.tokens = Some(epic_tokens.clone());
                
                // Ensure the username is properly saved for future use
                println!("💾 Saving username '{}' to tokens", username);

                // Save tokens to database
                if let Some(db) = &self.database {
                    let _ = db.save_epic_tokens(&epic_tokens).await;
                }

                Ok(AuthStatus {
                    is_authenticated: true,
                    username: Some(username),
                    expires_at: Some(expires_at),
                })
            }
            Err(e) => {
                println!("⚠️  Could not get user info: {}", e);
                Ok(AuthStatus {
                    is_authenticated: true,
                    username: Some("Epic User".to_string()),
                    expires_at: Some(chrono::Utc::now() + chrono::Duration::hours(8)),
                })
            }
        }
    }

    fn extract_username_from_info(&self, info_output: &str) -> String {
        // Parse legendary auth --info output
        for line in info_output.lines() {
            // Try multiple possible patterns for username
            if line.contains("Account name:") || line.contains("Display name:") || line.contains("Username:") {
                if let Some(name) = line.split(':').nth(1) {
                    let username = name.trim().to_string();
                    if !username.is_empty() {
                        return username;
                    }
                }
            }
            // Try to parse JSON-like output if present
            if line.contains("\"displayName\"") {
                if let Some(start) = line.find("\"displayName\":\"") {
                    let start = start + 15; // length of '"displayName":"'
                    if let Some(end) = line[start..].find('"') {
                        let username = line[start..start + end].to_string();
                        if !username.is_empty() {
                            return username;
                        }
                    }
                }
            }
        }
        "Epic User".to_string()
    }

    fn extract_username_from_status(&self, status_output: &str) -> String {
        // Parse legendary status output to extract Epic account name
        for line in status_output.lines() {
            if line.starts_with("Epic account:") {
                if let Some(name) = line.split(':').nth(1) {
                    let username = name.trim().to_string();
                    if !username.is_empty() {
                        println!("✅ Found username from status: '{}'", username);
                        return username;
                    }
                }
            }
        }
        println!("⚠️ Could not find username in status output");
        "Epic User".to_string()
    }

    pub async fn check_auth_status(&self) -> Result<AuthStatus> {
        match &self.tokens {
            Some(tokens) => {
                if chrono::Utc::now() < tokens.expires_at {
                    let username = tokens.display_name.clone();

                    Ok(AuthStatus {
                        is_authenticated: true,
                        username: Some(username),
                        expires_at: Some(tokens.expires_at),
                    })
                } else {
                    Ok(AuthStatus {
                        is_authenticated: false,
                        username: None,
                        expires_at: None,
                    })
                }
            }
            None => Ok(AuthStatus {
                is_authenticated: false,
                username: None,
                expires_at: None,
            }),
        }
    }

    pub async fn is_authenticated(&self) -> Result<bool> {
        let status = self.check_auth_status().await?;
        Ok(status.is_authenticated)
    }

    pub async fn get_access_token(&self) -> Result<String> {
        match &self.tokens {
            Some(tokens) => {
                if chrono::Utc::now() < tokens.expires_at {
                    // Get fresh token from legendary
                    match LegendaryWrapper::call_legendary_async(&["auth", "--token"]).await {
                        Ok(token_output) => {
                            let token = token_output.trim().to_string();
                            Ok(token)
                        }
                        Err(_) => Ok(tokens.access_token.clone()),
                    }
                } else {
                    Err(anyhow!("Access token expired"))
                }
            }
            None => Err(anyhow!("Not authenticated")),
        }
    }

    async fn refresh_tokens(&mut self) -> Result<()> {
        // Try to refresh using legendary
        match LegendaryWrapper::call_legendary_async(&["auth", "--refresh"]).await {
            Ok(_) => {
                println!("✅ Tokens refreshed successfully");
                Ok(())
            }
            Err(e) => {
                println!("❌ Token refresh failed: {}", e);
                Err(e)
            }
        }
    }

    pub fn get_tokens(&self) -> Option<&EpicTokens> {
        self.tokens.as_ref()
    }

    pub fn set_tokens(&mut self, tokens: EpicTokens) {
        self.tokens = Some(tokens);
    }

    pub async fn logout(&mut self) -> Result<()> {
        println!("🚪 Logging out...");

        // Clear tokens from memory
        self.tokens = None;

        // Clear tokens from database
        if let Some(db) = &self.database {
            if let Err(e) = db.clear_epic_tokens().await {
                println!("⚠️  Warning: Failed to clear tokens from database: {}", e);
            } else {
                println!("💾 Tokens cleared from database");
            }
        }

        // Call legendary logout
        match LegendaryWrapper::call_legendary_async(&["auth", "--delete"]).await {
            Ok(_) => println!("✅ Legendary logout successful"),
            Err(e) => println!("⚠️  Legendary logout warning: {}", e),
        }

        println!("✅ Successfully logged out from Epic Games");
        Ok(())
    }

    pub fn has_tokens(&self) -> bool {
        self.tokens.is_some()
    }
}

// Library module that uses legendary binary
#[derive(Clone)]
pub struct LegendaryLibrary;

impl LegendaryLibrary {
    pub fn new() -> Self {
        Self
    }

    pub async fn get_owned_games(&self, _access_token: &str) -> Result<Vec<Game>> {
        println!("🎮 Fetching owned games from Epic Games via legendary...");

        // Call legendary list-games --json
        match LegendaryWrapper::call_legendary_async(&["list-games", "--json"]).await {
            Ok(json_output) => {
                self.parse_games_json(&json_output)
            }
            Err(e) => {
                println!("❌ Failed to get games from legendary: {}", e);
                Err(e)
            }
        }
    }

    fn parse_games_json(&self, json_output: &str) -> Result<Vec<Game>> {
        // Parse the JSON output from legendary list-games --json
        // The output is an array of game objects, not a map
        let games_data: Vec<serde_json::Value> = serde_json::from_str(json_output)?;

        println!("🔍 Debug: First game object structure:");
        if let Some(first_game) = games_data.first() {
            println!("🔍 First game JSON: {}", serde_json::to_string_pretty(first_game).unwrap_or("Failed to serialize".to_string()));
        }

        let mut games = Vec::new();

        for (index, game_value) in games_data.iter().enumerate() {
            if let Some(game_obj) = game_value.as_object() {
                // Debug first few games
                if index < 3 {
                    println!("🔍 Game {} keys: {:?}", index, game_obj.keys().collect::<Vec<_>>());
                }

                // Extract app_name from the object - try multiple possible field names
                let app_name = game_obj.get("app_name")
                    .or_else(|| game_obj.get("appName"))
                    .or_else(|| game_obj.get("id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();

                // Extract title - try multiple possible field names
                let app_title = game_obj.get("title")
                    .or_else(|| game_obj.get("app_title"))
                    .or_else(|| game_obj.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&app_name)
                    .to_string();

                // Extract developer/publisher info
                let developer = game_obj.get("developer")
                    .or_else(|| game_obj.get("metadata"))
                    .and_then(|v| v.get("developer"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let publisher = game_obj.get("publisher")
                    .or_else(|| game_obj.get("metadata"))
                    .and_then(|v| v.get("publisher"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                // Extract image URLs from metadata.keyImages
                let tall_cover = game_obj.get("metadata")
                    .and_then(|v| v.get("keyImages"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.iter().find(|img| {
                        img.get("type").and_then(|t| t.as_str()) == Some("DieselGameBoxTall")
                    }))
                    .and_then(|img| img.get("url"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let wide_cover = game_obj.get("metadata")
                    .and_then(|v| v.get("keyImages"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.iter().find(|img| {
                        img.get("type").and_then(|t| t.as_str()) == Some("DieselGameBox")
                    }))
                    .and_then(|img| img.get("url"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let logo = game_obj.get("metadata")
                    .and_then(|v| v.get("keyImages"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.iter().find(|img| {
                        img.get("type").and_then(|t| t.as_str()) == Some("DieselGameBoxLogo")
                    }))
                    .and_then(|img| img.get("url"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                // Extract download size
                let download_size = game_obj.get("mainGameItem")
                    .and_then(|v| v.get("releaseInfo"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|release| release.get("appSize"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                // Extract genres and tags
                let genres = game_obj.get("genres")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_string())
                        .collect())
                    .unwrap_or_default();

                let tags = game_obj.get("tags")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_string())
                        .collect())
                    .unwrap_or_default();

                // Extract release date
                let release_date = game_obj.get("releaseDate")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                // Debug first game
                if index == 0 {
                    println!("🔍 Game 0 parsed data:");
                    println!("  - app_name: {}", app_name);
                    println!("  - app_title: {}", app_title);
                    println!("  - developer: {:?}", developer);
                    println!("  - download_size: {}", download_size);
                    println!("  - tall_cover: {:?}", tall_cover);
                    println!("  - wide_cover: {:?}", wide_cover);
                    println!("  - logo: {:?}", logo);
                    println!("  - metadata.keyImages exists: {}", game_obj.get("metadata").and_then(|m| m.get("keyImages")).is_some());
                }

                let game = Game {
                    app_name: app_name.clone(),
                    app_title: app_title.clone(),
                    app_version: game_obj.get("version")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    asset_id: game_obj.get("asset_info")
                        .and_then(|v| v.get("asset_id"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    base_url: String::new(),
                    build_version: game_obj.get("version")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    can_run_offline: true,
                    catalog_item_id: game_obj.get("catalog_item_id")
                        .or_else(|| game_obj.get("catalogItemId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    namespace: game_obj.get("namespace")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    label_name: game_obj.get("metadata")
                        .and_then(|v| v.get("customAttributes"))
                        .and_then(|v| v.get("CloudSaveFolder"))
                        .and_then(|v| v.get("value"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    is_dlc: game_obj.get("isDLC")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    platform: "Windows".to_string(),
                    install_size: 0, // Will be filled from manifest
                    download_size,
                    install_path: None,
                    installed: game_obj.get("install_path").is_some(),
                    needs_verification: false,
                    executable: None,
                    launch_parameters: None,
                    metadata: GameMetadata {
                        title: Some(app_title.clone()),
                        description: game_obj.get("description")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        developer,
                        publisher,
                        release_date: release_date.map(|s| {
                            // Try to parse the date string
                            chrono::DateTime::parse_from_rfc3339(&s)
                                .or_else(|_| chrono::DateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S.%fZ"))
                                .map(|dt| dt.with_timezone(&Utc))
                                .unwrap_or_else(|_| Utc::now())
                        }),
                        genres,
                        tags,
                        images: GameImages {
                            tall_cover,
                            wide_cover,
                            logo,
                            screenshots: Vec::new(), // Could be extracted from keyImages if needed
                        },
                    },
                };

                games.push(game);
            }
        }

        println!("📊 Successfully parsed {} games with metadata", games.len());
        Ok(games)
    }
}

// Manifest module that uses legendary binary
#[derive(Clone)]
pub struct LegendaryManifest;

impl LegendaryManifest {
    pub fn new() -> Self {
        Self
    }

    pub async fn get_manifest(&self, _namespace: &str, _catalog_item_id: &str, app_name: &str, _platform: &str, _access_token: &str) -> Result<DownloadManifest> {
        println!("📦 Getting manifest for {} via legendary...", app_name);

        // Call legendary list-files --json <app_name> to get detailed file information
        // Use --yes to automatically answer yes to any prompts
        match LegendaryWrapper::call_legendary_with_yes_async(&["list-files", app_name, "--json"]).await {
            Ok(json_output) => {
                self.parse_manifest_json(&json_output, _namespace, _catalog_item_id, app_name)
            }
            Err(e) => {
                println!("❌ Failed to get manifest from legendary: {}", e);
                Err(e)
            }
        }
    }

    pub async fn get_manifest_with_fallbacks(
        &self,
        namespace: &str,
        catalog_item_id: &str,
        app_name: &str,
        _asset_id: &str,
        _label_name: &str,
        platform: &str,
        access_token: &str,
    ) -> Result<DownloadManifest> {
        // Try the main method first
        match self.get_manifest(namespace, catalog_item_id, app_name, platform, access_token).await {
            Ok(manifest) => Ok(manifest),
            Err(_) => {
                // Fallback: try with different parameters
                println!("🔄 Trying manifest fallback for {}...", app_name);
                self.get_manifest(namespace, catalog_item_id, app_name, platform, access_token).await
            }
        }
    }

    fn parse_manifest_json(&self, json_output: &str, _namespace: &str, _catalog_item_id: &str, app_name: &str) -> Result<DownloadManifest> {
        // Parse the JSON output from legendary list-files --json
        let files_data: Vec<serde_json::Value> = serde_json::from_str(json_output)?;

        let mut files = Vec::new();
        let mut total_size = 0u64;

        for file_value in files_data {
            if let Some(file_obj) = file_value.as_object() {
                let filename = file_obj.get("filename")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let file_size = file_obj.get("file_size")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                let hash = file_obj.get("sha_hash")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let install_tags = file_obj.get("install_tags")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_string())
                        .collect())
                    .unwrap_or_default();

                let flags = file_obj.get("flags")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                // Determine file properties based on flags and filename
                let is_executable = filename.ends_with(".exe") || filename.ends_with(".dll");
                let is_readonly = flags & 1 != 0; // Assuming bit 0 indicates readonly
                let is_compressed = flags & 2 != 0; // Assuming bit 1 indicates compressed

                let file_info = FileInfo {
                    filename,
                    hash,
                    file_size,
                    chunk_parts: Vec::new(), // For now, empty - we can add chunk info later if needed
                    install_tags,
                    is_executable,
                    is_readonly,
                    is_compressed,
                };

                total_size += file_size;
                files.push(file_info);
            }
        }

        let files_len = files.len();

        let manifest = DownloadManifest {
            app_name: app_name.to_string(),
            base_urls: vec!["https://cloudflare.epicgamescdn.com".to_string()], // Correct CDN URL from legendary
            chunk_hash_list: Vec::new(), // Empty for now
            file_manifest_list: files,
            manifest_meta: ManifestMeta {
                build_version: "1.0.0".to_string(), // Placeholder
                launch_exe: "Game.exe".to_string(), // Placeholder
                launch_command: "".to_string(), // Placeholder
                prereq_ids: Vec::new(),
                uninstall_action_path: None,
            },
        };

                println!("✅ Successfully parsed manifest with {} files, total size: {} bytes", files_len, total_size);
        Ok(manifest)
    }
}