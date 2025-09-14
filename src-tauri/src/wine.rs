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

    /// Launch a game with cross-platform support
    pub async fn launch_game(&self, game: &Game, options: &LaunchOptions) -> Result<tokio::process::Child> {
        // Find the game executable
        let executable_path = self.find_game_executable_from_game(game).await?;
        
        // Detect platform and launch accordingly
        if cfg!(target_os = "windows") {
            self.launch_native_windows(&executable_path, options).await
        } else {
            self.launch_with_wine_or_proton(&executable_path, options).await
        }
    }

    /// Launch game natively on Windows
    async fn launch_native_windows(&self, executable_path: &Path, options: &LaunchOptions) -> Result<tokio::process::Child> {
        let mut cmd = Command::new(executable_path);

        // Add additional arguments
        for arg in &options.additional_args {
            cmd.arg(arg);
        }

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

        // Configure process to run detached
        cmd.stdin(Stdio::null())
           .stdout(Stdio::piped())
           .stderr(Stdio::piped());

        let child = cmd.spawn()?;
        println!("Launched game natively on Windows: {:?}", executable_path);
        
        Ok(child)
    }

    /// Launch game using Wine or Proton on Linux
    async fn launch_with_wine_or_proton(&self, executable_path: &Path, options: &LaunchOptions) -> Result<tokio::process::Child> {
        // Check if Wine is available
        if !self.check_wine_installation().await? {
            return Err(anyhow!("Wine is not installed or not working properly"));
        }

        // Determine Wine prefix
        let wine_prefix = options.wine_prefix
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.get_game_wine_prefix(&options.app_name));

        // Ensure Wine prefix exists
        self.ensure_wine_prefix(&wine_prefix).await?;

        // Build command based on whether we're using Proton or Wine
        let mut cmd = if let Some(proton_version) = &options.proton_version {
            self.build_proton_command(proton_version, executable_path, options)?
        } else {
            self.build_wine_command(executable_path, &wine_prefix, options)?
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

        let child = cmd.spawn()?;
        println!("Launched game with Wine/Proton: {:?}", executable_path);
        
        Ok(child)
    }

    /// Get game-specific Wine prefix
    fn get_game_wine_prefix(&self, app_name: &str) -> PathBuf {
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        home_dir.join(".wine_prefixes").join(app_name)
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

    /// Find game executable from Game struct with install_path and executable info
    async fn find_game_executable_from_game(&self, game: &Game) -> Result<PathBuf> {
        // If the game has a specific executable path recorded in the database
        if let Some(executable) = &game.executable {
            let exe_path = PathBuf::from(executable);
            if exe_path.exists() {
                return Ok(exe_path);
            }
        }

        // If we have an install path, search within it
        if let Some(install_path) = &game.install_path {
            let install_dir = PathBuf::from(install_path);
            
            // Try to find the executable in the install directory
            if let Ok(executable) = self.search_for_executable(&install_dir, &game.app_name).await {
                return Ok(executable);
            }
        }

        // Fallback to searching common game directories
        self.find_game_executable_fallback(&game.app_name)
    }

    /// Search for executable within a directory
    async fn search_for_executable(&self, install_dir: &Path, app_name: &str) -> Result<PathBuf> {
        if !install_dir.exists() {
            return Err(anyhow!("Install directory does not exist: {:?}", install_dir));
        }

        // Common executable patterns for games
        let exe_patterns = vec![
            format!("{}.exe", app_name),
            format!("{}Launcher.exe", app_name),
            format!("{}Game.exe", app_name),
            format!("Game{}.exe", app_name),
            "launcher.exe".to_string(),
            "game.exe".to_string(),
            "start.exe".to_string(),
        ];

        // Search in root directory first
        for pattern in &exe_patterns {
            let exe_path = install_dir.join(pattern);
            if exe_path.exists() {
                return Ok(exe_path);
            }
        }

        // Search in common subdirectories
        let common_subdirs = ["bin", "Binaries", "Binaries/Win64", "Engine/Binaries/Win64", "Game/Binaries/Win64"];
        
        for subdir in &common_subdirs {
            let sub_path = install_dir.join(subdir);
            if sub_path.exists() {
                for pattern in &exe_patterns {
                    let exe_path = sub_path.join(pattern);
                    if exe_path.exists() {
                        return Ok(exe_path);
                    }
                }
            }
        }

        // Search for any .exe files in the directory tree (limited depth)
        if let Ok(exe_file) = self.find_any_executable(install_dir, 3).await {
            return Ok(exe_file);
        }

        Err(anyhow!("Could not find executable for game: {}", app_name))
    }

    /// Search for any executable file with limited depth using iterative approach
    async fn find_any_executable(&self, dir: &Path, max_depth: usize) -> Result<PathBuf> {
        use std::collections::VecDeque;
        
        let mut queue = VecDeque::new();
        queue.push_back((dir.to_path_buf(), 0));
        let mut all_executables = Vec::new();

        while let Some((current_dir, depth)) = queue.pop_front() {
            if depth >= max_depth {
                continue;
            }

            if let Ok(mut entries) = tokio::fs::read_dir(&current_dir).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let path = entry.path();
                    
                    if path.is_file() {
                        if let Some(extension) = path.extension() {
                            if extension == "exe" {
                                all_executables.push(path);
                            }
                        }
                    } else if path.is_dir() && depth + 1 < max_depth {
                        queue.push_back((path, depth + 1));
                    }
                }
            }
        }

        // Prefer main executable over others
        for exe in &all_executables {
            let filename = exe.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if filename.contains("launcher") || filename.contains("game") || filename.contains("main") {
                return Ok(exe.clone());
            }
        }

        // Return first executable found
        if let Some(exe) = all_executables.first() {
            Ok(exe.clone())
        } else {
            Err(anyhow!("No executable files found"))
        }
    }

    /// Fallback method for finding executables (legacy support)
    fn find_game_executable_fallback(&self, app_name: &str) -> Result<PathBuf> {
        // Try common game installation directories
        let possible_game_dirs = vec![
            dirs::home_dir().map(|p| p.join("Games").join(app_name)),
            dirs::home_dir().map(|p| p.join(".wine").join("drive_c").join("Program Files").join(app_name)),
            dirs::home_dir().map(|p| p.join(".wine").join("drive_c").join("Program Files (x86)").join(app_name)),
            Some(PathBuf::from(format!("/opt/games/{}", app_name))),
            Some(PathBuf::from(format!("/usr/games/{}", app_name))),
        ];

        for game_dir_opt in possible_game_dirs {
            if let Some(game_dir) = game_dir_opt {
                if game_dir.exists() {
                    // Try to find executable in this directory
                    if let Ok(exe) = tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(
                            self.search_for_executable(&game_dir, app_name)
                        )
                    }) {
                        return Ok(exe);
                    }
                }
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
        
        cmd.env("WINEPREFIX", wine_prefix.to_string_lossy().to_string());
        cmd.arg(executable_path);
        
        // Add additional arguments
        for arg in &options.additional_args {
            cmd.arg(arg);
        }

        // Configure for detached execution
        cmd.stdin(Stdio::null())
           .stdout(Stdio::piped())
           .stderr(Stdio::piped());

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

        // Get the prefix for this game
        let game_prefix = self.get_game_wine_prefix(&options.app_name);

        let mut cmd = Command::new("python3");
        cmd.arg(&proton_path);
        cmd.arg("run");
        cmd.arg(executable_path);

        // Add additional arguments
        for arg in &options.additional_args {
            cmd.arg(arg);
        }

        // Set up Proton environment
        cmd.env("STEAM_COMPAT_DATA_PATH", game_prefix.join("pfx").to_string_lossy().to_string());
        cmd.env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam_dir.to_string_lossy().to_string());

        // Configure for detached execution
        cmd.stdin(Stdio::null())
           .stdout(Stdio::piped())
           .stderr(Stdio::piped());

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
