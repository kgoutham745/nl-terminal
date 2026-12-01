mod cache;
mod config;
mod llm;
mod safety;
mod shell;
mod spinner;
mod translator;
mod updater;

use cache::TranslationCache;
use clap::Parser;
use colored::Colorize;
use config::{
    AppConfig, ProviderKind, RuntimeOverrides, ShellKind, mask_api_key, run_interactive_setup,
    save_dotenv_file,
};
use llm::{ChatMessage, LlmClient};
use rustyline::completion::Completer;
use rustyline::error::ReadlineError;
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{Editor, Helper};
use safety::{RiskLevel, assess_command};
use shell::{current_os_name, execute_command};
use spinner::Spinner;
use std::borrow::Cow;
use std::io::{self, Write};
use std::path::PathBuf;
use std::str::FromStr;
use translator::{diagnose_error, translate_to_command};
use updater::{CURRENT_VERSION, UpdateOutcome};

const MAX_HISTORY_MESSAGES: usize = 12;

#[derive(Parser, Debug)]
#[command(
    name = "nlterm",
    version,
    about = "AI-powered natural language terminal for Windows PowerShell and Linux shells"
)]
struct Cli {
    /// Natural language prompt to translate and run in one-shot mode (omit for interactive REPL)
    #[arg(trailing_var_arg = true)]
    prompt: Vec<String>,

    /// AI provider (openai, anthropic, gemini, openrouter, groq, deepseek, mistral, xai, together, ollama, custom)
    #[arg(short, long, value_name = "PROVIDER")]
    provider: Option<ProviderKind>,

    /// Model name to use (overrides provider default and config)
    #[arg(short, long, value_name = "MODEL")]
    model: Option<String>,

    /// API key for the selected provider
    #[arg(short = 'k', long, value_name = "KEY")]
    api_key: Option<String>,

    /// Custom API base URL (for Ollama, vLLM, LM Studio, or custom OpenAI-compatible endpoints)
    #[arg(long, value_name = "URL")]
    base_url: Option<String>,

    /// Target shell (powershell, pwsh, cmd, bash, sh, zsh)
    #[arg(short, long, value_name = "SHELL")]
    shell: Option<ShellKind>,

    /// Translate the command and show safety analysis without executing it
    #[arg(long)]
    dry_run: bool,

    /// Auto-confirm destructive commands without prompting (use with caution)
    #[arg(short = 'y', long)]
    yes: bool,

    /// Ask for confirmation before running every command (not just destructive ones)
    #[arg(long)]
    confirm_all: bool,

    /// Run interactive setup wizard to configure provider, API key, model, and shell
    #[arg(long)]
    setup: bool,

    /// Disable translation cache for this run
    #[arg(long)]
    no_cache: bool,

    /// Skip checking for updates on startup
    #[arg(long)]
    no_update_check: bool,

    /// Check GitHub Releases and self-update nlterm to the latest version
    #[arg(long)]
    update: bool,
}

#[tokio::main]
async fn main() {
    updater::cleanup_old_binary();
    load_dotenv();
    let cli = Cli::parse();

    if cli.update {
        let ok = run_self_update().await;
        std::process::exit(if ok { 0 } else { 1 });
    }

    let mut cfg = AppConfig::load();

    if cli.confirm_all {
        cfg.confirm_all = true;
    }

    let mut overrides = RuntimeOverrides {
        provider: cli.provider,
        model: cli.model,
        api_key: cli.api_key,
        base_url: cli.base_url,
        shell: cli.shell,
    };

    if cli.setup {
        if let Err(e) = run_interactive_setup(&mut cfg, &mut overrides) {
            eprintln!("{} {}", "Setup failed:".red().bold(), e);
            std::process::exit(1);
        }
        if cli.prompt.is_empty() {
            return;
        }
    }

    let client = match LlmClient::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} {}", "Initialization error:".red().bold(), e);
            std::process::exit(1);
        }
    };

    let mut cache = TranslationCache::load(cfg.cache_enabled && !cli.no_cache);
    let mut cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    if !cli.prompt.is_empty() {
        let input = cli.prompt.join(" ");
        let mut history = Vec::new();
        let exit_code = handle_nl_input(
            &client,
            &cfg,
            &overrides,
            &mut cwd,
            &mut history,
            &mut cache,
            &input,
            cli.dry_run,
            cli.yes,
            false,
        )
        .await;
        std::process::exit(exit_code);
    }

    run_repl(
        &client,
        &mut cfg,
        overrides,
        &mut cwd,
        &mut cache,
        cli.dry_run,
        cli.yes,
        !cli.no_update_check,
    )
    .await;
}

#[allow(clippy::too_many_arguments)]
async fn run_repl(
    client: &LlmClient,
    cfg: &mut AppConfig,
    mut overrides: RuntimeOverrides,
    cwd: &mut PathBuf,
    cache: &mut TranslationCache,
    dry_run: bool,
    auto_yes: bool,
    check_updates: bool,
) {
    print_banner(cfg, &overrides, cache);

    if check_updates && cfg.auto_check_updates {
        if let Some(release) = updater::check_for_update_quietly().await {
            println!(
                "{} {} (current: {}). Run {} or {} to upgrade.\n",
                "★ Update available:".bright_yellow().bold(),
                release.tag_name.bright_green().bold(),
                format!("v{}", CURRENT_VERSION).dimmed(),
                "/update".bright_cyan().bold(),
                "nlterm --update".bright_cyan().bold()
            );
        }
    }

    if cfg.resolve_llm(&overrides).is_err() {
        println!(
            "{}",
            "No API key configured for the current provider yet."
                .yellow()
                .bold()
        );
        print!("Would you like to run the initial setup now? [Y/n]: ");
        let _ = io::stdout().flush();
        let mut ans = String::new();
        if io::stdin().read_line(&mut ans).is_ok() {
            let trimmed = ans.trim().to_lowercase();
            if trimmed.is_empty() || trimmed == "y" || trimmed == "yes" {
                match run_interactive_setup(cfg, &mut overrides) {
                    Ok(true) => print_banner(cfg, &overrides, cache),
                    Ok(false) => {}
                    Err(e) => eprintln!("{} {}", "Setup error:".red(), e),
                }
            }
        }
    } else {
        print!(
            "{}",
            "Press Enter to start, or type 's' to change initial setup (provider, model, API key, etc.): "
                .dimmed()
        );
        let _ = io::stdout().flush();
        let mut ans = String::new();
        if io::stdin().read_line(&mut ans).is_ok() {
            let trimmed = ans.trim().to_lowercase();
            if matches!(trimmed.as_str(), "s" | "setup" | "y" | "yes" | "c" | "change") {
                match run_interactive_setup(cfg, &mut overrides) {
                    Ok(true) => print_banner(cfg, &overrides, cache),
                    Ok(false) => {}
                    Err(e) => eprintln!("{} {}", "Setup error:".red(), e),
                }
            }
        }
    }

    let mut editor = match Editor::<PromptHelper, DefaultHistory>::new() {
        Ok(ed) => ed,
        Err(e) => {
            eprintln!("{} {}", "Failed to start line editor:".red().bold(), e);
            std::process::exit(1);
        }
    };
    editor.set_helper(Some(PromptHelper));

    let history_path = AppConfig::config_path()
        .parent()
        .map(|p| p.join("history.txt"));
    if let Some(ref hp) = history_path {
        let _ = editor.load_history(hp);
    }

    let mut chat_history: Vec<ChatMessage> = Vec::new();

    loop {
        let shell = cfg.effective_shell(overrides.shell);
        // Keep the raw prompt free of ANSI codes so rustyline calculates cursor column width accurately.
        let prompt = format!("[{}] {}> ", shell, cwd.display());

        match editor.readline(&prompt) {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let _ = editor.add_history_entry(trimmed);

                if trimmed.starts_with('/') {
                    if handle_slash_command(trimmed, cfg, &mut overrides, &mut chat_history, cache)
                        .await
                    {
                        break;
                    }
                    continue;
                }

                if let Some(raw_cmd) = trimmed.strip_prefix('!') {
                    let raw_cmd = raw_cmd.trim();
                    if !raw_cmd.is_empty() {
                        run_direct_command(
                            client, cfg, &overrides, cwd, raw_cmd, None, dry_run, auto_yes, true,
                        )
                        .await;
                    }
                    continue;
                }

                handle_nl_input(
                    client,
                    cfg,
                    &overrides,
                    cwd,
                    &mut chat_history,
                    cache,
                    trimmed,
                    dry_run,
                    auto_yes,
                    true,
                )
                .await;
            }
            Err(ReadlineError::Interrupted) => {
                println!("{}", "^C (type /exit or press Ctrl+D to quit)".dimmed());
            }
            Err(ReadlineError::Eof) => {
                println!("Goodbye.");
                break;
            }
            Err(e) => {
                eprintln!("{} {}", "Input error:".red(), e);
                break;
            }
        }
    }

    if let Some(ref hp) = history_path {
        if let Some(parent) = hp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = editor.save_history(hp);
    }
}

#[allow(clippy::too_many_arguments)]
async fn handle_nl_input(
    client: &LlmClient,
    cfg: &AppConfig,
    overrides: &RuntimeOverrides,
    cwd: &mut PathBuf,
    history: &mut Vec<ChatMessage>,
    cache: &mut TranslationCache,
    input: &str,
    dry_run: bool,
    auto_yes: bool,
    interactive: bool,
) -> i32 {
    let llm_cfg = match cfg.resolve_llm(overrides) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} {}", "Configuration error:".red().bold(), e);
            return 1;
        }
    };

    let shell = cfg.effective_shell(overrides.shell);
    let cacheable = TranslationCache::is_cacheable_query(input);
    let cache_key =
        TranslationCache::build_key(llm_cfg.provider.id(), &llm_cfg.model, shell, cwd, input);

    let (translation, from_cache) = if cacheable {
        if let Some(cached) = cache.get(&cache_key) {
            (cached, true)
        } else {
            let spinner = Spinner::start(format!(
                "Translating with {}/{}...",
                llm_cfg.provider.id(),
                llm_cfg.model
            ));
            let progress = spinner.progress_counter();
            let res = translate_to_command(
                client,
                &llm_cfg,
                shell,
                cwd,
                history,
                input,
                Some(&progress),
            )
            .await;
            spinner.stop().await;
            match res {
                Ok(t) => (t, false),
                Err(e) => {
                    eprintln!("{} {}", "Translation failed:".red().bold(), e);
                    return 1;
                }
            }
        }
    } else {
        let spinner = Spinner::start(format!(
            "Translating with {}/{}...",
            llm_cfg.provider.id(),
            llm_cfg.model
        ));
        let progress = spinner.progress_counter();
        let res = translate_to_command(
            client,
            &llm_cfg,
            shell,
            cwd,
            history,
            input,
            Some(&progress),
        )
        .await;
        spinner.stop().await;
        match res {
            Ok(t) => (t, false),
            Err(e) => {
                eprintln!("{} {}", "Translation failed:".red().bold(), e);
                return 1;
            }
        }
    };

    println!(
        "{} {}",
        "❯ [Natural Language]".bright_magenta().bold(),
        input.bright_magenta()
    );
    if from_cache {
        println!(
            "{} {} {}",
            "▶ [Command]         ".bright_cyan().bold(),
            translation.command.bright_cyan().bold(),
            "(cached)".cyan().dimmed()
        );
    } else {
        println!(
            "{} {}",
            "▶ [Command]         ".bright_cyan().bold(),
            translation.command.bright_cyan().bold()
        );
    }
    if !translation.explanation.trim().is_empty() {
        println!("  {} {}", "Summary:".cyan().dimmed(), translation.explanation.cyan());
    }

    let assessment = assess_command(
        &translation.command,
        shell,
        translation.destructive,
        translation.risk_reason.as_deref(),
    );

    if dry_run {
        if assessment.risk != RiskLevel::Safe {
            print_safety_warning(&assessment);
        }
        println!("{}", "(dry-run: command not executed)".dimmed());
        return 0;
    }

    if !confirm_execution(&assessment, cfg.confirm_all, auto_yes) {
        println!("{}", "Execution cancelled.".yellow());
        return 0;
    }

    let result = execute_with_output_frame(&translation.command, shell, cwd).await;

    if cacheable {
        if result.succeeded() && !from_cache {
            cache.insert(cache_key, translation.clone());
        } else if !result.succeeded() && from_cache {
            cache.invalidate(&cache_key);
        }
    }

    // Record turn in rolling history
    history.push(ChatMessage::user(input));
    history.push(ChatMessage::assistant(format!(
        "{{\"command\": {:?}, \"exit_code\": {}}}",
        translation.command, result.exit_code
    )));
    while history.len() > MAX_HISTORY_MESSAGES {
        history.remove(0);
    }

    if !result.succeeded() {
        report_and_advise_error(
            client,
            cfg,
            overrides,
            cwd,
            Some(input),
            &translation.command,
            &result,
            auto_yes,
            interactive,
        )
        .await;
    }

    result.exit_code
}

#[allow(clippy::too_many_arguments)]
async fn run_direct_command(
    client: &LlmClient,
    cfg: &AppConfig,
    overrides: &RuntimeOverrides,
    cwd: &mut PathBuf,
    command: &str,
    user_request: Option<&str>,
    dry_run: bool,
    auto_yes: bool,
    interactive: bool,
) -> i32 {
    let shell = cfg.effective_shell(overrides.shell);
    let assessment = assess_command(command, shell, false, None);

    if dry_run {
        println!(
            "{} {}",
            "▶ [Command]".bright_cyan().bold(),
            command.bright_cyan().bold()
        );
        if assessment.risk != RiskLevel::Safe {
            print_safety_warning(&assessment);
        }
        return 0;
    }

    if !confirm_execution(&assessment, false, auto_yes) {
        println!("{}", "Execution cancelled.".yellow());
        return 0;
    }

    println!(
        "{} {}",
        "▶ [Command]".bright_cyan().bold(),
        command.bright_cyan().bold()
    );
    let result = execute_with_output_frame(command, shell, cwd).await;

    if !result.succeeded() {
        report_and_advise_error(
            client,
            cfg,
            overrides,
            cwd,
            user_request,
            command,
            &result,
            auto_yes,
            interactive,
        )
        .await;
    }

    result.exit_code
}

#[allow(clippy::too_many_arguments)]
async fn report_and_advise_error(
    client: &LlmClient,
    cfg: &AppConfig,
    overrides: &RuntimeOverrides,
    cwd: &mut PathBuf,
    user_request: Option<&str>,
    command: &str,
    result: &shell::CommandResult,
    auto_yes: bool,
    interactive: bool,
) {
    if let Some(ref spawn_err) = result.spawn_error {
        eprintln!("{} {}", "Execution error:".red().bold(), spawn_err);
    } else {
        eprintln!(
            "{} Command failed with exit code {}",
            "✗".red().bold(),
            result.exit_code
        );
    }

    if !cfg.auto_suggest_on_error {
        return;
    }

    let shell = cfg.effective_shell(overrides.shell);
    let advice = match cfg.resolve_llm(overrides) {
        Ok(llm_cfg) => {
            let spinner = Spinner::start("Analyzing error & generating fix suggestions...");
            let progress = spinner.progress_counter();
            let res = diagnose_error(
                client,
                &llm_cfg,
                shell,
                cwd,
                user_request,
                command,
                result,
                Some(&progress),
            )
            .await;
            spinner.stop().await;
            res
        }
        Err(_) => translator::fallback_error_advice(command, shell, result),
    };

    println!(
        "\n{}",
        "▲ [Error Analysis] ────────────────────────────────────────────"
            .bright_yellow()
            .bold()
    );
    println!("  {} {}", "Cause      :".red().bold(), advice.diagnosis.bright_yellow());
    if !advice.suggestions.is_empty() {
        println!("  {}", "Suggestions:".yellow().bold());
        for (idx, s) in advice.suggestions.iter().enumerate() {
            println!("    {}. {}", format!("{}", idx + 1).yellow().bold(), s.yellow());
        }
    }

    if let Some(ref fix_cmd) = advice.suggested_command {
        let fix_trimmed = fix_cmd.trim();
        if !fix_trimmed.is_empty() {
            println!(
                "  {} {}",
                "Suggested fix:".bright_green().bold(),
                fix_trimmed.bright_cyan().bold()
            );
            if interactive {
                print!("Run suggested fix? [y/N]: ");
                let _ = io::stdout().flush();
                let mut ans = String::new();
                if io::stdin().read_line(&mut ans).is_ok() {
                    let a = ans.trim().to_lowercase();
                    if a == "y" || a == "yes" {
                        let fix_assessment = assess_command(fix_trimmed, shell, false, None);
                        if confirm_execution(&fix_assessment, false, auto_yes) {
                            let fix_res = execute_with_output_frame(fix_trimmed, shell, cwd).await;
                            if !fix_res.succeeded() {
                                eprintln!(
                                    "{} Suggested fix exited with code {}",
                                    "✗".red().bold(),
                                    fix_res.exit_code
                                );
                            }
                        } else {
                            println!("{}", "Suggested fix cancelled.".yellow());
                        }
                    }
                }
            }
        }
    }
    println!();
}

async fn execute_with_output_frame(
    command: &str,
    shell: ShellKind,
    cwd: &mut PathBuf,
) -> shell::CommandResult {
    println!(
        "{}",
        "┌─ [Command Output] ───────────────────────────────────────────"
            .green()
            .bold()
    );
    let result = execute_command(command, shell, cwd).await;
    if result.succeeded() {
        println!(
            "{}",
            "└─ [Exit 0] ───────────────────────────────────────────────────"
                .green()
                .dimmed()
        );
    } else {
        println!(
            "{}",
            format!(
                "└─ [Exit {}] ──────────────────────────────────────────────────",
                result.exit_code
            )
            .red()
            .bold()
        );
    }
    if let Some(ref new_dir) = result.new_cwd {
        *cwd = new_dir.clone();
    }
    result
}

fn print_safety_warning(assessment: &safety::SafetyAssessment) {
    let header = match assessment.risk {
        RiskLevel::Critical => "⚠ CRITICAL DESTRUCTIVE COMMAND DETECTED".red().bold(),
        RiskLevel::Destructive => "⚠ DESTRUCTIVE COMMAND DETECTED".yellow().bold(),
        RiskLevel::Safe => return,
    };
    println!("\n{}", header);
    for reason in &assessment.reasons {
        println!("  • {}", reason);
    }
}

fn confirm_execution(
    assessment: &safety::SafetyAssessment,
    confirm_all: bool,
    auto_yes: bool,
) -> bool {
    match assessment.risk {
        RiskLevel::Safe => {
            if !confirm_all || auto_yes {
                return true;
            }
            print!("Execute command? [Y/n]: ");
            let _ = io::stdout().flush();
            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_err() {
                return false;
            }
            let ans = input.trim().to_lowercase();
            ans.is_empty() || ans == "y" || ans == "yes"
        }
        RiskLevel::Destructive => {
            print_safety_warning(assessment);
            if auto_yes {
                println!("{}", "Auto-confirmed via --yes flag.".yellow());
                return true;
            }
            print!("Are you sure you want to execute this command? [y/N]: ");
            let _ = io::stdout().flush();
            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_err() {
                return false;
            }
            let ans = input.trim().to_lowercase();
            ans == "y" || ans == "yes"
        }
        RiskLevel::Critical => {
            print_safety_warning(assessment);
            if auto_yes {
                println!("{}", "Auto-confirmed via --yes flag.".red());
                return true;
            }
            print!("Type 'yes' to confirm execution of this CRITICAL command: ");
            let _ = io::stdout().flush();
            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_err() {
                return false;
            }
            input.trim().eq_ignore_ascii_case("yes")
        }
    }
}

async fn handle_slash_command(
    line: &str,
    cfg: &mut AppConfig,
    overrides: &mut RuntimeOverrides,
    history: &mut Vec<ChatMessage>,
    cache: &mut TranslationCache,
) -> bool {
    let mut parts = line.splitn(2, char::is_whitespace);
    let cmd = parts.next().unwrap_or("").to_lowercase();
    let arg = parts.next().map(str::trim).unwrap_or("");

    match cmd.as_str() {
        "/exit" | "/quit" | "/q" => return true,
        "/help" | "/h" | "/?" => print_help(),
        "/version" | "/v" => {
            println!("{} {}", "NL-Terminal".cyan().bold(), format!("v{}", CURRENT_VERSION).green().bold());
        }
        "/update" => {
            let _ = run_self_update().await;
        }
        "/cache" => match arg.to_lowercase().as_str() {
            "" | "status" => {
                println!(
                    "Cache: {} | Entries: {} | Hits: {} | File: {}",
                    if cache.is_enabled() { "on".green().bold() } else { "off".yellow().bold() },
                    cache.len(),
                    cache.total_hits(),
                    cache.path().display()
                );
            }
            "clear" => {
                cache.clear();
                println!("{}", "Translation cache cleared.".green());
            }
            "on" | "true" | "1" => {
                cache.set_enabled(true);
                cfg.cache_enabled = true;
                let _ = cfg.save();
                println!("{}", "Translation cache enabled.".green());
            }
            "off" | "false" | "0" => {
                cache.set_enabled(false);
                cfg.cache_enabled = false;
                let _ = cfg.save();
                println!("{}", "Translation cache disabled.".yellow());
            }
            _ => println!("Usage: /cache [status|clear|on|off]"),
        },
        "/clear" => {
            history.clear();
            println!("{}", "Conversation context cleared.".green());
        }
        "/setup" => {
            if let Err(e) = run_interactive_setup(cfg, overrides) {
                eprintln!("{} {}", "Setup failed:".red(), e);
            }
        }
        "/config" | "/status" => print_config(cfg, overrides, cache),
        "/provider" => {
            if arg.is_empty() {
                println!("Available providers:");
                for p in ProviderKind::ALL {
                    println!(
                        "  - {:12} ({}, default: {})",
                        p.id(),
                        p.display_name(),
                        p.default_model()
                    );
                }
            } else {
                match ProviderKind::from_str(arg) {
                    Ok(p) => {
                        cfg.provider = p;
                        overrides.provider = Some(p);
                        overrides.model = None;
                        overrides.base_url = None;
                        let _ = cfg.save();
                        sync_local_dotenv_if_exists(cfg, overrides);
                        println!("Switched provider to {} ({}).", p.display_name(), p.id());
                    }
                    Err(e) => eprintln!("{}", e.red()),
                }
            }
        }
        "/model" => {
            if arg.is_empty() {
                println!("Usage: /model <model-name>");
            } else {
                let p = cfg.effective_provider(overrides.provider);
                cfg.set_provider_config(p, None, Some(arg.to_string()), None);
                overrides.model = Some(arg.to_string());
                let _ = cfg.save();
                sync_local_dotenv_if_exists(cfg, overrides);
                println!("Model set to '{}' for {}.", arg, p.display_name());
            }
        }
        "/key" => {
            if arg.is_empty() {
                println!("Usage: /key <api-key>");
            } else {
                let p = cfg.effective_provider(overrides.provider);
                cfg.set_provider_config(p, Some(arg.to_string()), None, None);
                overrides.api_key = Some(arg.to_string());
                sync_local_dotenv_if_exists(cfg, overrides);
                match cfg.save() {
                    Ok(path) => println!(
                        "Saved API key ({}) for {} to {}.",
                        mask_api_key(arg),
                        p.display_name(),
                        path.display()
                    ),
                    Err(e) => eprintln!("Updated in memory, failed to save config: {}", e),
                }
            }
        }
        "/url" => {
            if arg.is_empty() {
                println!("Usage: /url <base-url>");
            } else {
                let p = cfg.effective_provider(overrides.provider);
                cfg.set_provider_config(p, None, None, Some(arg.to_string()));
                overrides.base_url = Some(arg.to_string());
                let _ = cfg.save();
                println!("Base URL set to '{}' for {}.", arg, p.display_name());
            }
        }
        "/shell" => {
            if arg.is_empty() {
                println!("Usage: /shell <powershell|pwsh|cmd|bash|sh|zsh>");
            } else {
                match ShellKind::from_str(arg) {
                    Ok(sh) => {
                        cfg.shell = Some(sh);
                        overrides.shell = Some(sh);
                        let _ = cfg.save();
                        println!("Switched shell to {}.", sh.display_name());
                    }
                    Err(e) => eprintln!("{}", e.red()),
                }
            }
        }
        "/confirm-all" => match arg.to_lowercase().as_str() {
            "on" | "true" | "1" => {
                cfg.confirm_all = true;
                let _ = cfg.save();
                println!("Confirmation required for ALL commands.");
            }
            "off" | "false" | "0" => {
                cfg.confirm_all = false;
                let _ = cfg.save();
                println!("Confirmation required only for destructive commands.");
            }
            _ => println!(
                "Current confirm-all: {} (usage: /confirm-all on|off)",
                cfg.confirm_all
            ),
        },
        _ => {
            eprintln!(
                "Unknown command '{}'. Type /help for available commands.",
                cmd
            );
        }
    }

    false
}

fn sync_local_dotenv_if_exists(cfg: &AppConfig, overrides: &RuntimeOverrides) {
    let env_path = PathBuf::from(".env");
    if !env_path.is_file() {
        return;
    }
    if let Ok(resolved) = cfg.resolve_llm(overrides) {
        let _ = save_dotenv_file(&env_path, resolved.provider, &resolved.model, &resolved.api_key);
    }
}

async fn run_self_update() -> bool {
    let spinner = Spinner::start(format!(
        "Checking GitHub Releases for updates (current: v{})...",
        CURRENT_VERSION
    ));
    let res = updater::perform_self_update().await;
    spinner.stop().await;

    match res {
        Ok(UpdateOutcome::AlreadyUpToDate { current }) => {
            println!(
                "{} nlterm is already up to date (v{}).",
                "✓".green().bold(),
                current
            );
            true
        }
        Ok(UpdateOutcome::Updated { from, to, exe_path }) => {
            println!(
                "{} Updated nlterm from {} to {} at {}",
                "✓".green().bold(),
                from.dimmed(),
                to.bright_green().bold(),
                exe_path.display()
            );
            println!("Restart nlterm to use the new version.");
            true
        }
        Err(e) => {
            eprintln!("{} {}", "Update failed:".red().bold(), e);
            false
        }
    }
}

fn print_banner(cfg: &AppConfig, overrides: &RuntimeOverrides, cache: &TranslationCache) {
    let shell = cfg.effective_shell(overrides.shell);
    let provider = cfg.effective_provider(overrides.provider);
    let resolved = cfg.resolve_llm(overrides).ok();
    let model = resolved
        .as_ref()
        .map(|r| r.model.clone())
        .unwrap_or_else(|| provider.default_model().to_string());
    let key_status = resolved
        .as_ref()
        .map(|r| mask_api_key(&r.api_key))
        .unwrap_or_else(|| "<not set>".to_string());
    let title_line = format!(
        "│          NL-Terminal v{}  (AI Shell Assistant)          │",
        CURRENT_VERSION
    );

    println!(
        "{}",
        "╭──────────────────────────────────────────────────────────────╮".cyan()
    );
    println!("{}", title_line.cyan().bold());
    println!(
        "{}",
        "╰──────────────────────────────────────────────────────────────╯".cyan()
    );
    println!(
        "  Version: {} | OS: {} | Shell: {} | Provider: {} | Model: {}",
        format!("v{}", CURRENT_VERSION).green().bold(),
        current_os_name().bold(),
        shell.to_string().bold(),
        provider.id().bold(),
        model.bold()
    );
    println!(
        "  API Key: {} | Confirm-all: {} | Error advice: {} | Cache: {}",
        key_status.bold(),
        if cfg.confirm_all { "on" } else { "off" },
        if cfg.auto_suggest_on_error { "on" } else { "off" },
        if cache.is_enabled() {
            format!("on ({})", cache.len())
        } else {
            "off".to_string()
        }
    );
    println!(
        "  Colors : {} | {} | {} | {}",
        "Natural Language".bright_magenta().bold(),
        "Command".bright_cyan().bold(),
        "Output".green().bold(),
        "Error Analysis".bright_yellow().bold()
    );
    println!(
        "  Type natural language (e.g. \"show me all files\"), !<cmd> for raw shell, /setup, /update, or /help.\n"
    );
}

fn print_config(cfg: &AppConfig, overrides: &RuntimeOverrides, cache: &TranslationCache) {
    let shell = cfg.effective_shell(overrides.shell);
    let provider = cfg.effective_provider(overrides.provider);
    println!("\nCurrent Configuration:");
    println!("  Version     : v{}", CURRENT_VERSION);
    println!("  Config file : {}", AppConfig::config_path().display());
    println!("  OS          : {}", current_os_name());
    println!("  Shell       : {} ({})", shell.display_name(), shell);
    println!("  Provider    : {} ({})", provider.display_name(), provider);
    match cfg.resolve_llm(overrides) {
        Ok(r) => {
            println!("  Model       : {}", r.model);
            println!("  Base URL    : {}", r.base_url);
            println!("  API Key     : {}", mask_api_key(&r.api_key));
        }
        Err(e) => {
            println!("  Status      : {}", e.yellow());
        }
    }
    println!("  Confirm all : {}", cfg.confirm_all);
    println!("  Error advice: {}", cfg.auto_suggest_on_error);
    println!(
        "  Cache       : {} ({} entries, {} hits)",
        cache.is_enabled(),
        cache.len(),
        cache.total_hits()
    );
    println!("  Auto-update : {}\n", cfg.auto_check_updates);
}

fn print_help() {
    println!("\nCommands:");
    println!("  <text>              Translate natural language and run in the active shell");
    println!("  !<command>          Run a raw shell command directly");
    println!("  /setup              Interactive wizard for provider, API key, model & shell");
    println!("  /config             Show active configuration and version");
    println!("  /version            Show current nlterm version");
    println!("  /update             Check for and install the latest GitHub Release");
    println!("  /cache [cmd]        Manage translation cache (status, clear, on, off)");
    println!(
        "  /provider [name]    List or switch AI provider (openai, anthropic, gemini, groq, ...)"
    );
    println!("  /model <name>       Change the active AI model");
    println!("  /key <api-key>      Set API key for the active provider");
    println!("  /url <base-url>     Set custom API base URL (Ollama, vLLM, OpenRouter, etc.)");
    println!("  /shell <shell>      Switch shell (powershell, pwsh, cmd, bash, sh, zsh)");
    println!("  /confirm-all on|off Confirm every command vs destructive commands only");
    println!("  /clear              Clear conversation history");
    println!("  /exit               Exit nlterm\n");
}

struct PromptHelper;

impl Completer for PromptHelper {
    type Candidate = String;
}

impl Hinter for PromptHelper {
    type Hint = String;
}

impl Validator for PromptHelper {}

impl Helper for PromptHelper {}

impl Highlighter for PromptHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        if line.is_empty() {
            return Cow::Borrowed(line);
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('/') {
            Cow::Owned(line.yellow().to_string())
        } else if trimmed.starts_with('!') {
            Cow::Owned(line.bright_cyan().to_string())
        } else {
            Cow::Owned(line.bright_magenta().to_string())
        }
    }

    fn highlight_char(&self, _line: &str, _pos: usize, kind: CmdKind) -> bool {
        matches!(kind, CmdKind::Other)
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        default: bool,
    ) -> Cow<'b, str> {
        if !default {
            return Cow::Borrowed(prompt);
        }
        if let Some(split_idx) = prompt.find("] ") {
            let shell_part = &prompt[..=split_idx];
            let rest = &prompt[split_idx + 2..];
            if let Some(path_part) = rest.strip_suffix("> ") {
                return Cow::Owned(format!(
                    "{} {}{} ",
                    shell_part.blue().bold(),
                    path_part.dimmed(),
                    ">".bright_magenta().bold()
                ));
            }
        }
        Cow::Borrowed(prompt)
    }
}

fn load_dotenv() {
    // Load .env from current directory (or parent directories) without overriding real env vars
    let _ = dotenvy::dotenv();

    // Fallback: also load .env from the nl-terminal config directory if present
    if let Some(config_env) = dirs::config_dir().map(|d| d.join("nl-terminal").join(".env")) {
        if config_env.is_file() {
            let _ = dotenvy::from_path(config_env);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn loads_three_fields_from_dotenv_file() {
        let dir = tempfile::tempdir().unwrap();
        let env_path = dir.path().join(".env");
        std::fs::write(
            &env_path,
            "PROVIDER=gemini\nMODEL=gemini-2.5-flash\nAPI_KEY=test-key-123\n",
        )
        .unwrap();

        let vars: std::collections::HashMap<String, String> = dotenvy::from_path_iter(&env_path)
            .unwrap()
            .map(|r| r.unwrap())
            .collect();

        assert_eq!(vars.get("PROVIDER").map(String::as_str), Some("gemini"));
        assert_eq!(
            vars.get("MODEL").map(String::as_str),
            Some("gemini-2.5-flash")
        );
        assert_eq!(
            vars.get("API_KEY").map(String::as_str),
            Some("test-key-123")
        );
    }

    #[test]
    fn prompt_helper_highlights_only_when_default_and_preserves_plain_width() {
        use super::PromptHelper;
        use rustyline::highlight::{CmdKind, Highlighter};
        let helper = PromptHelper;
        let plain = "[powershell] D:\\projects\\nl-terminal-rust> ";
        assert!(!plain.contains('\x1b'));
        let non_default = helper.highlight_prompt("(reverse-i-search): ", false);
        assert_eq!(non_default.as_ref(), "(reverse-i-search): ");
        let highlighted = helper.highlight_prompt(plain, true);
        assert!(highlighted.contains("[powershell]"));
        assert!(highlighted.contains("D:\\projects\\nl-terminal-rust"));
        assert!(highlighted.ends_with(' '));

        let nl = helper.highlight("show me all files", 0);
        assert!(nl.contains("show me all files"));
        assert!(helper.highlight_char("show", 4, CmdKind::Other));
        assert!(!helper.highlight_char("show", 2, CmdKind::MoveCursor));
    }
}
