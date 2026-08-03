use tauri::{AppHandle, State};

use crate::{domain::AuthState, infrastructure::TauriBrowser, AppState};

#[tauri::command]
pub async fn get_auth_state(state: State<'_, AppState>) -> Result<AuthState, String> {
    state.auth.state().await.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn sign_in_with_google(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AuthState, String> {
    state
        .auth
        .sign_in(&TauriBrowser::new(app))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn sign_out(state: State<'_, AppState>) -> Result<AuthState, String> {
    state
        .auth
        .sign_out()
        .await
        .map_err(|error| error.to_string())
}
