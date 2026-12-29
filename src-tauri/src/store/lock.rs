//! `<app data>/store.lock`: held around every read-change-write, so the app and the MCP
//! server never overwrite each other. Reads need no lock: writes are atomic renames.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use super::fsio;
use crate::error::{AppError, ErrorCode};

const LOCK_FILE: &str = "store.lock";
const LOCK_TIMEOUT: Duration = Duration::from_secs(2);
const RETRY_DELAY: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub struct StoreLock {
    path: PathBuf,
    held: Mutex<Weak<StoreGuard>>,
}

/// Holds the lock until the last clone is dropped.
#[derive(Debug)]
pub struct StoreGuard(File);

impl Drop for StoreGuard {
    /// Unlocked explicitly: a child process may still hold a copy of the open file.
    fn drop(&mut self) {
        if let Err(error) = self.0.unlock() {
            tracing::warn!(%error, "could not release the store lock");
        }
    }
}

impl StoreLock {
    pub fn new(app_data: &Path) -> Self {
        Self {
            path: app_data.join(LOCK_FILE),
            held: Mutex::new(Weak::new()),
        }
    }

    /// Takes the lock, or shares it when this `StoreLock` already holds it.
    pub fn acquire(&self) -> Result<Arc<StoreGuard>, AppError> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(guard) = held.upgrade() {
            return Ok(guard);
        }
        let file = fsio::open_lock_file(&self.path)?;
        let deadline = Instant::now() + LOCK_TIMEOUT;
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(RETRY_DELAY);
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(AppError::new(
                        ErrorCode::Io,
                        "Papan is busy. Try again in a moment.",
                    ));
                }
                Err(TryLockError::Error(source)) => return Err(source.into()),
            }
        }
        let guard = Arc::new(StoreGuard(file));
        *held = Arc::downgrade(&guard);
        Ok(guard)
    }
}

#[cfg(test)]
#[path = "lock_tests.rs"]
mod tests;
