use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    OpenAi,
    Anthropic,
    Gemini,
    OpenRouter,
    Groq,
    DeepSeek,
    Mistral,
    Xai,
    Together,
    Ollama,
    Custom,
}

impl ProviderKind {
    pub const ALL: &'static [ProviderKind] = &[
        ProviderKind::OpenAi,
        ProviderKind::Anthropic,
        ProviderKind::Gemini,
        ProviderKind::OpenRouter,
        ProviderKind::Groq,
        ProviderKind::DeepSeek,
        ProviderKind::Mistral,
        ProviderKind::Xai,
        ProviderKind::Together,
        ProviderKind::Ollama,
        ProviderKind::Custom,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            ProviderKind::OpenAi => "openai",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Gemini => "gemini",
            ProviderKind::OpenRouter => "openrouter",
            ProviderKind::Groq => "groq",
            ProviderKind::DeepSeek => "deepseek",
            ProviderKind::Mistral => "mistral",
            ProviderKind::Xai => "xai",
            ProviderKind::Together => "together",
            ProviderKind::Ollama => "ollama",
            ProviderKind::Custom => "custom",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ProviderKind::OpenAi => "OpenAI",
            ProviderKind::Anthropic => "Anthropic (Claude)",
            ProviderKind::Gemini => "Google Gemini",
            ProviderKind::OpenRouter => "OpenRouter",
            ProviderKind::Groq => "Groq",
            ProviderKind::DeepSeek => "DeepSeek",
            ProviderKind::Mistral => "Mistral AI",
            ProviderKind::Xai => "xAI (Grok)",
            ProviderKind::Together => "Together AI",
            ProviderKind::Ollama => "Ollama (Local)",
            ProviderKind::Custom => "Custom (OpenAI-compatible)",
        }
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            ProviderKind::OpenAi => "https://api.openai.com/v1",
            ProviderKind::Anthropic => "https://api.anthropic.com/v1",
            ProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            ProviderKind::OpenRouter => "https://openrouter.ai/api/v1",
            ProviderKind::Groq => "https://api.groq.com/openai/v1",
            ProviderKind::DeepSeek => "https://api.deepseek.com/v1",
            ProviderKind::Mistral => "https://api.mistral.ai/v1",
            ProviderKind::Xai => "https://api.x.ai/v1",
            ProviderKind::Together => "https://api.together.xyz/v1",
            ProviderKind::Ollama => "http://localhost:11434/v1",
            ProviderKind::Custom => "http://localhost:8000/v1",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            ProviderKind::OpenAi => "gpt-4o-mini",
            ProviderKind::Anthropic => "claude-sonnet-4-20250514",
            ProviderKind::Gemini => "gemini-2.5-flash",
            ProviderKind::OpenRouter => "openai/gpt-4o-mini",
            ProviderKind::Groq => "llama-3.3-70b-versatile",
            ProviderKind::DeepSeek => "deepseek-chat",
            ProviderKind::Mistral => "mistral-small-latest",
            ProviderKind::Xai => "grok-2-latest",
            ProviderKind::Together => "meta-llama/Llama-3.3-70B-Instruct-Turbo",
            ProviderKind::Ollama => "llama3.2",
            ProviderKind::Custom => "default",
        }
    }

    pub fn env_var_names(&self) -> &'static [&'static str] {
        match self {
            ProviderKind::OpenAi => &["OPENAI_API_KEY"],
            ProviderKind::Anthropic => &["ANTHROPIC_API_KEY"],
            ProviderKind::Gemini => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
            ProviderKind::OpenRouter => &["OPENROUTER_API_KEY"],
            ProviderKind::Groq => &["GROQ_API_KEY"],
            ProviderKind::DeepSeek => &["DEEPSEEK_API_KEY"],
            ProviderKind::Mistral => &["MISTRAL_API_KEY"],
            ProviderKind::Xai => &["XAI_API_KEY"],
            ProviderKind::Together => &["TOGETHER_API_KEY"],
            ProviderKind::Ollama => &["OLLAMA_API_KEY"],
            ProviderKind::Custom => &["NLTERM_API_KEY", "CUSTOM_API_KEY"],
        }
    }

    pub fn requires_api_key(&self) -> bool {
        !matches!(self, ProviderKind::Ollama)
    }
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.id())
    }
}

impl FromStr for ProviderKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "openai" | "gpt" => Ok(ProviderKind::OpenAi),
            "anthropic" | "claude" => Ok(ProviderKind::Anthropic),
            "gemini" | "google" => Ok(ProviderKind::Gemini),
            "openrouter" => Ok(ProviderKind::OpenRouter),
            "groq" => Ok(ProviderKind::Groq),
            "deepseek" => Ok(ProviderKind::DeepSeek),
            "mistral" => Ok(ProviderKind::Mistral),
            "xai" | "grok" => Ok(ProviderKind::Xai),
            "together" => Ok(ProviderKind::Together),
            "ollama" | "local" => Ok(ProviderKind::Ollama),
            "custom" | "openai-compatible" => Ok(ProviderKind::Custom),
            other => Err(format!(
                "Unknown provider '{}'. Valid options: openai, anthropic, gemini, openrouter, groq, deepseek, mistral, xai, together, ollama, custom",
                other
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShellKind {
    PowerShell,
    Pwsh,
    Cmd,
    Bash,
    Sh,
    Zsh,
}

impl ShellKind {
    pub fn default_for_os() -> Self {
        if cfg!(target_os = "windows") {
            ShellKind::PowerShell
        } else {
            ShellKind::Bash
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ShellKind::PowerShell => "Windows PowerShell",
            ShellKind::Pwsh => "PowerShell Core (pwsh)",
            ShellKind::Cmd => "Windows Command Prompt (cmd)",
            ShellKind::Bash => "Bash",
            ShellKind::Sh => "POSIX sh",
            ShellKind::Zsh => "Zsh",
        }
    }
}

impl fmt::Display for ShellKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ShellKind::PowerShell => "powershell",
            ShellKind::Pwsh => "pwsh",
            ShellKind::Cmd => "cmd",
            ShellKind::Bash => "bash",
            ShellKind::Sh => "sh",
            ShellKind::Zsh => "zsh",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for ShellKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "powershell" | "ps" | "powershell.exe" => Ok(ShellKind::PowerShell),
            "pwsh" | "pwsh.exe" => Ok(ShellKind::Pwsh),
            "cmd" | "cmd.exe" => Ok(ShellKind::Cmd),
            "bash" => Ok(ShellKind::Bash),
            "sh" => Ok(ShellKind::Sh),
            "zsh" => Ok(ShellKind::Zsh),
            other => Err(format!(
                "Unknown shell '{}'. Valid options: powershell, pwsh, cmd, bash, sh, zsh",
                other
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_provider")]
    pub provider: ProviderKind,
    #[serde(default)]
    pub shell: Option<ShellKind>,
    #[serde(default)]
    pub confirm_all: bool,
    #[serde(default = "default_true")]
    pub auto_suggest_on_error: bool,
    #[serde(default = "default_true")]
    pub cache_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub providers: HashMap<String, ProviderSettings>,
}

fn default_provider() -> ProviderKind {
    ProviderKind::OpenAi
}

fn default_true() -> bool {
    true
}

fn default_temperature() -> f32 {
    0.1
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            provider: ProviderKind::OpenAi,
            shell: None,
            confirm_all: false,
            auto_suggest_on_error: true,
            cache_enabled: true,
            auto_check_updates: true,
            temperature: 0.1,
            providers: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeOverrides {
    pub provider: Option<ProviderKind>,
    pub model: Option<String>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub shell: Option<ShellKind>,
}

#[derive(Debug, Clone)]
pub struct ResolvedLlmConfig {
    pub provider: ProviderKind,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub temperature: f32,
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Ok(custom) = std::env::var("NLTERM_CONFIG") {
            return PathBuf::from(custom);
        }
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("nl-terminal").join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<AppConfig>(&content) {
                return cfg;
            }
        }
        let mut cfg = Self::default();
        if let Some(detected) = Self::detect_provider_from_env() {
            cfg.provider = detected;
        }
        cfg
    }

    pub fn save(&self) -> io::Result<PathBuf> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        fs::write(&path, content)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(path)
    }

    pub fn detect_provider_from_env() -> Option<ProviderKind> {
        for var in ["NLTERM_PROVIDER", "PROVIDER"] {
            if let Ok(p) = std::env::var(var) {
                if !p.trim().is_empty() {
                    if let Ok(kind) = ProviderKind::from_str(&p) {
                        return Some(kind);
                    }
                }
            }
        }
        for kind in [
            ProviderKind::OpenAi,
            ProviderKind::Anthropic,
            ProviderKind::Gemini,
            ProviderKind::OpenRouter,
            ProviderKind::Groq,
            ProviderKind::DeepSeek,
            ProviderKind::Mistral,
            ProviderKind::Xai,
            ProviderKind::Together,
        ] {
            for var in kind.env_var_names() {
                if std::env::var(var).map(|v| !v.trim().is_empty()).unwrap_or(false) {
                    return Some(kind);
                }
            }
        }
        None
    }

    pub fn effective_provider(&self, override_provider: Option<ProviderKind>) -> ProviderKind {
        override_provider
            .or_else(|| {
                ["NLTERM_PROVIDER", "PROVIDER"].iter().find_map(|var| {
                    std::env::var(var)
                        .ok()
                        .filter(|s| !s.trim().is_empty())
                        .and_then(|s| ProviderKind::from_str(&s).ok())
                })
            })
            .unwrap_or(self.provider)
    }

    pub fn effective_shell(&self, override_shell: Option<ShellKind>) -> ShellKind {
        override_shell
            .or(self.shell)
            .unwrap_or_else(ShellKind::default_for_os)
    }

    pub fn set_provider_config(
        &mut self,
        provider: ProviderKind,
        api_key: Option<String>,
        model: Option<String>,
        base_url: Option<String>,
    ) {
        self.provider = provider;
        let entry = self.providers.entry(provider.id().to_string()).or_default();
        if let Some(k) = api_key {
            if !k.trim().is_empty() {
                entry.api_key = Some(k.trim().to_string());
            }
        }
        if let Some(m) = model {
            if !m.trim().is_empty() {
                entry.model = Some(m.trim().to_string());
            }
        }
        if let Some(u) = base_url {
            if !u.trim().is_empty() {
                entry.base_url = Some(u.trim().trim_end_matches('/').to_string());
            }
        }
    }

    pub fn resolve_llm(&self, overrides: &RuntimeOverrides) -> Result<ResolvedLlmConfig, String> {
        let provider = self.effective_provider(overrides.provider);
        let stored = self.providers.get(provider.id());

        let model = overrides
            .model
            .clone()
            .or_else(|| {
                ["NLTERM_MODEL", "MODEL"]
                    .iter()
                    .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
            })
            .or_else(|| stored.and_then(|s| s.model.clone()))
            .unwrap_or_else(|| provider.default_model().to_string());

        let base_url = overrides
            .base_url
            .clone()
            .or_else(|| {
                std::env::var("NLTERM_BASE_URL")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
            .or_else(|| stored.and_then(|s| s.base_url.clone()))
            .unwrap_or_else(|| provider.default_base_url().to_string())
            .trim_end_matches('/')
            .to_string();

        let api_key = overrides
            .api_key
            .clone()
            .or_else(|| {
                ["NLTERM_API_KEY", "API_KEY"]
                    .iter()
                    .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
            })
            .or_else(|| {
                provider
                    .env_var_names()
                    .iter()
                    .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
            })
            .or_else(|| stored.and_then(|s| s.api_key.clone()))
            .unwrap_or_default();

        if provider.requires_api_key() && api_key.trim().is_empty() {
            return Err(format!(
                "No API key found for provider '{}'. Set API_KEY (with PROVIDER={}) in .env, pass --api-key, or run setup (/setup or `nlterm --setup`).",
                provider.display_name(),
                provider.id()
            ));
        }

        let effective_key = if api_key.trim().is_empty() && provider == ProviderKind::Ollama {
            "ollama".to_string()
        } else {
            api_key
        };

        Ok(ResolvedLlmConfig {
            provider,
            model,
            api_key: effective_key,
            base_url,
            temperature: self.temperature,
        })
    }
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return "<none>".to_string();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{}...{}", prefix, suffix)
}

pub fn save_dotenv_file(
    path: &Path,
    provider: ProviderKind,
    model: &str,
    api_key: &str,
) -> io::Result<()> {
    let content = format!(
        "PROVIDER={}\nMODEL={}\nAPI_KEY={}\n",
        provider.id(),
        model.trim(),
        api_key.trim()
    );
    fs::write(path, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn prompt_line(prompt: &str) -> io::Result<String> {
    print!("{}", prompt);
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn choose_provider_interactive(current: ProviderKind) -> io::Result<ProviderKind> {
    println!("\nSelect an AI provider:");
    for (idx, p) in ProviderKind::ALL.iter().enumerate() {
        let marker = if *p == current { "*" } else { " " };
        println!(
            "  {} {:2}. {:28} (default model: {})",
            marker,
            idx + 1,
            p.display_name(),
            p.default_model()
        );
    }

    let trimmed = prompt_line(&format!("\nEnter provider number or name [{}]: ", current.id()))?;
    if trimmed.is_empty() {
        return Ok(current);
    }
    if let Ok(num) = trimmed.parse::<usize>() {
        if num >= 1 && num <= ProviderKind::ALL.len() {
            return Ok(ProviderKind::ALL[num - 1]);
        }
        println!("Invalid selection, keeping {}.", current.id());
        return Ok(current);
    }
    match ProviderKind::from_str(&trimmed) {
        Ok(p) => Ok(p),
        Err(e) => {
            println!("{}. Keeping {}.", e, current.id());
            Ok(current)
        }
    }
}

fn current_setting_values(
    cfg: &AppConfig,
    overrides: &RuntimeOverrides,
) -> (ProviderKind, String, String, Option<String>, ShellKind, bool, bool) {
    let provider = cfg.effective_provider(overrides.provider);
    let stored = cfg.providers.get(provider.id());

    let model = overrides
        .model
        .clone()
        .or_else(|| {
            ["NLTERM_MODEL", "MODEL"]
                .iter()
                .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
        })
        .or_else(|| stored.and_then(|s| s.model.clone()))
        .unwrap_or_else(|| provider.default_model().to_string());

    let api_key = overrides
        .api_key
        .clone()
        .or_else(|| {
            ["NLTERM_API_KEY", "API_KEY"]
                .iter()
                .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
        })
        .or_else(|| {
            provider
                .env_var_names()
                .iter()
                .find_map(|var| std::env::var(var).ok().filter(|s| !s.trim().is_empty()))
        })
        .or_else(|| stored.and_then(|s| s.api_key.clone()))
        .unwrap_or_default();

    let base_url = overrides
        .base_url
        .clone()
        .or_else(|| {
            std::env::var("NLTERM_BASE_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .or_else(|| stored.and_then(|s| s.base_url.clone()));

    let shell = cfg.effective_shell(overrides.shell);
    (
        provider,
        model,
        api_key,
        base_url,
        shell,
        cfg.confirm_all,
        cfg.auto_suggest_on_error,
    )
}

pub fn run_interactive_setup(
    cfg: &mut AppConfig,
    overrides: &mut RuntimeOverrides,
) -> io::Result<bool> {
    let (
        mut provider,
        mut model,
        mut api_key,
        mut base_url,
        mut shell,
        mut confirm_all,
        mut auto_suggest,
    ) = current_setting_values(cfg, overrides);

    let local_env_path = PathBuf::from(".env");

    loop {
        let effective_url = base_url
            .clone()
            .unwrap_or_else(|| provider.default_base_url().to_string());
        let key_display = if api_key.trim().is_empty() {
            if provider.requires_api_key() {
                "<not set>".to_string()
            } else {
                "<optional>".to_string()
            }
        } else {
            mask_api_key(&api_key)
        };

        println!("\n=== Initial Setup & Configuration ===");
        println!("  1. Provider          : {} ({})", provider.id(), provider.display_name());
        println!("  2. Model             : {}", model);
        println!("  3. API Key           : {}", key_display);
        println!("  4. Base URL          : {}", effective_url);
        println!("  5. Default Shell     : {} ({})", shell, shell.display_name());
        println!("  6. Confirm all cmds  : {}", confirm_all);
        println!("  7. Error suggestions : {}", auto_suggest);
        println!("\nActions:");
        println!("  [1-7] Change a setting   [a] Change all step-by-step");
        println!("  [s]   Save & continue    [e] Save & write .env (PROVIDER, MODEL, API_KEY)");
        println!("  [q]   Cancel");

        let choice = prompt_line("\nSelect an option [s]: ")?.to_lowercase();
        match choice.as_str() {
            "" | "s" => {
                apply_and_save_setup(
                    cfg,
                    overrides,
                    provider,
                    model,
                    api_key,
                    base_url,
                    shell,
                    confirm_all,
                    auto_suggest,
                    local_env_path.is_file().then_some(local_env_path.as_path()),
                )?;
                return Ok(true);
            }
            "e" => {
                apply_and_save_setup(
                    cfg,
                    overrides,
                    provider,
                    model,
                    api_key,
                    base_url,
                    shell,
                    confirm_all,
                    auto_suggest,
                    Some(local_env_path.as_path()),
                )?;
                return Ok(true);
            }
            "q" | "cancel" => {
                println!("Setup cancelled; keeping existing configuration.\n");
                return Ok(false);
            }
            "1" => {
                let new_provider = choose_provider_interactive(provider)?;
                if new_provider != provider {
                    provider = new_provider;
                    let stored = cfg.providers.get(provider.id());
                    model = stored
                        .and_then(|s| s.model.clone())
                        .unwrap_or_else(|| provider.default_model().to_string());
                    base_url = stored.and_then(|s| s.base_url.clone());
                    if let Some(stored_key) = stored.and_then(|s| s.api_key.clone()) {
                        api_key = stored_key;
                    }
                    println!(
                        "Provider set to {} (model updated to '{}').",
                        provider.display_name(),
                        model
                    );
                }
            }
            "2" => {
                let m = prompt_line(&format!("Model name [{}]: ", model))?;
                if !m.is_empty() {
                    model = m;
                }
            }
            "3" => {
                let k = prompt_line(&format!("API key (current: {}, Enter to keep): ", key_display))?;
                if !k.is_empty() {
                    api_key = k;
                }
            }
            "4" => {
                let u = prompt_line(&format!(
                    "API base URL (type 'default' to reset) [{}]: ",
                    effective_url
                ))?;
                if u.eq_ignore_ascii_case("default") {
                    base_url = None;
                } else if !u.is_empty() {
                    base_url = Some(u.trim_end_matches('/').to_string());
                }
            }
            "5" => {
                let sh_in = prompt_line(&format!(
                    "Default shell (powershell, pwsh, cmd, bash, sh, zsh) [{}]: ",
                    shell
                ))?;
                if !sh_in.is_empty() {
                    match ShellKind::from_str(&sh_in) {
                        Ok(sh) => shell = sh,
                        Err(e) => println!("{}. Keeping {}.", e, shell),
                    }
                }
            }
            "6" => {
                let ans = prompt_line(&format!(
                    "Confirm EVERY command before running? (y/n) [{}]: ",
                    if confirm_all { "y" } else { "n" }
                ))?;
                match ans.to_lowercase().as_str() {
                    "y" | "yes" | "true" | "on" => confirm_all = true,
                    "n" | "no" | "false" | "off" => confirm_all = false,
                    "" => confirm_all = !confirm_all,
                    _ => println!("Keeping confirm_all = {}.", confirm_all),
                }
            }
            "7" => {
                let ans = prompt_line(&format!(
                    "Show AI error suggestions on failed commands? (y/n) [{}]: ",
                    if auto_suggest { "y" } else { "n" }
                ))?;
                match ans.to_lowercase().as_str() {
                    "y" | "yes" | "true" | "on" => auto_suggest = true,
                    "n" | "no" | "false" | "off" => auto_suggest = false,
                    "" => auto_suggest = !auto_suggest,
                    _ => println!("Keeping auto_suggest = {}.", auto_suggest),
                }
            }
            "a" | "all" => {
                let new_provider = choose_provider_interactive(provider)?;
                if new_provider != provider {
                    provider = new_provider;
                    let stored = cfg.providers.get(provider.id());
                    model = stored
                        .and_then(|s| s.model.clone())
                        .unwrap_or_else(|| provider.default_model().to_string());
                    base_url = stored.and_then(|s| s.base_url.clone());
                }

                let m = prompt_line(&format!("Model name [{}]: ", model))?;
                if !m.is_empty() {
                    model = m;
                }

                let k = prompt_line(&format!("API key (current: {}, Enter to keep): ", key_display))?;
                if !k.is_empty() {
                    api_key = k;
                }

                let current_u = base_url
                    .clone()
                    .unwrap_or_else(|| provider.default_base_url().to_string());
                let u = prompt_line(&format!("API base URL [{}]: ", current_u))?;
                if !u.is_empty() {
                    base_url = Some(u.trim_end_matches('/').to_string());
                }

                let sh_in = prompt_line(&format!(
                    "Default shell (powershell, pwsh, cmd, bash, sh, zsh) [{}]: ",
                    shell
                ))?;
                if !sh_in.is_empty() {
                    match ShellKind::from_str(&sh_in) {
                        Ok(sh) => shell = sh,
                        Err(e) => println!("{}. Keeping {}.", e, shell),
                    }
                }

                let c_ans = prompt_line(&format!(
                    "Confirm EVERY command (not just destructive)? [{}]: ",
                    if confirm_all { "y/N" } else { "y/N" }
                ))?;
                if matches!(c_ans.to_lowercase().as_str(), "y" | "yes") {
                    confirm_all = true;
                } else if matches!(c_ans.to_lowercase().as_str(), "n" | "no") {
                    confirm_all = false;
                }

                let write_env = if local_env_path.is_file() {
                    true
                } else {
                    let env_ans = prompt_line("Save PROVIDER, MODEL, API_KEY to .env in current folder? [Y/n]: ")?;
                    env_ans.is_empty() || matches!(env_ans.to_lowercase().as_str(), "y" | "yes")
                };

                apply_and_save_setup(
                    cfg,
                    overrides,
                    provider,
                    model,
                    api_key,
                    base_url,
                    shell,
                    confirm_all,
                    auto_suggest,
                    write_env.then_some(local_env_path.as_path()),
                )?;
                return Ok(true);
            }
            _ => println!("Unknown option '{}'. Choose 1-7, a, s, e, or q.", choice),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_and_save_setup(
    cfg: &mut AppConfig,
    overrides: &mut RuntimeOverrides,
    provider: ProviderKind,
    model: String,
    api_key: String,
    base_url: Option<String>,
    shell: ShellKind,
    confirm_all: bool,
    auto_suggest: bool,
    dotenv_path: Option<&Path>,
) -> io::Result<()> {
    cfg.shell = Some(shell);
    cfg.confirm_all = confirm_all;
    cfg.auto_suggest_on_error = auto_suggest;
    cfg.set_provider_config(
        provider,
        (!api_key.trim().is_empty()).then_some(api_key.clone()),
        Some(model.clone()),
        base_url.clone(),
    );

    overrides.provider = Some(provider);
    overrides.model = Some(model.clone());
    overrides.api_key = (!api_key.trim().is_empty()).then_some(api_key.clone());
    overrides.base_url = base_url;
    overrides.shell = Some(shell);

    let saved_path = cfg.save()?;
    println!("Configuration saved to {}", saved_path.display());

    if let Some(env_path) = dotenv_path {
        save_dotenv_file(env_path, provider, &model, &api_key)?;
        println!("Updated {} (PROVIDER, MODEL, API_KEY)", env_path.display());
    }
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_parsing_aliases() {
        assert_eq!(ProviderKind::from_str("openai").unwrap(), ProviderKind::OpenAi);
        assert_eq!(ProviderKind::from_str("claude").unwrap(), ProviderKind::Anthropic);
        assert_eq!(ProviderKind::from_str("google").unwrap(), ProviderKind::Gemini);
        assert_eq!(ProviderKind::from_str("local").unwrap(), ProviderKind::Ollama);
        assert!(ProviderKind::from_str("unknown_xyz").is_err());
    }

    #[test]
    fn mask_api_key_hides_middle() {
        assert_eq!(mask_api_key("sk-1234567890abcdef"), "sk-1...cdef");
        assert_eq!(mask_api_key("short"), "****");
        assert_eq!(mask_api_key(""), "<none>");
    }

    #[test]
    fn resolves_runtime_overrides_over_stored_config() {
        let mut cfg = AppConfig::default();
        cfg.set_provider_config(
            ProviderKind::OpenAi,
            Some("sk-stored-123456".to_string()),
            Some("gpt-4o-mini".to_string()),
            None,
        );

        let overrides = RuntimeOverrides {
            provider: Some(ProviderKind::Anthropic),
            model: Some("claude-sonnet-4-20250514".to_string()),
            api_key: Some("sk-ant-override-9999".to_string()),
            base_url: None,
            shell: Some(ShellKind::PowerShell),
        };

        let resolved = cfg.resolve_llm(&overrides).unwrap();
        assert_eq!(resolved.provider, ProviderKind::Anthropic);
        assert_eq!(resolved.model, "claude-sonnet-4-20250514");
        assert_eq!(resolved.api_key, "sk-ant-override-9999");
        assert_eq!(resolved.base_url, "https://api.anthropic.com/v1");
    }

    #[test]
    fn ollama_works_without_api_key() {
        let cfg = AppConfig::default();
        let overrides = RuntimeOverrides {
            provider: Some(ProviderKind::Ollama),
            model: None,
            api_key: None,
            base_url: None,
            shell: None,
        };
        let resolved = cfg.resolve_llm(&overrides).unwrap();
        assert_eq!(resolved.provider, ProviderKind::Ollama);
        assert_eq!(resolved.api_key, "ollama");
        assert_eq!(resolved.base_url, "http://localhost:11434/v1");
    }

    #[test]
    fn save_dotenv_writes_only_three_fields() {
        let dir = tempfile::tempdir().unwrap();
        let env_path = dir.path().join(".env");
        save_dotenv_file(
            &env_path,
            ProviderKind::Gemini,
            "gemini-2.5-flash",
            "test-gemini-key",
        )
        .unwrap();

        let content = std::fs::read_to_string(&env_path).unwrap();
        assert_eq!(
            content,
            "PROVIDER=gemini\nMODEL=gemini-2.5-flash\nAPI_KEY=test-gemini-key\n"
        );
    }
}

