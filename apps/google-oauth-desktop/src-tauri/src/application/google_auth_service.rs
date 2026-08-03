use std::sync::Arc;

use tokio::sync::{Mutex, RwLock};

use crate::{
    domain::{AuthState, GrantedSession},
    ports::{CredentialStore, ExternalBrowser, GoogleOAuthGateway, RefreshFailure},
};

use super::AuthError;

#[derive(Clone)]
struct RuntimeSession {
    access_token: String,
    user: crate::domain::UserProfile,
}

pub struct GoogleAuthService {
    gateway: Arc<dyn GoogleOAuthGateway>,
    credential_store: Arc<dyn CredentialStore>,
    current: RwLock<Option<RuntimeSession>>,
    operation: Mutex<()>,
}

impl GoogleAuthService {
    pub fn new(
        gateway: Arc<dyn GoogleOAuthGateway>,
        credential_store: Arc<dyn CredentialStore>,
    ) -> Self {
        Self {
            gateway,
            credential_store,
            current: RwLock::new(None),
            operation: Mutex::new(()),
        }
    }

    pub async fn state(&self) -> Result<AuthState, AuthError> {
        if !self.gateway.is_configured() {
            return Ok(AuthState::NotConfigured);
        }

        if let Some(session) = self.current.read().await.as_ref() {
            return Ok(AuthState::SignedIn {
                user: session.user.clone(),
            });
        }

        let _operation = self.operation.lock().await;

        if let Some(session) = self.current.read().await.as_ref() {
            return Ok(AuthState::SignedIn {
                user: session.user.clone(),
            });
        }

        let Some(refresh_token) = self
            .credential_store
            .load_refresh_token()
            .await
            .map_err(|error| AuthError::CredentialStore(error.message))?
        else {
            return Ok(AuthState::SignedOut);
        };

        match self.gateway.refresh(&refresh_token).await {
            Ok(grant) => self.accept_grant(grant).await,
            Err(RefreshFailure::Rejected) => {
                self.credential_store
                    .clear_refresh_token()
                    .await
                    .map_err(|error| AuthError::CredentialStore(error.message))?;
                Ok(AuthState::SignedOut)
            }
            Err(RefreshFailure::Unavailable(message)) => Err(AuthError::OAuth(message)),
        }
    }

    pub async fn sign_in(&self, browser: &dyn ExternalBrowser) -> Result<AuthState, AuthError> {
        if !self.gateway.is_configured() {
            return Err(AuthError::NotConfigured);
        }

        let _operation = self.operation.lock().await;
        let grant = self
            .gateway
            .authorize(browser)
            .await
            .map_err(|error| AuthError::OAuth(error.message))?;

        self.accept_grant(grant).await
    }

    pub async fn sign_out(&self) -> Result<AuthState, AuthError> {
        let _operation = self.operation.lock().await;

        let refresh_token = self
            .credential_store
            .load_refresh_token()
            .await
            .map_err(|error| AuthError::CredentialStore(error.message))?;
        let access_token = self
            .current
            .write()
            .await
            .take()
            .map(|session| session.access_token);

        self.credential_store
            .clear_refresh_token()
            .await
            .map_err(|error| AuthError::CredentialStore(error.message))?;

        if let Some(token) = refresh_token.or(access_token) {
            // Local logout must succeed even if the network is offline. Revocation is best effort.
            let _ = self.gateway.revoke(&token).await;
        }

        Ok(AuthState::SignedOut)
    }

    async fn accept_grant(&self, grant: GrantedSession) -> Result<AuthState, AuthError> {
        if let Some(refresh_token) = grant.refresh_token.as_deref() {
            self.credential_store
                .save_refresh_token(refresh_token)
                .await
                .map_err(|error| AuthError::CredentialStore(error.message))?;
        }

        let user = grant.user.clone();
        *self.current.write().await = Some(RuntimeSession {
            access_token: grant.access_token,
            user: grant.user,
        });

        Ok(AuthState::SignedIn { user })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex as StdMutex};

    use async_trait::async_trait;

    use crate::{
        domain::{AuthState, GrantedSession, UserProfile},
        ports::{
            BrowserFailure, CredentialStore, CredentialStoreFailure, ExternalBrowser,
            GoogleOAuthGateway, OAuthFailure, RefreshFailure,
        },
    };

    use super::GoogleAuthService;

    struct FakeBrowser;

    impl ExternalBrowser for FakeBrowser {
        fn open(&self, _url: &str) -> Result<(), BrowserFailure> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct MemoryCredentialStore {
        token: StdMutex<Option<String>>,
    }

    #[async_trait]
    impl CredentialStore for MemoryCredentialStore {
        async fn load_refresh_token(&self) -> Result<Option<String>, CredentialStoreFailure> {
            Ok(self.token.lock().unwrap().clone())
        }

        async fn save_refresh_token(&self, token: &str) -> Result<(), CredentialStoreFailure> {
            *self.token.lock().unwrap() = Some(token.to_string());
            Ok(())
        }

        async fn clear_refresh_token(&self) -> Result<(), CredentialStoreFailure> {
            *self.token.lock().unwrap() = None;
            Ok(())
        }
    }

    enum RefreshBehavior {
        Grant,
        Reject,
    }

    struct FakeGateway {
        configured: bool,
        refresh_behavior: RefreshBehavior,
    }

    fn grant() -> GrantedSession {
        GrantedSession {
            access_token: "access-token".into(),
            refresh_token: Some("refresh-token".into()),
            user: UserProfile {
                subject: "google-subject".into(),
                email: "person@example.com".into(),
                email_verified: true,
                name: "Test Person".into(),
                picture_url: None,
            },
        }
    }

    #[async_trait]
    impl GoogleOAuthGateway for FakeGateway {
        fn is_configured(&self) -> bool {
            self.configured
        }

        async fn authorize(
            &self,
            _browser: &dyn ExternalBrowser,
        ) -> Result<GrantedSession, OAuthFailure> {
            Ok(grant())
        }

        async fn refresh(&self, _refresh_token: &str) -> Result<GrantedSession, RefreshFailure> {
            match self.refresh_behavior {
                RefreshBehavior::Grant => Ok(grant()),
                RefreshBehavior::Reject => Err(RefreshFailure::Rejected),
            }
        }

        async fn revoke(&self, _token: &str) -> Result<(), OAuthFailure> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn reports_missing_configuration_without_touching_storage() {
        let service = GoogleAuthService::new(
            Arc::new(FakeGateway {
                configured: false,
                refresh_behavior: RefreshBehavior::Grant,
            }),
            Arc::new(MemoryCredentialStore::default()),
        );

        assert_eq!(service.state().await.unwrap(), AuthState::NotConfigured);
    }

    #[tokio::test]
    async fn sign_in_persists_refresh_token_and_exposes_only_profile() {
        let store = Arc::new(MemoryCredentialStore::default());
        let service = GoogleAuthService::new(
            Arc::new(FakeGateway {
                configured: true,
                refresh_behavior: RefreshBehavior::Grant,
            }),
            store.clone(),
        );

        let state = service.sign_in(&FakeBrowser).await.unwrap();

        assert!(matches!(state, AuthState::SignedIn { .. }));
        assert_eq!(
            store.load_refresh_token().await.unwrap().as_deref(),
            Some("refresh-token")
        );
    }

    #[tokio::test]
    async fn rejected_refresh_token_is_removed() {
        let store = Arc::new(MemoryCredentialStore {
            token: StdMutex::new(Some("expired".into())),
        });
        let service = GoogleAuthService::new(
            Arc::new(FakeGateway {
                configured: true,
                refresh_behavior: RefreshBehavior::Reject,
            }),
            store.clone(),
        );

        assert_eq!(service.state().await.unwrap(), AuthState::SignedOut);
        assert_eq!(store.load_refresh_token().await.unwrap(), None);
    }
}
