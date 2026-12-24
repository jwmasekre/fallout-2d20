//! Looks on GitHub for a newer release of the app (8.0.2). Nothing about the
//! player is sent: it reads the public list of releases.

use std::time::Duration;

use serde::Deserialize;

use crate::version_number;

const API: &str = "https://api.github.com/repos/jwmasekre/fallout-2d20/releases";
const SITE: &str = "https://github.com/jwmasekre/fallout-2d20/releases";

/// A published version, with its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Its page on GitHub.
    pub page: String,
    files: Vec<File>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct File {
    name: String,
    url: String,
    /// GitHub's checksum, in hex.
    sha256: Option<String>,
}

/// Bigger than a release will be.
const LIMIT: usize = 200 * 1024 * 1024;

/// GitHub's answer, as far as it's used here.
#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

impl Release {
    /// From GitHub's answer.
    pub fn read(text: &str) -> Result<Release, String> {
        let odd = || "GitHub answered something unexpected".to_string();
        let answer: Answer = serde_json::from_str(text).map_err(|_| odd())?;
        let version = answer.tag_name.trim_start_matches('v').to_string();
        let page = page(&version).ok_or_else(odd)?;
        // only links to this project's own files get opened
        let own = format!("{SITE}/download/");
        let files = answer
            .assets
            .into_iter()
            .filter(|a| a.browser_download_url.starts_with(&own))
            .map(|a| File {
                name: a.name,
                url: a.browser_download_url,
                sha256: a.digest.and_then(|d| d.strip_prefix("sha256:").map(str::to_lowercase)),
            })
            .collect();
        Ok(Release { version, page, files })
    }

    pub fn newer_than(&self, version: &str) -> bool {
        version_number(&self.version) > version_number(version)
    }

    /// The address of the file whose name ends like this.
    pub fn file(&self, end: &str) -> Option<&str> {
        self.files.iter().find(|f| f.name.ends_with(end)).map(|f| f.url.as_str())
    }
}

/// The page to download a version from. `None` when that isn't a version (it
/// may come from another computer).
pub fn page(version: &str) -> Option<String> {
    let (a, b, c) = version_number(version)?;
    Some(format!("{SITE}/tag/v{a}.{b}.{c}"))
}

/// Where a version's file is, by the names releases have. It isn't looked up.
pub fn file(version: &str, end: &str) -> Option<String> {
    let (a, b, c) = version_number(version)?;
    Some(format!("{SITE}/download/v{a}.{b}.{c}/fallout_2d20-{a}.{b}.{c}{end}"))
}

/// Downloads a release's file, and checks that it's the one GitHub has.
/// `progress` gets percents.
pub async fn fetch(release: &Release, end: &str, progress: impl Fn(u64)) -> Result<Vec<u8>, String> {
    let file = release.files.iter().find(|f| f.name.ends_with(end)).ok_or("that version has no file for this device")?;
    let sum = file.sha256.as_ref().ok_or("GitHub has no checksum for that file")?;
    let lost = |_| "the download stopped: try again".to_string();
    let http = reqwest::Client::builder()
        .user_agent("fallout_2d20")
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let mut answer = http.get(&file.url).send().await.and_then(|a| a.error_for_status()).map_err(lost)?;
    let size = answer.content_length().unwrap_or(0);
    let (mut bytes, mut told) = (Vec::new(), None);
    while let Some(part) = answer.chunk().await.map_err(lost)? {
        if bytes.len() + part.len() > LIMIT {
            return Err("the download is too big to be right".into());
        }
        bytes.extend_from_slice(&part);
        let percent = (bytes.len() as u64 * 100).checked_div(size);
        if percent != told {
            told = percent;
            progress(percent.unwrap_or(0).min(100));
        }
    }
    check(&bytes, sum)?;
    Ok(bytes)
}

fn check(bytes: &[u8], sum: &str) -> Result<(), String> {
    use sha2::Digest;
    let is: String = sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if is == sum { Ok(()) } else { Err("the download is damaged: try again".into()) }
}

/// The newest release, or a certain version's.
pub async fn release(version: Option<&str>) -> Result<Release, String> {
    let url = match version {
        None => format!("{API}/latest"),
        Some(v) => {
            let (a, b, c) = version_number(v).ok_or("that isn't a version")?;
            format!("{API}/tags/v{a}.{b}.{c}")
        }
    };
    let http = reqwest::Client::builder()
        // GitHub wants a name
        .user_agent("fallout_2d20")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let answer = http.get(url).send().await.map_err(|_| "can't reach GitHub".to_string())?;
    match answer.status().as_u16() {
        200 => Release::read(&answer.text().await.map_err(|_| "can't reach GitHub".to_string())?),
        404 => Err("that version isn't on GitHub".into()),
        403 | 429 => Err("GitHub is busy: try again in an hour".into()),
        n => Err(format!("GitHub answered {n}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release() {
        let r = Release::read(
            r#"{"tag_name": "v8.0.10", "name": "x", "assets": [
                {"name": "fallout_2d20-8.0.10-windows.zip", "browser_download_url": "https://github.com/jwmasekre/fallout-2d20/releases/download/v8.0.10/a.zip"},
                {"name": "fallout_2d20-8.0.10-windows-update.zip", "browser_download_url": "https://github.com/jwmasekre/fallout-2d20/releases/download/v8.0.10/b.zip"},
                {"name": "x-android.apk", "browser_download_url": "https://example.org/x.apk"}]}"#,
        )
        .unwrap();
        assert_eq!(r.page, "https://github.com/jwmasekre/fallout-2d20/releases/tag/v8.0.10");
        // numbers, not text
        assert!(r.newer_than("8.0.9") && !r.newer_than("8.0.10") && !r.newer_than("8.1.0"));
        assert!(r.file("-windows-update.zip").unwrap().ends_with("/b.zip"));
        assert!(r.file("-windows.zip").unwrap().ends_with("/a.zip"));
        assert_eq!(r.file("-android.apk"), None, "someone else's site");
        assert!(Release::read(r#"{"tag_name": "nightly"}"#).is_err());
        assert!(Release::read(r#"{"message": "Not Found"}"#).is_err());
        assert_eq!(page("8.0.2/../../evil"), None);
        assert_eq!(file("8.0.2/../../evil", ".apk"), None);
        assert_eq!(file("8.0.4", "-android.apk").unwrap(), "https://github.com/jwmasekre/fallout-2d20/releases/download/v8.0.4/fallout_2d20-8.0.4-android.apk");
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(check(b"abc", abc).is_ok() && check(b"abd", abc).is_err() && check(b"abc", "").is_err());
    }

    /// Asks GitHub.
    #[test]
    #[ignore]
    fn github_has_the_releases() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (newest, old, none) = rt.block_on(async { tokio::join!(release(None), release(Some("8.0.1")), release(Some("0.0.1"))) });
        assert!(newest.unwrap().newer_than("8.0.0"));
        let old = old.unwrap();
        assert_eq!(old.version, "8.0.1");
        assert!(old.file("-windows.zip").is_some() && old.file("-android.apk").is_some());
        assert_eq!(old.file("-windows-update.zip"), None);
        assert_eq!(none.unwrap_err(), "that version isn't on GitHub");
    }
}
