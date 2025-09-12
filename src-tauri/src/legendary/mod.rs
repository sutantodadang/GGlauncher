pub mod auth;
pub mod library;
pub mod manifest;

use anyhow::Result;
use reqwest::Client;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::models::*;

pub struct LegendaryClient {
    pub client: Arc<Client>,
    pub auth: Arc<Mutex<auth::EpicAuth>>,
    pub library: library::LibraryManager,
    pub manifest: manifest::ManifestManager,
}

impl LegendaryClient {
    pub fn new() -> Result<Self> {
        let client = Arc::new(
            Client::builder()
                .cookie_store(true)
                .user_agent("EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
                .build()?,
        );

        let auth = Arc::new(Mutex::new(auth::EpicAuth::new(client.clone())));
        let library = library::LibraryManager::new(client.clone());
        let manifest = manifest::ManifestManager::new(client.clone());

        Ok(Self {
            client,
            auth,
            library,
            manifest,
        })
    }

    pub async fn authenticate(&self) -> Result<AuthStatus> {
        let mut auth = self.auth.lock().await;
        auth.authenticate().await
    }

    pub async fn check_auth(&self) -> Result<AuthStatus> {
        let auth = self.auth.lock().await;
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

    pub async fn get_game_manifest(&self, app_name: &str, platform: &str) -> Result<DownloadManifest> {
        let auth_guard = self.auth.lock().await;
        if !auth_guard.is_authenticated().await? {
            return Err(anyhow::anyhow!("Not authenticated"));
        }
        
        let access_token = auth_guard.get_access_token().await?;
        drop(auth_guard);
        
        self.manifest.get_manifest(app_name, platform, &access_token).await
    }

    pub async fn get_install_manifest(&self, app_name: &str) -> Result<DownloadManifest> {
        // Default to Windows platform for now
        self.get_game_manifest(app_name, "Windows").await
    }
}