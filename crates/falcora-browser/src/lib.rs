//! # falcora-browser
//!
//! Thin, typed wrapper around **Playwright** (via `playwright-rs`) exposing
//! browser-automation primitives to the rest of FalcoraOS.
//!
//! Design principles:
//! - **No AI logic lives here.** This crate only drives a browser. Any model
//!   or agent (Claude, GPT, Gemini, local LLM, …) talks to it through the
//!   native MCP server in the sibling `falcora-mcp` crate.
//! - Every operation returns serializable data ([`PageSnapshot`],
//!   [`ActionReport`]) so language models can consume page state without
//!   needing screenshots/vision.

pub mod error;
pub mod snapshot;

use base64::Engine as _;
use playwright_rs::{Browser, LaunchOptions, Page, Playwright};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;

pub use error::BrowserError;
pub use snapshot::{ElementInfo, PageSnapshot};

/// Options used when opening a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOptions {
    /// Run the browser without UI (recommended for agents). Default: true.
    #[serde(default = "default_true")]
    pub headless: bool,
    /// Optional user-agent override.
    #[serde(default)]
    pub user_agent: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self { headless: true, user_agent: None }
    }
}

/// How an MCP client addresses an element on the page.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum TargetSelector {
    /// CSS selector, e.g. `#submit`, `button.primary`.
    Css(String),
    /// XPath expression, e.g. `//button[text()="OK"]`.
    XPath(String),
    /// Visible text of an element.
    Text { value: String, #[serde(default)] exact: bool },
    /// Zero-based index into the latest snapshot's element list.
    Index(usize),
}

impl TargetSelector {
    /// Convert to a Playwright-compatible selector string.
    pub fn to_pw_selector(&self) -> String {
        match self {
            TargetSelector::Css(s) => s.clone(),
            TargetSelector::XPath(x) => format!("xpath={x}"),
            TargetSelector::Text { value, exact } => {
                if *exact {
                    format!("text=\"{value}\"")
                } else {
                    format!("text={value}")
                }
            }
            TargetSelector::Index(i) => format!("[data-falcora-id=\"{i}\"]"),
        }
    }
}

/// Result of an action, including cheap "what changed" feedback for the model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionReport {
    pub ok: bool,
    pub detail: String,
    /// URL after the action.
    pub url: String,
}

/// Shared state owned by the running Playwright session.
struct Inner {
    browser: Browser,
    page: Option<Page>,
}

/// A single managed browser session.
///
/// Wraps a Playwright browser + its active page and provides high-level,
/// model-friendly operations: navigate, snapshot, act, extract.
#[derive(Clone)]
pub struct BrowserSession {
    inner: Arc<Mutex<Option<Inner>>>,
}

impl BrowserSession {
    /// Launch a Playwright-managed Chromium instance.
    ///
    /// Requires the Playwright driver and browsers to be installed:
    /// `npx playwright install chromium`.
    pub async fn launch(opts: SessionOptions) -> Result<Self, BrowserError> {
        let playwright = Playwright::launch_with_system_driver(None)
            .await
            .map_err(|e| BrowserError::Launch(e.to_string()))?;

        let mut launch = LaunchOptions::default();
        launch.headless(opts.headless);
        if let Some(ua) = &opts.user_agent {
            launch.user_agent(ua.clone());
        }

        let browser = playwright
            .chromium()
            .launcher()
            .launch(launch)
            .await
            .map_err(|e| BrowserError::Launch(e.to_string()))?;

        tracing::info!(headless = opts.headless, "browser session launched");
        Ok(Self { inner: Arc::new(Mutex::new(Some(Inner { browser, page: None }))) })
    }

    /// Open a new page and navigate to `url`.
    pub async fn open(&self, url: &str) -> Result<ActionReport, BrowserError> {
        let mut guard = self.inner.lock().await;
        let inner = guard.as_mut().ok_or(BrowserError::Launch("session shut down".into()))?;

        let page = inner
            .browser
            .new_page()
            .await
            .map_err(|e| BrowserError::Navigation(e.to_string()))?;

        // Tag interactive elements with stable ids so Index targets resolve
        // consistently against the latest snapshot.
        Self::annotate_elements(&page).await?;

        let resp = page.goto(url).await.map_err(|e| BrowserError::Navigation(e.to_string()))?;
        drop(resp);

        let report = Self::report(&page, true, format!("opened {url}"));
        inner.page = Some(page);
        Ok(report)
    }

    /// Navigate the current page to `url`.
    pub async fn goto(&self, url: &str) -> Result<ActionReport, BrowserError> {
        let page = self.page().await?;
        page.goto(url).await.map_err(|e| BrowserError::Navigation(e.to_string()))?;
        Self::annotate_elements(&page).await?;
        Ok(Self::report(&page, true, format!("navigated to {url}")))
    }

    /// Capture a structured, LLM-friendly snapshot of the current page.
    pub async fn snapshot(&self) -> Result<PageSnapshot, BrowserError> {
        let page = self.page().await?;

        let url = page.url().await.map_err(|e| BrowserError::Driver(e.to_string()))?;
        let title = page.get_title().await.map_err(|e| BrowserError::Driver(e.to_string()))?;

        let elements_json = page
            .evaluate(
                r#"() => Array.from(document.querySelectorAll(
                        '[data-falcora-id]'
                   )).map(el => ({
                        id: Number(el.dataset.falcoraId),
                        role: el.tagName.toLowerCase(),
                        name: (el.innerText || el.getAttribute('aria-label') || el.placeholder || '').trim().slice(0, 120),
                        selector: el.tagName.toLowerCase() + (el.id ? '#' + el.id : ''),
                        value: el.value ?? el.getAttribute('href') ?? null,
                   }))"#,
                None,
            )
            .await
            .map_err(|e| BrowserError::Driver(e.to_string()))?;

        let elements: Vec<ElementInfo> =
            serde_json::from_value(elements_json).unwrap_or_default();

        let text = page.evaluate("() => document.body.innerText.slice(0, 4000)", None).await;
        let text_preview = text.ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();

        Ok(PageSnapshot { url, title, text_preview, elements, ready: true })
    }

    /// Click an element identified by a [`TargetSelector`].
    pub async fn click(&self, target: TargetSelector) -> Result<ActionReport, BrowserError> {
        let page = self.page().await?;
        let sel = target.to_pw_selector();
        page.click(&sel, None)
            .await
            .map_err(|_| BrowserError::ElementNotFound(sel.clone()))?;
        Self::annotate_elements(&page).await?;
        Ok(Self::report(&page, true, format!("clicked {sel}")))
    }

    /// Fill a text input/textarea identified by a [`TargetSelector`].
    pub async fn fill(&self, target: TargetSelector, text: &str) -> Result<ActionReport, BrowserError> {
        let page = self.page().await?;
        let sel = target.to_pw_selector();
        page.fill(&sel, text, None)
            .await
            .map_err(|_| BrowserError::ElementNotFound(sel.clone()))?;
        Ok(Self::report(&page, true, format!("filled {text:?} into {sel}")))
    }

    /// Press a key, e.g. `Enter`, `Tab`, `Control+a`.
    pub async fn press_key(&self, key: &str) -> Result<ActionReport, BrowserError> {
        let page = self.page().await?;
        page.keyboard().press(key).await.map_err(|e| BrowserError::Action(e.to_string()))?;
        Ok(Self::report(&page, true, format!("pressed {key}")))
    }

    /// Scroll the page: `up`, `down`, `top`, or `bottom`.
    pub async fn scroll(&self, direction: &str) -> Result<ActionReport, BrowserError> {
        let js = match direction {
            "up" => "window.scrollBy(0, -innerHeight * 0.8)",
            "down" => "window.scrollBy(0, innerHeight * 0.8)",
            "top" => "window.scrollTo(0, 0)",
            "bottom" => "window.scrollTo(0, document.body.scrollHeight)",
            other => return Err(BrowserError::Action(format!("unknown scroll direction: {other}"))),
        };
        let page = self.page().await?;
        page.evaluate(&format!("() => {{ {js} }}"), None)
            .await
            .map_err(|e| BrowserError::Action(e.to_string()))?;
        Ok(Self::report(&page, true, format!("scrolled {direction}")))
    }

    /// Extract visible text of the page, truncated to `max_chars`.
    pub async fn read_text(&self, max_chars: usize) -> Result<String, BrowserError> {
        let page = self.page().await?;
        let v = page
            .evaluate("() => document.body.innerText", None)
            .await
            .map_err(|e| BrowserError::Driver(e.to_string()))?;
        let full = v.as_str().unwrap_or("").to_string();
        Ok(full.chars().take(max_chars).collect())
    }

    /// Take a PNG screenshot, returned as base64 for vision-capable clients.
    pub async fn screenshot_b64(&self) -> Result<String, BrowserError> {
        let page = self.page().await?;
        let png = page.screenshot(None).await.map_err(|e| BrowserError::Action(e.to_string()))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(png))
    }

    /// Close the browser and release the driver.
    pub async fn shutdown(&self) -> Result<(), BrowserError> {
        let mut guard = self.inner.lock().await;
        if let Some(mut inner) = guard.take() {
            if let Some(page) = inner.page.take() {
                let _ = page.close(None).await;
            }
            inner.browser.close().await.map_err(|e| BrowserError::Driver(e.to_string()))?;
            tracing::info!("browser session closed");
        }
        Ok(())
    }

    // ---- internals -------------------------------------------------------

    async fn page(&self) -> Result<Page, BrowserError> {
        let guard = self.inner.lock().await;
        let inner = guard.as_ref().ok_or(BrowserError::NoPage)?;
        inner.page.clone().ok_or(BrowserError::NoPage)
    }

    /// Stamp every interactive element with `data-falcora-id` matching the
    /// order used by [`Self::snapshot`], enabling `TargetSelector::Index`.
    async fn annotate_elements(page: &Page) -> Result<(), BrowserError> {
        page.evaluate(
            r#"() => {
                const sel = 'a,button,input,textarea,select,[role=button],[onclick],[contenteditable=true]';
                document.querySelectorAll(sel).forEach((el, i) => el.dataset.falcoraId = i);
            }"#,
            None,
        )
        .await
        .map_err(|e| BrowserError::Driver(e.to_string()))?;
        Ok(())
    }

    fn report(page: &Page, ok: bool, detail: String) -> ActionReport {
        ActionReport { ok, detail, url: page.url().blocking_url() }
    }
}
