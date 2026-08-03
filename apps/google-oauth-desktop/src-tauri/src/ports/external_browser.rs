#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct BrowserFailure {
    pub message: String,
}

pub trait ExternalBrowser: Send + Sync {
    fn open(&self, url: &str) -> Result<(), BrowserFailure>;
}
