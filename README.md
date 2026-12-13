<p align="center">
  <img src="assets/logo.png" alt="FOS — Monochrome Falcon Swoosh Emblem" width="180">
</p>

# FOS — Fully-Rust Workspace · Playwright · Native MCP

FOS is now a **100% Rust Cargo workspace** — no Electron, no Node.js runtime,
no JavaScript source files remain. The built-in AI layer was removed; the
browser is exposed as a **native MCP (Model Context Protocol) server** driven
by **Playwright**, so *any* AI client can use it.

```
crates/
├── fos-browser/     # Playwright wrapper: open/navigate/snapshot/click/fill/scroll/screenshot
├── fos-mcp/         # Native MCP server over stdio (JSON-RPC 2.0) — binary: fos-mcp
└── fos-animations/  # Pure-Rust FLIP/easing math (replaces utils/animations.js), WASM-ready
```

## Architecture

```
Claude Desktop / Cursor / Zed / OpenAI / custom agent
        │  MCP over stdio (tools + resources)
        ▼
fos-mcp  (rmcp, Rust)
        ▼
fos-browser  (playwright-rs)
        ▼
Chromium via Playwright driver
```

No AI logic in the OS anymore — intelligence lives entirely in whichever model
connects through MCP.

## Build & run

```bash
# 1. Toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"

# 2. Playwright runtime (driver + Chromium)
npm i -D playwright && npx playwright install chromium

# 3. Build
cargo build --release

# 4. Smoke-test the MCP server manually
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}' \
  | ./target/release/fos-mcp
```

## Connect any AI client

**Claude Desktop** (`claude_desktop_config.json`):
```json
{
  "mcpServers": {
    "fos-browser": {
      "command": "/path/to/fos-mcp",
      "args": []
    }
  }
}
```

**Zed** (`settings.json`):
```json
{
  "context_servers": {
    "fos-browser": {
      "command": "fos-mcp",
      "args": []
    }
  }
}
```

**Cursor / Windsurf**: same shape under `mcpServers`.

## Exposed MCP tools

| Tool | Args | Purpose |
|---|---|---|
| `browser_open` | `url` | Launch Chromium + open page |
| `browser_navigate` | `url` | Navigate current tab |
| `browser_snapshot` | – | LLM-friendly page state (indexed elements) |
| `browser_click` | `target` | Click by css / xpath / text / index |
| `browser_fill` | `target`, `text` | Type into a field |
| `browser_press_key` | `key` | Enter, Tab, shortcuts… |
| `browser_scroll` | `direction` | up / down / top / bottom |
| `browser_read_text` | `max_chars?` | Visible text extraction |
| `browser_screenshot` | – | PNG base64 for vision models |
| `browser_close` | – | Shut down session |

Target format (used by click/fill):
`{"by":"css","css":"#submit"}` · `{"by":"xpath","xpath":"//button"}` ·
`{"by":"text","value":"Log in","exact":false}` · `{"by":"index","index":3}`

Recommended agent loop: `browser_open → browser_snapshot → act → browser_snapshot …`

## Tests

```bash
cargo test
```
