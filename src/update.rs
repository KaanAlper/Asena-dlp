//! In-app update: ask GitHub for the latest release, download its APK in the background.

use std::io::{Read, Write};
use std::path::Path;

pub const REPO: &str = "KaanAlper/Asena-dlp";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
}

/// The ABI name this build's APK is published under.
pub fn abi() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64-v8a"
    } else if cfg!(target_arch = "arm") {
        "armeabi-v7a"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "universal"
    }
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(3)
        .map(|s| s.parse().unwrap_or(0))
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse(latest), parse(current));
    a.resize(3, 0);
    b.resize(3, 0);
    a > b
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent("Asena-dlp")
        .build()
        .into()
}

/// The tag of the latest release, read from the release page's redirect (the API is rate limited).
pub fn latest_tag(repo: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent("Asena-dlp")
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let resp = agent
        .get(&format!("https://github.com/{repo}/releases/latest"))
        .call()
        .map_err(|e| e.to_string())?;
    resp.headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .and_then(|l| l.rsplit("/tag/").next())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && !t.contains('/'))
        .ok_or_else(|| "there is no release yet".to_string())
}

/// `Ok(Some(release))` when GitHub's latest release is newer than `current`.
pub fn check(current: &str) -> Result<Option<Release>, String> {
    let tag = latest_tag(REPO)?;
    if !is_newer(&tag, current) {
        return Ok(None);
    }
    let name = format!("Asena-dlp-{}.apk", abi());
    let notes = agent()
        .get(&format!("https://api.github.com/repos/{REPO}/releases/tags/{tag}"))
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json::<serde_json::Value>().ok())
        .and_then(|v| v.get("body").and_then(|b| b.as_str()).map(String::from))
        .unwrap_or_default();
    Ok(Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        notes,
        asset_url: format!("https://github.com/{REPO}/releases/download/{tag}/{name}"),
        asset_name: name,
    }))
}

/// Streams `url` into `dest` (through a `.part` file), reporting 0.0..=1.0.
pub fn download(url: &str, dest: &Path, mut progress: impl FnMut(f32)) -> Result<(), String> {
    let mut resp = agent().get(url).call().map_err(|e| e.to_string())?;
    let total = resp.body().content_length().unwrap_or(0);
    let part = dest.with_extension("part");
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    let (mut done, mut last) = (0u64, -1.0f32);
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if total > 0 {
            let p = done as f32 / total as f32;
            if p - last >= 0.01 {
                last = p;
                progress(p);
            }
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
    progress(1.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_order() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0-nightly", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.0"));
    }
}
