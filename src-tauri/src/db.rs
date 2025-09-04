use crate::models::*;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, Row};
use std::path::Path;
use tokio::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub async fn new(db_path: &Path) -> Result<Self> {
        // Create parent directories if they don't exist
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let conn = Connection::open(db_path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };

        db.initialize_tables().await?;
        Ok(db)
    }

    async fn initialize_tables(&self) -> Result<()> {
        let conn = self.conn.lock().await;

        // Games table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS games (
                app_name TEXT PRIMARY KEY,
                app_title TEXT NOT NULL,
                app_version TEXT,
                asset_id TEXT,
                base_url TEXT,
                build_version TEXT,
                can_run_offline BOOLEAN,
                catalog_item_id TEXT,
                is_dlc BOOLEAN,
                platform TEXT,
                install_size INTEGER,
                download_size INTEGER,
                install_path TEXT,
                installed BOOLEAN DEFAULT FALSE,
                needs_verification BOOLEAN DEFAULT FALSE,
                executable TEXT,
                launch_parameters TEXT,
                created_at TEXT,
                updated_at TEXT
            )",
            [],
        )?;

        // Game metadata table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS game_metadata (
                app_name TEXT PRIMARY KEY,
                description TEXT,
                developer TEXT,
                publisher TEXT,
                release_date TEXT,
                genres TEXT, -- JSON array
                tags TEXT,   -- JSON array
                FOREIGN KEY (app_name) REFERENCES games (app_name) ON DELETE CASCADE
            )",
            [],
        )?;

        // Game images table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS game_images (
                app_name TEXT PRIMARY KEY,
                tall_cover TEXT,
                wide_cover TEXT,
                logo TEXT,
                screenshots TEXT, -- JSON array
                FOREIGN KEY (app_name) REFERENCES games (app_name) ON DELETE CASCADE
            )",
            [],
        )?;

        // Download progress table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS download_progress (
                app_name TEXT PRIMARY KEY,
                status TEXT,
                bytes_downloaded INTEGER,
                bytes_total INTEGER,
                files_completed INTEGER,
                files_total INTEGER,
                created_at TEXT,
                updated_at TEXT
            )",
            [],
        )?;

        // Game configurations table (Wine/Proton settings)
        conn.execute(
            "CREATE TABLE IF NOT EXISTS game_configs (
                app_name TEXT PRIMARY KEY,
                wine_version TEXT,
                proton_version TEXT,
                wine_prefix TEXT,
                dll_overrides TEXT, -- JSON object
                registry_entries TEXT, -- JSON object
                environment_vars TEXT, -- JSON object
                launch_args TEXT, -- JSON array
                pre_launch_commands TEXT, -- JSON array
                post_launch_commands TEXT, -- JSON array
                created_at TEXT,
                updated_at TEXT,
                FOREIGN KEY (app_name) REFERENCES games (app_name) ON DELETE CASCADE
            )",
            [],
        )?;

        // Authentication table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS auth_status (
                id INTEGER PRIMARY KEY,
                username TEXT,
                is_authenticated BOOLEAN,
                expires_at TEXT,
                created_at TEXT,
                updated_at TEXT
            )",
            [],
        )?;

        // Create indexes for better performance
        conn.execute("CREATE INDEX IF NOT EXISTS idx_games_installed ON games(installed)", [])?;
        conn.execute("CREATE INDEX IF NOT EXISTS idx_games_app_title ON games(app_title)", [])?;
        conn.execute("CREATE INDEX IF NOT EXISTS idx_download_progress_status ON download_progress(status)", [])?;

        Ok(())
    }

    pub async fn insert_or_update_game(&self, game: &Game) -> Result<()> {
        let conn = self.conn.lock().await;
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT OR REPLACE INTO games (
                app_name, app_title, app_version, asset_id, base_url, build_version,
                can_run_offline, catalog_item_id, is_dlc, platform, install_size,
                download_size, install_path, installed, needs_verification, executable,
                launch_parameters, created_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                COALESCE((SELECT created_at FROM games WHERE app_name = ?1), ?18), ?18
            )",
            params![
                game.app_name,
                game.app_title,
                game.app_version,
                game.asset_id,
                game.base_url,
                game.build_version,
                game.can_run_offline,
                game.catalog_item_id,
                game.is_dlc,
                game.platform,
                game.install_size as i64,
                game.download_size as i64,
                game.install_path,
                game.installed,
                game.needs_verification,
                game.executable,
                game.launch_parameters,
                now,
            ],
        )?;

        // Insert metadata
        conn.execute(
            "INSERT OR REPLACE INTO game_metadata (
                app_name, description, developer, publisher, release_date, genres, tags
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                game.app_name,
                game.metadata.description,
                game.metadata.developer,
                game.metadata.publisher,
                game.metadata.release_date.map(|dt| dt.to_rfc3339()),
                serde_json::to_string(&game.metadata.genres)?,
                serde_json::to_string(&game.metadata.tags)?,
            ],
        )?;

        // Insert images
        conn.execute(
            "INSERT OR REPLACE INTO game_images (
                app_name, tall_cover, wide_cover, logo, screenshots
            ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                game.app_name,
                game.metadata.images.tall_cover,
                game.metadata.images.wide_cover,
                game.metadata.images.logo,
                serde_json::to_string(&game.metadata.images.screenshots)?,
            ],
        )?;

        Ok(())
    }

    pub async fn get_game(&self, app_name: &str) -> Result<Option<Game>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT 
                g.app_name, g.app_title, g.app_version, g.asset_id, g.base_url, g.build_version,
                g.can_run_offline, g.catalog_item_id, g.is_dlc, g.platform, g.install_size,
                g.download_size, g.install_path, g.installed, g.needs_verification, g.executable,
                g.launch_parameters,
                m.description, m.developer, m.publisher, m.release_date, m.genres, m.tags,
                i.tall_cover, i.wide_cover, i.logo, i.screenshots
             FROM games g
             LEFT JOIN game_metadata m ON g.app_name = m.app_name
             LEFT JOIN game_images i ON g.app_name = i.app_name
             WHERE g.app_name = ?1"
        )?;

        let game_result = stmt.query_row(params![app_name], |row| {
            self.row_to_game(row)
        });

        match game_result {
            Ok(game) => Ok(Some(game)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(anyhow::Error::from(e)),
        }
    }

    pub async fn get_all_games(&self) -> Result<Vec<Game>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT 
                g.app_name, g.app_title, g.app_version, g.asset_id, g.base_url, g.build_version,
                g.can_run_offline, g.catalog_item_id, g.is_dlc, g.platform, g.install_size,
                g.download_size, g.install_path, g.installed, g.needs_verification, g.executable,
                g.launch_parameters,
                m.description, m.developer, m.publisher, m.release_date, m.genres, m.tags,
                i.tall_cover, i.wide_cover, i.logo, i.screenshots
             FROM games g
             LEFT JOIN game_metadata m ON g.app_name = m.app_name
             LEFT JOIN game_images i ON g.app_name = i.app_name
             ORDER BY g.app_title"
        )?;

        let game_iter = stmt.query_map([], |row| {
            self.row_to_game(row)
        })?;

        let mut games = Vec::new();
        for game in game_iter {
            games.push(game?);
        }

        Ok(games)
    }

    pub async fn get_installed_games(&self) -> Result<Vec<Game>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT 
                g.app_name, g.app_title, g.app_version, g.asset_id, g.base_url, g.build_version,
                g.can_run_offline, g.catalog_item_id, g.is_dlc, g.platform, g.install_size,
                g.download_size, g.install_path, g.installed, g.needs_verification, g.executable,
                g.launch_parameters,
                m.description, m.developer, m.publisher, m.release_date, m.genres, m.tags,
                i.tall_cover, i.wide_cover, i.logo, i.screenshots
             FROM games g
             LEFT JOIN game_metadata m ON g.app_name = m.app_name
             LEFT JOIN game_images i ON g.app_name = i.app_name
             WHERE g.installed = TRUE
             ORDER BY g.app_title"
        )?;

        let game_iter = stmt.query_map([], |row| {
            self.row_to_game(row)
        })?;

        let mut games = Vec::new();
        for game in game_iter {
            games.push(game?);
        }

        Ok(games)
    }

    pub async fn update_game_install_status(&self, app_name: &str, installed: bool, install_path: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().await;
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "UPDATE games SET installed = ?1, install_path = ?2, updated_at = ?3 WHERE app_name = ?4",
            params![installed, install_path, now, app_name],
        )?;

        Ok(())
    }

    pub async fn save_download_progress(&self, progress: &DownloadProgress) -> Result<()> {
        let conn = self.conn.lock().await;
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT OR REPLACE INTO download_progress (
                app_name, status, bytes_downloaded, bytes_total, files_completed, files_total,
                created_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                COALESCE((SELECT created_at FROM download_progress WHERE app_name = ?1), ?7), ?7
            )",
            params![
                progress.app_name,
                serde_json::to_string(&progress.status)?,
                progress.bytes_downloaded as i64,
                progress.bytes_total as i64,
                progress.files_completed as i64,
                progress.files_total as i64,
                now,
            ],
        )?;

        Ok(())
    }

    pub async fn get_download_progress(&self, app_name: &str) -> Result<Option<DownloadProgress>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT app_name, status, bytes_downloaded, bytes_total, files_completed, files_total
             FROM download_progress WHERE app_name = ?1"
        )?;

        let result = stmt.query_row(params![app_name], |row| {
            let status_str: String = row.get(1)?;
            let status: DownloadStatus = serde_json::from_str(&status_str)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e)))?;

            Ok(DownloadProgress {
                app_name: row.get(0)?,
                status,
                bytes_downloaded: row.get::<_, i64>(2)? as u64,
                bytes_total: row.get::<_, i64>(3)? as u64,
                files_completed: row.get::<_, i64>(4)? as u32,
                files_total: row.get::<_, i64>(5)? as u32,
                speed_bytes_per_sec: 0,
                eta_seconds: None,
                current_file: None,
                error_message: None,
            })
        });

        match result {
            Ok(progress) => Ok(Some(progress)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(anyhow::Error::from(e)),
        }
    }

    pub async fn save_auth_status(&self, auth: &AuthStatus) -> Result<()> {
        let conn = self.conn.lock().await;
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT OR REPLACE INTO auth_status (id, username, is_authenticated, expires_at, created_at, updated_at)
             VALUES (1, ?1, ?2, ?3, COALESCE((SELECT created_at FROM auth_status WHERE id = 1), ?4), ?4)",
            params![
                auth.username,
                auth.is_authenticated,
                auth.expires_at.map(|dt| dt.to_rfc3339()),
                now,
            ],
        )?;

        Ok(())
    }

    pub async fn get_auth_status(&self) -> Result<Option<AuthStatus>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT username, is_authenticated, expires_at FROM auth_status WHERE id = 1"
        )?;

        let result = stmt.query_row([], |row| {
            let expires_at_str: Option<String> = row.get(2)?;
            let expires_at = expires_at_str
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            Ok(AuthStatus {
                username: row.get(0)?,
                is_authenticated: row.get(1)?,
                expires_at,
            })
        });

        match result {
            Ok(auth) => Ok(Some(auth)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(anyhow::Error::from(e)),
        }
    }

    fn row_to_game(&self, row: &Row) -> Result<Game, rusqlite::Error> {
        let genres_str: Option<String> = row.get(21)?;
        let tags_str: Option<String> = row.get(22)?;
        let screenshots_str: Option<String> = row.get(26)?;

        let genres = genres_str
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let tags = tags_str
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let screenshots = screenshots_str
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let release_date_str: Option<String> = row.get(20)?;
        let release_date = release_date_str
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        Ok(Game {
            app_name: row.get(0)?,
            app_title: row.get(1)?,
            app_version: row.get(2)?,
            asset_id: row.get(3)?,
            base_url: row.get(4)?,
            build_version: row.get(5)?,
            can_run_offline: row.get(6)?,
            catalog_item_id: row.get(7)?,
            is_dlc: row.get(8)?,
            platform: row.get(9)?,
            install_size: row.get::<_, i64>(10)? as u64,
            download_size: row.get::<_, i64>(11)? as u64,
            install_path: row.get(12)?,
            installed: row.get(13)?,
            needs_verification: row.get(14)?,
            executable: row.get(15)?,
            launch_parameters: row.get(16)?,
            metadata: GameMetadata {
                description: row.get(17)?,
                developer: row.get(18)?,
                publisher: row.get(19)?,
                release_date,
                genres,
                tags,
                images: GameImages {
                    tall_cover: row.get(23)?,
                    wide_cover: row.get(24)?,
                    logo: row.get(25)?,
                    screenshots,
                },
            },
        })
    }
}
