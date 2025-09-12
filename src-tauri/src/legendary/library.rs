use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::models::*;

#[derive(Debug, Deserialize)]
struct EpicLibraryResponse {
    records: Vec<EpicGameRecord>,
}

#[derive(Debug, Deserialize)]
struct EpicGameRecord {
    #[serde(rename = "appName")]
    app_name: String,
    #[serde(rename = "appTitle")]
    app_title: String,
    #[serde(rename = "appVersion")]
    app_version: Option<String>,
    #[serde(rename = "assetId")]
    asset_id: String,
    #[serde(rename = "baseURLs")]
    base_urls: Vec<String>,
    #[serde(rename = "buildVersion")]
    build_version: Option<String>,
    #[serde(rename = "catalogItemId")]
    catalog_item_id: String,
    #[serde(rename = "namespace")]
    namespace: String,
    platform: Option<String>,
    #[serde(rename = "installSize")]
    install_size: Option<u64>,
    #[serde(rename = "downloadSize")]
    download_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct CatalogResponse {
    elements: Vec<CatalogElement>,
}

#[derive(Debug, Deserialize)]
struct CatalogElement {
    id: String,
    title: String,
    description: Option<String>,
    developer: Option<String>,
    publisher: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    categories: Option<Vec<Category>>,
    tags: Option<Vec<Tag>>,
    #[serde(rename = "keyImages")]
    key_images: Option<Vec<KeyImage>>,
    #[serde(rename = "offerMappings")]
    offer_mappings: Option<Vec<OfferMapping>>,
}

#[derive(Debug, Deserialize)]
struct Category {
    path: String,
}

#[derive(Debug, Deserialize)]
struct Tag {
    id: String,
}

#[derive(Debug, Deserialize)]
struct KeyImage {
    #[serde(rename = "type")]
    image_type: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct OfferMapping {
    #[serde(rename = "pageSlug")]
    page_slug: Option<String>,
}

pub struct LibraryManager {
    client: Arc<Client>,
}

impl LibraryManager {
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    pub async fn get_owned_games(&self, access_token: &str) -> Result<Vec<Game>> {
        // First, get the library from Epic
        let library = self.fetch_library(access_token).await?;
        
        // Then, get catalog information for metadata
        let mut games = Vec::new();
        
        for record in library.records {
            let metadata = self.fetch_game_metadata(&record.catalog_item_id, access_token).await
                .unwrap_or_else(|_| GameMetadata::default());
            
            let game = Game {
                app_name: record.app_name,
                app_title: record.app_title,
                app_version: record.app_version,
                asset_id: record.asset_id,
                base_url: record.base_urls.first().unwrap_or(&String::new()).clone(),
                build_version: record.build_version,
                can_run_offline: true, // Default assumption
                catalog_item_id: record.catalog_item_id,
                is_dlc: false, // TODO: Detect DLC
                platform: record.platform.unwrap_or_else(|| "Windows".to_string()),
                install_size: record.install_size.unwrap_or(0),
                download_size: record.download_size.unwrap_or(0),
                install_path: None,
                installed: false,
                needs_verification: false,
                executable: None,
                launch_parameters: None,
                metadata,
            };
            
            games.push(game);
        }
        
        Ok(games)
    }

    async fn fetch_library(&self, access_token: &str) -> Result<EpicLibraryResponse> {
        let response = self
            .client
            .get("https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/public/assets/Windows")
            .bearer_auth(access_token)
            .header("User-Agent", "EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to fetch library: {}", response.status()));
        }

        let library: EpicLibraryResponse = response.json().await?;
        Ok(library)
    }

    async fn fetch_game_metadata(&self, catalog_item_id: &str, access_token: &str) -> Result<GameMetadata> {
        let url = format!(
            "https://catalog-public-service-prod06.ol.epicgames.com/catalog/api/shared/namespace/epic/bulk/items?id={}",
            catalog_item_id
        );
        
        let response = self
            .client
            .get(&url)
            .bearer_auth(access_token)
            .header("User-Agent", "EpicGamesLauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to fetch catalog data: {}", response.status()));
        }

        let catalog_response: HashMap<String, CatalogElement> = response.json().await?;
        
        if let Some(element) = catalog_response.values().next() {
            let mut images = GameImages {
                tall_cover: None,
                wide_cover: None,
                logo: None,
                screenshots: Vec::new(),
            };

            if let Some(key_images) = &element.key_images {
                for image in key_images {
                    match image.image_type.as_str() {
                        "Thumbnail" => images.tall_cover = Some(image.url.clone()),
                        "DieselStoreFrontWide" => images.wide_cover = Some(image.url.clone()),
                        "OfferImageWide" => {
                            if images.wide_cover.is_none() {
                                images.wide_cover = Some(image.url.clone());
                            }
                        },
                        "Logo" => images.logo = Some(image.url.clone()),
                        "Screenshot" => images.screenshots.push(image.url.clone()),
                        _ => {}
                    }
                }
            }

            let release_date = element.release_date
                .as_ref()
                .and_then(|date_str| DateTime::parse_from_rfc3339(date_str).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let genres = element.categories
                .as_ref()
                .map(|cats| cats.iter().map(|cat| cat.path.clone()).collect())
                .unwrap_or_default();

            let tags = element.tags
                .as_ref()
                .map(|tags| tags.iter().map(|tag| tag.id.clone()).collect())
                .unwrap_or_default();

            Ok(GameMetadata {
                description: element.description.clone(),
                developer: element.developer.clone(),
                publisher: element.publisher.clone(),
                release_date,
                genres,
                tags,
                images,
            })
        } else {
            Ok(GameMetadata::default())
        }
    }
}

impl GameMetadata {
    fn default() -> Self {
        Self {
            description: None,
            developer: None,
            publisher: None,
            release_date: None,
            genres: Vec::new(),
            tags: Vec::new(),
            images: GameImages {
                tall_cover: None,
                wide_cover: None,
                logo: None,
                screenshots: Vec::new(),
            },
        }
    }
}