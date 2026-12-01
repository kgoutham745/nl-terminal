# NL-Terminal (`nlterm`)

An AI-powered terminal in Rust that converts natural language into shell commands (**Windows PowerShell** on Windows and **Bash/POSIX shell** on Linux), executes them safely, explains errors with actionable fix suggestions, and asks for confirmation before running destructive commands.

## Features

- **Natural Language -> Shell Commands**: Type plain English (e.g. `"show me all files"` -> `Get-ChildItem` on Windows PowerShell, or `ls -la` on Linux).
- **Cross-Platform (Windows & Linux)**:
  - Defaults to **Windows PowerShell** (`powershell.exe`, or `pwsh`) on Windows and **Bash** on Linux.
  - Supports switching shells anytime (`powershell`, `pwsh`, `cmd`, `bash`, `sh`, `zsh`).
  - Preserves directory changes (`cd` / `Set-Location`) across commands in the interactive REPL.
- **Supports All Major AI Models & Providers via API Keys**:
  - **OpenAI** (`OPENAI_API_KEY`)
  - **Anthropic Claude** (`ANTHROPIC_API_KEY`)
  - **Google Gemini** (`GEMINI_API_KEY` / `GOOGLE_API_KEY`)
  - **OpenRouter** (`OPENROUTER_API_KEY`)
  - **Groq** (`GROQ_API_KEY`)
  - **DeepSeek** (`DEEPSEEK_API_KEY`)
  - **Mistral** (`MISTRAL_API_KEY`)
  - **xAI Grok** (`XAI_API_KEY`)
  - **Together AI** (`TOGETHER_API_KEY`)
  - **Ollama** (local, no API key required)
  - **Custom OpenAI-compatible** endpoints (LM Studio, vLLM, Azure OpenAI proxies, etc.)
- **Destructive Command Guardrails**:
  - Combines LLM risk classification with a deterministic static analyzer for both PowerShell and Linux commands (`Remove-Item`, `rm`, `del`, `Format-Volume`, `Clear-Disk`, `Stop-Process`, `kill`, `mkfs`, `dd`, `sudo`, remote script pipes like `iwr ... | iex`, `git reset --hard`, etc.).
  - Prompts for explicit confirmation (`[y/N]` for destructive commands, typing `yes` for critical commands).
- **AI Error Analysis & Fix Suggestions**:
  - Whenever a command fails, explains the root cause, lists fix suggestions, and offers an executable suggested fix command (with built-in local fallbacks even if offline).
- **Context-Aware Prompts, Streaming/Spinner Feedback & Caching**:
  - Includes current directory contents, detected project tooling (`Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`, `Dockerfile`, `Makefile`), and active Git branch in LLM prompts.
  - Streams SSE deltas with an animated terminal spinner showing live elapsed time and character progress.
  - Caches standalone translations locally (`cache.json`) for instant repeat lookups (`/cache`, `--no-cache`).
- **Built-in Version & SHA256-Verified Self-Update**:
  - Displays the active version in the startup banner, checks GitHub Releases on startup (`--no-update-check` to skip), and supports one-command updates via `/update` or `nlterm --update`.

## Installation & Build

```bash
cargo build --release
```

The binary is built at `target/release/nlterm` (or `target\release\nlterm.exe` on Windows).

## Quick Start

### 1. Configure an API key

Option A — `.env` file (recommended):
Copy `.env.example` to `.env` in your working directory (or in the `nl-terminal` config directory) and set the three fields:
```env
PROVIDER=openai
MODEL=gpt-4o-mini
API_KEY=your-api-key-here
```

Option B — Environment variable:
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

Option C — Interactive setup wizard:
```bash
nlterm --setup
```

### 2. Run Interactive Mode

```bash
nlterm
```

Example session on Windows:
```text
[powershell] D:\projects> show me all files
→ Command: Get-ChildItem
  Lists all files and directories in the current directory.
...

[powershell] D:\projects> delete the temp folder
→ Command: Remove-Item -Recurse -Force .\temp
⚠ DESTRUCTIVE COMMAND DETECTED
  • Deletes files or directories
Are you sure you want to execute this command? [y/N]:
```

### 3. One-Shot Mode

```bash
nlterm "find the 10 largest files in this directory"
nlterm --provider anthropic --model claude-sonnet-4-20250514 "list running processes using the most memory"
nlterm --dry-run "remove all log files older than 7 days"
```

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

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
