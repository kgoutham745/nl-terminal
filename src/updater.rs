use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/kgoutham745/nl-terminal/releases/latest";

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub enum UpdateOutcome {
    AlreadyUpToDate { current: String },
    Updated { from: String, to: String, exe_path: PathBuf },
}

pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(latest_tag: &str, current_version: &str) -> bool {
    match (parse_semver(latest_tag), parse_semver(current_version)) {
        (Some(latest), Some(cur)) => latest > cur,
        _ => false,
    }
}

pub fn expected_asset_name(tag: &str) -> String {
    let norm_tag = if tag.starts_with('v') || tag.starts_with('V') {
        tag.to_string()
    } else {
        format!("v{}", tag)
    };
    if cfg!(target_os = "windows") {
        format!("nlterm-{}-windows-x86_64.exe", norm_tag)
    } else {
        format!("nlterm-{}-linux-x86_64", norm_tag)
    }
}

fn select_platform_assets<'a>(
    release: &'a ReleaseInfo,
) -> Option<(&'a ReleaseAsset, Option<&'a ReleaseAsset>)> {
    let preferred = expected_asset_name(&release.tag_name);
    let binary = release
        .assets
        .iter()
        .find(|a| a.name == preferred)
        .or_else(|| {
            release.assets.iter().find(|a| {
                if cfg!(target_os = "windows") {
                    a.name.ends_with(".exe")
                } else {
                    a.name.contains("linux") && !a.name.ends_with(".sha256")
                }
            })
        })?;

    let sha_name = format!("{}.sha256", binary.name);
    let checksum = release.assets.iter().find(|a| a.name == sha_name);
    Some((binary, checksum))
}

pub fn verify_sha256(bytes: &[u8], expected_file_content: &str) -> Result<(), String> {
    let token = expected_file_content
        .split_whitespace()
        .next()
        .ok_or_else(|| "Checksum string is empty".to_string())?;
    let expected = token
        .strip_prefix("sha256:")
        .or_else(|| token.strip_prefix("SHA256:"))
        .unwrap_or(token)
        .to_lowercase();

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = format!("{:x}", hasher.finalize());

    if actual != expected {
        return Err(format!(
            "SHA256 verification failed: expected {}, got {}",
            expected, actual
        ));
    }
    Ok(())
}

fn build_http_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("nlterm/{}", CURRENT_VERSION))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))
}

pub async fn fetch_latest_release(timeout_secs: u64) -> Result<ReleaseInfo, String> {
    let client = build_http_client(timeout_secs)?;
    let resp = client
        .get(LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Failed to reach GitHub Releases: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub Releases API returned HTTP {}", resp.status()));
    }

    resp.json::<ReleaseInfo>()
        .await
        .map_err(|e| format!("Invalid GitHub Releases JSON: {}", e))
}

pub async fn check_for_update_quietly() -> Option<ReleaseInfo> {
    let info = fetch_latest_release(3).await.ok()?;
    if is_newer_version(&info.tag_name, CURRENT_VERSION) {
        Some(info)
    } else {
        None
    }
}

pub async fn perform_self_update() -> Result<UpdateOutcome, String> {
    let release = fetch_latest_release(15).await?;
    if !is_newer_version(&release.tag_name, CURRENT_VERSION) {
        return Ok(UpdateOutcome::AlreadyUpToDate {
            current: CURRENT_VERSION.to_string(),
        });
    }

    let (bin_asset, sha_asset) = select_platform_assets(&release).ok_or_else(|| {
        format!(
            "No compatible binary asset found in release {} for this OS.",
            release.tag_name
        )
    })?;

    let client = build_http_client(120)?;
    let bin_bytes = client
        .get(&bin_asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("Failed to download {}: {}", bin_asset.name, e))?
        .error_for_status()
        .map_err(|e| format!("Download failed for {}: {}", bin_asset.name, e))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading binary stream: {}", e))?;

    if let Some(ref digest) = bin_asset.digest {
        verify_sha256(&bin_bytes, digest)?;
    } else if let Some(sha) = sha_asset {
        let sha_text = client
            .get(&sha.browser_download_url)
            .send()
            .await
            .map_err(|e| format!("Failed to download checksum {}: {}", sha.name, e))?
            .error_for_status()
            .map_err(|e| format!("Checksum download failed: {}", e))?
            .text()
            .await
            .map_err(|e| format!("Failed reading checksum: {}", e))?;
        verify_sha256(&bin_bytes, &sha_text)?;
    }

    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Could not determine current executable path: {}", e))?;

    install_binary_over(&exe_path, &bin_bytes)?;

    Ok(UpdateOutcome::Updated {
        from: format!("v{}", CURRENT_VERSION),
        to: release.tag_name,
        exe_path,
    })
}

fn install_binary_over(exe_path: &Path, new_bytes: &[u8]) -> Result<(), String> {
    let parent = exe_path
        .parent()
        .ok_or_else(|| "Executable has no parent directory".to_string())?;
    let file_name = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid executable filename".to_string())?;

    let new_path = parent.join(format!("{}.new", file_name));
    let old_path = parent.join(format!("{}.old", file_name));

    let _ = fs::remove_file(&new_path);
    let _ = fs::remove_file(&old_path);

    fs::write(&new_path, new_bytes)
        .map_err(|e| format!("Failed writing update file '{}': {}", new_path.display(), e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed setting executable permissions: {}", e))?;
        fs::rename(&new_path, exe_path)
            .map_err(|e| format!("Failed replacing executable: {}", e))?;
    }

    #[cfg(windows)]
    {
        fs::rename(exe_path, &old_path).map_err(|e| {
            let _ = fs::remove_file(&new_path);
            format!(
                "Failed staging current executable for replacement (try running as Administrator if installed in Program Files): {}",
                e
            )
        })?;

        if let Err(e) = fs::rename(&new_path, exe_path) {
            let _ = fs::rename(&old_path, exe_path);
            let _ = fs::remove_file(&new_path);
            return Err(format!("Failed moving new executable into place: {}", e));
        }
    }

    Ok(())
}

/// Remove any leftover `<exe>.old` left behind by a previous Windows self-update.
pub fn cleanup_old_binary() {
    if let Ok(exe_path) = std::env::current_exe() {
        if let (Some(parent), Some(name)) = (exe_path.parent(), exe_path.file_name().and_then(|n| n.to_str())) {
            let old_path = parent.join(format!("{}.old", name));
            if old_path.exists() {
                let _ = fs::remove_file(old_path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_tags_correctly() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("v0.10.0", "0.2.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.2.0", "0.2.0"));
        assert!(!is_newer_version("v0.1.9", "0.2.0"));
    }

    #[test]
    fn verifies_sha256_checksum() {
        let payload = b"nlterm-binary-payload";
        let mut hasher = Sha256::new();
        hasher.update(payload);
        let hex = format!("{:x}", hasher.finalize());
        let file_content = format!("{}  nlterm-v0.2.0-linux-x86_64\n", hex);

        assert!(verify_sha256(payload, &file_content).is_ok());
        assert!(verify_sha256(payload, &format!("sha256:{}", hex)).is_ok());
        assert!(verify_sha256(b"tampered", &file_content).is_err());
    }

    #[test]
    fn selects_platform_asset_and_checksum() {
        let release = ReleaseInfo {
            tag_name: "v0.2.0".to_string(),
            assets: vec![
                ReleaseAsset {
                    name: "nlterm-v0.2.0-windows-x86_64.exe".to_string(),
                    browser_download_url: "https://example.com/win.exe".to_string(),
                    digest: Some("sha256:abcd".to_string()),
                },
                ReleaseAsset {
                    name: "nlterm-v0.2.0-linux-x86_64".to_string(),
                    browser_download_url: "https://example.com/linux".to_string(),
                    digest: Some("sha256:ef01".to_string()),
                },
            ],
        };

        let (bin, sha) = select_platform_assets(&release).expect("matching asset");
        assert_eq!(bin.name, expected_asset_name("v0.2.0"));
        assert!(bin.digest.is_some());
        assert!(sha.is_none());
    }
}
