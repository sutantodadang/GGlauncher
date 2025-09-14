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
use tokio::process::Child;

#[derive(Clone)]
pub struct GameDownloader {
    client: Client,
    max_concurrent_downloads: usize,
    chunk_size: usize,
    progress_sender: Arc<Mutex<Option<mpsc::UnboundedSender<DownloadProgress>>>>,
    downloads: Arc<RwLock<HashMap<String, DownloadState>>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
    running_processes: Arc<RwLock<HashMap<String, Arc<Mutex<Option<Child>>>>>>,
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
            running_processes: Arc::new(RwLock::new(HashMap::new())),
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

        // Use legendary install command instead of downloading files directly
        // This handles authentication and URL construction internally
        println!("🚀 Starting legendary install for {}", app_name);
        
        match Self::run_legendary_install(&app_name, &install_path, &self.running_processes, &self.downloads, &self.progress_sender, &self.app_handle).await {
            Ok(()) => {
                println!("✅ Legendary install completed for {}", app_name);
                
                // Mark as completed
                {
                    let mut downloads = self.downloads.write().await;
                    if let Some(state) = downloads.get_mut(&app_name) {
                        state.status = DownloadStatus::Completed;
                        state.bytes_downloaded = state.bytes_total;
                        state.files_completed = state.files_total;
                    }
                }
                
                self.send_progress(&app_name).await;
                Ok(())
            },
            Err(e) => {
                println!("❌ Legendary install failed for {}: {}", app_name, e);
                
                // Mark as failed
                {
                    let mut downloads = self.downloads.write().await;
                    if let Some(state) = downloads.get_mut(&app_name) {
                        state.status = DownloadStatus::Failed;
                    }
                }
                
                self.send_progress(&app_name).await;
                Err(e)
            }
        }
    }

    async fn run_legendary_install(app_name: &str, install_path: &Path, running_processes: &Arc<RwLock<HashMap<String, Arc<Mutex<Option<Child>>>>>>, downloads: &Arc<RwLock<HashMap<String, DownloadState>>>, progress_sender: &Arc<Mutex<Option<mpsc::UnboundedSender<DownloadProgress>>>>, app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>) -> Result<()> {
        use tokio::process::Command as TokioCommand;
        use tokio::io::{AsyncBufReadExt, BufReader};
        
        // Get the directory where the current executable is located
        let exe_path = std::env::current_exe()?;
        let exe_dir = exe_path.parent().unwrap_or(std::path::Path::new("."));
        let legendary_path = exe_dir.join("legendary.exe");

        println!("📦 Running legendary install for {} to {}", app_name, install_path.display());
        
        // Run legendary install with --yes to avoid prompts
        let mut command = TokioCommand::new(legendary_path);
        command
            .args(&["install", app_name, "--yes"])
            .arg("--game-folder")
            .arg(install_path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        let mut child = command.spawn()?;
        
        // Get stdout and stderr handles
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("Failed to capture stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| anyhow!("Failed to capture stderr"))?;
        
        // Store the process handle
        {
            let mut processes = running_processes.write().await;
            processes.insert(app_name.to_string(), Arc::new(Mutex::new(Some(child))));
        }

        // Create readers for stdout and stderr
        let mut stdout_reader = BufReader::new(stdout).lines();
        let mut stderr_reader = BufReader::new(stderr).lines();
        
        // Monitor output in real-time
        let app_name_clone = app_name.to_string();
        let downloads_clone = downloads.clone();
        let progress_sender_clone = progress_sender.clone();
        let app_handle_clone = app_handle.clone();
        
        let monitor_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    // Read stdout
                    line = stdout_reader.next_line() => {
                        match line {
                            Ok(Some(line)) => {
                                println!("📝 Legendary stdout: {}", line);
                                Self::parse_legendary_output(&app_name_clone, &line, &downloads_clone, &progress_sender_clone, &app_handle_clone).await;
                            }
                            Ok(None) => break, // EOF
                            Err(e) => {
                                println!("❌ Error reading stdout: {}", e);
                                break;
                            }
                        }
                    }
                    
                    // Read stderr
                    line = stderr_reader.next_line() => {
                        match line {
                            Ok(Some(line)) => {
                                println!("📝 Legendary stderr: {}", line);
                                Self::parse_legendary_output(&app_name_clone, &line, &downloads_clone, &progress_sender_clone, &app_handle_clone).await;
                            }
                            Ok(None) => break, // EOF
                            Err(e) => {
                                println!("❌ Error reading stderr: {}", e);
                                break;
                            }
                        }
                    }
                }
            }
        });

        // Wait for the process to complete
        let status_result = {
            let mut processes = running_processes.write().await;
            if let Some(process_arc) = processes.get_mut(app_name) {
                let mut process_guard = process_arc.lock().await;
                if let Some(child) = process_guard.as_mut() {
                    child.wait().await
                } else {
                    return Err(anyhow!("Process was cancelled"));
                }
            } else {
                return Err(anyhow!("Process not found"));
            }
        };

        // Wait for the monitoring task to complete
        let _ = monitor_task.await;

        // Remove the process handle
        {
            let mut processes = running_processes.write().await;
            processes.remove(app_name);
        }

        if status_result?.success() {
            println!("✅ Legendary install completed successfully for {}", app_name);
            Ok(())
        } else {
            println!("❌ Legendary install failed for {}", app_name);
            Err(anyhow!("Legendary install failed"))
        }
    }

    async fn parse_legendary_output(
        app_name: &str,
        line: &str,
        downloads: &Arc<RwLock<HashMap<String, DownloadState>>>,
        progress_sender: &Arc<Mutex<Option<mpsc::UnboundedSender<DownloadProgress>>>>,
        app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>,
    ) {
        // Parse different types of legendary output
        
        // Progress percentage: "[ 45%] [123.4 MiB/s] [ETA: 2m 30s] ..."
        if let Some(captures) = regex::Regex::new(r"\[(\d+)%\]").unwrap().captures(line) {
            if let Ok(percentage) = captures[1].parse::<u32>() {
                let mut downloads_guard = downloads.write().await;
                if let Some(state) = downloads_guard.get_mut(app_name) {
                    if state.bytes_total > 0 {
                        state.bytes_downloaded = (state.bytes_total * percentage as u64) / 100;
                        state.files_completed = (state.files_total * percentage) / 100;
                    }
                    
                    // Send progress update
                    Self::send_progress_static(app_name, downloads, progress_sender, app_handle).await;
                    
                    if percentage % 10 == 0 { // Log every 10%
                        println!("📦 {} download progress: {}%", app_name, percentage);
                    }
                }
            }
        }
        
        // Speed information: "[123.4 MiB/s]"
        if let Some(captures) = regex::Regex::new(r"\[([\d.]+) ([KMGT]iB)/s\]").unwrap().captures(line) {
            if let (Ok(speed), Ok(unit)) = (captures[1].parse::<f64>(), captures[2].parse::<String>()) {
                let _speed_bytes = match unit.as_str() {
                    "KiB" => (speed * 1024.0) as u64,
                    "MiB" => (speed * 1024.0 * 1024.0) as u64,
                    "GiB" => (speed * 1024.0 * 1024.0 * 1024.0) as u64,
                    "TiB" => (speed * 1024.0 * 1024.0 * 1024.0 * 1024.0) as u64,
                    _ => speed as u64,
                };
                
                let mut downloads_guard = downloads.write().await;
                if let Some(state) = downloads_guard.get_mut(app_name) {
                    state.last_bytes_downloaded = state.bytes_downloaded;
                    state.last_progress_time = tokio::time::Instant::now();
                }
            }
        }
        
        // File information: "Downloading: file_name.ext"
        if line.contains("Downloading:") || line.contains("Installing:") {
            println!("📁 {}", line);
        }
        
        // Completion messages
        if line.contains("Download complete") || line.contains("Installation finished") {
            println!("✅ {}", line);
        }
        
        // Error messages
        if line.contains("ERROR") || line.contains("FAILED") || line.contains("Error") {
            println!("❌ {}", line);
        }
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
        
        // Try to pause the process (on Unix-like systems)
        #[cfg(unix)]
        {
            let processes = self.running_processes.read().await;
            if let Some(process_arc) = processes.get(app_name) {
                let process_guard = process_arc.lock().await;
                if let Some(child) = process_guard.as_ref() {
                    use std::os::unix::process::CommandExt;
                    // On Unix, we can try to send SIGSTOP to pause the process
                    unsafe {
                        libc::kill(child.id().unwrap_or(0) as i32, libc::SIGSTOP);
                    }
                }
            }
        }
        
        Ok(())
    }

    pub async fn resume_download(&self, app_name: &str) -> Result<()> {
        let mut downloads = self.downloads.write().await;
        if let Some(state) = downloads.get_mut(app_name) {
            state.status = DownloadStatus::Downloading;
        }
        
        // Try to resume the process (on Unix-like systems)
        #[cfg(unix)]
        {
            let processes = self.running_processes.read().await;
            if let Some(process_arc) = processes.get(app_name) {
                let process_guard = process_arc.lock().await;
                if let Some(child) = process_guard.as_ref() {
                    use std::os::unix::process::CommandExt;
                    // On Unix, we can try to send SIGCONT to resume the process
                    unsafe {
                        libc::kill(child.id().unwrap_or(0) as i32, libc::SIGCONT);
                    }
                }
            }
        }
        
        Ok(())
    }

    pub async fn cancel_download(&self, app_name: &str) -> Result<()> {
        // Mark as cancelled in state
        {
            let mut downloads = self.downloads.write().await;
            if let Some(state) = downloads.get_mut(app_name) {
                state.status = DownloadStatus::Cancelled;
            }
        }
        
        // Kill the process if it's running
        {
            let processes = self.running_processes.read().await;
            if let Some(process_arc) = processes.get(app_name) {
                let mut process_guard = process_arc.lock().await;
                if let Some(child) = process_guard.as_mut() {
                    let _ = child.kill().await;
                    *process_guard = None;
                }
            }
        }
        
        // Remove from running processes
        {
            let mut processes = self.running_processes.write().await;
            processes.remove(app_name);
        }
        
        Ok(())
    }
}
