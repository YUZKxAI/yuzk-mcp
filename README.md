# yuzk-mcp

Single-binary Rust MCP server (`stdio`) and CLI for [yuzk.ai](https://yuzk.ai) static endpoints (`/api/theories.json`, `/api/projects.json`, `/api/roles.json`, and `/roles/<id>.md`).

## Installation

Download prebuilt binaries for macOS (`aarch64-apple-darwin`), Linux (`x86_64-unknown-linux-gnu`), or Windows (`x86_64-pc-windows-msvc`) from [GitHub Releases](https://github.com/YUZKxAI/yuzk-mcp/releases), or build from source:

```bash
cargo install --git https://github.com/YUZKxAI/yuzk-mcp
```

## MCP Client Configuration

```json
{
  "mcpServers": {
    "yuzk": {
      "command": "yuzk-mcp",
      "args": ["serve"]
    }
  }
}
```

### Exposed MCP Tools

- `search_theories(query, domain?, limit?)` — Search AI theory essays
- `get_theory(id)` — Fetch full theory markdown, metadata, and BibTeX
- `search_projects(query?, category?, kind?, limit?)` — Search open-source AI agent repositories
- `list_roles(category?)` — List available agent role specs
- `get_role_prompt(id)` — Fetch raw `/roles/<id>.md` system prompt

## CLI Usage

```bash
yuzk-mcp search FlashAttention
yuzk-mcp role code-reviewer
yuzk-mcp --base-url https://yuzk.ai serve
```

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
