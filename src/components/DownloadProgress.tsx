import React from "react";
import { useApp } from "../context/AppContext";

export const DownloadProgress: React.FC = () => {
  const { downloadProgress, pauseDownload, resumeDownload, cancelDownload } =
    useApp();

  const activeDownloads = Object.values(downloadProgress).filter(
    (progress) =>
      progress &&
      ["Queued", "Downloading", "Verifying", "Installing", "Paused"].includes(
        progress.status
      )
  );

  if (activeDownloads.length === 0) {
    return null;
  }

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

  const formatTime = (seconds: number | undefined) => {
    if (!seconds || seconds <= 0) return "Unknown";

    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);

    if (hours > 0) {
      return `${hours}h ${minutes}m`;
    } else if (minutes > 0) {
      return `${minutes}m ${secs}s`;
    } else {
      return `${secs}s`;
    }
  };

  const handlePause = async (appName: string) => {
    try {
      await pauseDownload(appName);
    } catch (error) {
      console.error("Failed to pause download:", error);
    }
  };

  const handleResume = async (appName: string) => {
    try {
      await resumeDownload(appName);
    } catch (error) {
      console.error("Failed to resume download:", error);
    }
  };

  const handleCancel = async (appName: string) => {
    try {
      await cancelDownload(appName);
    } catch (error) {
      console.error("Failed to cancel download:", error);
    }
  };

  return (
    <div className="fixed bottom-4 right-4 bg-gray-800 border border-gray-700 rounded-lg shadow-xl max-w-md w-full mx-4 z-50">
      <div className="p-4">
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-white font-medium">Downloads</h3>
          <span className="text-gray-400 text-sm">
            {activeDownloads.length} active
          </span>
        </div>

        <div className="space-y-3 max-h-64 overflow-y-auto">
          {activeDownloads.map((progress) => (
            <div key={progress.app_name} className="bg-gray-700 rounded-lg p-3">
              <div className="flex items-center justify-between mb-2">
                <div className="text-white text-sm font-medium truncate">
                  {progress.app_name}
                </div>
                <div className="text-xs text-gray-300 ml-2">
                  {progress.status}
                </div>
              </div>

              {/* Progress Bar */}
              <div className="w-full bg-gray-600 rounded-full h-2 mb-2">
                <div
                  className={`h-2 rounded-full transition-all ${
                    progress.status === "Paused"
                      ? "bg-yellow-500"
                      : "bg-blue-500"
                  }`}
                  style={{
                    width:
                      progress.bytes_total > 0
                        ? `${
                            (progress.bytes_downloaded / progress.bytes_total) *
                            100
                          }%`
                        : "0%",
                  }}
                />
              </div>

              {/* Progress Info */}
              <div className="flex items-center justify-between text-xs text-gray-400 mb-2">
                <div>
                  {formatBytes(progress.bytes_downloaded)} /{" "}
                  {formatBytes(progress.bytes_total)}
                </div>

                <div className="flex items-center space-x-2">
                  {progress.speed_bytes_per_sec > 0 && (
                    <span>{formatSpeed(progress.speed_bytes_per_sec)}</span>
                  )}
                  {progress.eta_seconds && progress.eta_seconds > 0 && (
                    <span>• ETA: {formatTime(progress.eta_seconds)}</span>
                  )}
                </div>
              </div>

              {/* File Progress */}
              {progress.files_total > 0 && (
                <div className="text-xs text-gray-400 mb-2">
                  Files: {progress.files_completed} / {progress.files_total}
                </div>
              )}

              {/* Control Buttons */}
              <div className="flex items-center justify-end space-x-2">
                {progress.status === "Downloading" && (
                  <button
                    onClick={() => handlePause(progress.app_name)}
                    className="px-3 py-1 text-xs bg-yellow-600 hover:bg-yellow-700 text-white rounded transition-colors"
                    title="Pause Download"
                  >
                    ⏸️ Pause
                  </button>
                )}

                {progress.status === "Paused" && (
                  <button
                    onClick={() => handleResume(progress.app_name)}
                    className="px-3 py-1 text-xs bg-green-600 hover:bg-green-700 text-white rounded transition-colors"
                    title="Resume Download"
                  >
                    ▶️ Resume
                  </button>
                )}

                {["Downloading", "Paused", "Queued"].includes(
                  progress.status
                ) && (
                  <button
                    onClick={() => handleCancel(progress.app_name)}
                    className="px-3 py-1 text-xs bg-red-600 hover:bg-red-700 text-white rounded transition-colors"
                    title="Cancel Download"
                  >
                    ❌ Cancel
                  </button>
                )}
              </div>

              {/* Error Message */}
              {progress.error_message && (
                <div className="text-xs text-red-400 mt-2">
                  Error: {progress.error_message}
                </div>
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
