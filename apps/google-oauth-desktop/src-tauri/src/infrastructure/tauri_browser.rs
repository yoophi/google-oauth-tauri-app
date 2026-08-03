use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::ports::{BrowserFailure, ExternalBrowser};

pub struct TauriBrowser {
    app: AppHandle,
}

impl TauriBrowser {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl ExternalBrowser for TauriBrowser {
    fn open(&self, url: &str) -> Result<(), BrowserFailure> {
        self.app
            .opener()
            .open_url(url, None::<&str>)
            .map_err(|error| BrowserFailure {
                message: error.to_string(),
            })
    }
}
