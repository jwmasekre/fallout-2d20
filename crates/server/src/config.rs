//! Settings, from environment variables (docs/web.md).

use std::path::PathBuf;

use url::Url;

#[derive(Debug, Clone)]
pub struct Google {
    pub client_id: String,
    pub client_secret: String,
    /// Google's own, except in the tests.
    pub auth_url: String,
    pub token_url: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// Where `game.db`, `accounts.db` and `backups` are. A local disk: SQLite
    /// files break on a network share.
    pub data: PathBuf,
    /// The GM's sourcebook PDFs, if there are any (8.25.0). Only read.
    pub books: PathBuf,
    /// The built pages.
    pub web: PathBuf,
    pub listen: String,
    /// The address in the players' browsers, such as `https://fallout.example.org`.
    pub public_url: Url,
    pub google: Option<Google>,
    /// The header a proxy puts the visitor's address in. Only set it when every
    /// request comes through that proxy: anyone else can write what they like.
    pub ip_header: Option<String>,
    pub source_url: String,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Result<Config, String> {
        let public_url = check_url(&var("FALLOUT_URL").ok_or("set FALLOUT_URL to the site's address, such as https://fallout.example.org")?)?;
        let google = match (var("GOOGLE_CLIENT_ID"), var("GOOGLE_CLIENT_SECRET")) {
            (Some(client_id), Some(client_secret)) => Some(Google {
                client_id,
                client_secret,
                auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
                token_url: "https://oauth2.googleapis.com/token".into(),
            }),
            (None, None) => None,
            _ => return Err("set both GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET, or neither".into()),
        };
        let data = PathBuf::from(var("FALLOUT_DATA").unwrap_or_else(|| "data".into()));
        Ok(Config {
            books: var("FALLOUT_BOOKS").map_or_else(|| data.join("books"), PathBuf::from),
            data,
            web: var("FALLOUT_WEB").unwrap_or_else(|| "web".into()).into(),
            listen: var("FALLOUT_LISTEN").unwrap_or_else(|| "127.0.0.1:8420".into()),
            public_url,
            google,
            ip_header: var("FALLOUT_IP_HEADER").map(|h| h.to_lowercase()),
            source_url: var("FALLOUT_SOURCE_URL").unwrap_or_else(|| "https://github.com/jwmasekre/fallout-2d20".into()),
        })
    }

    pub fn secure(&self) -> bool {
        self.public_url.scheme() == "https"
    }

    /// `https://fallout.example.org`, as browsers send it in `Origin`.
    pub fn origin(&self) -> String {
        self.public_url.origin().ascii_serialization()
    }
}

/// Passwords don't go over plain http, except to this same computer.
pub fn check_url(text: &str) -> Result<Url, String> {
    let url = Url::parse(text).map_err(|e| format!("FALLOUT_URL: {e}"))?;
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("FALLOUT_URL should be only the address, such as https://fallout.example.org".into());
    }
    match url.scheme() {
        "https" => Ok(url),
        "http" if matches!(url.host_str(), Some("localhost" | "127.0.0.1")) => Ok(url),
        _ => Err("FALLOUT_URL has to start with https:// (http only works for localhost)".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::check_url;

    #[test]
    fn plain_http_only_for_this_computer() {
        assert!(check_url("https://fallout.example.org").is_ok());
        assert!(check_url("http://localhost:8420").is_ok());
        assert!(check_url("http://fallout.example.org").is_err());
        assert!(check_url("http://localhost.example.org").is_err());
        assert!(check_url("https://example.org/fallout").is_err());
    }
}
