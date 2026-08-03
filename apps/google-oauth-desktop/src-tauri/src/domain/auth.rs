use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub subject: String,
    pub email: String,
    pub email_verified: bool,
    pub name: String,
    pub picture_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AuthState {
    NotConfigured,
    SignedOut,
    SignedIn { user: UserProfile },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantedSession {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub user: UserProfile,
}
