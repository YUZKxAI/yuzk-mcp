# yuzk-mcp

Single-binary Rust MCP server (`stdio`: Tools, Resources, Prompts) and CLI for [yuzk.ai](https://yuzk.ai) static knowledge endpoints (`/api/*.json`, `/theories/<id>.md`, `/roles/<id>.md`, `/skills/<id>/SKILL.md`), with local HTTP ETag caching and offline fallback.

## Installation

Install via Homebrew (macOS Apple Silicon & Linux x86_64):

```bash
brew install yuzkxai/tap/yuzk-mcp
```

Or download prebuilt binaries for macOS (`aarch64-apple-darwin`), Linux (`x86_64-unknown-linux-gnu`), or Windows (`x86_64-pc-windows-msvc`) from [GitHub Releases](https://github.com/YUZKxAI/yuzk-mcp/releases), or build from source:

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

- `search_theories(query, domain?, limit?)` — Search AI theory essays (returns canonical `/theories/<id>/` & `.md` URLs)
- `get_theory(id)` — Fetch full theory markdown, metadata, cross-links, and BibTeX
- `search_projects(query?, category?, kind?, limit?)` — Search open-source AI agent repositories
- `list_roles(category?)` — List available agent role specs with `.md` and `SKILL.md` links
- `get_role_prompt(id)` — Fetch raw `/roles/<id>.md` system prompt
- `list_tracks()` — List curated reading & engineering tracks

### Exposed MCP Resources

- `yuzk://tracks` (`application/json`) — Curated tracks index
- `yuzk://theories` (`application/json`) — AI Theory Anthology index
- `yuzk://projects` (`application/json`) — AI Agent Open Source Directory
- `yuzk://roles` (`application/json`) — Agent Role Library index
- `yuzk://theories/{id}` (`text/markdown`) — Individual theory essay (`/theories/<id>.md`)
- `yuzk://roles/{id}` (`text/markdown`) — Individual agent role prompt (`/roles/<id>.md`)
- `yuzk://skills/{id}` (`text/markdown`) — Portable Agent Skill (`/skills/<id>/SKILL.md`)

### Exposed MCP Prompts

Every YUZK.AI agent role (e.g., `code-reviewer`, `agent-harness-designer`, `root-cause-debugger`) is dynamically exposed as an MCP Prompt with an optional `task` argument.

## CLI Usage

```bash
# Search theories, open-source projects, and roles
yuzk-mcp search FlashAttention

# List curated reading & engineering tracks
yuzk-mcp tracks

# Print a raw role prompt
yuzk-mcp role code-reviewer

# Install a role directly into your workspace
yuzk-mcp install agent-harness-designer --target skill      # .agents/skills/<id>/SKILL.md
yuzk-mcp install code-reviewer --target cursor              # .cursor/rules/<id>.mdc
yuzk-mcp install security-auditor --target claude           # .claude/agents/<id>.md
yuzk-mcp install fullstack-architect --target agents-md     # idempotent block in AGENTS.md

# Local disk ETag cache defaults to ~/.cache/yuzk-mcp (override or disable)
yuzk-mcp --cache-dir /tmp/yuzk-cache search MCP
yuzk-mcp --no-cache tracks
```

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
