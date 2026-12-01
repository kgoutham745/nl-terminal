# NL-Terminal (`nlterm`)

An AI-powered terminal in Rust that converts natural language into shell commands (**Windows PowerShell** on Windows and **Bash/POSIX shell** on Linux), visually separates every stage in color, executes commands safely with destructive-command guardrails, and diagnoses errors with actionable fixes.

Website: **https://kgoutham745.github.io/nl-terminal/**

## Features

- **Natural Language -> Native Shell Commands**: Type plain English (e.g. `"show me all files"` -> `Get-ChildItem` on Windows PowerShell, or `ls -la` on Linux).
- **4-Color Visual Terminal Stages**:
  - **Natural Language** (`bright magenta`): Live REPL input highlighting and query header.
  - **Actual Command** (`bright cyan`): Translated command and one-line summary.
  - **Command Output** (`green` stdout / `bright red` stderr): Framed live output stream preserving native ANSI colors when emitted by child tools.
  - **Error Analysis** (`bright yellow` / `red`): Root cause, numbered suggestions, and executable fix commands.
- **Cross-Platform (Windows & Linux)**:
  - Defaults to **Windows PowerShell** (`powershell.exe`, or `pwsh`) on Windows and **Bash** on Linux; also supports `cmd`, `sh`, and `zsh`.
  - Preserves directory changes (`cd` / `Set-Location`) across commands in the interactive REPL.
  - Supports `!<command>` pass-through for raw shell commands.
- **Supports 11 AI Provider Backends via API Keys**:
  - **OpenAI** (`OPENAI_API_KEY`)
  - **Anthropic Claude** (`ANTHROPIC_API_KEY`)
  - **Google Gemini** (`GEMINI_API_KEY` / `GOOGLE_API_KEY`)
  - **OpenRouter** (`OPENROUTER_API_KEY`)
  - **Groq** (`GROQ_API_KEY`)
  - **DeepSeek** (`DEEPSEEK_API_KEY`)
  - **Mistral AI** (`MISTRAL_API_KEY`)
  - **xAI Grok** (`XAI_API_KEY`)
  - **Together AI** (`TOGETHER_API_KEY`)
  - **Ollama** (local, no API key required)
  - **Custom OpenAI-compatible** endpoints (LM Studio, vLLM, Azure OpenAI proxies, etc.)
- **Context-Aware Prompts**:
  - Automatically injects top-level files/folders in `cwd`, detected project tooling (`Cargo.toml`, `package.json`, `pyproject.toml`, `requirements.txt`, `setup.py`, `go.mod`, `Dockerfile`, `Makefile`), and the active Git branch into translation and error-analysis prompts.
- **Streaming & Animated Spinner Feedback**:
  - Streams SSE responses across OpenAI-compatible, Anthropic, and Gemini endpoints (with automatic non-streaming fallback) while displaying an animated terminal spinner with elapsed time and received character count.
- **Persistent Translation Cache**:
  - Caches standalone translations locally (`cache.json`, 7-day TTL, up to 500 entries) for instant repeat execution (`(cached)` badge).
  - Skips pronoun follow-up queries (`it`, `them`, `that`, `those`, `previous`, etc.) and invalidates cached entries if execution fails.
- **Destructive Command Guardrails**:
  - Combines LLM risk classification with a deterministic static analyzer for PowerShell and Linux commands (`Remove-Item`, `rm`, `del`, `Format-Volume`, `Clear-Disk`, `Stop-Process`, `kill`, `mkfs`, `dd`, `sudo`, remote script pipes like `iwr ... | iex`, `git reset --hard`, etc.).
  - Prompts `[y/N]` for destructive commands, requires typing `yes` for critical commands, and supports `--confirm-all`.
- **AI Error Analysis & Fix Suggestions**:
  - Explains failed commands, lists suggestions, and offers an executable suggested fix command (with built-in local fallbacks even when offline).
- **Built-in Version Display & Self-Update**:
  - Displays the active version in the startup banner, `/config`, `/version`, and `nlterm --version`.
  - Checks GitHub Releases on startup (`--no-update-check` to skip) and upgrades in place with SHA256 verification via `/update` or `nlterm --update`.

## Installation

### One-Line Installers

**Windows (PowerShell):**
```powershell
irm https://kgoutham745.github.io/nl-terminal/install.ps1 | iex
nlterm --setup
```

**Linux (curl):**
```bash
curl -fsSL https://kgoutham745.github.io/nl-terminal/install.sh | bash
nlterm --setup
```

### Direct Binary Download

Download the latest standalone binary from [GitHub Releases](https://github.com/kgoutham745/nl-terminal/releases):
- Windows x64: `nlterm-v0.2.0-windows-x86_64.exe`
- Linux x64: `nlterm-v0.2.0-linux-x86_64` (`chmod +x` before running)

### Build from Source

```bash
cargo build --release
```

The binary is built at `target/release/nlterm` (or `target\release\nlterm.exe` on Windows), or install directly with Cargo:
```bash
cargo install --git https://github.com/kgoutham745/nl-terminal.git
```

## Quick Start

### 1. Configure an API key

**Option A — `.env` file (recommended):**
Copy `.env.example` to `.env` in your working directory (or in the `nl-terminal` config directory) and set the three fields:
```env
PROVIDER=openai
MODEL=gpt-4o-mini
API_KEY=your-api-key-here
```

**Option B — Environment variables:**
```powershell
# PowerShell
$env:OPENAI_API_KEY = "sk-..."
# or $env:GEMINI_API_KEY = "..."
# or $env:ANTHROPIC_API_KEY = "..."
```

```bash
# Linux Bash
export OPENAI_API_KEY="sk-..."
```

**Option C — Interactive setup menu:**
```bash
nlterm --setup
```
Or press `s` at launch (or run `/setup` inside the REPL) to update Provider, Model, API Key, Base URL, Shell, and Confirmation/Error settings.

### 2. Run Interactive Mode

```bash
nlterm
```

Example session on Windows:
```text
[powershell] D:\projects> show me all files
❯ [Natural Language] show me all files
▶ [Command]          Get-ChildItem
  Summary: Lists all files and directories in the current directory.
┌─ [Command Output] ───────────────────────────────────────────
...
└─ [Exit 0] ───────────────────────────────────────────────────

[powershell] D:\projects> delete the temp folder
❯ [Natural Language] delete the temp folder
▶ [Command]          Remove-Item -Recurse -Force .\temp
⚠ DESTRUCTIVE COMMAND DETECTED
  • Deletes files or directories
Are you sure you want to execute this command? [y/N]:
```

### 3. One-Shot Mode & CLI Flags

```bash
nlterm "find the 10 largest files in this directory"
nlterm --provider anthropic --model claude-sonnet-4-20250514 "list running processes using the most memory"
nlterm --dry-run "remove all log files older than 7 days"
nlterm --no-cache "show disk usage"
nlterm --update
```

Available flags:
- `-p, --provider <PROVIDER>` — AI provider (`openai`, `anthropic`, `gemini`, `openrouter`, `groq`, `deepseek`, `mistral`, `xai`, `together`, `ollama`, `custom`)
- `-m, --model <MODEL>` — Model name override
- `-k, --api-key <KEY>` — API key override
- `--base-url <URL>` — Custom OpenAI-compatible base URL
- `-s, --shell <SHELL>` — Target shell (`powershell`, `pwsh`, `cmd`, `bash`, `sh`, `zsh`)
- `--dry-run` — Translate and check safety without executing
- `-y, --yes` — Auto-confirm destructive commands
- `--confirm-all` — Confirm every command before running
- `--setup` — Launch interactive setup wizard
- `--no-cache` — Disable translation cache for this run
- `--no-update-check` — Skip startup update check
- `--update` — Check GitHub Releases and self-update

## Interactive REPL Commands

- `<natural language>` — Translate and run command
- `!<command>` — Run a raw shell command directly
- `/setup` — Interactive setup wizard
- `/config` — Show active configuration and version
- `/version` — Show current `nlterm` version
- `/update` — Check for and install the latest GitHub Release
- `/cache [status|clear|on|off]` — Inspect, clear, or toggle translation cache
- `/provider [name]` — List or switch AI provider
- `/model <name>` — Switch model
- `/key <api-key>` — Set and save API key for active provider
- `/url <base-url>` — Set custom API base URL
- `/shell <name>` — Switch target shell (`powershell`, `pwsh`, `cmd`, `bash`, `sh`, `zsh`)
- `/confirm-all on|off` — Confirm every command vs destructive only
- `/clear` — Clear conversation context
- `/exit` — Quit

## Contributing

Contributions are welcome! Whether it's adding a new shell integration, improving safety rules, supporting another AI provider, or polishing the terminal UX:

### Project Structure

- [src/main.rs](src/main.rs) — CLI flags (`clap`), interactive REPL (`rustyline`), 4-color output formatting, slash commands
- [src/config.rs](src/config.rs) — Configuration loading/saving (`config.toml`, `.env`), provider definitions, interactive `/setup` menu
- [src/llm.rs](src/llm.rs) — Multi-provider HTTP & SSE streaming client (OpenAI-compatible, Anthropic, Gemini)
- [src/translator.rs](src/translator.rs) — Workspace context collection, NL-to-command translation, and error diagnosis
- [src/safety.rs](src/safety.rs) — Static destructive/critical command analyzer across Windows and Linux shells
- [src/shell.rs](src/shell.rs) — Cross-platform shell execution, output streaming, and `cwd` tracking
- [src/cache.rs](src/cache.rs) — Persistent translation cache (`cache.json`)
- [src/spinner.rs](src/spinner.rs) — Async terminal spinner with live streaming progress
- [src/updater.rs](src/updater.rs) — GitHub Releases self-updater with SHA256 digest verification

### Development Workflow

1. **Fork & clone** the repository:
   ```bash
   git clone https://github.com/kgoutham745/nl-terminal.git
   cd nl-terminal
   ```
2. **Create a branch** for your change:
   ```bash
   git checkout -b feat/my-improvement
   ```
3. **Run tests & build** before submitting:
   ```bash
   cargo test
   cargo build --release
   ```
   *(Optional: `cargo fmt --check` and `cargo clippy` to catch formatting and lint issues.)*
4. **Open a Pull Request** targeting `main` with a clear description of your changes and any tests added.

By contributing, you agree that your contributions will be licensed under the [Apache License, Version 2.0](LICENSE).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
