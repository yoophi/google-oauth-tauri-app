mod application;
mod domain;
mod inbound;
mod infrastructure;
mod ports;

use std::sync::Arc;

use application::GoogleAuthService;
use infrastructure::{GoogleOAuthClient, KeyringCredentialStore};

pub struct AppState {
    auth: Arc<GoogleAuthService>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let google_oauth = GoogleOAuthClient::from_configuration()
        .expect("failed to initialize the Google OAuth HTTP client");
    let auth = Arc::new(GoogleAuthService::new(
        Arc::new(google_oauth),
        Arc::new(KeyringCredentialStore::new()),
    ));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { auth })
        .invoke_handler(tauri::generate_handler![
            inbound::auth_commands::get_auth_state,
            inbound::auth_commands::sign_in_with_google,
            inbound::auth_commands::sign_out,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Tauri application");
}
