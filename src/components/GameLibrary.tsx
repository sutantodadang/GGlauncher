import React, { useState } from 'react';
import { useApp } from '../context/AppContext';
import { GameCard } from './GameCard';

export const GameLibrary: React.FC = () => {
    const { games, installedGames, authStatus, refreshGames, isLoading } = useApp();
    const [view, setView] = useState<'all' | 'installed'>('all');
    const [searchQuery, setSearchQuery] = useState('');

    const handleRefresh = async () => {
        try {
            await refreshGames();
        } catch (error) {
            console.error('Failed to refresh games:', error);
        }
    };

    const filteredGames = (view === 'installed' ? installedGames : games).filter(game =>
        game.app_title.toLowerCase().includes(searchQuery.toLowerCase()) ||
        game.metadata.developer?.toLowerCase().includes(searchQuery.toLowerCase()) ||
        game.metadata.publisher?.toLowerCase().includes(searchQuery.toLowerCase())
    );

    if (!authStatus?.is_authenticated) {
        return null; // This will be handled by the main App component
    }

    return (
        <div className="min-h-screen bg-gray-900 text-white">
            {/* Header */}
            <header className="bg-gray-800 border-b border-gray-700 p-4">
                <div className="max-w-7xl mx-auto flex items-center justify-between">
                    <div className="flex items-center space-x-6">
                        <h1 className="text-2xl font-bold">GG Launcher</h1>

                        {/* View Toggle */}
                        <div className="flex bg-gray-700 rounded-lg p-1">
                            <button
                                onClick={() => setView('all')}
                                className={`px-4 py-2 rounded-md transition-colors ${view === 'all'
                                        ? 'bg-blue-600 text-white'
                                        : 'text-gray-300 hover:text-white'
                                    }`}
                            >
                                All Games ({games.length})
                            </button>
                            <button
                                onClick={() => setView('installed')}
                                className={`px-4 py-2 rounded-md transition-colors ${view === 'installed'
                                        ? 'bg-blue-600 text-white'
                                        : 'text-gray-300 hover:text-white'
                                    }`}
                            >
                                Installed ({installedGames.length})
                            </button>
                        </div>
                    </div>

                    <div className="flex items-center space-x-4">
                        {/* Search */}
                        <input
                            type="text"
                            placeholder="Search games..."
                            value={searchQuery}
                            onChange={(e) => setSearchQuery(e.target.value)}
                            className="bg-gray-700 text-white px-4 py-2 rounded-lg border border-gray-600 focus:border-blue-500 focus:outline-none"
                        />

                        {/* Refresh Button */}
                        <button
                            onClick={handleRefresh}
                            disabled={isLoading}
                            className="bg-blue-600 hover:bg-blue-700 disabled:bg-blue-400 px-4 py-2 rounded-lg transition-colors"
                        >
                            {isLoading ? 'Refreshing...' : 'Refresh'}
                        </button>

                        {/* User Info */}
                        <div className="text-sm text-gray-300">
                            Welcome, {authStatus.username || 'User'}
                        </div>
                    </div>
                </div>
            </header>

            {/* Main Content */}
            <main className="max-w-7xl mx-auto p-6">
                {isLoading ? (
                    <div className="flex items-center justify-center h-64">
                        <div className="text-center">
                            <div className="animate-spin rounded-full h-12 w-12 border-b-2 border-blue-500 mx-auto mb-4"></div>
                            <p className="text-gray-400">Loading games...</p>
                        </div>
                    </div>
                ) : filteredGames.length === 0 ? (
                    <div className="text-center py-12">
                        <div className="text-gray-400 mb-4">
                            {searchQuery ? (
                                <p>No games found matching "{searchQuery}"</p>
                            ) : view === 'installed' ? (
                                <p>No games installed yet</p>
                            ) : (
                                <p>No games available</p>
                            )}
                        </div>
                        {!searchQuery && view === 'all' && (
                            <button
                                onClick={handleRefresh}
                                className="bg-blue-600 hover:bg-blue-700 px-6 py-3 rounded-lg transition-colors"
                            >
                                Refresh Game Library
                            </button>
                        )}
                    </div>
                ) : (
                    <>
                        {/* Game Count */}
                        <div className="mb-6">
                            <p className="text-gray-400">
                                Showing {filteredGames.length} {view === 'all' ? 'games' : 'installed games'}
                                {searchQuery && ` matching "${searchQuery}"`}
                            </p>
                        </div>

                        {/* Games Grid */}
                        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
                            {filteredGames.map((game) => (
                                <GameCard key={game.app_name} game={game} />
                            ))}
                        </div>
                    </>
                )}
            </main>
        </div>
    );
};
