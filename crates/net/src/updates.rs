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
    /// Names and addresses.
    files: Vec<(String, String)>,
}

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
        let files = answer.assets.into_iter().map(|a| (a.name, a.browser_download_url)).filter(|(_, url)| url.starts_with(&own)).collect();
        Ok(Release { version, page, files })
    }

    pub fn newer_than(&self, version: &str) -> bool {
        version_number(&self.version) > version_number(version)
    }

    /// The address of the file whose name ends like this.
    pub fn file(&self, end: &str) -> Option<&str> {
        self.files.iter().find(|(name, _)| name.ends_with(end)).map(|(_, url)| url.as_str())
    }
}

/// The page to download a version from. `None` when that isn't a version (it
/// may come from another computer).
pub fn page(version: &str) -> Option<String> {
    let (a, b, c) = version_number(version)?;
    Some(format!("{SITE}/tag/v{a}.{b}.{c}"))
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
