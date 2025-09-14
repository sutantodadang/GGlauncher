import React, { useState } from "react";
import { Game } from "../api";
import { useApp } from "../context/AppContext";

interface GameCardProps {
  game: Game;
}

export const GameCard: React.FC<GameCardProps> = ({ game }) => {
  const { downloadGame, launchGame, uninstallGame, downloadProgress } =
    useApp();
  const [isHovered, setIsHovered] = useState(false);
  const [imageLoaded, setImageLoaded] = useState(false);
  const [imageError, setImageError] = useState(false);

  // Debug logging
  console.log(`GameCard for ${game.app_title}:`, {
    images: game.metadata.images,
    metadata: game.metadata,
  });

  const progress = downloadProgress[game.app_name];
  const isDownloading =
    progress &&
    ["Queued", "Downloading", "Verifying", "Installing"].includes(
      progress.status
    );

  const handleAction = async () => {
    if (game.installed) {
      await launchGame(game.app_name);
    } else if (isDownloading) {
      // Handle pause/resume logic
      return;
    } else {
      await downloadGame(game.app_name);
    }
  };

  const handleUninstall = async () => {
    if (confirm(`Are you sure you want to uninstall ${game.app_title}?`)) {
      await uninstallGame(game.app_name);
    }
  };

  const formatBytes = (bytes: number) => {
    if (bytes === 0) return "0 Bytes";
    const k = 1024;
    const sizes = ["Bytes", "KB", "MB", "GB", "TB"];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + " " + sizes[i];
  };

  const formatSpeed = (bytesPerSec: number) => {
    return formatBytes(bytesPerSec) + "/s";
  };

  const getActionButtonText = () => {
    if (isDownloading) {
      switch (progress.status) {
        case "Queued":
          return "Queued";
        case "Downloading":
          return "Downloading...";
        case "Verifying":
          return "Verifying...";
        case "Installing":
          return "Installing...";
        default:
          return "Download";
      }
    }
    return game.installed ? "Play" : "Install";
  };

  const getActionButtonStyle = () => {
    if (game.installed) {
      return "bg-gradient-to-r from-green-600 to-green-700 hover:from-green-700 hover:to-green-800 shadow-lg shadow-green-500/25";
    }
    if (isDownloading) {
      return "bg-gradient-to-r from-yellow-600 to-orange-600 hover:from-yellow-700 hover:to-orange-700 shadow-lg shadow-yellow-500/25";
    }
    return "bg-gradient-to-r from-blue-600 to-purple-600 hover:from-blue-700 hover:to-purple-700 shadow-lg shadow-blue-500/25";
  };

  const imageUrl =
    game.metadata.images.wide_cover ||
    game.metadata.images.tall_cover ||
    game.metadata.images.logo;

  return (
    <div
      className="bg-gray-800/80 backdrop-blur-sm rounded-xl overflow-hidden shadow-lg hover:shadow-2xl transition-all duration-300 transform hover:scale-105 border border-gray-700/50 hover:border-gray-600/50"
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
    >
      {/* Game Image */}
      <div className="aspect-video bg-gradient-to-br from-gray-700 to-gray-800 relative overflow-hidden">
        {imageUrl && !imageError ? (
          <>
            <img
              src={imageUrl}
              alt={game.app_title}
              className={`w-full h-full object-cover transition-all duration-500 ${
                imageLoaded ? "opacity-100 scale-100" : "opacity-0 scale-105"
              }`}
              loading="lazy"
              onLoad={() => setImageLoaded(true)}
              onError={() => setImageError(true)}
            />
            {!imageLoaded && (
              <div className="absolute inset-0 bg-gradient-to-r from-gray-700 to-gray-800 animate-pulse flex items-center justify-center">
                <div className="w-8 h-8 border-2 border-blue-500 border-t-transparent rounded-full animate-spin"></div>
              </div>
            )}
          </>
        ) : (
          <div className="w-full h-full flex items-center justify-center bg-gradient-to-br from-gray-700 to-gray-800">
            <div className="text-center">
              <div className="text-6xl mb-3 animate-bounce">🎮</div>
              <span className="text-gray-400 text-sm font-medium">
                No Image Available
              </span>
            </div>
          </div>
        )}

        {/* Hover Overlay */}
        {isHovered && !isDownloading && (
          <div className="absolute inset-0 bg-black/60 backdrop-blur-sm flex items-center justify-center transition-all duration-300">
            <div className="text-center text-white">
              <div className="text-lg font-semibold mb-2">{game.app_title}</div>
              <div className="text-sm text-gray-300">
                {game.installed ? "Click to play" : "Click to install"}
              </div>
            </div>
          </div>
        )}

        {/* Progress Overlay */}
        {isDownloading && progress && (
          <div className="absolute inset-0 bg-black/80 backdrop-blur-md flex items-center justify-center">
            <div className="text-center text-white w-full px-4">
              <div className="mb-4">
                <div className="text-lg font-semibold mb-1">
                  {progress.status}
                </div>
                <div className="text-sm text-gray-300">
                  {progress.speed_bytes_per_sec > 0 &&
                    formatSpeed(progress.speed_bytes_per_sec)}
                </div>
              </div>
              <div className="w-full bg-gray-600/50 rounded-full h-3 mb-2 overflow-hidden">
                <div
                  className="bg-gradient-to-r from-blue-500 to-purple-500 h-3 rounded-full transition-all duration-300 shadow-lg"
                  style={{
                    width: `${
                      progress.bytes_total > 0
                        ? (progress.bytes_downloaded / progress.bytes_total) *
                          100
                        : 0
                    }%`,
                  }}
                />
              </div>
              <div className="text-xs text-gray-300">
                {formatBytes(progress.bytes_downloaded)} /{" "}
                {formatBytes(progress.bytes_total)}
                {progress.eta_seconds && (
                  <div className="mt-1">
                    {Math.ceil(progress.eta_seconds / 60)}m remaining
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Status Badge */}
        <div className="absolute top-3 right-3">
          {game.installed && (
            <div className="bg-green-500/90 backdrop-blur-sm text-white text-xs px-2 py-1 rounded-full font-medium shadow-lg">
              Installed
            </div>
          )}
          {isDownloading && (
            <div className="bg-yellow-500/90 backdrop-blur-sm text-white text-xs px-2 py-1 rounded-full font-medium shadow-lg animate-pulse">
              Downloading
            </div>
          )}
        </div>
      </div>

      {/* Game Info */}
      <div className="p-5">
        <h3 className="text-white font-bold text-lg mb-2 line-clamp-2 leading-tight">
          {game.app_title}
        </h3>

        <div className="text-gray-400 text-sm mb-4 space-y-1">
          {game.metadata.developer && (
            <p className="truncate font-medium">{game.metadata.developer}</p>
          )}
          <div className="flex items-center justify-between text-xs">
            <span>
              {game.installed
                ? "Ready to play"
                : `Size: ${formatBytes(game.download_size)}`}
            </span>
            {game.metadata.release_date && (
              <span className="text-gray-500">
                {new Date(game.metadata.release_date).getFullYear()}
              </span>
            )}
          </div>
        </div>

        {/* Action Buttons */}
        <div className="flex space-x-3">
          <button
            onClick={handleAction}
            disabled={isDownloading}
            className={`flex-1 py-3 px-4 rounded-lg text-white font-semibold transition-all duration-300 transform hover:scale-105 active:scale-95 shadow-lg ${getActionButtonStyle()} disabled:opacity-50 disabled:cursor-not-allowed disabled:transform-none`}
          >
            {getActionButtonText()}
          </button>

          {game.installed && (
            <button
              onClick={handleUninstall}
              className="px-4 py-3 bg-red-600/80 hover:bg-red-600 backdrop-blur-sm text-white rounded-lg transition-all duration-300 hover:scale-105 active:scale-95 shadow-lg border border-red-500/30"
              title="Uninstall game"
            >
              <svg
                className="w-4 h-4"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
                />
              </svg>
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
