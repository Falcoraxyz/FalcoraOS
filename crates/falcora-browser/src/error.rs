//! Error types for the falcora-browser crate.

use thiserror::Error;

/// Errors produced by browser operations.
#[derive(Debug, Error)]
pub enum BrowserError {
    #[error("failed to launch Playwright/Chromium: {0}")]
    Launch(String),

    #[error("no page is open; call `browser_open` first")]
    NoPage,

    #[error("navigation failed: {0}")]
    Navigation(String),

    #[error("element not found: {0}")]
    ElementNotFound(String),

    #[error("action failed: {0}")]
    Action(String),

    #[error("Playwright driver error: {0}")]
    Driver(String),
}
