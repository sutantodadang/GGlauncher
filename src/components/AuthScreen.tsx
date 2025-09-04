import React from 'react';
import { useApp } from '../context/AppContext';

export const AuthScreen: React.FC = () => {
    const { login, isLoading } = useApp();

    const handleLogin = async () => {
        try {
            await login();
        } catch (error) {
            console.error('Login failed:', error);
            // You might want to show a toast or error message here
        }
    };

    return (
        <div className="min-h-screen bg-gray-900 flex items-center justify-center">
            <div className="bg-gray-800 p-8 rounded-lg shadow-xl max-w-md w-full mx-4">
                <div className="text-center mb-8">
                    <h1 className="text-3xl font-bold text-white mb-2">GG Launcher</h1>
                    <p className="text-gray-400">Epic Games Launcher Alternative for Linux</p>
                </div>

                <div className="space-y-6">
                    <div className="text-center">
                        <p className="text-gray-300 mb-4">
                            Sign in with your Epic Games account to access your game library.
                        </p>
                    </div>

                    <button
                        onClick={handleLogin}
                        disabled={isLoading}
                        className="w-full bg-blue-600 hover:bg-blue-700 disabled:bg-blue-400 text-white font-medium py-3 px-4 rounded-lg transition-colors flex items-center justify-center space-x-2"
                    >
                        {isLoading ? (
                            <>
                                <div className="animate-spin rounded-full h-5 w-5 border-b-2 border-white"></div>
                                <span>Signing in...</span>
                            </>
                        ) : (
                            <>
                                <span>🔑</span>
                                <span>Sign in with Epic Games</span>
                            </>
                        )}
                    </button>

                    <div className="text-sm text-gray-400 text-center">
                        <p>This will open Epic Games authentication in your browser.</p>
                        <p className="mt-2">Your credentials are handled securely by Epic Games.</p>
                    </div>
                </div>
            </div>
        </div>
    );
};
