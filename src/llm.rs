use crate::config::{ProviderKind, ResolvedLlmConfig};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

pub struct LlmClient {
    http: Client,
}

impl LlmClient {
    pub fn new() -> Result<Self, String> {
        let http = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| format!("Failed to initialize HTTP client: {}", e))?;
        Ok(Self { http })
    }

    pub async fn complete(
        &self,
        cfg: &ResolvedLlmConfig,
        system_prompt: &str,
        messages: &[ChatMessage],
    ) -> Result<String, String> {
        match cfg.provider {
            ProviderKind::Anthropic => {
                self.complete_anthropic(cfg, system_prompt, messages).await
            }
            ProviderKind::Gemini => self.complete_gemini(cfg, system_prompt, messages).await,
            _ => {
                self.complete_openai_compatible(cfg, system_prompt, messages)
                    .await
            }
        }
    }

    async fn complete_openai_compatible(
        &self,
        cfg: &ResolvedLlmConfig,
        system_prompt: &str,
        messages: &[ChatMessage],
    ) -> Result<String, String> {
        let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));

        let mut all_messages = Vec::with_capacity(messages.len() + 1);
        all_messages.push(serde_json::json!({
            "role": "system",
            "content": system_prompt,
        }));
        for m in messages {
            all_messages.push(serde_json::json!({
                "role": m.role,
                "content": m.content,
            }));
        }

        let body = serde_json::json!({
            "model": cfg.model,
            "messages": all_messages,
            "temperature": cfg.temperature,
        });

        let mut req = self
            .http
            .post(&url)
            .bearer_auth(&cfg.api_key)
            .json(&body);

        if cfg.provider == ProviderKind::OpenRouter {
            req = req
                .header("HTTP-Referer", "https://github.com/nl-terminal")
                .header("X-Title", "nl-terminal");
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Network error contacting {}: {}", cfg.provider.display_name(), e))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read response body: {}", e))?;

        if !status.is_success() {
            return Err(format_api_error(cfg.provider.display_name(), status.as_u16(), &text));
        }

        let parsed: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid JSON from {}: {} (body: {})", cfg.provider.display_name(), e, truncate_str(&text, 300)))?;

        parsed["choices"][0]["message"]["content"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| {
                format!(
                    "Unexpected response format from {}: {}",
                    cfg.provider.display_name(),
                    truncate_str(&text, 300)
                )
            })
    }

    async fn complete_anthropic(
        &self,
        cfg: &ResolvedLlmConfig,
        system_prompt: &str,
        messages: &[ChatMessage],
    ) -> Result<String, String> {
        let url = format!("{}/messages", cfg.base_url.trim_end_matches('/'));

        let msg_payload: Vec<serde_json::Value> = messages
            .iter()
            .map(|m| {
                serde_json::json!({
                    "role": if m.role == "assistant" { "assistant" } else { "user" },
                    "content": m.content,
                })
            })
            .collect();

        let body = serde_json::json!({
            "model": cfg.model,
            "max_tokens": 1024,
            "temperature": cfg.temperature,
            "system": system_prompt,
            "messages": msg_payload,
        });

        let resp = self
            .http
            .post(&url)
            .header("x-api-key", &cfg.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Network error contacting Anthropic: {}", e))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read response body: {}", e))?;

        if !status.is_success() {
            return Err(format_api_error("Anthropic", status.as_u16(), &text));
        }

        let parsed: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid JSON from Anthropic: {}", e))?;

        if let Some(arr) = parsed["content"].as_array() {
            let combined: Vec<&str> = arr
                .iter()
                .filter_map(|item| {
                    if item["type"].as_str() == Some("text") {
                        item["text"].as_str()
                    } else {
                        None
                    }
                })
                .collect();
            if !combined.is_empty() {
                return Ok(combined.join("\n"));
            }
        }

        Err(format!(
            "Unexpected response format from Anthropic: {}",
            truncate_str(&text, 300)
        ))
    }

    async fn complete_gemini(
        &self,
        cfg: &ResolvedLlmConfig,
        system_prompt: &str,
        messages: &[ChatMessage],
    ) -> Result<String, String> {
        let model_path = if cfg.model.starts_with("models/") {
            cfg.model.clone()
        } else {
            format!("models/{}", cfg.model)
        };
        let url = format!(
            "{}/{}:generateContent?key={}",
            cfg.base_url.trim_end_matches('/'),
            model_path,
            cfg.api_key
        );

        let contents: Vec<serde_json::Value> = messages
            .iter()
            .map(|m| {
                let role = if m.role == "assistant" { "model" } else { "user" };
                serde_json::json!({
                    "role": role,
                    "parts": [{ "text": m.content }],
                })
            })
            .collect();

        let body = serde_json::json!({
            "systemInstruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": contents,
            "generationConfig": {
                "temperature": cfg.temperature,
            }
        });

        let resp = self
            .http
            .post(&url)
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Network error contacting Google Gemini: {}", e))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read response body: {}", e))?;

        if !status.is_success() {
            return Err(format_api_error("Google Gemini", status.as_u16(), &text));
        }

        let parsed: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid JSON from Google Gemini: {}", e))?;

        if let Some(parts) = parsed["candidates"][0]["content"]["parts"].as_array() {
            let texts: Vec<&str> = parts.iter().filter_map(|p| p["text"].as_str()).collect();
            if !texts.is_empty() {
                return Ok(texts.join("\n"));
            }
        }

        Err(format!(
            "Unexpected response format from Google Gemini: {}",
            truncate_str(&text, 300)
        ))
    }
}

fn format_api_error(provider: &str, status: u16, body: &str) -> String {
    let extracted = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["message"].as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| truncate_str(body, 300));

    let hint = match status {
        401 | 403 => "Check that your API key is valid and has permission for this model.",
        404 => "Check the model name and API base URL.",
        429 => "Rate limit or quota exceeded; retry shortly or switch model/provider.",
        500..=599 => "Provider server error; try again in a moment.",
        _ => "Check your request configuration.",
    };

    format!("{} API error (HTTP {}): {} ({})", provider, status, extracted, hint)
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}
