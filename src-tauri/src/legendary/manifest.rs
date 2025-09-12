use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::models::*;

#[derive(Debug, Deserialize)]
struct ManifestResponse {
    elements: Vec<ManifestElement>,
}

#[derive(Debug, Deserialize)]
struct ManifestElement {
    #[serde(rename = "buildVersion")]
    build_version: String,
    #[serde(rename = "hash")]
    hash: String,
    #[serde(rename = "manifestLocation")]
    manifest_location: String,
    #[serde(rename = "appName")]
    app_name: String,
    #[serde(rename = "labelName")]
    label_name: String,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    #[serde(rename = "ManifestFileVersion")]
    manifest_file_version: u32,
    #[serde(rename = "bIsFileData")]
    is_file_data: bool,
    #[serde(rename = "AppID")]
    app_id: String,
    #[serde(rename = "AppNameString")]
    app_name_string: String,
    #[serde(rename = "BuildVersionString")]
    build_version_string: String,
    #[serde(rename = "LaunchExeString")]
    launch_exe_string: String,
    #[serde(rename = "LaunchCommand")]
    launch_command: String,
    #[serde(rename = "PrereqIds")]
    prereq_ids: Vec<String>,
    #[serde(rename = "UninstallActionPath")]
    uninstall_action_path: Option<String>,
    #[serde(rename = "ChunkHashList")]
    chunk_hash_list: HashMap<String, ChunkData>,
    #[serde(rename = "FileManifestList")]
    file_manifest_list: HashMap<String, FileData>,
}

#[derive(Debug, Deserialize)]
struct ChunkData {
    #[serde(rename = "Guid")]
    guid: String,
    #[serde(rename = "Hash")]
    hash: String,
    #[serde(rename = "ShaHash")]
    sha_hash: String,
    #[serde(rename = "GroupNumber")]
    group_number: u8,
    #[serde(rename = "WindowSize")]
    window_size: u32,
    #[serde(rename = "FileSize")]
    file_size: u64,
}

#[derive(Debug, Deserialize)]
struct FileData {
    #[serde(rename = "Filename")]
    filename: String,
    #[serde(rename = "FileHash")]
    file_hash: String,
    #[serde(rename = "FileChunkParts")]
    file_chunk_parts: Vec<ChunkPartData>,
    #[serde(rename = "InstallTags")]
    install_tags: Vec<String>,
    #[serde(rename = "bIsUnixExecutable")]
    is_unix_executable: bool,
    #[serde(rename = "bIsReadOnly")]
    is_read_only: bool,
    #[serde(rename = "bIsCompressed")]
    is_compressed: bool,
}

#[derive(Debug, Deserialize)]
struct ChunkPartData {
    #[serde(rename = "Guid")]
    guid: String,
    #[serde(rename = "Offset")]
    offset: u64,
    #[serde(rename = "Size")]
    size: u64,
    #[serde(rename = "FileOffset")]
    file_offset: u64,
}

pub struct ManifestManager {
    client: Arc<Client>,
}

impl ManifestManager {
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    pub async fn get_manifest(
        &self,
        app_name: &str,
        platform: &str,
        access_token: &str,
    ) -> Result<DownloadManifest> {
        // First, get the manifest location from Epic's API
        let manifest_location = self.get_manifest_location(app_name, platform, access_token).await?;
        
        // Then, download and parse the actual manifest
        let raw_manifest = self.download_manifest(&manifest_location).await?;
        
        // Convert to our internal format
        self.parse_manifest(raw_manifest)
    }

    async fn get_manifest_location(
        &self,
        app_name: &str,
        platform: &str,
        access_token: &str,
    ) -> Result<String> {
        let url = format!(
            "https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/public/assets/v2/platform/{}/namespace/epic/catalogItem/{}/app/{}/label/Live",
            platform, app_name, app_name
        );

        let response = self
            .client
            .get(&url)
            .bearer_auth(access_token)
            .header("User-Agent", "EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to get manifest location: {}", response.status()));
        }

        let manifest_response: ManifestResponse = response.json().await?;
        
        manifest_response
            .elements
            .first()
            .map(|element| element.manifest_location.clone())
            .ok_or_else(|| anyhow!("No manifest found for app: {}", app_name))
    }

    async fn download_manifest(&self, manifest_url: &str) -> Result<RawManifest> {
        let response = self
            .client
            .get(manifest_url)
            .header("User-Agent", "EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to download manifest: {}", response.status()));
        }

        let bytes = response.bytes().await?;
        
        // Epic manifests are often compressed or in a binary format
        // For now, assume JSON format - in a real implementation you'd handle the binary format
        let manifest_str = String::from_utf8(bytes.to_vec())?;
        let raw_manifest: RawManifest = serde_json::from_str(&manifest_str)?;
        
        Ok(raw_manifest)
    }

    fn parse_manifest(&self, raw_manifest: RawManifest) -> Result<DownloadManifest> {
        // Convert chunk hash list
        let chunk_hash_list: Vec<ChunkInfo> = raw_manifest
            .chunk_hash_list
            .into_iter()
            .map(|(_, chunk_data)| ChunkInfo {
                guid: chunk_data.guid,
                hash: chunk_data.hash,
                sha_hash: chunk_data.sha_hash,
                group_id: chunk_data.group_number,
                window_size: chunk_data.window_size,
                file_size: chunk_data.file_size,
            })
            .collect();

        // Convert file manifest list
        let file_manifest_list: Vec<FileInfo> = raw_manifest
            .file_manifest_list
            .into_iter()
            .map(|(_, file_data)| {
                let chunk_parts: Vec<ChunkPart> = file_data
                    .file_chunk_parts
                    .into_iter()
                    .map(|part| ChunkPart {
                        guid: part.guid,
                        offset: part.offset,
                        size: part.size,
                        file_offset: part.file_offset,
                    })
                    .collect();

                FileInfo {
                    filename: file_data.filename,
                    hash: file_data.file_hash,
                    file_size: chunk_parts.iter().map(|part| part.size).sum(),
                    chunk_parts,
                    install_tags: file_data.install_tags,
                    is_executable: file_data.is_unix_executable,
                    is_readonly: file_data.is_read_only,
                    is_compressed: file_data.is_compressed,
                }
            })
            .collect();

        // Create manifest metadata
        let manifest_meta = ManifestMeta {
            build_version: raw_manifest.build_version_string,
            launch_exe: raw_manifest.launch_exe_string,
            launch_command: raw_manifest.launch_command,
            prereq_ids: raw_manifest.prereq_ids,
            uninstall_action_path: raw_manifest.uninstall_action_path,
        };

        Ok(DownloadManifest {
            app_name: raw_manifest.app_name_string,
            base_urls: vec!["https://epicgames-download1.akamaized.net/Builds".to_string()], // Default CDN
            chunk_hash_list,
            file_manifest_list,
            manifest_meta,
        })
    }

    pub async fn get_download_info(
        &self,
        app_name: &str,
        platform: &str,
        access_token: &str,
    ) -> Result<(u64, u64)> {
        let manifest = self.get_manifest(app_name, platform, access_token).await?;
        
        let download_size: u64 = manifest.chunk_hash_list.iter().map(|chunk| chunk.file_size).sum();
        let install_size: u64 = manifest.file_manifest_list.iter().map(|file| file.file_size).sum();
        
        Ok((download_size, install_size))
    }
}