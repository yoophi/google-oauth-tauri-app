use std::time::Duration;

use async_trait::async_trait;
use oauth2::{
    basic::{BasicClient, BasicErrorResponseType},
    reqwest, AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    EndpointNotSet, EndpointSet, PkceCodeChallenge, RedirectUrl, RefreshToken, RequestTokenError,
    Scope, TokenResponse, TokenUrl,
};
use serde::Deserialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

use crate::{
    application::AuthError,
    domain::{GrantedSession, UserProfile},
    ports::{ExternalBrowser, GoogleOAuthGateway, OAuthFailure, RefreshFailure},
};

const AUTHORIZATION_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const USER_INFO_ENDPOINT: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const REVOCATION_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(180);

type GoogleTokenClient =
    BasicClient<EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

pub struct GoogleOAuthClient {
    client_id: Option<String>,
    client_secret: Option<String>,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    name: String,
    picture: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct CallbackPayload {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

impl GoogleOAuthClient {
    pub fn from_configuration() -> Result<Self, AuthError> {
        let client_id = option_env!("GOOGLE_OAUTH_CLIENT_ID")
            .map(str::to_owned)
            .or_else(|| std::env::var("GOOGLE_OAUTH_CLIENT_ID").ok())
            .filter(|value| !value.trim().is_empty());
        let client_secret = option_env!("GOOGLE_OAUTH_CLIENT_SECRET")
            .map(str::to_owned)
            .or_else(|| std::env::var("GOOGLE_OAUTH_CLIENT_SECRET").ok())
            .filter(|value| !value.trim().is_empty());

        let http = reqwest::ClientBuilder::new()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|error| AuthError::OAuth(error.to_string()))?;

        Ok(Self {
            client_id,
            client_secret,
            http,
        })
    }

    fn credentials(&self) -> Result<(&str, &str), OAuthFailure> {
        self.client_id
            .as_deref()
            .zip(self.client_secret.as_deref())
            .ok_or_else(|| OAuthFailure {
                message: "Google OAuth client ID or client secret is not configured".into(),
            })
    }

    async fn user_profile(&self, access_token: &str) -> Result<UserProfile, OAuthFailure> {
        let response = self
            .http
            .get(USER_INFO_ENDPOINT)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(oauth_failure)?;

        if !response.status().is_success() {
            return Err(OAuthFailure {
                message: format!("Google user info returned HTTP {}", response.status()),
            });
        }

        let info = response
            .json::<GoogleUserInfo>()
            .await
            .map_err(oauth_failure)?;

        let name = if info.name.trim().is_empty() {
            info.email.clone()
        } else {
            info.name
        };

        Ok(UserProfile {
            subject: info.sub,
            email: info.email,
            email_verified: info.email_verified,
            name,
            picture_url: info.picture,
        })
    }
}

fn google_token_client(
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<GoogleTokenClient, OAuthFailure> {
    let client = BasicClient::new(ClientId::new(client_id.to_owned()))
        .set_token_uri(TokenUrl::new(TOKEN_ENDPOINT.into()).map_err(oauth_failure)?);

    Ok(match client_secret {
        Some(secret) => client
            .set_client_secret(ClientSecret::new(secret.to_owned()))
            .set_auth_type(AuthType::RequestBody),
        None => client,
    })
}

#[async_trait]
impl GoogleOAuthGateway for GoogleOAuthClient {
    fn is_configured(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }

    async fn authorize(
        &self,
        browser: &dyn ExternalBrowser,
    ) -> Result<GrantedSession, OAuthFailure> {
        let (client_id, client_secret) = self.credentials()?;
        let client_id = client_id.to_owned();
        let client_secret = client_secret.to_owned();
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(oauth_failure)?;
        let port = listener.local_addr().map_err(oauth_failure)?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}");

        let client = google_token_client(&client_id, Some(&client_secret))?
            .set_auth_uri(AuthUrl::new(AUTHORIZATION_ENDPOINT.into()).map_err(oauth_failure)?)
            .set_redirect_uri(RedirectUrl::new(redirect_uri).map_err(oauth_failure)?);

        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        let (authorization_url, expected_state) = client
            .authorize_url(CsrfToken::new_random)
            .add_scope(Scope::new("openid".into()))
            .add_scope(Scope::new("email".into()))
            .add_scope(Scope::new("profile".into()))
            .add_extra_param("access_type", "offline")
            .add_extra_param("prompt", "consent")
            .set_pkce_challenge(pkce_challenge)
            .url();

        browser
            .open(authorization_url.as_str())
            .map_err(|error| OAuthFailure {
                message: error.message,
            })?;

        let callback = timeout(CALLBACK_TIMEOUT, receive_callback(&listener))
            .await
            .map_err(|_| OAuthFailure {
                message: "the Google sign-in timed out after 3 minutes".into(),
            })?
            .map_err(|error| OAuthFailure {
                message: error.to_string(),
            })?;

        if let Some(error) = callback.error {
            return Err(OAuthFailure { message: error });
        }

        let returned_state = callback.state.ok_or_else(|| OAuthFailure {
            message: "the OAuth callback did not include state".into(),
        })?;
        if returned_state != *expected_state.secret() {
            return Err(OAuthFailure {
                message: "OAuth state validation failed".into(),
            });
        }

        let code = callback.code.ok_or_else(|| OAuthFailure {
            message: "the OAuth callback did not include an authorization code".into(),
        })?;
        let token = client
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(pkce_verifier)
            .request_async(&self.http)
            .await
            .map_err(oauth_failure)?;

        let access_token = token.access_token().secret().to_owned();
        let refresh_token = token.refresh_token().map(|token| token.secret().to_owned());
        let user = self.user_profile(&access_token).await?;

        Ok(GrantedSession {
            access_token,
            refresh_token,
            user,
        })
    }

    async fn refresh(&self, refresh_token: &str) -> Result<GrantedSession, RefreshFailure> {
        let (client_id, client_secret) = self
            .credentials()
            .map_err(|error| RefreshFailure::Unavailable(error.message))?;
        let client = google_token_client(client_id, Some(client_secret))
            .map_err(|error| RefreshFailure::Unavailable(error.message))?;

        let token = client
            .exchange_refresh_token(&RefreshToken::new(refresh_token.to_owned()))
            .request_async(&self.http)
            .await
            .map_err(|error| match error {
                RequestTokenError::ServerResponse(response)
                    if response.error() == &BasicErrorResponseType::InvalidGrant =>
                {
                    RefreshFailure::Rejected
                }
                other => RefreshFailure::Unavailable(other.to_string()),
            })?;

        let access_token = token.access_token().secret().to_owned();
        let user = self
            .user_profile(&access_token)
            .await
            .map_err(|error| RefreshFailure::Unavailable(error.message))?;

        Ok(GrantedSession {
            access_token,
            refresh_token: token
                .refresh_token()
                .map(|token| token.secret().to_owned())
                .or_else(|| Some(refresh_token.to_owned())),
            user,
        })
    }

    async fn revoke(&self, token: &str) -> Result<(), OAuthFailure> {
        let response = self
            .http
            .post(REVOCATION_ENDPOINT)
            .form(&[("token", token)])
            .send()
            .await
            .map_err(oauth_failure)?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(OAuthFailure {
                message: format!("Google revocation returned HTTP {}", response.status()),
            })
        }
    }
}

async fn receive_callback(listener: &TcpListener) -> Result<CallbackPayload, AuthError> {
    let (mut stream, _) = listener
        .accept()
        .await
        .map_err(|error| AuthError::Callback(error.to_string()))?;

    let result = read_callback_request(&mut stream).await;
    let accepted = result
        .as_ref()
        .is_ok_and(|payload| payload.error.is_none() && payload.code.is_some());
    let response = callback_response(accepted);
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
    result
}

async fn read_callback_request(stream: &mut TcpStream) -> Result<CallbackPayload, AuthError> {
    let mut buffer = [0_u8; 8192];
    let bytes_read = stream
        .read(&mut buffer)
        .await
        .map_err(|error| AuthError::Callback(error.to_string()))?;
    let request = std::str::from_utf8(&buffer[..bytes_read])
        .map_err(|error| AuthError::Callback(error.to_string()))?;
    let target = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .ok_or_else(|| AuthError::Callback("invalid HTTP request".into()))?;

    parse_callback_target(target)
}

fn parse_callback_target(target: &str) -> Result<CallbackPayload, AuthError> {
    let url = oauth2::url::Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|error| AuthError::Callback(error.to_string()))?;
    let mut payload = CallbackPayload {
        code: None,
        state: None,
        error: None,
    };

    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => payload.code = Some(value.into_owned()),
            "state" => payload.state = Some(value.into_owned()),
            "error" => payload.error = Some(value.into_owned()),
            _ => {}
        }
    }

    Ok(payload)
}

fn callback_response(success: bool) -> String {
    let (title, message) = if success {
        (
            "로그인이 완료되었습니다",
            "이 탭을 닫고 Stillroom으로 돌아가세요.",
        )
    } else {
        (
            "로그인을 완료하지 못했습니다",
            "Stillroom으로 돌아가 다시 시도해 주세요.",
        )
    };
    let body = format!(
        "<!doctype html><html lang=\"ko\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#f2eee5;color:#20221f;font-family:system-ui,sans-serif}}main{{max-width:32rem;padding:3rem;text-align:center}}b{{display:grid;width:3rem;height:3rem;margin:0 auto 1.5rem;place-items:center;border:1px solid #b34a2e;border-radius:50%;color:#b34a2e}}h1{{font-family:Georgia,serif;font-size:2rem}}p{{color:#706f68;line-height:1.7}}</style><main><b>✓</b><h1>{title}</h1><p>{message}</p></main></html>"
    );
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn oauth_failure(error: impl std::fmt::Display) -> OAuthFailure {
    OAuthFailure {
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use oauth2::{
        http::{header::CONTENT_TYPE, Response, StatusCode},
        AuthorizationCode,
    };

    use super::{google_token_client, parse_callback_target, CallbackPayload};

    #[tokio::test]
    async fn sends_google_client_secret_in_token_request_body() {
        let client = google_token_client("client-id", Some("client-secret")).unwrap();

        client
            .exchange_code(AuthorizationCode::new("authorization-code".into()))
            .request_async(&|request: oauth2::HttpRequest| async move {
                let body = String::from_utf8(request.body().clone()).unwrap();
                assert!(body.contains("client_id=client-id"));
                assert!(body.contains("client_secret=client-secret"));
                assert!(request.headers().get("authorization").is_none());

                Ok::<_, std::io::Error>(
                    Response::builder()
                        .status(StatusCode::OK)
                        .header(CONTENT_TYPE, "application/json")
                        .body(br#"{"access_token":"access-token","token_type":"bearer"}"#.to_vec())
                        .unwrap(),
                )
            })
            .await
            .unwrap();
    }

    #[test]
    fn parses_and_decodes_success_callback() {
        assert_eq!(
            parse_callback_target("/?code=a%2Fb&state=secure-state").unwrap(),
            CallbackPayload {
                code: Some("a/b".into()),
                state: Some("secure-state".into()),
                error: None,
            }
        );
    }

    #[test]
    fn parses_denied_callback_without_code() {
        assert_eq!(
            parse_callback_target("/?error=access_denied&state=secure-state").unwrap(),
            CallbackPayload {
                code: None,
                state: Some("secure-state".into()),
                error: Some("access_denied".into()),
            }
        );
    }
}
