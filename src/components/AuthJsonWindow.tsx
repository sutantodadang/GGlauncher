import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface AuthJsonWindowProps {
  onClose: () => void;
  onAuthSuccess: (authStatus: any) => void;
  onAuthError: (error: string) => void;
}

const AuthJsonWindow: React.FC<AuthJsonWindowProps> = ({
  onClose,
  onAuthSuccess,
  onAuthError,
}) => {
  const [jsonInput, setJsonInput] = useState("");
  const [isProcessing, setIsProcessing] = useState(false);
  const [error, setError] = useState("");

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setIsProcessing(true);
    setError("");

    try {
      // Validate JSON format first
      let authData;
      try {
        authData = JSON.parse(jsonInput.trim());
        console.log("📄 Parsed JSON data:", authData);
      } catch (parseError) {
        setError("Invalid JSON format. Please check your input.");
        setIsProcessing(false);
        return;
      }

      // Validate required fields - be more flexible
      if (
        !authData.authorizationCode &&
        !authData.authorization_code &&
        !authData.code
      ) {
        setError(
          "Missing authorization code. Expected one of: authorizationCode, authorization_code, or code."
        );
        setIsProcessing(false);
        return;
      }

      // Normalize the data structure to match backend expectations
      const normalizedData = {
        redirectUrl:
          authData.redirectUrl ||
          authData.redirect_url ||
          "https://legendary.gl/epiclogin/success",
        authorizationCode:
          authData.authorizationCode ||
          authData.authorization_code ||
          authData.code,
        exchangeCode: authData.exchangeCode || authData.exchange_code || null,
        sid: authData.sid || null,
        ssoV2Enabled:
          authData.ssoV2Enabled ||
          authData.sso_v2_enabled ||
          (authData.ssoV2Enabled !== undefined ? authData.ssoV2Enabled : true),
      };

      console.log("🔄 Normalized auth data:", normalizedData);
      console.log(
        "📤 Sending to backend:",
        JSON.stringify({ authData: normalizedData }, null, 2)
      );

      // Call the backend command to process authentication
      const authStatus = await invoke("authenticate_with_json", {
        authData: normalizedData,
      });

      console.log("Authentication successful:", authStatus);
      onAuthSuccess(authStatus);
      onClose();
    } catch (err) {
      const errorMessage = err as string;
      console.error("Authentication failed:", errorMessage);
      setError(errorMessage);
      onAuthError(errorMessage);
    } finally {
      setIsProcessing(false);
    }
  };

  const handleCancel = () => {
    onClose();
  };

  const exampleJson = `{
  "redirectUrl": "https://localhost/launcher/authorized?code=...",
  "authorizationCode": "your-authorization-code",
  "sid": "session_id",
  "ssoV2Enabled": true
}

// Alternative formats Epic Games might return:
{
  "redirect_url": "https://localhost/launcher/authorized?code=...",
  "authorization_code": "your-authorization-code",
  "code": "your-authorization-code"
}`;

  return (
    <div className="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50">
      <div className="bg-white rounded-lg shadow-lg max-w-2xl w-full mx-4 max-h-[90vh] overflow-y-auto">
        <div className="p-6">
          <div className="flex justify-between items-center mb-6">
            <h2 className="text-2xl font-bold text-gray-800">
              Epic Games Authentication
            </h2>
            <button
              onClick={handleCancel}
              className="text-gray-500 hover:text-gray-700 text-2xl font-bold"
            >
              ×
            </button>
          </div>

          <div className="mb-6">
            <h3 className="text-lg font-semibold text-gray-700 mb-3">
              Authentication Instructions:
            </h3>
            <ol className="list-decimal list-inside text-gray-600 space-y-2 mb-4">
              <li>
                <strong>Your browser should open automatically</strong> to the
                Epic Games login page
              </li>
              <li>
                If the browser doesn't open, manually go to:{" "}
                <code className="bg-gray-100 px-2 py-1 rounded">
                  https://legendary.gl/epiclogin
                </code>
              </li>
              <li>
                Click "Login with Epic Games" and complete the Epic Games login
              </li>
              <li>After successful login, you'll see a JSON response</li>
              <li>
                <strong>Immediately</strong> copy the entire JSON response and
                paste it below
              </li>
              <li>Click "Authenticate" to complete the process</li>
            </ol>

            <div className="bg-blue-50 border border-blue-200 p-3 rounded mb-4">
              <p className="text-sm text-blue-800">
                <strong>💡 Tip:</strong> Keep this window open while you
                complete the browser authentication. The authorization code
                expires quickly!
              </p>
            </div>

            <div className="bg-gray-50 p-3 rounded mb-4">
              <p className="text-sm text-gray-600 mb-2">
                <strong>Example JSON formats:</strong>
              </p>
              <pre className="text-xs text-gray-500 overflow-x-auto whitespace-pre-wrap">
                {exampleJson}
              </pre>
              <p className="text-xs text-gray-500 mt-2">
                <strong>Note:</strong> Epic Games may return JSON with different
                field names. The app will automatically handle variations like
                authorizationCode, authorization_code, or code.
              </p>
            </div>
          </div>

          <form onSubmit={handleSubmit}>
            <div className="mb-4">
              <label
                htmlFor="json-input"
                className="block text-sm font-medium text-gray-700 mb-2"
              >
                Paste Authentication JSON:
              </label>
              <textarea
                id="json-input"
                value={jsonInput}
                onChange={(e) => setJsonInput(e.target.value)}
                className="w-full h-40 px-3 py-2 border border-gray-300 rounded-md shadow-sm focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-blue-500 font-mono text-sm"
                placeholder="Paste your authentication JSON here..."
                required
                disabled={isProcessing}
              />
            </div>

            {error && (
              <div className="mb-4 p-3 bg-red-50 border border-red-200 rounded-md">
                <p className="text-red-600 text-sm">{error}</p>
              </div>
            )}

            <div className="flex justify-end space-x-3">
              <button
                type="button"
                onClick={handleCancel}
                className="px-4 py-2 text-gray-600 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors"
                disabled={isProcessing}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-6 py-2 bg-blue-600 text-white hover:bg-blue-700 rounded-md transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                disabled={isProcessing || !jsonInput.trim()}
              >
                {isProcessing ? "Authenticating..." : "Authenticate"}
              </button>
            </div>
          </form>
        </div>
      </div>
    </div>
  );
};

export default AuthJsonWindow;
