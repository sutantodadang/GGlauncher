use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, AuthUrl, AuthorizationCode, ClientId,
    ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl, Scope, TokenResponse, TokenUrl,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use url::Url;

use crate::models::AuthStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpicTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub account_id: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
struct EpicUserInfo {
    id: String,
    #[serde(rename = "displayName")]
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct EpicTokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    token_type: String,
}

pub struct EpicAuth {
    client: Arc<Client>,
    oauth_client: BasicClient,
    tokens: Option<EpicTokens>,
}

impl EpicAuth {
    pub fn new(client: Arc<Client>) -> Self {
        // Epic Games OAuth2 configuration
        let client_id = ClientId::new("3446cd72694c4a4485d81b77adbb2141".to_string()); // EGL Client ID
        let client_secret = ClientSecret::new("9209d4a5e25a457fb9b07489d313b41a".to_string()); // EGL Client Secret
        
        let auth_url = AuthUrl::new("https://www.epicgames.com/id/oauth/authorize".to_string())
            .expect("Invalid authorization endpoint URL");
        let token_url = TokenUrl::new("https://api.epicgames.dev/epic/oauth/v1/token".to_string())
            .expect("Invalid token endpoint URL");

        let oauth_client = BasicClient::new(client_id, Some(client_secret), auth_url, Some(token_url))
            .set_redirect_uri(RedirectUrl::new("http://localhost:8080/callback".to_string()).unwrap());

        Self {
            client,
            oauth_client,
            tokens: None,
        }
    }

    pub async fn authenticate(&mut self) -> Result<AuthStatus> {
        // Generate PKCE challenge
        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

        // Generate authorization URL
        let (auth_url, csrf_token) = self
            .oauth_client
            .authorize_url(CsrfToken::new_random)
            .add_scope(Scope::new("basic_profile".to_string()))
            .set_pkce_challenge(pkce_challenge)
            .url();

        // Open browser for user authentication
        opener::open(auth_url.as_str())?;

        // Start local server to receive callback
        let auth_code = self.wait_for_callback().await?;

        // Exchange authorization code for tokens
        let token_response = self
            .oauth_client
            .exchange_code(AuthorizationCode::new(auth_code))
            .set_pkce_verifier(pkce_verifier)
            .request_async(async_http_client)
            .await?;

        let access_token = token_response.access_token().secret();
        let refresh_token = token_response
            .refresh_token()
            .ok_or_else(|| anyhow!("No refresh token received"))?
            .secret();

        // Calculate expiration time
        let expires_in = token_response
            .expires_in()
            .unwrap_or(std::time::Duration::from_secs(3600));
        let expires_at = Utc::now() + chrono::Duration::seconds(expires_in.as_secs() as i64);

        // Get user info
        let user_info = self.get_user_info(access_token).await?;

        self.tokens = Some(EpicTokens {
            access_token: access_token.to_string(),
            refresh_token: refresh_token.to_string(),
            expires_at,
            account_id: user_info.id.clone(),
            display_name: user_info.display_name.clone(),
        });

        Ok(AuthStatus {
            is_authenticated: true,
            username: Some(user_info.display_name),
            expires_at: Some(expires_at),
        })
    }

    pub async fn check_auth_status(&self) -> Result<AuthStatus> {
        match &self.tokens {
            Some(tokens) => {
                if Utc::now() < tokens.expires_at {
                    Ok(AuthStatus {
                        is_authenticated: true,
                        username: Some(tokens.display_name.clone()),
                        expires_at: Some(tokens.expires_at),
                    })
                } else {
                    Ok(AuthStatus {
                        is_authenticated: false,
                        username: None,
                        expires_at: None,
                    })
                }
            }
            None => Ok(AuthStatus {
                is_authenticated: false,
                username: None,
                expires_at: None,
            }),
        }
    }

    pub async fn is_authenticated(&self) -> Result<bool> {
        let status = self.check_auth_status().await?;
        Ok(status.is_authenticated)
    }

    pub async fn get_access_token(&self) -> Result<String> {
        match &self.tokens {
            Some(tokens) => {
                if Utc::now() < tokens.expires_at {
                    Ok(tokens.access_token.clone())
                } else {
                    Err(anyhow!("Access token expired"))
                }
            }
            None => Err(anyhow!("Not authenticated")),
        }
    }

    async fn wait_for_callback(&self) -> Result<String> {
        use std::net::TcpListener;
        use std::io::Read;

        let listener = TcpListener::bind("127.0.0.1:8080")?;
        
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let mut buffer = [0; 1024];
                    stream.read(&mut buffer)?;
                    
                    let request = String::from_utf8_lossy(&buffer);
                    if let Some(code_start) = request.find("code=") {
                        let code_end = request[code_start + 5..]
                            .find(&[' ', '&', '\n', '\r'][..])
                            .unwrap_or(request.len() - code_start - 5);
                        
                        let auth_code = &request[code_start + 5..code_start + 5 + code_end];
                        
                        // Send success response
                        let response = "HTTP/1.1 200 OK\r\n\r\n<html><body><h1>Authentication successful!</h1><p>You can close this window.</p></body></html>";
                        std::io::Write::write_all(&mut stream, response.as_bytes())?;
                        
                        return Ok(auth_code.to_string());
                    }
                }
                Err(_) => continue,
            }
        }
        
        Err(anyhow!("Failed to receive authentication callback"))
    }

    async fn get_user_info(&self, access_token: &str) -> Result<EpicUserInfo> {
        let response = self
            .client
            .get("https://api.epicgames.dev/epic/id/v1/accounts")
            .bearer_auth(access_token)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to get user info: {}", response.status()));
        }

        let user_info: Vec<EpicUserInfo> = response.json().await?;
        user_info
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("No user info received"))
    }

    pub async fn refresh_tokens(&mut self) -> Result<()> {
        let tokens = self.tokens.as_ref().ok_or_else(|| anyhow!("No tokens to refresh"))?;
        
        let mut params = HashMap::new();
        params.insert("grant_type", "refresh_token");
        params.insert("refresh_token", &tokens.refresh_token);

        let response = self
            .client
            .post("https://api.epicgames.dev/epic/oauth/v1/token")
            .form(&params)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Failed to refresh tokens: {}", response.status()));
        }

        let token_response: EpicTokenResponse = response.json().await?;
        let expires_at = Utc::now() + chrono::Duration::seconds(token_response.expires_in);

        // Get updated user info
        let user_info = self.get_user_info(&token_response.access_token).await?;

        self.tokens = Some(EpicTokens {
            access_token: token_response.access_token,
            refresh_token: token_response.refresh_token,
            expires_at,
            account_id: user_info.id,
            display_name: user_info.display_name,
        });

        Ok(())
    }

    pub fn get_tokens(&self) -> Option<&EpicTokens> {
        self.tokens.as_ref()
    }

    pub fn set_tokens(&mut self, tokens: EpicTokens) {
        self.tokens = Some(tokens);
    }
}