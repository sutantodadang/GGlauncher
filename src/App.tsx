import React from 'react';
import { AppProvider, useApp } from './context/AppContext';
import { AuthScreen } from './components/AuthScreen';
import { GameLibrary } from './components/GameLibrary';
import { DownloadProgress } from './components/DownloadProgress';
import './App.css';

const AppContent: React.FC = () => {
  const { authStatus, isLoading } = useApp();

  if (isLoading) {
    return (
      <div className="min-h-screen bg-gray-900 flex items-center justify-center">
        <div className="text-center">
          <div className="animate-spin rounded-full h-12 w-12 border-b-2 border-blue-500 mx-auto mb-4"></div>
          <p className="text-white">Loading GG Launcher...</p>
        </div>
      </div>
    );
  }

  if (!authStatus?.is_authenticated) {
    return <AuthScreen />;
  }

  return (
    <>
      <GameLibrary />
      <DownloadProgress />
    </>
  );
};

function App() {
  return (
    <AppProvider>
      <AppContent />
    </AppProvider>
  );
}

export default App;
