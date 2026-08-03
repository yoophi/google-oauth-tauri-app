#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error(
        "Google OAuth is not configured. Set GOOGLE_OAUTH_CLIENT_ID and GOOGLE_OAUTH_CLIENT_SECRET in the project .env file."
    )]
    NotConfigured,
    #[error("OAuth callback failed: {0}")]
    Callback(String),
    #[error("Google authentication failed: {0}")]
    OAuth(String),
    #[error("the operating system credential store failed: {0}")]
    CredentialStore(String),
}
