use async_trait::async_trait;
use keyring::{Entry, Error as KeyringError};

use crate::ports::{CredentialStore, CredentialStoreFailure};

const SERVICE: &str = "com.yoophi.stillroom.google-oauth";
const ACCOUNT: &str = "google-refresh-token";

pub struct KeyringCredentialStore;

impl KeyringCredentialStore {
    pub fn new() -> Self {
        Self
    }
}

fn failure(error: impl std::fmt::Display) -> CredentialStoreFailure {
    CredentialStoreFailure {
        message: error.to_string(),
    }
}

#[async_trait]
impl CredentialStore for KeyringCredentialStore {
    async fn load_refresh_token(&self) -> Result<Option<String>, CredentialStoreFailure> {
        tokio::task::spawn_blocking(|| {
            let entry = Entry::new(SERVICE, ACCOUNT).map_err(failure)?;
            match entry.get_password() {
                Ok(token) => Ok(Some(token)),
                Err(KeyringError::NoEntry) => Ok(None),
                Err(error) => Err(failure(error)),
            }
        })
        .await
        .map_err(failure)?
    }

    async fn save_refresh_token(&self, refresh_token: &str) -> Result<(), CredentialStoreFailure> {
        let refresh_token = refresh_token.to_owned();
        tokio::task::spawn_blocking(move || {
            Entry::new(SERVICE, ACCOUNT)
                .map_err(failure)?
                .set_password(&refresh_token)
                .map_err(failure)
        })
        .await
        .map_err(failure)?
    }

    async fn clear_refresh_token(&self) -> Result<(), CredentialStoreFailure> {
        tokio::task::spawn_blocking(|| {
            let entry = Entry::new(SERVICE, ACCOUNT).map_err(failure)?;
            match entry.delete_credential() {
                Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
                Err(error) => Err(failure(error)),
            }
        })
        .await
        .map_err(failure)?
    }
}
