use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub app_name: String,
    pub app_title: String,
    pub app_version: Option<String>,
    pub asset_id: String,
    pub base_url: String,
    pub build_version: Option<String>,
    pub can_run_offline: bool,
    pub catalog_item_id: String,
    pub namespace: String,
    pub label_name: String,
    pub is_dlc: bool,
    pub platform: String,
    pub install_size: u64,
    pub download_size: u64,
    pub install_path: Option<String>,
    pub installed: bool,
    pub needs_verification: bool,
    pub executable: Option<String>,
    pub launch_parameters: Option<String>,
    pub metadata: GameMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameMetadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_date: Option<DateTime<Utc>>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub images: GameImages,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameImages {
    pub tall_cover: Option<String>,
    pub wide_cover: Option<String>,
    pub logo: Option<String>,
    pub screenshots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadManifest {
    pub app_name: String,
    pub base_urls: Vec<String>,
    pub chunk_hash_list: Vec<ChunkInfo>,
    pub file_manifest_list: Vec<FileInfo>,
    pub manifest_meta: ManifestMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkInfo {
    pub guid: String,
    pub hash: String,
    pub sha_hash: String,
    pub group_id: u8,
    pub window_size: u32,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub filename: String,
    pub hash: String,
    pub file_size: u64,
    pub chunk_parts: Vec<ChunkPart>,
    pub install_tags: Vec<String>,
    pub is_executable: bool,
    pub is_readonly: bool,
    pub is_compressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkPart {
    pub guid: String,
    pub offset: u64,
    pub size: u64,
    pub file_offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestMeta {
    pub build_version: String,
    pub launch_exe: String,
    pub launch_command: String,
    pub prereq_ids: Vec<String>,
    pub uninstall_action_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub app_name: String,
    pub status: DownloadStatus,
    pub bytes_downloaded: u64,
    pub bytes_total: u64,
    pub files_completed: u32,
    pub files_total: u32,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
    pub current_file: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Verifying,
    Installing,
    Completed,
    Failed,
    Paused,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchOptions {
    pub app_name: String,
    pub wine_prefix: Option<String>,
    pub proton_version: Option<String>,
    pub additional_args: Vec<String>,
    pub environment_vars: std::collections::HashMap<String, String>,
    pub working_directory: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub is_authenticated: bool,
    pub username: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthJsonData {
    pub redirect_url: Option<String>,
    pub authorization_code: String,
    pub exchange_code: Option<String>,
    pub sid: Option<String>,
    pub sso_v2_enabled: Option<bool>,
}
