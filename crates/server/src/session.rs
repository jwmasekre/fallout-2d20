//! Who is asking: the session cookie, and the accounts it stands for.

use std::net::{IpAddr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use fallout_net::web::Palette;
use sqlx::Row;

use crate::config::Config;
use crate::store::now;
use crate::{secrets, Answer, App, Error, Shared};

const DAY: i64 = 24 * 60 * 60;
/// Signed out after this long without a visit, or this long in any case.
const IDLE: i64 = 30 * DAY;
const LONGEST: i64 = 180 * DAY;

#[derive(Debug, Clone)]
pub struct User {
    pub id: String,
    pub username: Option<String>,
    pub google_email: Option<String>,
    pub has_password: bool,
    pub has_google: bool,
    pub gm: bool,
    pub player_id: Option<String>,
    pub theme: Option<String>,
    pub palette: Option<Palette>,
    /// May open the GM's sourcebook PDFs.
    pub books: bool,
    /// Of the session this request came with.
    pub session: String,
}

impl User {
    pub fn name(&self) -> String {
        self.username.clone().or_else(|| self.google_email.clone()).unwrap_or_else(|| "someone".into())
    }
}

impl User {
    /// For the others to see: not their Google address.
    pub fn signature(&self) -> String {
        self.username.clone().unwrap_or_else(|| if self.gm { "the GM".into() } else { "the player".into() })
    }
}

/// A signed-in GM.
pub struct Gm(pub User);

/// `__Host-` makes the browser refuse it from another subdomain or without
/// https.
fn full_name(config: &Config, name: &str) -> String {
    if config.secure() { format!("__Host-{name}") } else { name.to_string() }
}

pub fn read_cookie(config: &Config, headers: &HeaderMap, name: &str) -> Option<String> {
    let wanted = full_name(config, name);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == wanted)
        .map(|(_, v)| v.to_string())
}

/// Scripts can't read it, and other sites' requests don't carry it except when
/// following a link here. A `max_age` of 0 deletes it.
pub fn cookie(config: &Config, name: &str, value: &str, max_age: i64) -> (header::HeaderName, HeaderValue) {
    let secure = if config.secure() { "; Secure" } else { "" };
    let text = format!("{}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}", full_name(config, name));
    (header::SET_COOKIE, HeaderValue::from_str(&text).unwrap_or(HeaderValue::from_static("")))
}

pub const SESSION: &str = "session";

/// Signs them in; the cookie to answer with.
pub async fn begin(app: &App, user_id: &str) -> Answer<(header::HeaderName, HeaderValue)> {
    let token = secrets::token();
    sqlx::query("DELETE FROM sessions WHERE last_seen < ?1 OR created < ?2")
        .bind(now() - IDLE)
        .bind(now() - LONGEST)
        .execute(&app.accounts)
        .await?;
    sqlx::query("INSERT INTO sessions (token_hash, user_id, created, last_seen) VALUES (?1, ?2, ?3, ?3)")
        .bind(secrets::hash(&token))
        .bind(user_id)
        .bind(now())
        .execute(&app.accounts)
        .await?;
    Ok(cookie(&app.config, SESSION, &token, LONGEST))
}

pub async fn find(app: &App, headers: &HeaderMap) -> Answer<Option<User>> {
    let Some(token) = read_cookie(&app.config, headers, SESSION) else { return Ok(None) };
    let session = secrets::hash(&token);
    let row = sqlx::query(
        "SELECT u.*, s.last_seen AS seen FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = ?1 AND s.last_seen >= ?2 AND s.created >= ?3 AND u.disabled = 0",
    )
    .bind(&session)
    .bind(now() - IDLE)
    .bind(now() - LONGEST)
    .fetch_optional(&app.accounts)
    .await?;
    let Some(row) = row else { return Ok(None) };
    // an open page of someone who has signed out since, in a browser where
    // another person signed in: it must not take their answers for its own
    if headers.get("x-account").is_some_and(|a| a.as_bytes() != row.try_get::<String, _>("id").unwrap_or_default().as_bytes()) {
        return Ok(None);
    }
    if row.try_get::<i64, _>("seen")? < now() - 60 * 60 {
        sqlx::query("UPDATE sessions SET last_seen = ?1 WHERE token_hash = ?2").bind(now()).bind(&session).execute(&app.accounts).await?;
    }
    Ok(Some(User {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        google_email: row.try_get("google_email")?,
        has_password: row.try_get::<Option<String>, _>("password_hash")?.is_some(),
        has_google: row.try_get::<Option<String>, _>("google_sub")?.is_some(),
        gm: row.try_get::<String, _>("role")? == "gm",
        player_id: row.try_get("player_id")?,
        theme: row.try_get("theme")?,
        palette: row.try_get::<Option<String>, _>("palette")?.and_then(|p| serde_json::from_str(&p).ok()),
        books: row.try_get::<String, _>("role")? == "gm" || row.try_get("books")?,
        session,
    }))
}

impl FromRequestParts<Shared> for User {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<User, Error> {
        find(app, &parts.headers).await?.ok_or_else(|| Error(StatusCode::UNAUTHORIZED, "sign in first".into()))
    }
}

impl FromRequestParts<Shared> for Gm {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Gm, Error> {
        let user = User::from_request_parts(parts, app).await?;
        if !user.gm {
            return Err(Error(StatusCode::FORBIDDEN, "only a GM can do that".into()));
        }
        Ok(Gm(user))
    }
}

/// The visitor's address, for counting failed tries. None when it's only known
/// to be some proxy's.
pub struct Visitor(pub Option<IpAddr>);

impl FromRequestParts<Shared> for Visitor {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Visitor, Error> {
        if let Some(name) = &app.config.ip_header {
            // the last one is the proxy's own word
            let last = parts.headers.get_all(name.as_str()).iter().next_back().and_then(|v| v.to_str().ok());
            return Ok(Visitor(last.and_then(|v| v.rsplit(',').next()?.trim().parse().ok())));
        }
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_canonical());
        Ok(Visitor(peer.filter(|ip| match ip {
            IpAddr::V4(ip) => !ip.is_loopback() && !ip.is_private(),
            IpAddr::V6(ip) => !ip.is_loopback() && !ip.is_unique_local(),
        })))
    }
}
