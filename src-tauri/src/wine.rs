use crate::models::*;
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

pub struct WineManager {
    wine_path: String,
    proton_path: Option<String>,
    default_prefix: PathBuf,
}

impl WineManager {
    pub fn new() -> Result<Self> {
        let home_dir = dirs::home_dir().ok_or_else(|| anyhow!("Could not find home directory"))?;
        let default_prefix = home_dir.join(".wine");

        Ok(Self {
            wine_path: "wine".to_string(), // Assumes wine is in PATH
            proton_path: None,
            default_prefix,
        })
    }

    pub fn with_wine_path(mut self, path: String) -> Self {
        self.wine_path = path;
        self
    }

    pub fn with_proton_path(mut self, path: String) -> Self {
        self.proton_path = Some(path);
        self
    }

    pub fn with_default_prefix(mut self, prefix: PathBuf) -> Self {
        self.default_prefix = prefix;
        self
    }

    /// Launch a game using Wine or Proton
    pub async fn launch_game(&self, options: LaunchOptions) -> Result<tokio::process::Child> {
        let executable_path = self.find_game_executable(&options.app_name)?;
        
        // Determine Wine prefix
        let wine_prefix = options.wine_prefix
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.default_prefix.clone());

        // Ensure Wine prefix exists
        self.ensure_wine_prefix(&wine_prefix).await?;

        // Build command based on whether we're using Proton or Wine
        let mut cmd = if let Some(proton_version) = &options.proton_version {
            self.build_proton_command(proton_version, &executable_path, &options)?
        } else {
            self.build_wine_command(&executable_path, &wine_prefix, &options)?
        };

        // Set environment variables
        for (key, value) in &options.environment_vars {
            cmd.env(key, value);
        }

        // Set working directory
        if let Some(working_dir) = &options.working_directory {
            cmd.current_dir(working_dir);
        } else if let Some(parent) = executable_path.parent() {
            cmd.current_dir(parent);
        }

        // Launch the game
        let child = cmd.spawn()?;
        
        Ok(child)
    }

    /// Check if Wine is properly installed and configured
    pub async fn check_wine_installation(&self) -> Result<bool> {
        let output = Command::new(&self.wine_path)
            .arg("--version")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        Ok(output.status.success())
    }

    /// Initialize a new Wine prefix
    pub async fn create_wine_prefix(&self, prefix_path: &Path) -> Result<()> {
        if prefix_path.exists() {
            return Ok(());
        }

        let output = Command::new(&self.wine_path)
            .arg("wineboot")
            .arg("--init")
            .env("WINEPREFIX", prefix_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Failed to create Wine prefix: {}", error));
        }

        Ok(())
    }

    /// Install dependencies (DirectX, Visual C++ redistributables, etc.)
    pub async fn install_dependencies(&self, prefix_path: &Path, dependencies: &[String]) -> Result<()> {
        // This would typically use winetricks
        for dependency in dependencies {
            let output = Command::new("winetricks")
                .args(&["-q", dependency]) // -q for quiet installation
                .env("WINEPREFIX", prefix_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await?;

            if !output.status.success() {
                let error = String::from_utf8_lossy(&output.stderr);
                eprintln!("Warning: Failed to install {}: {}", dependency, error);
                // Continue with other dependencies
            }
        }

        Ok(())
    }

    /// Get available Proton versions
    pub async fn get_proton_versions(&self) -> Result<Vec<String>> {
        let steam_dir = self.find_steam_directory()?;
        let steamapps_common = steam_dir.join("steamapps").join("common");

        let mut proton_versions = Vec::new();

        if steamapps_common.exists() {
            let mut entries = tokio::fs::read_dir(&steamapps_common).await?;
            while let Some(entry) = entries.next_entry().await? {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                
                if name_str.starts_with("Proton") {
                    proton_versions.push(name_str.to_string());
                }
            }
        }

        proton_versions.sort();
        Ok(proton_versions)
    }

    /// Configure game-specific settings
    pub async fn configure_game(&self, app_name: &str, config: GameConfig) -> Result<()> {
        // This would save game-specific Wine/Proton configurations
        // For now, we'll just create a config file
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow!("Could not find config directory"))?
            .join("gglauncher")
            .join("games");

        tokio::fs::create_dir_all(&config_dir).await?;

        let config_file = config_dir.join(format!("{}.json", app_name));
        let config_json = serde_json::to_string_pretty(&config)?;
        tokio::fs::write(config_file, config_json).await?;

        Ok(())
    }

    fn find_game_executable(&self, app_name: &str) -> Result<PathBuf> {
        // This would typically query the database or config files
        // For now, we'll use a simple approach
        let games_dir = dirs::home_dir()
            .ok_or_else(|| anyhow!("Could not find home directory"))?
            .join("Games")
            .join(app_name);

        // Look for common executable patterns
        let common_patterns = ["*.exe", "*.bat"];
        
        for pattern in &common_patterns {
            let pattern_path = games_dir.join(pattern);
            if pattern_path.exists() {
                return Ok(pattern_path);
            }
        }

        Err(anyhow!("Could not find executable for game: {}", app_name))
    }

    async fn ensure_wine_prefix(&self, prefix_path: &Path) -> Result<()> {
        if !prefix_path.exists() {
            self.create_wine_prefix(prefix_path).await?;
        }
        Ok(())
    }

    fn build_wine_command(
        &self,
        executable_path: &Path,
        wine_prefix: &Path,
        options: &LaunchOptions,
    ) -> Result<Command> {
        let mut cmd = Command::new(&self.wine_path);
        
        cmd.env("WINEPREFIX", wine_prefix);
        cmd.arg(executable_path);
        
        // Add additional arguments
        for arg in &options.additional_args {
            cmd.arg(arg);
        }

        Ok(cmd)
    }

    fn build_proton_command(
        &self,
        proton_version: &str,
        executable_path: &Path,
        options: &LaunchOptions,
    ) -> Result<Command> {
        let steam_dir = self.find_steam_directory()?;
        let proton_path = steam_dir
            .join("steamapps")
            .join("common")
            .join(proton_version)
            .join("proton");

        if !proton_path.exists() {
            return Err(anyhow!("Proton version {} not found", proton_version));
        }

        let mut cmd = Command::new("python3");
        cmd.arg(&proton_path);
        cmd.arg("run");
        cmd.arg(executable_path);

        // Add additional arguments
        for arg in &options.additional_args {
            cmd.arg(arg);
        }

        Ok(cmd)
    }

    fn find_steam_directory(&self) -> Result<PathBuf> {
        let home_dir = dirs::home_dir().ok_or_else(|| anyhow!("Could not find home directory"))?;
        
        // Common Steam locations on Linux
        let possible_paths = [
            home_dir.join(".steam"),
            home_dir.join(".local/share/Steam"),
            PathBuf::from("/usr/share/steam"),
        ];

        for path in &possible_paths {
            if path.exists() {
                return Ok(path.clone());
            }
        }

        Err(anyhow!("Could not find Steam directory"))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GameConfig {
    pub wine_version: Option<String>,
    pub proton_version: Option<String>,
    pub wine_prefix: Option<String>,
    pub dll_overrides: HashMap<String, String>,
    pub registry_entries: HashMap<String, String>,
    pub environment_vars: HashMap<String, String>,
    pub launch_args: Vec<String>,
    pub pre_launch_commands: Vec<String>,
    pub post_launch_commands: Vec<String>,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            wine_version: None,
            proton_version: None,
            wine_prefix: None,
            dll_overrides: HashMap::new(),
            registry_entries: HashMap::new(),
            environment_vars: HashMap::new(),
            launch_args: Vec::new(),
            pre_launch_commands: Vec::new(),
            post_launch_commands: Vec::new(),
        }
    }
}
