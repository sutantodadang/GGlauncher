use crate::models::*;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::process::{Command, Stdio};
use tokio::process::Command as AsyncCommand;

pub struct LegendaryClient {
    binary_path: String,
}

impl LegendaryClient {
    pub fn new() -> Self {
        Self {
            binary_path: "legendary".to_string(), // Assumes legendary is in PATH
        }
    }

    pub fn with_binary_path(path: String) -> Self {
        Self { binary_path: path }
    }

    /// Check if user is authenticated with Epic Games
    pub async fn check_auth(&self) -> Result<AuthStatus> {
        let output = AsyncCommand::new(&self.binary_path)
            .args(&["status", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            return Ok(AuthStatus {
                is_authenticated: false,
                username: None,
                expires_at: None,
            });
        }

        let status_str = String::from_utf8(output.stdout)?;
        let status_json: Value = serde_json::from_str(&status_str)?;

        let is_authenticated = status_json
            .get("logged_in")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let username = status_json
            .get("account")
            .and_then(|v| v.get("displayName"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let expires_at = status_json
            .get("expires_at")
            .and_then(|v| v.as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc));

        Ok(AuthStatus {
            is_authenticated,
            username,
            expires_at,
        })
    }

    /// Authenticate with Epic Games (opens browser)
    pub async fn authenticate(&self) -> Result<AuthStatus> {
        let output = AsyncCommand::new(&self.binary_path)
            .args(&["auth"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Authentication failed: {}", error));
        }

        // Check auth status after authentication
        self.check_auth().await
    }

    /// Get list of games owned by the user
    pub async fn get_games(&self) -> Result<Vec<Game>> {
        let output = AsyncCommand::new(&self.binary_path)
            .args(&["list-games", "--json", "--include-ue"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Failed to get games list: {}", error));
        }

        let games_str = String::from_utf8(output.stdout)?;
        let games_json: Value = serde_json::from_str(&games_str)?;

        let mut games = Vec::new();

        if let Some(games_array) = games_json.as_array() {
            for game_value in games_array {
                if let Ok(game) = self.parse_game_from_json(game_value) {
                    games.push(game);
                }
            }
        }

        Ok(games)
    }

    /// Get installation manifest for a game (dry run)
    pub async fn get_install_manifest(&self, app_name: &str) -> Result<DownloadManifest> {
        let output = AsyncCommand::new(&self.binary_path)
            .args(&[
                "install",
                app_name,
                "--dry-run",
                "--json",
                "--no-install"
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Failed to get install manifest: {}", error));
        }

        let manifest_str = String::from_utf8(output.stdout)?;
        let manifest_json: Value = serde_json::from_str(&manifest_str)?;

        self.parse_manifest_from_json(&manifest_json)
    }

    /// Get list of installed games
    pub async fn get_installed_games(&self) -> Result<Vec<Game>> {
        let output = AsyncCommand::new(&self.binary_path)
            .args(&["list-installed", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Failed to get installed games: {}", error));
        }

        let games_str = String::from_utf8(output.stdout)?;
        let games_json: Value = serde_json::from_str(&games_str)?;

        let mut games = Vec::new();

        if let Some(games_array) = games_json.as_array() {
            for game_value in games_array {
                if let Ok(game) = self.parse_installed_game_from_json(game_value) {
                    games.push(game);
                }
            }
        }

        Ok(games)
    }

    fn parse_game_from_json(&self, value: &Value) -> Result<Game> {
        let app_name = value.get("app_name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing app_name"))?
            .to_string();

        let app_title = value.get("app_title")
            .and_then(|v| v.as_str())
            .unwrap_or(&app_name)
            .to_string();

        let metadata = GameMetadata {
            description: value.get("description")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            developer: value.get("developer")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            publisher: value.get("publisher")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            release_date: value.get("release_date")
                .and_then(|v| v.as_str())
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc)),
            genres: value.get("genres")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default(),
            tags: value.get("tags")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default(),
            images: self.parse_game_images(value),
        };

        Ok(Game {
            app_name,
            app_title,
            app_version: value.get("app_version")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            asset_id: value.get("asset_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            base_url: value.get("base_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            build_version: value.get("build_version")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            can_run_offline: value.get("can_run_offline")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            catalog_item_id: value.get("catalog_item_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            is_dlc: value.get("is_dlc")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            platform: value.get("platform")
                .and_then(|v| v.as_str())
                .unwrap_or("Windows")
                .to_string(),
            install_size: value.get("install_size")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            download_size: value.get("download_size")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            install_path: None,
            installed: false,
            needs_verification: false,
            executable: None,
            launch_parameters: None,
            metadata,
        })
    }

    fn parse_installed_game_from_json(&self, value: &Value) -> Result<Game> {
        let mut game = self.parse_game_from_json(value)?;
        
        game.installed = true;
        game.install_path = value.get("install_path")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        game.executable = value.get("executable")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        game.needs_verification = value.get("needs_verification")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        
        Ok(game)
    }

    fn parse_game_images(&self, value: &Value) -> GameImages {
        GameImages {
            tall_cover: value.get("metadata")
                .and_then(|m| m.get("keyImages"))
                .and_then(|images| images.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|img| img.get("type").and_then(|t| t.as_str()) == Some("DieselStoreFrontTall"))
                        .and_then(|img| img.get("url"))
                        .and_then(|url| url.as_str())
                        .map(|s| s.to_string())
                }),
            wide_cover: value.get("metadata")
                .and_then(|m| m.get("keyImages"))
                .and_then(|images| images.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|img| img.get("type").and_then(|t| t.as_str()) == Some("DieselStoreFrontWide"))
                        .and_then(|img| img.get("url"))
                        .and_then(|url| url.as_str())
                        .map(|s| s.to_string())
                }),
            logo: value.get("metadata")
                .and_then(|m| m.get("keyImages"))
                .and_then(|images| images.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|img| img.get("type").and_then(|t| t.as_str()) == Some("DieselGameBoxLogo"))
                        .and_then(|img| img.get("url"))
                        .and_then(|url| url.as_str())
                        .map(|s| s.to_string())
                }),
            screenshots: value.get("metadata")
                .and_then(|m| m.get("keyImages"))
                .and_then(|images| images.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter(|img| img.get("type").and_then(|t| t.as_str()) == Some("Screenshot"))
                        .filter_map(|img| img.get("url").and_then(|url| url.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn parse_manifest_from_json(&self, value: &Value) -> Result<DownloadManifest> {
        // This is a simplified parser - actual implementation would be more complex
        let app_name = value.get("app_name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing app_name in manifest"))?
            .to_string();

        Ok(DownloadManifest {
            app_name,
            base_urls: vec![], // Parse from manifest
            chunk_hash_list: vec![], // Parse from manifest
            file_manifest_list: vec![], // Parse from manifest
            manifest_meta: ManifestMeta {
                build_version: "".to_string(),
                launch_exe: "".to_string(),
                launch_command: "".to_string(),
                prereq_ids: vec![],
                uninstall_action_path: None,
            },
        })
    }
}
