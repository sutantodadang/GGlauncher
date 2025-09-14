import React, { createContext, useContext, useEffect, useState } from "react";
import { api, AuthStatus, Game, DownloadProgress } from "../api";

interface AppContextType {
  // Auth
  authStatus: AuthStatus | null;
  isLoading: boolean;
  isRefreshing: boolean;

  // Games
  games: Game[];
  installedGames: Game[];
  downloadProgress: Record<string, DownloadProgress>;

  // Actions
  login: () => Promise<void>;
  logout: () => Promise<void>;
  refreshGames: () => Promise<void>;
  downloadGame: (appName: string, installPath?: string) => Promise<void>;
  launchGame: (appName: string) => Promise<void>;
  pauseDownload: (appName: string) => Promise<void>;
  resumeDownload: (appName: string) => Promise<void>;
  cancelDownload: (appName: string) => Promise<void>;
  uninstallGame: (appName: string) => Promise<void>;
}

const AppContext = createContext<AppContextType | null>(null);

export const useApp = () => {
  const context = useContext(AppContext);
  if (!context) {
    throw new Error("useApp must be used within AppProvider");
  }
  return context;
};

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const [authStatus, setAuthStatus] = useState<AuthStatus | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [games, setGames] = useState<Game[]>([]);
  const [installedGames, setInstalledGames] = useState<Game[]>([]);
  const [downloadProgress, setDownloadProgress] = useState<
    Record<string, DownloadProgress>
  >({});

  // Initialize app
  useEffect(() => {
    const initializeApp = async () => {
      try {
        // Check auth status
        const auth = await api.checkAuthStatus();
        setAuthStatus(auth);

        if (auth.is_authenticated) {
          // Load games if authenticated
          await loadGames();
        }
      } catch (error) {
        console.error("Failed to initialize app:", error);
      } finally {
        setIsLoading(false);
      }
    };

    initializeApp();
  }, []);

  // Listen to download progress
  useEffect(() => {
    const setupProgressListener = async () => {
      try {
        await api.listenToDownloadProgress((progress) => {
          setDownloadProgress((prev) => ({
            ...prev,
            [progress.app_name]: progress,
          }));

          // If download completed, refresh the installed games list
          if (progress.status === "Completed") {
            console.log(
              `📦 Download completed for ${progress.app_name}, refreshing installed games...`
            );
            setTimeout(async () => {
              try {
                const installed = await api.getInstalledGames();
                setInstalledGames(installed);
                console.log(
                  `✅ Refreshed installed games list, found ${installed.length} installed games`
                );

                // Also update the main games list to reflect install status
                const allGames = await api.getGames();
                setGames(allGames);
              } catch (error) {
                console.error(
                  "Failed to refresh games after download completion:",
                  error
                );
              }
            }, 1000); // Small delay to ensure backend has processed the installation
          }
        });
      } catch (error) {
        console.error("Failed to setup progress listener:", error);
      }
    };

    setupProgressListener();
  }, []);

  const loadGames = async () => {
    try {
      const [allGames, installed] = await Promise.all([
        api.getGames(),
        api.getInstalledGames(),
      ]);
      setGames(allGames);
      setInstalledGames(installed);
    } catch (error) {
      console.error("Failed to load games:", error);
    }
  };

  const login = async () => {
    try {
      setIsLoading(true);
      const auth = await api.authenticate();
      setAuthStatus(auth);

      if (auth.is_authenticated) {
        await loadGames();
      }
    } catch (error) {
      console.error("Login failed:", error);
      throw error;
    } finally {
      setIsLoading(false);
    }
  };

  const logout = async () => {
    try {
      setIsLoading(true);
      await api.logout();

      // Clear all state
      setAuthStatus(null);
      setGames([]);
      setInstalledGames([]);
      setDownloadProgress({});
    } catch (error) {
      console.error("Logout failed:", error);
      throw error;
    } finally {
      setIsLoading(false);
    }
  };

  const refreshGames = async () => {
    try {
      setIsRefreshing(true);
      const allGames = await api.getGames(true); // Force refresh from Legendary
      const installed = await api.getInstalledGames();
      setGames(allGames);
      setInstalledGames(installed);
    } catch (error) {
      console.error("Failed to refresh games:", error);
      throw error;
    } finally {
      setIsRefreshing(false);
    }
  };

  const downloadGame = async (appName: string, installPath?: string) => {
    try {
      await api.startDownload(appName, installPath);
      // Progress will be updated via the event listener
    } catch (error) {
      console.error("Failed to start download:", error);
      throw error;
    }
  };

  const launchGame = async (appName: string) => {
    try {
      await api.launchGame(appName);
    } catch (error) {
      console.error("Failed to launch game:", error);
      throw error;
    }
  };

  const pauseDownload = async (appName: string) => {
    try {
      await api.pauseDownload(appName);
    } catch (error) {
      console.error("Failed to pause download:", error);
      throw error;
    }
  };

  const resumeDownload = async (appName: string) => {
    try {
      await api.resumeDownload(appName);
    } catch (error) {
      console.error("Failed to resume download:", error);
      throw error;
    }
  };

  const cancelDownload = async (appName: string) => {
    try {
      await api.cancelDownload(appName);
      // Remove from progress tracking
      setDownloadProgress((prev) => {
        const newProgress = { ...prev };
        delete newProgress[appName];
        return newProgress;
      });
    } catch (error) {
      console.error("Failed to cancel download:", error);
      throw error;
    }
  };

  const uninstallGame = async (appName: string) => {
    try {
      await api.uninstallGame(appName);
      // Refresh installed games
      const installed = await api.getInstalledGames();
      setInstalledGames(installed);

      // Update main games list to reflect uninstall status
      setGames((prev) =>
        prev.map((game) =>
          game.app_name === appName
            ? { ...game, installed: false, install_path: undefined }
            : game
        )
      );
    } catch (error) {
      console.error("Failed to uninstall game:", error);
      throw error;
    }
  };

  const value: AppContextType = {
    authStatus,
    isLoading,
    isRefreshing,
    games,
    installedGames,
    downloadProgress,
    login,
    logout,
    refreshGames,
    downloadGame,
    launchGame,
    pauseDownload,
    resumeDownload,
    cancelDownload,
    uninstallGame,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
};
