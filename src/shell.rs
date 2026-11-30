use crate::config::ShellKind;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tempfile::NamedTempFile;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

const MAX_CAPTURE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub new_cwd: Option<PathBuf>,
    pub spawn_error: Option<String>,
}

impl CommandResult {
    pub fn succeeded(&self) -> bool {
        self.spawn_error.is_none() && self.exit_code == 0
    }
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        std::env::consts::OS
    }
}

fn build_wrapped_command(command: &str, shell: ShellKind) -> (String, Vec<String>) {
    match shell {
        ShellKind::PowerShell | ShellKind::Pwsh => {
            let exe = if shell == ShellKind::Pwsh {
                "pwsh"
            } else if cfg!(target_os = "windows") {
                "powershell.exe"
            } else {
                "pwsh"
            };
            let script = format!(
                "$__nl_ok = $true\n$__nl_code = 0\ntry {{\n{}\n$__nl_ok = $?\n$__nl_code = $LASTEXITCODE\n}} catch {{\nWrite-Error $_\n$__nl_ok = $false\n}} finally {{\ntry {{ if ($env:NLTERM_PWD_FILE) {{ [System.IO.File]::WriteAllText($env:NLTERM_PWD_FILE, (Get-Location).Path) }} }} catch {{}}\n}}\nif (-not $__nl_ok -and ($null -eq $__nl_code -or $__nl_code -eq 0)) {{ exit 1 }}\nelseif ($null -ne $__nl_code) {{ exit $__nl_code }}\nelse {{ exit 0 }}",
                command
            );
            (
                exe.to_string(),
                vec![
                    "-NoProfile".to_string(),
                    "-NonInteractive".to_string(),
                    "-Command".to_string(),
                    script,
                ],
            )
        }
        ShellKind::Cmd => {
            let script = format!(
                "{} & set __nl_ec=%ERRORLEVEL% & (if defined NLTERM_PWD_FILE cd > \"%NLTERM_PWD_FILE%\") & exit /b %__nl_ec%",
                command
            );
            (
                "cmd.exe".to_string(),
                vec!["/C".to_string(), script],
            )
        }
        ShellKind::Bash | ShellKind::Sh | ShellKind::Zsh => {
            let exe = match shell {
                ShellKind::Bash => "bash",
                ShellKind::Sh => "sh",
                ShellKind::Zsh => "zsh",
                _ => "bash",
            };
            let script = format!(
                "__nlterm_save_pwd() {{\n  __nl_ec=$?\n  if [ -n \"$NLTERM_PWD_FILE\" ]; then\n    pwd > \"$NLTERM_PWD_FILE\" 2>/dev/null || true\n  fi\n  exit $__nl_ec\n}}\ntrap __nlterm_save_pwd EXIT\n{}",
                command
            );
            (exe.to_string(), vec!["-c".to_string(), script])
        }
    }
}

async fn stream_and_capture<R, W>(
    mut reader: R,
    mut writer: W,
    color_code: Option<&'static str>,
) -> String
where
    R: AsyncRead + Unpin,
    W: AsyncWriteExt + Unpin,
{
    let mut captured: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    let mut child_uses_ansi = false;

    loop {
        match reader.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => {
                let slice = &buf[..n];
                if slice.windows(2).any(|w| w == b"\x1b[") {
                    child_uses_ansi = true;
                }
                if let (Some(code), false) = (color_code, child_uses_ansi) {
                    let _ = writer.write_all(code.as_bytes()).await;
                    let _ = writer.write_all(slice).await;
                    let _ = writer.write_all(b"\x1b[0m").await;
                } else {
                    let _ = writer.write_all(slice).await;
                }
                let _ = writer.flush().await;
                if captured.len() < MAX_CAPTURE_BYTES {
                    let remaining = MAX_CAPTURE_BYTES - captured.len();
                    let take = remaining.min(n);
                    captured.extend_from_slice(&slice[..take]);
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&captured).to_string()
}

pub async fn execute_command(
    command: &str,
    shell: ShellKind,
    cwd: &Path,
) -> CommandResult {
    // Convert NamedTempFile into TempPath immediately so the file handle is closed
    // (required on Windows for child processes to write to the path).
    let pwd_file = NamedTempFile::new().ok().map(|f| f.into_temp_path());
    let (exe, args) = build_wrapped_command(command, shell);

    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .current_dir(cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(ref path) = pwd_file {
        cmd.env("NLTERM_PWD_FILE", path);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return CommandResult {
                exit_code: 127,
                stdout: String::new(),
                stderr: String::new(),
                new_cwd: None,
                spawn_error: Some(format!("Failed to launch '{}': {}", exe, e)),
            };
        }
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let use_color = colored::control::SHOULD_COLORIZE.should_colorize();
    let out_color = use_color.then_some("\x1b[32m");
    let err_color = use_color.then_some("\x1b[91m");

    let out_task = tokio::spawn(async move {
        if let Some(out) = stdout_pipe {
            stream_and_capture(out, tokio::io::stdout(), out_color).await
        } else {
            String::new()
        }
    });

    let err_task = tokio::spawn(async move {
        if let Some(err) = stderr_pipe {
            stream_and_capture(err, tokio::io::stderr(), err_color).await
        } else {
            String::new()
        }
    });

    let status = child.wait().await;
    let stdout = out_task.await.unwrap_or_default();
    let stderr = err_task.await.unwrap_or_default();

    let new_cwd = pwd_file.and_then(|path| {
        std::fs::read_to_string(&path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
    });

    match status {
        Ok(st) => CommandResult {
            exit_code: st.code().unwrap_or(1),
            stdout,
            stderr,
            new_cwd,
            spawn_error: None,
        },
        Err(e) => CommandResult {
            exit_code: 1,
            stdout,
            stderr,
            new_cwd,
            spawn_error: Some(format!("Failed waiting for '{}': {}", exe, e)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[tokio::test]
    async fn executes_powershell_get_childitem_and_tracks_cwd() {
        let cwd = std::env::current_dir().unwrap();
        let res = execute_command("Get-ChildItem -Name Cargo.toml", ShellKind::PowerShell, &cwd).await;
        assert!(res.succeeded(), "stderr: {}", res.stderr);
        assert!(res.stdout.contains("Cargo.toml"), "stdout: {}", res.stdout);

        let cd_res = execute_command("Set-Location src", ShellKind::PowerShell, &cwd).await;
        assert!(cd_res.succeeded(), "stderr: {}", cd_res.stderr);
        let new_dir = cd_res.new_cwd.expect("expected new_cwd");
        assert!(new_dir.ends_with("src"), "got {:?}", new_dir);
    }

    #[cfg(target_os = "windows")]
    #[tokio::test]
    async fn detects_powershell_cmdlet_error_exit_code() {
        let cwd = std::env::current_dir().unwrap();
        let res = execute_command(
            "Get-ChildItem definitely_does_not_exist_12345",
            ShellKind::PowerShell,
            &cwd,
        )
        .await;
        assert!(!res.succeeded());
        assert_ne!(res.exit_code, 0);
    }
}

