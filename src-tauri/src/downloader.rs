use crate::models::*;
use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Emitter;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::time::{Duration, Instant};

pub struct GameDownloader {
    client: Client,
    max_concurrent_downloads: usize,
    chunk_size: usize,
    progress_sender: Arc<Mutex<Option<mpsc::UnboundedSender<DownloadProgress>>>>,
    downloads: Arc<RwLock<HashMap<String, DownloadState>>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
}

#[derive(Debug, Clone)]
struct DownloadState {
    status: DownloadStatus,
    bytes_downloaded: u64,
    bytes_total: u64,
    files_completed: u32,
    files_total: u32,
    start_time: Instant,
    last_progress_time: Instant,
    last_bytes_downloaded: u64,
}

impl GameDownloader {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            max_concurrent_downloads: 4,
            chunk_size: 1024 * 1024, // 1MB chunks
            progress_sender: Arc::new(Mutex::new(None)),
            downloads: Arc::new(RwLock::new(HashMap::new())),
            app_handle: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn set_app_handle(&self, app_handle: tauri::AppHandle) {
        let mut handle = self.app_handle.lock().await;
        *handle = Some(app_handle);
    }

    pub async fn set_progress_sender(&self, sender: mpsc::UnboundedSender<DownloadProgress>) {
        let mut progress_sender = self.progress_sender.lock().await;
        *progress_sender = Some(sender);
    }

    pub async fn download_game(
        &self,
        manifest: DownloadManifest,
        install_path: PathBuf,
    ) -> Result<()> {
        let app_name = manifest.app_name.clone();
        
        // Initialize download state
        {
            let mut downloads = self.downloads.write().await;
            downloads.insert(
                app_name.clone(),
                DownloadState {
                    status: DownloadStatus::Downloading,
                    bytes_downloaded: 0,
                    bytes_total: manifest.file_manifest_list.iter().map(|f| f.file_size).sum(),
                    files_completed: 0,
                    files_total: manifest.file_manifest_list.len() as u32,
                    start_time: Instant::now(),
                    last_progress_time: Instant::now(),
                    last_bytes_downloaded: 0,
                },
            );
        }

        // Send initial progress
        self.send_progress(&app_name).await;

        // Create install directory
        tokio::fs::create_dir_all(&install_path).await?;

        // Download files with semaphore for concurrency control
        let semaphore = Arc::new(tokio::sync::Semaphore::new(self.max_concurrent_downloads));
        let mut handles = Vec::new();

        for file_info in manifest.file_manifest_list.clone() {
            let semaphore = semaphore.clone();
            let client = self.client.clone();
            let install_path = install_path.clone();
            let app_name = app_name.clone();
            let downloads = self.downloads.clone();
            let progress_sender = self.progress_sender.clone();
            let base_urls = manifest.base_urls.clone();

            let handle = tokio::spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                
                let result = Self::download_file(
                    &client,
                    &file_info,
                    &base_urls,
                    &install_path,
                ).await;

                if result.is_ok() {
                    // Update progress
                    {
                        let mut downloads_guard = downloads.write().await;
                        if let Some(state) = downloads_guard.get_mut(&app_name) {
                            state.files_completed += 1;
                            state.bytes_downloaded += file_info.file_size;
                        }
                    }

                    // Send progress update
                    Self::send_progress_static(&app_name, &downloads, &progress_sender, &Arc::new(Mutex::new(None))).await;
                }

                result
            });

            handles.push(handle);
        }

        // Wait for all downloads to complete
        let mut all_successful = true;
        for handle in handles {
            match handle.await {
                Ok(Ok(())) => {},
                Ok(Err(e)) => {
                    eprintln!("File download failed: {}", e);
                    all_successful = false;
                },
                Err(e) => {
                    eprintln!("Task failed: {}", e);
                    all_successful = false;
                },
            }
        }

        // Update final status
        {
            let mut downloads = self.downloads.write().await;
            if let Some(state) = downloads.get_mut(&app_name) {
                state.status = if all_successful {
                    DownloadStatus::Verifying
                } else {
                    DownloadStatus::Failed
                };
            }
        }

        if all_successful {
            // Verify downloaded files
            self.verify_installation(&manifest, &install_path).await?;
            
            // Mark as completed
            {
                let mut downloads = self.downloads.write().await;
                if let Some(state) = downloads.get_mut(&app_name) {
                    state.status = DownloadStatus::Completed;
                }
            }
        }

        self.send_progress(&app_name).await;

        if all_successful {
            Ok(())
        } else {
            Err(anyhow!("Some files failed to download"))
        }
    }

    async fn download_file(
        client: &Client,
        file_info: &FileInfo,
        base_urls: &[String],
        install_path: &Path,
    ) -> Result<()> {
        let file_path = install_path.join(&file_info.filename);
        
        // Create parent directories
        if let Some(parent) = file_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        // Check if file already exists and has correct size/hash
        if file_path.exists() {
            if let Ok(existing_file) = File::open(&file_path).await {
                let metadata = existing_file.metadata().await?;
                if metadata.len() == file_info.file_size {
                    // Verify hash
                    if Self::verify_file_hash(&file_path, &file_info.hash).await? {
                        return Ok(()); // File already correct
                    }
                }
            }
        }

        // Try downloading from each base URL until successful
        for base_url in base_urls {
            let url = format!("{}/{}", base_url.trim_end_matches('/'), file_info.filename);
            
            match Self::download_file_from_url(client, &url, &file_path, file_info.file_size).await {
                Ok(()) => {
                    // Verify downloaded file
                    if Self::verify_file_hash(&file_path, &file_info.hash).await? {
                        return Ok(());
                    } else {
                        // Hash mismatch, try next URL
                        let _ = tokio::fs::remove_file(&file_path).await;
                        continue;
                    }
                },
                Err(e) => {
                    eprintln!("Failed to download from {}: {}", url, e);
                    continue;
                }
            }
        }

        Err(anyhow!("Failed to download file {} from any URL", file_info.filename))
    }

    async fn download_file_from_url(
        client: &Client,
        url: &str,
        file_path: &Path,
        expected_size: u64,
    ) -> Result<()> {
        let response = client.get(url).send().await?;
        
        if !response.status().is_success() {
            return Err(anyhow!("HTTP error: {}", response.status()));
        }

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(file_path)
            .await?;

        let mut stream = response.bytes_stream();
        let mut downloaded = 0u64;

        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            if downloaded > expected_size {
                return Err(anyhow!("Downloaded size exceeds expected size"));
            }
        }

        file.flush().await?;

        if downloaded != expected_size {
            return Err(anyhow!(
                "Downloaded size ({}) doesn't match expected size ({})",
                downloaded,
                expected_size
            ));
        }

        Ok(())
    }

    async fn verify_file_hash(file_path: &Path, expected_hash: &str) -> Result<bool> {
        let mut file = File::open(file_path).await?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 8192];

        loop {
            let bytes_read = file.read(&mut buffer).await?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let calculated_hash = format!("{:x}", hasher.finalize());
        Ok(calculated_hash.eq_ignore_ascii_case(expected_hash))
    }

    pub async fn verify_installation(
        &self,
        manifest: &DownloadManifest,
        install_path: &Path,
    ) -> Result<()> {
        let _app_name = &manifest.app_name;

        for file_info in &manifest.file_manifest_list {
            let file_path = install_path.join(&file_info.filename);
            
            if !file_path.exists() {
                return Err(anyhow!("Missing file: {}", file_info.filename));
            }

            if !Self::verify_file_hash(&file_path, &file_info.hash).await? {
                return Err(anyhow!("Hash verification failed for: {}", file_info.filename));
            }
        }

        Ok(())
    }

    async fn send_progress(&self, app_name: &str) {
        Self::send_progress_static(app_name, &self.downloads, &self.progress_sender, &self.app_handle).await;
    }

    async fn send_progress_static(
        app_name: &str,
        downloads: &Arc<RwLock<HashMap<String, DownloadState>>>,
        progress_sender: &Arc<Mutex<Option<mpsc::UnboundedSender<DownloadProgress>>>>,
        app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>,
    ) {
        let state = {
            let downloads_guard = downloads.read().await;
            downloads_guard.get(app_name).cloned()
        };

        if let Some(state) = state {
            let now = Instant::now();
            let elapsed = now.duration_since(state.last_progress_time).as_secs_f64();
            let bytes_diff = state.bytes_downloaded.saturating_sub(state.last_bytes_downloaded);
            
            let speed_bytes_per_sec = if elapsed > 0.0 {
                (bytes_diff as f64 / elapsed) as u64
            } else {
                0
            };

            let eta_seconds = if speed_bytes_per_sec > 0 {
                let remaining_bytes = state.bytes_total.saturating_sub(state.bytes_downloaded);
                Some(remaining_bytes / speed_bytes_per_sec)
            } else {
                None
            };

            let progress = DownloadProgress {
                app_name: app_name.to_string(),
                status: state.status,
                bytes_downloaded: state.bytes_downloaded,
                bytes_total: state.bytes_total,
                files_completed: state.files_completed,
                files_total: state.files_total,
                speed_bytes_per_sec,
                eta_seconds,
                current_file: None,
                error_message: None,
            };

            let sender_guard = progress_sender.lock().await;
            if let Some(sender) = sender_guard.as_ref() {
                let _ = sender.send(progress.clone());
            }
            drop(sender_guard);

            // Also emit Tauri event
            let app_handle_guard = app_handle.lock().await;
            if let Some(handle) = app_handle_guard.as_ref() {
                let _ = handle.emit("download-progress", &progress);
            }
        }
    }

    pub async fn pause_download(&self, app_name: &str) -> Result<()> {
        let mut downloads = self.downloads.write().await;
        if let Some(state) = downloads.get_mut(app_name) {
            state.status = DownloadStatus::Paused;
        }
        Ok(())
    }

    pub async fn resume_download(&self, app_name: &str) -> Result<()> {
        let mut downloads = self.downloads.write().await;
        if let Some(state) = downloads.get_mut(app_name) {
            state.status = DownloadStatus::Downloading;
        }
        Ok(())
    }

    pub async fn cancel_download(&self, app_name: &str) -> Result<()> {
        let mut downloads = self.downloads.write().await;
        if let Some(state) = downloads.get_mut(app_name) {
            state.status = DownloadStatus::Cancelled;
        }
        Ok(())
    }
}
