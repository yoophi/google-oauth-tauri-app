use async_trait::async_trait;

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CredentialStoreFailure {
    pub message: String,
}

#[async_trait]
pub trait CredentialStore: Send + Sync {
    async fn load_refresh_token(&self) -> Result<Option<String>, CredentialStoreFailure>;
    async fn save_refresh_token(&self, refresh_token: &str) -> Result<(), CredentialStoreFailure>;
    async fn clear_refresh_token(&self) -> Result<(), CredentialStoreFailure>;
}
