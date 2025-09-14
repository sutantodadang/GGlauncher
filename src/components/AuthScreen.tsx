import React, { useState, useEffect } from "react";
import { useApp } from "../context/AppContext";
import AuthJsonWindow from "./AuthJsonWindow";
import { api } from "../api";

export const AuthScreen: React.FC = () => {
  const { login, isLoading } = useApp();
  const [showContent, setShowContent] = useState(false);
  const [currentStep, setCurrentStep] = useState(0);
  const [showJsonAuth, setShowJsonAuth] = useState(false);
  const [authError, setAuthError] = useState("");

  useEffect(() => {
    // Animate content in after component mounts
    const timer = setTimeout(() => setShowContent(true), 100);
    return () => clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (isLoading) {
      // Cycle through loading steps
      const steps = [
        "Connecting to Epic Games...",
        "Opening browser for authentication...",
        "Waiting for authentication...",
        "Verifying credentials...",
      ];

      const interval = setInterval(() => {
        setCurrentStep((prev) => (prev + 1) % steps.length);
      }, 2000);

      return () => clearInterval(interval);
    }
  }, [isLoading]);

  const handleLogin = async () => {
    // Show JSON input window immediately
    setShowJsonAuth(true);

    // Fire and forget: trigger legendary auth to open browser (don't wait for it)
    setTimeout(() => {
      api.authenticate().catch((error) => {
        // This is expected - the auth command will fail because it needs user interaction
        // The browser should have opened though
        console.log(
          "Legendary auth initiated (expected to fail until user completes browser auth):",
          error
        );
      });
    }, 100);
  };
  const handleJsonAuth = async (authData: any) => {
    try {
      await api.authenticateWithJson(authData);
      // Refresh auth status after successful authentication
      await login();
    } catch (error) {
      setAuthError(error as string);
    }
  };

  const handleAuthError = (error: string) => {
    setAuthError(error);
  };

  const handleCloseJsonAuth = () => {
    setShowJsonAuth(false);
    setAuthError("");
  };

  const loadingSteps = [
    "Connecting to Epic Games...",
    "Opening browser for authentication...",
    "Waiting for authentication...",
    "Verifying credentials...",
  ];

  return (
    <>
      <div className="min-h-screen bg-gradient-to-br from-gray-900 via-blue-900/20 to-purple-900/20 flex items-center justify-center relative overflow-hidden">
        {/* Animated background elements */}
        <div className="absolute inset-0 overflow-hidden">
          <div className="absolute -top-40 -right-40 w-80 h-80 bg-blue-500/10 rounded-full blur-3xl animate-pulse"></div>
          <div
            className="absolute -bottom-40 -left-40 w-80 h-80 bg-purple-500/10 rounded-full blur-3xl animate-pulse"
            style={{ animationDelay: "1s" }}
          ></div>
          <div
            className="absolute top-1/2 left-1/2 transform -translate-x-1/2 -translate-y-1/2 w-96 h-96 bg-indigo-500/5 rounded-full blur-3xl animate-pulse"
            style={{ animationDelay: "2s" }}
          ></div>
        </div>

        <div
          className={`relative z-10 transition-all duration-1000 transform ${
            showContent
              ? "translate-y-0 opacity-100"
              : "translate-y-8 opacity-0"
          }`}
        >
          <div className="bg-gray-800/80 backdrop-blur-xl p-8 rounded-2xl shadow-2xl max-w-md w-full mx-4 border border-gray-700/50">
            {/* Logo and Title */}
            <div className="text-center mb-8">
              <div className="mb-6">
                <div className="w-20 h-20 mx-auto bg-gradient-to-r from-blue-500 to-purple-500 rounded-2xl flex items-center justify-center mb-4 shadow-lg">
                  <span className="text-3xl">🎮</span>
                </div>
                <h1 className="text-4xl font-bold bg-gradient-to-r from-blue-400 via-purple-400 to-indigo-400 bg-clip-text text-transparent mb-2">
                  GG Launcher
                </h1>
                <p className="text-gray-400 text-sm">
                  Epic Games Launcher Alternative
                </p>
              </div>
            </div>

            {/* Main Content */}
            <div className="space-y-6">
              {!isLoading ? (
                <>
                  <div className="text-center">
                    <h2 className="text-xl font-semibold text-white mb-3">
                      Welcome Back
                    </h2>
                    <p className="text-gray-300 leading-relaxed">
                      Sign in with your Epic Games account using our secure JSON
                      authentication method to access your complete game
                      library.
                    </p>
                  </div>

                  <div className="space-y-4">
                    <button
                      onClick={handleLogin}
                      className="w-full bg-gradient-to-r from-blue-600 to-purple-600 hover:from-blue-700 hover:to-purple-700 text-white font-semibold py-4 px-6 rounded-xl transition-all duration-300 flex items-center justify-center space-x-3 shadow-lg hover:shadow-xl transform hover:scale-105 active:scale-95"
                    >
                      <div className="w-5 h-5 bg-white/20 rounded flex items-center justify-center">
                        <span className="text-xs">🌐</span>
                      </div>
                      <span>Login with Epic Games</span>
                    </button>

                    <div className="text-center">
                      <p className="text-xs text-gray-400 leading-relaxed">
                        This will open your browser for Epic Games
                        authentication and show a JSON input window. Complete
                        the login in your browser, then paste the authentication
                        JSON to continue. Your credentials are handled securely
                        by Epic Games.
                      </p>
                    </div>
                  </div>
                </>
              ) : (
                <div className="text-center py-8">
                  <div className="mb-6">
                    <div className="w-16 h-16 mx-auto bg-gradient-to-r from-blue-500 to-purple-500 rounded-full flex items-center justify-center mb-4">
                      <div className="w-8 h-8 border-3 border-white border-t-transparent rounded-full animate-spin"></div>
                    </div>
                    <h3 className="text-lg font-semibold text-white mb-2">
                      Signing you in...
                    </h3>
                    <p className="text-gray-300 text-sm animate-pulse">
                      {loadingSteps[currentStep]}
                    </p>
                  </div>

                  <div className="space-y-3">
                    <div className="flex justify-center space-x-2">
                      {loadingSteps.map((_, index) => (
                        <div
                          key={index}
                          className={`w-2 h-2 rounded-full transition-all duration-300 ${
                            index === currentStep
                              ? "bg-blue-500 scale-125"
                              : index < currentStep
                              ? "bg-green-500"
                              : "bg-gray-600"
                          }`}
                        />
                      ))}
                    </div>
                    <p className="text-xs text-gray-400">
                      Please complete the authentication in your browser
                    </p>
                  </div>
                </div>
              )}
            </div>

            {/* Footer */}
            <div className="mt-8 pt-6 border-t border-gray-700/50">
              <div className="flex items-center justify-center space-x-4 text-xs text-gray-500">
                <span>🔒 Secure</span>
                <span>•</span>
                <span>🚀 Fast</span>
                <span>•</span>
                <span>🎯 Reliable</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* JSON Authentication Window */}
      {showJsonAuth && (
        <AuthJsonWindow
          onClose={handleCloseJsonAuth}
          onAuthSuccess={handleJsonAuth}
          onAuthError={handleAuthError}
        />
      )}

      {/* Error Display */}
      {authError && !showJsonAuth && (
        <div className="fixed bottom-4 right-4 bg-red-600 text-white p-4 rounded-lg shadow-lg max-w-sm z-50">
          <p className="text-sm">{authError}</p>
          <button
            onClick={() => setAuthError("")}
            className="mt-2 text-xs underline hover:no-underline"
          >
            Dismiss
          </button>
        </div>
      )}
    </>
  );
};
