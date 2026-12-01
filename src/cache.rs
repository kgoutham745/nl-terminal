use crate::config::{AppConfig, ShellKind};
use crate::translator::TranslationResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CACHE_ENTRIES: usize = 500;
const DEFAULT_TTL_SECS: u64 = 7 * 24 * 60 * 60; // 7 days

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    translation: TranslationResult,
    created_at: u64,
    last_used_at: u64,
    hits: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CacheStore {
    entries: HashMap<String, CacheEntry>,
}

pub struct TranslationCache {
    path: PathBuf,
    enabled: bool,
    ttl_secs: u64,
    store: CacheStore,
}

impl TranslationCache {
    pub fn default_path() -> PathBuf {
        AppConfig::config_path()
            .parent()
            .map(|p| p.join("cache.json"))
            .unwrap_or_else(|| PathBuf::from("nlterm-cache.json"))
    }

    pub fn load(enabled: bool) -> Self {
        Self::load_from(Self::default_path(), enabled, DEFAULT_TTL_SECS)
    }

    pub fn load_from(path: PathBuf, enabled: bool, ttl_secs: u64) -> Self {
        let mut store = if let Ok(raw) = fs::read_to_string(&path) {
            serde_json::from_str::<CacheStore>(&raw).unwrap_or_default()
        } else {
            CacheStore::default()
        };
        let now = now_secs();
        store
            .entries
            .retain(|_, v| now.saturating_sub(v.created_at) <= ttl_secs);
        Self {
            path,
            enabled,
            ttl_secs,
            store,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn len(&self) -> usize {
        self.store.entries.len()
    }

    pub fn clear(&mut self) {
        self.store.entries.clear();
        let _ = self.save();
    }

    pub fn build_key(
        provider_id: &str,
        model: &str,
        shell: ShellKind,
        cwd: &Path,
        user_input: &str,
    ) -> String {
        let norm_input = user_input
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        format!(
            "{}|{}|{}|{}|{}",
            provider_id,
            model,
            shell,
            cwd.display(),
            norm_input
        )
    }

    /// Skip caching for pronoun/follow-up queries that depend on prior conversation turns.
    pub fn is_cacheable_query(user_input: &str) -> bool {
        let lower = user_input.trim().to_lowercase();
        if lower.is_empty() {
            return false;
        }
        let follow_up_markers = [
            " it ",
            " them ",
            " that ",
            " those ",
            " these ",
            " previous ",
            " last one",
            " same ",
            " instead",
            " again",
        ];
        let padded = format!(" {} ", lower);
        !follow_up_markers.iter().any(|m| padded.contains(m))
    }

    pub fn get(&mut self, key: &str) -> Option<TranslationResult> {
        if !self.enabled {
            return None;
        }
        let now = now_secs();
        let expired = self
            .store
            .entries
            .get(key)
            .map(|e| now.saturating_sub(e.created_at) > self.ttl_secs)
            .unwrap_or(false);
        if expired {
            self.store.entries.remove(key);
            let _ = self.save();
            return None;
        }
        if let Some(entry) = self.store.entries.get_mut(key) {
            entry.last_used_at = now;
            entry.hits += 1;
            return Some(entry.translation.clone());
        }
        None
    }

    pub fn insert(&mut self, key: String, translation: TranslationResult) {
        if !self.enabled {
            return;
        }
        let now = now_secs();
        self.store.entries.insert(
            key,
            CacheEntry {
                translation,
                created_at: now,
                last_used_at: now,
                hits: 1,
            },
        );
        self.evict_if_needed();
        let _ = self.save();
    }

    pub fn invalidate(&mut self, key: &str) {
        if self.store.entries.remove(key).is_some() {
            let _ = self.save();
        }
    }

    pub fn total_hits(&self) -> u64 {
        self.store
            .entries
            .values()
            .map(|e| e.hits.saturating_sub(1))
            .sum()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn evict_if_needed(&mut self) {
        while self.store.entries.len() > MAX_CACHE_ENTRIES {
            if let Some(oldest_key) = self
                .store
                .entries
                .iter()
                .min_by_key(|(_, v)| v.last_used_at)
                .map(|(k, _)| k.clone())
            {
                self.store.entries.remove(&oldest_key);
            } else {
                break;
            }
        }
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.store)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        fs::write(&self.path, json)
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_and_persists_translation_entries() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("cache.json");
        let cwd = PathBuf::from("D:\\projects\\demo");

        let mut cache = TranslationCache::load_from(cache_path.clone(), true, 3600);
        let key = TranslationCache::build_key("openai", "gpt-4o-mini", ShellKind::PowerShell, &cwd, "show me all files");
        assert!(cache.get(&key).is_none());

        cache.insert(
            key.clone(),
            TranslationResult {
                command: "Get-ChildItem".to_string(),
                explanation: "Lists files".to_string(),
                destructive: false,
                risk_reason: None,
            },
        );

        let reloaded = TranslationCache::load_from(cache_path, true, 3600);
        let mut reloaded = reloaded;
        let hit = reloaded.get(&key).expect("expected cached entry");
        assert_eq!(hit.command, "Get-ChildItem");
    }

    #[test]
    fn skips_follow_up_pronoun_queries_for_caching() {
        assert!(TranslationCache::is_cacheable_query("show me all files"));
        assert!(!TranslationCache::is_cacheable_query("delete that file now"));
        assert!(!TranslationCache::is_cacheable_query("sort them by size"));
    }
}
