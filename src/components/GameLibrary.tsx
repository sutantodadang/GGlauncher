import React, { useState } from "react";
import { useApp } from "../context/AppContext";
import { GameCard } from "./GameCard";
import { GameLibrarySkeleton } from "./GameCardSkeleton";

export const GameLibrary: React.FC = () => {
  const {
    games,
    installedGames,
    authStatus,
    refreshGames,
    logout,
    isLoading,
    isRefreshing,
  } = useApp();
  const [view, setView] = useState<"all" | "installed">("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [isSearchFocused, setIsSearchFocused] = useState(false);

  const handleRefresh = async () => {
    try {
      await refreshGames();
    } catch (error) {
      console.error("Failed to refresh games:", error);
    }
  };

  const filteredGames = (view === "installed" ? installedGames : games).filter(
    (game) =>
      game.app_title.toLowerCase().includes(searchQuery.toLowerCase()) ||
      game.metadata.developer
        ?.toLowerCase()
        .includes(searchQuery.toLowerCase()) ||
      game.metadata.publisher?.toLowerCase().includes(searchQuery.toLowerCase())
  );

  if (!authStatus?.is_authenticated) {
    return null; // This will be handled by the main App component
  }

  return (
    <div className="min-h-screen bg-gradient-to-br from-gray-900 via-gray-800 to-gray-900 text-white">
      {/* Header */}
      <header className="bg-gray-800/80 backdrop-blur-md border-b border-gray-700/50 p-4 shadow-lg">
        <div className="max-w-7xl mx-auto flex items-center justify-between">
          <div className="flex items-center space-x-6">
            <h1 className="text-3xl font-bold bg-gradient-to-r from-blue-400 to-purple-500 bg-clip-text text-transparent animate-pulse">
              GG Launcher
            </h1>

            {/* View Toggle */}
            <div className="flex bg-gray-700/50 rounded-xl p-1 backdrop-blur-sm border border-gray-600/30">
              <button
                onClick={() => setView("all")}
                className={`px-6 py-3 rounded-lg transition-all duration-300 ease-in-out transform hover:scale-105 ${
                  view === "all"
                    ? "bg-gradient-to-r from-blue-600 to-blue-700 text-white shadow-lg shadow-blue-500/25"
                    : "text-gray-300 hover:text-white hover:bg-gray-600/50"
                }`}
              >
                All Games ({games.length})
              </button>
              <button
                onClick={() => setView("installed")}
                className={`px-6 py-3 rounded-lg transition-all duration-300 ease-in-out transform hover:scale-105 ${
                  view === "installed"
                    ? "bg-gradient-to-r from-green-600 to-green-700 text-white shadow-lg shadow-green-500/25"
                    : "text-gray-300 hover:text-white hover:bg-gray-600/50"
                }`}
              >
                Installed ({installedGames.length})
              </button>
            </div>
          </div>

          <div className="flex items-center space-x-4">
            {/* Search */}
            <div
              className={`relative transition-all duration-300 ${
                isSearchFocused ? "scale-105" : ""
              }`}
            >
              <input
                type="text"
                placeholder="Search games..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onFocus={() => setIsSearchFocused(true)}
                onBlur={() => setIsSearchFocused(false)}
                className="bg-gray-700/50 backdrop-blur-sm text-white pl-6 pr-12 py-3 rounded-xl border border-gray-600/30 focus:border-blue-500/50 focus:outline-none focus:ring-2 focus:ring-blue-500/20 transition-all duration-300 w-80 placeholder-gray-400"
              />
              <div className="absolute inset-y-0 right-0 flex items-center justify-center pr-4">
                <svg
                  className="w-4 h-4 text-gray-400 pointer-events-none"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"
                  />
                </svg>
              </div>
            </div>

            {/* Refresh Button */}
            <button
              onClick={handleRefresh}
              disabled={isRefreshing}
              className="bg-gradient-to-r from-blue-600 to-purple-600 hover:from-blue-700 hover:to-purple-700 disabled:from-blue-400 disabled:to-purple-400 px-6 py-3 rounded-xl transition-all duration-300 flex items-center space-x-2 shadow-lg hover:shadow-xl transform hover:scale-105 disabled:transform-none disabled:shadow-none"
            >
              {isRefreshing && (
                <svg className="animate-spin h-5 w-5" viewBox="0 0 24 24">
                  <circle
                    className="opacity-25"
                    cx="12"
                    cy="12"
                    r="10"
                    stroke="currentColor"
                    strokeWidth="4"
                    fill="none"
                  />
                  <path
                    className="opacity-75"
                    fill="currentColor"
                    d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
                  />
                </svg>
              )}
              <span className="font-medium">
                {isRefreshing ? "Refreshing..." : "Refresh"}
              </span>
            </button>

            {/* User Info */}
            <div className="flex items-center space-x-4 bg-gray-700/30 backdrop-blur-sm rounded-xl px-4 py-2 border border-gray-600/30">
              <div className="flex items-center space-x-2">
                <div className="w-8 h-8 bg-gradient-to-r from-blue-500 to-purple-500 rounded-full flex items-center justify-center">
                  <svg
                    className="w-4 h-4 text-white"
                    fill="currentColor"
                    viewBox="0 0 20 20"
                  >
                    <path
                      fillRule="evenodd"
                      d="M10 9a3 3 0 100-6 3 3 0 000 6zm-7 9a7 7 0 1114 0H3z"
                      clipRule="evenodd"
                    />
                  </svg>
                </div>
                <div className="text-sm">
                  <div className="text-gray-300">Welcome back,</div>
                  <div className="font-semibold text-white">
                    {authStatus.username || "Epic User"}
                  </div>
                </div>
              </div>

              {/* Logout Button */}
              <button
                onClick={logout}
                className="text-sm bg-red-600/80 hover:bg-red-600 px-4 py-2 rounded-lg transition-all duration-300 hover:scale-105 backdrop-blur-sm border border-red-500/30"
              >
                Logout
              </button>
            </div>
          </div>
        </div>
      </header>

      {/* Main Content */}
      <main className="max-w-7xl mx-auto p-6">
        {isLoading ? (
          <div className="animate-fade-in">
            <div className="mb-8">
              <div className="h-8 bg-gray-700/50 rounded-lg animate-pulse w-48"></div>
              <div className="h-4 bg-gray-700/30 rounded mt-2 animate-pulse w-64"></div>
            </div>
            <GameLibrarySkeleton />
          </div>
        ) : filteredGames.length === 0 ? (
          <div className="text-center py-16 animate-fade-in">
            <div className="mb-8">
              <div className="w-24 h-24 mx-auto bg-gradient-to-r from-gray-600 to-gray-700 rounded-full flex items-center justify-center mb-6 animate-bounce">
                <svg
                  className="w-12 h-12 text-gray-400"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M9.172 16.172a4 4 0 015.656 0M9 12h6m-6-4h6m2 5.291A7.962 7.962 0 0112 15c-2.34 0-4.29-1.009-5.912-2.647M12 2l3 3m0 0l-3 3m3-3H9"
                  />
                </svg>
              </div>
              <h2 className="text-2xl font-bold text-gray-300 mb-4">
                No games found
              </h2>
              <p className="text-gray-400 mb-8 max-w-md mx-auto">
                {searchQuery
                  ? `No games match "${searchQuery}". Try a different search term.`
                  : view === "installed"
                  ? "You haven't installed any games yet. Browse your library and download some games to get started!"
                  : "Your game library is empty. Try refreshing to load your games from Epic Games."}
              </p>
            </div>
            {!searchQuery && view === "all" && (
              <button
                onClick={handleRefresh}
                className="bg-gradient-to-r from-blue-600 to-purple-600 hover:from-blue-700 hover:to-purple-700 px-8 py-4 rounded-xl transition-all duration-300 flex items-center space-x-3 shadow-lg hover:shadow-xl transform hover:scale-105 mx-auto"
              >
                <svg
                  className="w-5 h-5"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"
                  />
                </svg>
                <span className="font-medium">Refresh Game Library</span>
              </button>
            )}
            {searchQuery && (
              <button
                onClick={() => setSearchQuery("")}
                className="bg-gradient-to-r from-gray-600 to-gray-700 hover:from-gray-700 hover:to-gray-800 px-6 py-3 rounded-xl transition-all duration-300 flex items-center space-x-2 shadow-lg hover:shadow-xl transform hover:scale-105 mx-auto"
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
                    d="M6 18L18 6M6 6l12 12"
                  />
                </svg>
                <span>Clear Search</span>
              </button>
            )}
          </div>
        ) : (
          <div className="animate-fade-in">
            {/* Game Count */}
            <div className="mb-8">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="text-2xl font-bold text-white mb-2">
                    {view === "all" ? "Your Game Library" : "Installed Games"}
                  </h2>
                  <p className="text-gray-400">
                    Showing {filteredGames.length}{" "}
                    {view === "all" ? "games" : "installed games"}
                    {searchQuery && ` matching "${searchQuery}"`}
                  </p>
                </div>
                <div className="flex items-center space-x-2 text-sm text-gray-400">
                  <div className="w-2 h-2 bg-green-500 rounded-full animate-pulse"></div>
                  <span>Live from Epic Games</span>
                </div>
              </div>
            </div>

            {/* Games Grid */}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
              {filteredGames.map((game, index) => (
                <div
                  key={game.app_name}
                  className="animate-fade-in-up"
                  style={{ animationDelay: `${index * 100}ms` }}
                >
                  <GameCard game={game} />
                </div>
              ))}
            </div>
          </div>
        )}
      </main>
    </div>
  );
};
