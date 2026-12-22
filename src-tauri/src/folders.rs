//! Showing the app's own folders in Finder with Burrow's `folders`, which waits for a process.

use std::io;

use crate::error::{AppError, AppResult};

pub async fn on_blocking_pool(
    show: impl FnOnce() -> io::Result<()> + Send + 'static,
) -> AppResult<()> {
    tokio::task::spawn_blocking(show)
        .await
        .map_err(|_| AppError::Internal("Finder couldn't be asked".into()))?
        .map_err(AppError::from)
}
