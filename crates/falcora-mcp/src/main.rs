//! `falcora-mcp` — native Model Context Protocol server for the FalcoraOS browser.
//!
//! Speaks MCP over stdio (JSON-RPC 2.0), so **any** MCP-capable AI client can
//! drive the browser: Claude Desktop, Cursor, Zed, Windsurf, OpenAI AgentKit,
//! custom agents, etc. No proprietary AI layer is involved — this crate only
//! exposes Playwright primitives as MCP tools/resources.
//!
//! Tools:
//! - `browser_open {url, headless?}`     launch Chromium + open a page
//! - `browser_navigate {url}`            navigate current tab
//! - `browser_snapshot {}`               structured, LLM-friendly page state
//! - `browser_click {target}`            click by css/xpath/text/index
//! - `browser_fill {target, text}`       type into an input
//! - `browser_press_key {key}`           keyboard input
//! - `browser_scroll {direction}`        up/down/top/bottom
//! - `browser_read_text {max_chars?}`    visible page text
//! - `browser_screenshot {}`             PNG base64 (for vision clients)
//! - `browser_close {}`                  shut down the session
//!
//! Resources:
//! - `falcora://page/current`            live page snapshot

use anyhow::Result;
use falcora_browser::{BrowserSession, SessionOptions, TargetSelector};
use rmcp::model::*;
use rmcp::{tool, ErrorData as McpError, ServerHandler, ServiceExt};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

/// Lazily-created shared browser session for the whole server process.
static SESSION: OnceCell<BrowserSession> = OnceCell::const_new();

async fn session() -> Result<&'static BrowserSession, McpError> {
    SESSION
        .get_or_try_init(async { BrowserSession::launch(SessionOptions::default()).await })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))
}

/// JSON-ish target descriptor accepted by click/fill tools.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum TargetArg {
    Css(String),
    Xpath(String),
    Text { value: String, #[serde(default)] exact: bool },
    Index(usize),
}

impl From<TargetArg> for TargetSelector {
    fn from(a: TargetArg) -> Self {
        match a {
            TargetArg::Css(s) => TargetSelector::Css(s),
            TargetArg::Xpath(x) => TargetSelector::XPath(x),
            TargetArg::Text { value, exact } => TargetSelector::Text { value, exact },
            TargetArg::Index(i) => TargetSelector::Index(i),
        }
    }
}

/// The FalcoraOS MCP server.
#[derive(Clone, Default)]
pub struct FalcoraMcpServer;

/// Helper: serialize any tool result as pretty JSON text content.
fn json_content<T: Serialize>(v: &T) -> CallToolResult {
    match serde_json::to_string_pretty(v) {
        Ok(s) => CallToolResult::structured(s.into()),
        Err(e) => CallToolResult::error(format!("serialization error: {e}")),
    }
}

#[tool(tool_box)]
impl FalcoraMcpServer {
    /// Launch the browser (if needed) and open a URL in a new page.
    #[tool(description = "Launch the FalcoraOS browser and open a URL. Returns url + element count.")]
    async fn browser_open(
        &self,
        #[tool(param)]
        #[schemars(description = "URL to open, e.g. https://example.com")]
        url: String,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let report = s.open(&url).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&report))
    }

    /// Navigate the current page to a new URL.
    #[tool(description = "Navigate the current tab to a URL.")]
    async fn browser_navigate(
        &self,
        #[tool(param)] url: String,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let r = s.goto(&url).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&r))
    }

    /// Capture a structured snapshot of the current page.
    #[tool(description = "Get an LLM-friendly snapshot: url, title, text preview, and indexed interactive elements. Use element ids with target {\"by\":\"index\",\"index\":N}.")]
    async fn browser_snapshot(&self) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let snap = s.snapshot().await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&snap))
    }

    /// Click an element.
    #[tool(description = "Click an element. target examples: {\"by\":\"css\",\"css\":\"#submit\"} | {\"by\":\"text\",\"value\":\"Log in\"} | {\"by\":\"index\",\"index\":3}")]
    async fn browser_click(
        &self,
        #[tool(param)] target: TargetArg,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let r = s
            .click(target.into())
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&r))
    }

    /// Fill a text field.
    #[tool(description = "Type text into an input/textarea matched by target (same formats as browser_click).")]
    async fn browser_fill(
        &self,
        #[tool(param)] target: TargetArg,
        #[tool(param)] text: String,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let r = s
            .fill(target.into(), &text)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&r))
    }

    /// Press a keyboard key.
    #[tool(description = "Press a key or shortcut, e.g. Enter, Tab, Escape, Control+a.")]
    async fn browser_press_key(
        &self,
        #[tool(param)] key: String,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let r = s.press_key(&key).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&r))
    }

    /// Scroll the page.
    #[tool(description = "Scroll the page: one of up | down | top | bottom.")]
    async fn browser_scroll(
        &self,
        #[tool(param)] direction: String,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let r = s
            .scroll(&direction)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(json_content(&r))
    }

    /// Read visible page text.
    #[tool(description = "Extract visible text from the page (truncated). Good for reading articles without vision.")]
    async fn browser_read_text(
        &self,
        #[tool(param)]
        #[schemars(description = "Maximum characters to return (default 8000)")]
        max_chars: Option<usize>,
    ) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let t = s
            .read_text(max_chars.unwrap_or(8000))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(t)]))
    }

    /// Screenshot the page as base64 PNG.
    #[tool(description = "Take a PNG screenshot of the page, returned as base64 (for vision-capable models).")]
    async fn browser_screenshot(&self) -> Result<CallToolResult, McpError> {
        let s = session().await?;
        let b64 = s.screenshot_b64().await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::image(b64, Some("image/png".into()))]))
    }

    /// Close the browser session.
    #[tool(description = "Shut down the browser and release all resources.")]
    async fn browser_close(&self) -> Result<CallToolResult, McpError> {
        if let Some(s) = SESSION.get() {
            s.shutdown().await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        Ok(CallToolResult::success(vec![ContentBlock::text("browser closed".into())]))
    }
}

#[tool(tool_box)]
impl ServerHandler for FalcoraMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2025_06_18,
            server_info: Implementation {
                name: "falcora-browser".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            instructions: Some(
                "FalcoraOS browser control via Playwright. Workflow: browser_open → \
                 browser_snapshot → act (click/fill/press_key/scroll) → browser_snapshot again \
                 to observe results. Prefer index targets from the latest snapshot."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // Logs must go to stderr; stdout is reserved for the MCP JSON-RPC stream.
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();

    // stdio transport: stdin/stdout carry the JSON-RPC stream.
    let service = FalcoraMcpServer::default().serve((tokio::io::stdin(), tokio::io::stdout())).await?;

    service.waiting().await?;
    Ok(())
}
