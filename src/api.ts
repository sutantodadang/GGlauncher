import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Game {
    app_name: string;
    app_title: string;
    app_version?: string;
    asset_id: string;
    base_url: string;
    build_version?: string;
    can_run_offline: boolean;
    catalog_item_id: string;
    namespace: string;
    label_name: string;
    is_dlc: boolean;
    platform: string;
    install_size: number;
    download_size: number;
    install_path?: string;
    installed: boolean;
    needs_verification: boolean;
    executable?: string;
    launch_parameters?: string;
    metadata: GameMetadata;
}

export interface GameMetadata {
    description?: string;
    developer?: string;
    publisher?: string;
    release_date?: string;
    genres: string[];
    tags: string[];
    images: GameImages;
}

export interface GameImages {
    tall_cover?: string;
    wide_cover?: string;
    logo?: string;
    screenshots: string[];
}

export interface AuthStatus {
    is_authenticated: boolean;
    username?: string;
    expires_at?: string;
}

export interface AuthJsonData {
    redirectUrl?: string;
    authorizationCode: string;
    exchangeCode?: string;
    sid?: string;
    ssoV2Enabled?: boolean;
}

export interface DownloadProgress {
    app_name: string;
    status: 'Queued' | 'Downloading' | 'Verifying' | 'Installing' | 'Completed' | 'Failed' | 'Paused' | 'Cancelled';
    bytes_downloaded: number;
    bytes_total: number;
    files_completed: number;
    files_total: number;
    speed_bytes_per_sec: number;
    eta_seconds?: number;
    current_file?: string;
    error_message?: string;
}

export interface LaunchOptions {
    app_name: string;
    wine_prefix?: string;
    proton_version?: string;
    additional_args: string[];
    environment_vars: Record<string, string>;
    working_directory?: string;
}

export interface GameConfig {
    wine_version?: string;
    proton_version?: string;
    wine_prefix?: string;
    dll_overrides: Record<string, string>;
    registry_entries: Record<string, string>;
    environment_vars: Record<string, string>;
    launch_args: string[];
    pre_launch_commands: string[];
    post_launch_commands: string[];
}

// API functions
export const api = {
    // Authentication
    async checkAuthStatus(): Promise<AuthStatus> {
        return invoke('check_auth_status');
    },

    async authenticate(): Promise<AuthStatus> {
        return invoke('authenticate');
    },

    async authenticateWithJson(authData: AuthJsonData): Promise<AuthStatus> {
        return invoke('authenticate_with_json', { authData });
    },

    async logout(): Promise<void> {
        return invoke('logout');
    },

    // Games
    async getGames(refreshFromLegendary = false): Promise<Game[]> {
        return invoke('get_games', { refreshFromLegendary });
    },

    async getInstalledGames(): Promise<Game[]> {
        return invoke('get_installed_games');
    },

    // Downloads
    async startDownload(appName: string, installPath?: string): Promise<void> {
        return invoke('start_download', { appName, installPath });
    },

    async pauseDownload(appName: string): Promise<void> {
        return invoke('pause_download', { appName });
    },

    async resumeDownload(appName: string): Promise<void> {
        return invoke('resume_download', { appName });
    },

    async cancelDownload(appName: string): Promise<void> {
        return invoke('cancel_download', { appName });
    },

    // Game management
    async launchGame(appName: string, launchOptions?: LaunchOptions): Promise<void> {
        return invoke('launch_game', { appName, launchOptions });
    },

    async verifyGame(appName: string): Promise<boolean> {
        return invoke('verify_game', { appName });
    },

    async uninstallGame(appName: string): Promise<void> {
        return invoke('uninstall_game', { appName });
    },

    // Wine/Proton
    async getWineVersions(): Promise<string[]> {
        return invoke('get_wine_versions');
    },

    async checkWineStatus(): Promise<boolean> {
        return invoke('check_wine_status');
    },

    // Game info and configuration
    async getGameInfo(appName: string): Promise<Game> {
        return invoke('get_game_info', { appName });
    },

    async updateGameConfig(appName: string, config: GameConfig): Promise<void> {
        return invoke('update_game_config', { appName, config });
    },

    async installWineDependencies(appName: string, dependencies: string[]): Promise<void> {
        return invoke('install_wine_dependencies', { appName, dependencies });
    },

    async createGameWinePrefix(appName: string): Promise<void> {
        return invoke('create_game_wine_prefix', { appName });
    },

    // Events
    async listenToDownloadProgress(callback: (progress: DownloadProgress) => void) {
        return listen<DownloadProgress>('download-progress', (event) => {
            callback(event.payload);
        });
    },
};
