import React from 'react';
import { Game } from '../api';
import { useApp } from '../context/AppContext';

interface GameCardProps {
    game: Game;
}

export const GameCard: React.FC<GameCardProps> = ({ game }) => {
    const { downloadGame, launchGame, uninstallGame, downloadProgress } = useApp();

    const progress = downloadProgress[game.app_name];
    const isDownloading = progress && ['Queued', 'Downloading', 'Verifying', 'Installing'].includes(progress.status);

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
        if (bytes === 0) return '0 Bytes';
        const k = 1024;
        const sizes = ['Bytes', 'KB', 'MB', 'GB', 'TB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    };

    const formatSpeed = (bytesPerSec: number) => {
        return formatBytes(bytesPerSec) + '/s';
    };

    const getActionButtonText = () => {
        if (isDownloading) {
            switch (progress.status) {
                case 'Queued': return 'Queued';
                case 'Downloading': return 'Downloading...';
                case 'Verifying': return 'Verifying...';
                case 'Installing': return 'Installing...';
                default: return 'Download';
            }
        }
        return game.installed ? 'Play' : 'Install';
    };

    const getActionButtonStyle = () => {
        if (game.installed) {
            return 'bg-green-600 hover:bg-green-700';
        }
        if (isDownloading) {
            return 'bg-yellow-600 hover:bg-yellow-700';
        }
        return 'bg-blue-600 hover:bg-blue-700';
    };

    return (
        <div className="bg-gray-800 rounded-lg overflow-hidden shadow-lg hover:shadow-xl transition-shadow">
            {/* Game Image */}
            <div className="aspect-video bg-gray-700 relative">
                {game.metadata.images.wide_cover ? (
                    <img
                        src={game.metadata.images.wide_cover}
                        alt={game.app_title}
                        className="w-full h-full object-cover"
                        onError={(e) => {
                            const target = e.target as HTMLImageElement;
                            target.style.display = 'none';
                        }}
                    />
                ) : (
                    <div className="w-full h-full flex items-center justify-center">
                        <span className="text-gray-400 text-sm">No Image</span>
                    </div>
                )}

                {/* Progress Overlay */}
                {isDownloading && progress && (
                    <div className="absolute inset-0 bg-black bg-opacity-70 flex items-center justify-center">
                        <div className="text-center text-white">
                            <div className="mb-2">
                                <div className="text-sm font-medium">{progress.status}</div>
                                <div className="text-xs text-gray-300">
                                    {progress.speed_bytes_per_sec > 0 && formatSpeed(progress.speed_bytes_per_sec)}
                                </div>
                            </div>
                            <div className="w-48 bg-gray-600 rounded-full h-2">
                                <div
                                    className="bg-blue-500 h-2 rounded-full transition-all"
                                    style={{
                                        width: `${progress.bytes_total > 0 ? (progress.bytes_downloaded / progress.bytes_total) * 100 : 0}%`
                                    }}
                                />
                            </div>
                            <div className="text-xs text-gray-300 mt-1">
                                {formatBytes(progress.bytes_downloaded)} / {formatBytes(progress.bytes_total)}
                                {progress.eta_seconds && (
                                    <span> • {Math.ceil(progress.eta_seconds / 60)}m remaining</span>
                                )}
                            </div>
                        </div>
                    </div>
                )}
            </div>

            {/* Game Info */}
            <div className="p-4">
                <h3 className="text-white font-semibold text-lg mb-1 truncate">{game.app_title}</h3>

                <div className="text-gray-400 text-sm mb-3">
                    {game.metadata.developer && (
                        <p className="truncate">{game.metadata.developer}</p>
                    )}
                    <p className="text-xs">
                        {game.installed ? 'Installed' : `Download: ${formatBytes(game.download_size)}`}
                    </p>
                </div>

                {/* Action Buttons */}
                <div className="flex space-x-2">
                    <button
                        onClick={handleAction}
                        disabled={isDownloading}
                        className={`flex-1 py-2 px-4 rounded text-white font-medium transition-colors ${getActionButtonStyle()} disabled:opacity-50 disabled:cursor-not-allowed`}
                    >
                        {getActionButtonText()}
                    </button>

                    {game.installed && (
                        <button
                            onClick={handleUninstall}
                            className="px-3 py-2 bg-red-600 hover:bg-red-700 text-white rounded transition-colors"
                        >
                            ×
                        </button>
                    )}
                </div>
            </div>
        </div>
    );
};
