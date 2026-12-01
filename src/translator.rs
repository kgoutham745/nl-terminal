use crate::config::{ResolvedLlmConfig, ShellKind};
use crate::llm::{ChatMessage, LlmClient};
use crate::shell::{current_os_name, CommandResult};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationResult {
    pub command: String,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub destructive: bool,
    #[serde(default)]
    pub risk_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ErrorAdvice {
    pub diagnosis: String,
    #[serde(default)]
    pub suggestions: Vec<String>,
    #[serde(default)]
    pub suggested_command: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WorkspaceContext {
    pub entries: Vec<String>,
    pub total_entries: usize,
    pub project_types: Vec<&'static str>,
    pub git_branch: Option<String>,
}

impl WorkspaceContext {
    pub fn collect(cwd: &Path) -> Self {
        let mut ctx = Self::default();
        let mut names = Vec::new();
        let mut has_cargo = false;
        let mut has_node = false;
        let mut has_python = false;
        let mut has_go = false;
        let mut has_docker = false;
        let mut has_make = false;

        if let Ok(read_dir) = std::fs::read_dir(cwd) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                match name.as_str() {
                    "Cargo.toml" => has_cargo = true,
                    "package.json" => has_node = true,
                    "pyproject.toml" | "requirements.txt" | "setup.py" => has_python = true,
                    "go.mod" => has_go = true,
                    "Dockerfile" | "docker-compose.yml" | "docker-compose.yaml" | "compose.yml"
                    | "compose.yaml" => has_docker = true,
                    "Makefile" => has_make = true,
                    _ => {}
                }
                if name == ".git" {
                    continue;
                }
                names.push(if is_dir { format!("{}/", name) } else { name });
            }
        }

        names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        ctx.total_entries = names.len();
        ctx.entries = names.into_iter().take(25).collect();

        if has_cargo {
            ctx.project_types.push("Rust/Cargo");
        }
        if has_node {
            ctx.project_types.push("Node.js");
        }
        if has_python {
            ctx.project_types.push("Python");
        }
        if has_go {
            ctx.project_types.push("Go");
        }
        if has_docker {
            ctx.project_types.push("Docker");
        }
        if has_make {
            ctx.project_types.push("Make");
        }

        ctx.git_branch = read_git_branch(cwd);
        ctx
    }

    pub fn format_for_prompt(&self) -> String {
        let mut lines = Vec::new();
        if !self.project_types.is_empty() {
            lines.push(format!("- Detected Project Tooling: {}", self.project_types.join(", ")));
        }
        if let Some(ref branch) = self.git_branch {
            lines.push(format!("- Git Branch: {}", branch));
        }
        if !self.entries.is_empty() {
            let extra = if self.total_entries > self.entries.len() {
                format!(" (+{} more)", self.total_entries - self.entries.len())
            } else {
                String::new()
            };
            lines.push(format!(
                "- Files/Folders in Current Directory: {}{}",
                self.entries.join(", "),
                extra
            ));
        }
        if lines.is_empty() {
            "- Current directory appears empty.".to_string()
        } else {
            lines.join("\n")
        }
    }
}

fn read_git_branch(start: &Path) -> Option<String> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        let head = dir.join(".git").join("HEAD");
        if let Ok(content) = std::fs::read_to_string(&head) {
            let trimmed = content.trim();
            if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                return Some(branch.to_string());
            }
            if !trimmed.is_empty() {
                let short: String = trimmed.chars().take(8).collect();
                return Some(format!("detached@{}", short));
            }
        }
        cur = dir.parent();
    }
    None
}

pub fn build_translation_system_prompt(shell: ShellKind, cwd: &Path) -> String {
    let os_name = current_os_name();
    let workspace = WorkspaceContext::collect(cwd).format_for_prompt();
    let shell_guidance = match shell {
        ShellKind::PowerShell | ShellKind::Pwsh => {
            "Use idiomatic PowerShell cmdlets (e.g., Get-ChildItem, Get-Content, Select-String, Get-Process, Get-Service, New-Item, Remove-Item, Copy-Item, Move-Item, Set-Location, Get-NetTCPConnection). Avoid Unix-only flags like `ls -la` or `grep` when a PowerShell cmdlet is expected."
        }
        ShellKind::Cmd => {
            "Use valid Windows cmd.exe commands (e.g., dir, type, findstr, copy, move, del, mkdir, rmdir)."
        }
        ShellKind::Bash | ShellKind::Sh | ShellKind::Zsh => {
            "Use valid POSIX/Linux shell commands (e.g., ls, find, grep, cat, ps, ss, mkdir, rm, cp, mv, cd)."
        }
    };

    format!(
        r#"You are an expert terminal command translator.
Convert the user's natural language request into a single valid, runnable command for:
- Operating System: {os_name}
- Target Shell: {shell_display} ({shell_id})
- Current Working Directory: {cwd}
{workspace}

Rules:
1. {shell_guidance}
2. Use the workspace context above when the user refers to project tooling (e.g. Cargo, npm, pytest, git) or files/folders in the current directory.
3. Output ONLY a single JSON object with these exact keys:
   {{
     "command": "<the exact shell command to run>",
     "explanation": "<short 1-sentence description of what the command does>",
     "destructive": <true if the command deletes, overwrites, formats, kills processes, shuts down, changes permissions/registry, or mutates system state; false for read-only/inspection/navigation>,
     "risk_reason": "<short reason if destructive is true, otherwise null>"
   }}
4. Do NOT wrap the JSON in markdown code fences. Do NOT include any text outside the JSON object.
5. Keep commands safe and non-interactive where possible (do not launch interactive pagers like `less` or `vim` unless explicitly requested)."#,
        os_name = os_name,
        shell_display = shell.display_name(),
        shell_id = shell,
        cwd = cwd.display(),
        workspace = workspace,
        shell_guidance = shell_guidance
    )
}

pub async fn translate_to_command(
    client: &LlmClient,
    llm_cfg: &ResolvedLlmConfig,
    shell: ShellKind,
    cwd: &Path,
    history: &[ChatMessage],
    user_input: &str,
    progress_chars: Option<&Arc<AtomicUsize>>,
) -> Result<TranslationResult, String> {
    let system_prompt = build_translation_system_prompt(shell, cwd);
    let mut messages = history.to_vec();
    messages.push(ChatMessage::user(user_input));

    let raw = client
        .complete_streaming(llm_cfg, &system_prompt, &messages, progress_chars)
        .await?;
    parse_translation_response(&raw)
}

pub fn parse_translation_response(raw: &str) -> Result<TranslationResult, String> {
    let cleaned = strip_code_fences(raw);

    if let Ok(parsed) = serde_json::from_str::<TranslationResult>(&cleaned) {
        if !parsed.command.trim().is_empty() {
            return Ok(parsed);
        }
    }

    if let Some(json_slice) = extract_json_object(&cleaned) {
        if let Ok(parsed) = serde_json::from_str::<TranslationResult>(json_slice) {
            if !parsed.command.trim().is_empty() {
                return Ok(parsed);
            }
        }
    }

    // Fallback if the model returned a raw command line instead of JSON
    let single_line = cleaned
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('{') && !l.starts_with('}'));

    if let Some(cmd) = single_line {
        Ok(TranslationResult {
            command: cmd.trim_matches('`').to_string(),
            explanation: String::new(),
            destructive: false,
            risk_reason: None,
        })
    } else {
        Err(format!("Could not parse a valid command from model output: {}", raw))
    }
}

pub async fn diagnose_error(
    client: &LlmClient,
    llm_cfg: &ResolvedLlmConfig,
    shell: ShellKind,
    cwd: &Path,
    user_request: Option<&str>,
    command: &str,
    result: &CommandResult,
    progress_chars: Option<&Arc<AtomicUsize>>,
) -> ErrorAdvice {
    let system_prompt = format!(
        r#"You are an expert {os} ({shell}) troubleshooting assistant.
Analyze why the terminal command failed and provide clear, practical suggestions to fix it.
Respond ONLY with a valid JSON object (no markdown fences):
{{
  "diagnosis": "<concise 1-2 sentence explanation of the root cause>",
  "suggestions": ["<actionable fix step 1>", "<actionable fix step 2>"],
  "suggested_command": "<optional corrected single command for {shell} if applicable, or null>"
}}"#,
        os = current_os_name(),
        shell = shell.display_name()
    );

    let err_details = if let Some(ref spawn_err) = result.spawn_error {
        spawn_err.clone()
    } else {
        format!(
            "Exit code: {}\nStderr:\n{}\nStdout:\n{}",
            result.exit_code,
            tail_text(&result.stderr, 2000),
            tail_text(&result.stdout, 1000)
        )
    };

    let workspace = WorkspaceContext::collect(cwd).format_for_prompt();
    let prompt = format!(
        "Working Directory: {}\n{}\nOriginal User Request: {}\nExecuted Command: {}\n{}",
        cwd.display(),
        workspace,
        user_request.unwrap_or("(direct command)"),
        command,
        err_details
    );

    let messages = vec![ChatMessage::user(prompt)];
    match client
        .complete_streaming(llm_cfg, &system_prompt, &messages, progress_chars)
        .await
    {
        Ok(raw) => {
            if let Some(advice) = parse_error_advice(&raw) {
                return advice;
            }
            fallback_error_advice(command, shell, result)
        }
        Err(_) => fallback_error_advice(command, shell, result),
    }
}

pub fn parse_error_advice(raw: &str) -> Option<ErrorAdvice> {
    let cleaned = strip_code_fences(raw);
    if let Ok(parsed) = serde_json::from_str::<ErrorAdvice>(&cleaned) {
        return Some(parsed);
    }
    extract_json_object(&cleaned).and_then(|slice| serde_json::from_str::<ErrorAdvice>(slice).ok())
}

pub fn fallback_error_advice(
    command: &str,
    shell: ShellKind,
    result: &CommandResult,
) -> ErrorAdvice {
    let combined = format!(
        "{}\n{}\n{}",
        result.spawn_error.as_deref().unwrap_or(""),
        result.stderr,
        result.stdout
    )
    .to_lowercase();

    if result.spawn_error.is_some() {
        return ErrorAdvice {
            diagnosis: format!("Failed to start shell '{}'.", shell),
            suggestions: vec![
                format!("Verify that '{}' is installed and available in your PATH.", shell),
                "Switch shells using `/shell <name>` or `--shell` (e.g., powershell, pwsh, bash).".to_string(),
            ],
            suggested_command: None,
        };
    }

    if combined.contains("execution of scripts is disabled") || combined.contains("executionpolicy") {
        return ErrorAdvice {
            diagnosis: "PowerShell Execution Policy blocked running the script.".to_string(),
            suggestions: vec![
                "Allow local/signed scripts for the current user without admin rights.".to_string(),
                "Or run the script with `-ExecutionPolicy Bypass`.".to_string(),
            ],
            suggested_command: Some(
                "Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy RemoteSigned".to_string(),
            ),
        };
    }

    if combined.contains("access is denied")
        || combined.contains("unauthorizedaccessexception")
        || combined.contains("permission denied")
        || combined.contains("operation not permitted")
    {
        let fix = match shell {
            ShellKind::PowerShell | ShellKind::Pwsh | ShellKind::Cmd => {
                "Run your terminal as Administrator, or target a user-writable path."
            }
            _ => "Retry with elevated privileges (`sudo`) if appropriate, or check file permissions with `ls -la`.",
        };
        return ErrorAdvice {
            diagnosis: "Permission was denied while executing the command.".to_string(),
            suggestions: vec![fix.to_string()],
            suggested_command: if matches!(shell, ShellKind::Bash | ShellKind::Sh | ShellKind::Zsh)
                && !command.trim_start().starts_with("sudo ")
            {
                Some(format!("sudo {}", command))
            } else {
                None
            },
        };
    }

    if combined.contains("is not recognized as the name of a cmdlet")
        || combined.contains("command not found")
        || combined.contains("is not recognized as an internal or external command")
    {
        return ErrorAdvice {
            diagnosis: "The command or tool was not found in your PATH.".to_string(),
            suggestions: vec![
                "Verify the command/tool is installed and its directory is in PATH.".to_string(),
                "Check for typos or rephrase your natural language request with more detail.".to_string(),
            ],
            suggested_command: None,
        };
    }

    if combined.contains("cannot find path")
        || combined.contains("itemnotfoundexception")
        || combined.contains("no such file or directory")
    {
        let list_cmd = match shell {
            ShellKind::PowerShell | ShellKind::Pwsh => "Get-ChildItem",
            ShellKind::Cmd => "dir",
            _ => "ls -la",
        };
        return ErrorAdvice {
            diagnosis: "The target file or directory path does not exist.".to_string(),
            suggestions: vec![
                "Check the current directory contents and verify the file/folder name.".to_string(),
                "Use quotes around paths containing spaces.".to_string(),
            ],
            suggested_command: Some(list_cmd.to_string()),
        };
    }

    ErrorAdvice {
        diagnosis: format!("Command exited with non-zero status code {}.", result.exit_code),
        suggestions: vec![
            "Review the error output above for missing arguments, invalid flags, or missing files.".to_string(),
            "Try rephrasing your request with specific file names or flags.".to_string(),
        ],
        suggested_command: None,
    }
}

fn strip_code_fences(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.starts_with("```") {
        let mut lines = trimmed.lines();
        let _first = lines.next();
        let mut collected: Vec<&str> = lines.collect();
        if collected.last().map(|l| l.trim() == "```").unwrap_or(false) {
            collected.pop();
        }
        return collected.join("\n").trim().to_string();
    }
    trimmed.to_string()
}

fn extract_json_object(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end >= start {
        Some(&s[start..=end])
    } else {
        None
    }
}

fn tail_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let skip = count - max_chars;
    let tail: String = s.chars().skip(skip).collect();
    format!("...[truncated]...\n{}", tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clean_json_translation() {
        let raw = r#"{"command":"Get-ChildItem","explanation":"Lists files in current directory","destructive":false,"risk_reason":null}"#;
        let parsed = parse_translation_response(raw).unwrap();
        assert_eq!(parsed.command, "Get-ChildItem");
        assert!(!parsed.destructive);
    }

    #[test]
    fn parses_fenced_json_translation() {
        let raw = "```json\n{\"command\":\"Remove-Item foo.txt\",\"explanation\":\"Deletes foo.txt\",\"destructive\":true,\"risk_reason\":\"Deletes a file\"}\n```";
        let parsed = parse_translation_response(raw).unwrap();
        assert_eq!(parsed.command, "Remove-Item foo.txt");
        assert!(parsed.destructive);
        assert_eq!(parsed.risk_reason.as_deref(), Some("Deletes a file"));
    }

    #[test]
    fn fallback_advice_handles_execution_policy() {
        let res = CommandResult {
            exit_code: 1,
            stdout: String::new(),
            stderr: "File C:\\test.ps1 cannot be loaded because running scripts is disabled on this system. ExecutionPolicy".to_string(),
            new_cwd: None,
            spawn_error: None,
        };
        let advice = fallback_error_advice(".\\test.ps1", ShellKind::PowerShell, &res);
        assert!(advice.diagnosis.contains("Execution Policy"));
        assert!(advice.suggested_command.is_some());
    }

    #[test]
    fn fallback_advice_handles_permission_denied_linux() {
        let res = CommandResult {
            exit_code: 1,
            stdout: String::new(),
            stderr: "rm: cannot remove '/etc/foo': Permission denied".to_string(),
            new_cwd: None,
            spawn_error: None,
        };
    let advice = fallback_error_advice("rm /etc/foo", ShellKind::Bash, &res);
        assert_eq!(advice.suggested_command.as_deref(), Some("sudo rm /etc/foo"));
    }

    #[test]
    fn workspace_context_detects_project_tooling_and_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join(".git").join("HEAD"), "ref: refs/heads/0.2.0\n").unwrap();

        let ctx = WorkspaceContext::collect(dir.path());
        assert!(ctx.project_types.contains(&"Rust/Cargo"));
        assert_eq!(ctx.git_branch.as_deref(), Some("0.2.0"));
        assert!(ctx.entries.contains(&"Cargo.toml".to_string()));
        assert!(ctx.entries.contains(&"src/".to_string()));
    }
}

