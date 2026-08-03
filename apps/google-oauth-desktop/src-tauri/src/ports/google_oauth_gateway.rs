use async_trait::async_trait;

use crate::{domain::GrantedSession, ports::ExternalBrowser};

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct OAuthFailure {
    pub message: String,
}

#[derive(Debug, thiserror::Error)]
pub enum RefreshFailure {
    #[error("the saved Google session is no longer valid")]
    Rejected,
    #[error("{0}")]
    Unavailable(String),
}

#[async_trait]
pub trait GoogleOAuthGateway: Send + Sync {
    fn is_configured(&self) -> bool;

    async fn authorize(
        &self,
        browser: &dyn ExternalBrowser,
    ) -> Result<GrantedSession, OAuthFailure>;

    async fn refresh(&self, refresh_token: &str) -> Result<GrantedSession, RefreshFailure>;

    async fn revoke(&self, token: &str) -> Result<(), OAuthFailure>;
}
