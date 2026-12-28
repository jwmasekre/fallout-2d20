//! Signing in with a password, accepting an invite, and one's own account.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use fallout_net::web::{Account, Me, Palette};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::session::{self, User, Visitor};
use crate::store::now;
use crate::{bad, secrets, Answer, App, Error, Shared};

impl From<User> for Account {
    fn from(u: User) -> Account {
        Account {
            name: u.name(),
            id: u.id,
            username: u.username,
            google: u.has_google.then(|| u.google_email.unwrap_or_default()),
            password: u.has_password,
            gm: u.gm,
            player_id: u.player_id,
            theme: u.theme,
            palette: u.palette,
            books: u.books,
        }
    }
}

pub async fn me(State(app): State<Shared>, headers: HeaderMap) -> Answer<Json<Me>> {
    let user = session::find(&app, &headers).await?;
    Ok(Json(Me {
        user: user.map(Account::from),
        google: app.config.google.is_some(),
        ready: app.game.read().await.is_some(),
        version: env!("CARGO_PKG_VERSION").into(),
        source: app.config.source_url.clone(),
    }))
}

#[derive(Deserialize)]
pub struct Login {
    username: String,
    password: String,
}

/// Wrong tries in 15 minutes: at one name from one address, from one address,
/// and at one name from anywhere (high, or anyone could lock a player out).
const TRIES: [u32; 3] = [6, 30, 100];

pub async fn login(State(app): State<Shared>, Visitor(ip): Visitor, Json(l): Json<Login>) -> Answer<impl IntoResponse> {
    let username = l.username.trim().to_lowercase();
    if username.len() > 100 {
        return Err(bad("that username is too long"));
    }
    let from = ip.map(|ip| ip.to_string());
    let mut keys = vec![(format!("{}|{username}", from.as_deref().unwrap_or("?")), if from.is_some() { TRIES[0] } else { TRIES[1] })];
    keys.push((format!("name|{username}"), TRIES[2]));
    if let Some(from) = &from {
        keys.push((format!("from|{from}"), TRIES[1]));
    }
    if keys.iter().any(|(k, limit)| app.throttle.blocked(k, *limit)) {
        return Err(Error(StatusCode::TOO_MANY_REQUESTS, "too many wrong tries: wait 15 minutes".into()));
    }
    // counted before checking, so many at once don't get through together
    keys.iter().for_each(|(k, _)| app.throttle.failed(k));
    let row = sqlx::query("SELECT id, password_hash FROM users WHERE username = ?1 AND disabled = 0")
        .bind(&username)
        .fetch_optional(&app.accounts)
        .await?;
    let (id, stored): (Option<String>, Option<String>) = match row {
        Some(r) => (r.try_get("id")?, r.try_get("password_hash")?),
        None => (None, None),
    };
    let right = secrets::password_matches(l.password, stored).await;
    let Some(id) = id.filter(|_| right) else {
        return Err(Error(StatusCode::UNAUTHORIZED, "wrong username or password".into()));
    };
    app.throttle.clear(&keys[0].0);
    // or signing in to one's own account would buy more guesses at others
    keys[1..].iter().for_each(|(k, _)| app.throttle.take_back(k));
    Ok(([session::begin(&app, &id).await?], Json(json!({}))))
}

pub async fn logout(State(app): State<Shared>, user: User) -> Answer<impl IntoResponse> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?1").bind(&user.session).execute(&app.accounts).await?;
    Ok(([session::cookie(&app.config, session::SESSION, "", 0)], Json(json!({}))))
}

// ------------------------------------------------------------------ invites

pub struct Invite {
    pub reset: bool,
    pub role: String,
    pub player_id: Option<String>,
    pub party_id: Option<String>,
    pub user_id: Option<String>,
}

fn used_up() -> Error {
    Error(StatusCode::NOT_FOUND, "that link has been used or has expired: ask your GM for a new one".into())
}

pub async fn find_invite(app: &App, token_hash: &str) -> Answer<Invite> {
    let row = sqlx::query("SELECT * FROM invites WHERE token_hash = ?1 AND expires > ?2")
        .bind(token_hash)
        .bind(now())
        .fetch_optional(&app.accounts)
        .await?
        .ok_or_else(used_up)?;
    Ok(Invite {
        reset: row.try_get::<String, _>("kind")? == "reset",
        role: row.try_get("role")?,
        player_id: row.try_get("player_id")?,
        party_id: row.try_get("party_id")?,
        user_id: row.try_get("user_id")?,
    })
}

#[derive(Deserialize)]
pub struct Token {
    token: String,
}

#[derive(Serialize)]
pub struct InviteView {
    reset: bool,
    gm: bool,
    /// Whose characters they'll get.
    player: Option<String>,
    username: Option<String>,
}

pub async fn look_at_invite(State(app): State<Shared>, Json(t): Json<Token>) -> Answer<Json<InviteView>> {
    let invite = find_invite(&app, &secrets::hash(&t.token)).await?;
    let mut player = None;
    if let Some(id) = &invite.player_id {
        player = app.game().await?.load_players().await?.into_iter().find(|p| p.id == *id).map(|p| p.username);
    }
    let mut username = None;
    if let Some(id) = &invite.user_id {
        username = sqlx::query_scalar::<_, Option<String>>("SELECT username FROM users WHERE id = ?1")
            .bind(id)
            .fetch_optional(&app.accounts)
            .await?
            .flatten();
    }
    Ok(Json(InviteView { reset: invite.reset, gm: invite.role == "gm", player, username }))
}

pub fn username_problem(name: &str) -> Option<&'static str> {
    if !(2..=32).contains(&name.chars().count()) {
        return Some("a username has 2 to 32 characters");
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Some("a username has only letters, numbers, dots, dashes and underscores");
    }
    None
}

/// How the new account will sign in.
pub enum Way {
    Password { username: String, hash: String },
    Google { sub: String, email: String },
}

/// Uses up an invite and makes the account; its id. All or nothing.
pub async fn use_invite(app: &App, token_hash: &str, way: Way) -> Answer<String> {
    let invite = find_invite(app, token_hash).await?;
    if invite.reset {
        return Err(used_up());
    }
    let mut tx = app.accounts.begin().await?;
    // first: of two at once, one finds it gone
    let used = sqlx::query("DELETE FROM invites WHERE token_hash = ?1").bind(token_hash).execute(&mut *tx).await?;
    if used.rows_affected() == 0 {
        return Err(used_up());
    }
    let id = fallout_db::new_id();
    let (username, hash, sub, email) = match way {
        Way::Password { username, hash } => (Some(username), Some(hash), None, None),
        Way::Google { sub, email } => (None, None, Some(sub), Some(email)),
    };
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, google_sub, google_email, role, player_id, created) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(&id)
    .bind(username)
    .bind(hash)
    .bind(sub)
    .bind(email)
    .bind(&invite.role)
    .bind(&invite.player_id)
    .bind(now())
    .execute(&mut *tx)
    .await
    .map_err(taken)?;
    if let Some(party) = &invite.party_id {
        sqlx::query("INSERT INTO user_parties (user_id, party_id) VALUES (?1, ?2)").bind(&id).bind(party).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(id)
}

/// Which of the things only one account can have was taken.
pub fn taken(e: sqlx::Error) -> Error {
    let text = e.to_string();
    for (column, what) in [
        ("users.username", "that username is taken"),
        ("users.google_sub", "that Google account is already used by another account here"),
        ("users.player_id", "that player already has an account"),
    ] {
        if text.contains("UNIQUE") && text.contains(column) {
            return Error(StatusCode::CONFLICT, what.into());
        }
    }
    e.into()
}

#[derive(Deserialize)]
pub struct Accept {
    token: String,
    #[serde(default)]
    username: String,
    password: String,
}

pub async fn accept_invite(State(app): State<Shared>, Json(a): Json<Accept>) -> Answer<impl IntoResponse> {
    let token_hash = secrets::hash(&a.token);
    // before the slow hash
    let invite = find_invite(&app, &token_hash).await?;
    let username = a.username.trim().to_string();
    if let Some(problem) = secrets::password_problem(&a.password, &username) {
        return Err(bad(problem));
    }
    let id = if let (true, Some(user_id)) = (invite.reset, invite.user_id) {
        let hash = secrets::hash_password(a.password).await.map_err(crate::broken)?;
        let mut tx = app.accounts.begin().await?;
        let used = sqlx::query("DELETE FROM invites WHERE token_hash = ?1").bind(&token_hash).execute(&mut *tx).await?;
        if used.rows_affected() == 0 {
            return Err(used_up());
        }
        // an account made with Google has no username yet
        let named: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = ?1").bind(&user_id).fetch_one(&mut *tx).await?;
        if named.is_none() {
            if let Some(problem) = username_problem(&username) {
                return Err(bad(problem));
            }
            sqlx::query("UPDATE users SET username = ?1 WHERE id = ?2").bind(&username).bind(&user_id).execute(&mut *tx).await.map_err(taken)?;
        }
        sqlx::query("UPDATE users SET password_hash = ?1 WHERE id = ?2").bind(hash).bind(&user_id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1").bind(&user_id).execute(&mut *tx).await?;
        tx.commit().await?;
        user_id
    } else {
        if let Some(problem) = username_problem(&username) {
            return Err(bad(problem));
        }
        let hash = secrets::hash_password(a.password).await.map_err(crate::broken)?;
        use_invite(&app, &token_hash, Way::Password { username, hash }).await?
    };
    Ok(([session::begin(&app, &id).await?], Json(json!({}))))
}

// -------------------------------------------------------------- one's own

#[derive(Deserialize)]
pub struct NewPassword {
    #[serde(default)]
    current: String,
    #[serde(default)]
    username: String,
    new: String,
}

pub async fn change_password(State(app): State<Shared>, user: User, Json(p): Json<NewPassword>) -> Answer<Json<serde_json::Value>> {
    let key = format!("password|{}", user.id);
    if app.throttle.blocked(&key, TRIES[0]) {
        return Err(Error(StatusCode::TOO_MANY_REQUESTS, "too many wrong tries: wait 15 minutes".into()));
    }
    if user.has_password {
        let stored: Option<String> = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?1").bind(&user.id).fetch_one(&app.accounts).await?;
        app.throttle.failed(&key);
        if !secrets::password_matches(p.current, stored).await {
            return Err(Error(StatusCode::FORBIDDEN, "that isn't your current password".into()));
        }
        app.throttle.clear(&key);
    }
    let username = user.username.clone().unwrap_or_else(|| p.username.trim().to_string());
    if let Some(problem) = username_problem(&username).or(secrets::password_problem(&p.new, &username)) {
        return Err(bad(problem));
    }
    let hash = secrets::hash_password(p.new).await.map_err(crate::broken)?;
    sqlx::query("UPDATE users SET username = ?1, password_hash = ?2 WHERE id = ?3")
        .bind(&username)
        .bind(hash)
        .bind(&user.id)
        .execute(&app.accounts)
        .await
        .map_err(taken)?;
    // whoever knew the old one is out
    sign_out_others(State(app), user).await
}

/// The desktop app's. The pages have their colors (`web/src/app.css`), and
/// those of "custom" are kept with the account.
pub const THEMES: [&str; 6] = ["custom", "capital", "mojave", "commonwealth", "nuclear winter", "nuclear shadow"];

#[derive(Deserialize)]
pub struct Theme {
    theme: String,
    palette: Option<Palette>,
}

pub async fn set_theme(State(app): State<Shared>, user: User, Json(t): Json<Theme>) -> Answer<Json<serde_json::Value>> {
    if !THEMES.contains(&t.theme.as_str()) {
        return Err(bad("there's no such theme"));
    }
    if t.theme == "custom" && t.palette.or(user.palette).is_none() {
        return Err(bad("which colors?"));
    }
    let palette = t.palette.map(|p| serde_json::to_string(&p)).transpose().map_err(crate::broken)?;
    sqlx::query("UPDATE users SET theme = ?1, palette = COALESCE(?2, palette) WHERE id = ?3").bind(&t.theme).bind(palette).bind(&user.id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

pub async fn sign_out_others(State(app): State<Shared>, user: User) -> Answer<Json<serde_json::Value>> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND token_hash <> ?2")
        .bind(&user.id)
        .bind(&user.session)
        .execute(&app.accounts)
        .await?;
    Ok(Json(json!({})))
}

pub async fn remove_google(State(app): State<Shared>, user: User) -> Answer<Json<serde_json::Value>> {
    if !user.has_password {
        return Err(bad("set a password first, or you couldn't sign in any more"));
    }
    sqlx::query("UPDATE users SET google_sub = NULL, google_email = NULL WHERE id = ?1").bind(&user.id).execute(&app.accounts).await?;
    Ok(Json(json!({})))
}

/// Without any GM there is nobody to invite one: a new link for the first, for
/// the server's log.
pub async fn first_gm_link(app: &App) -> Answer<Option<String>> {
    let gms: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'gm'").fetch_one(&app.accounts).await?;
    if gms > 0 {
        return Ok(None);
    }
    sqlx::query("DELETE FROM invites WHERE role = 'gm'").execute(&app.accounts).await?;
    Ok(Some(crate::gm::make_link(app, "invite", "gm", None, None, None).await?))
}
