//! Signing in with Google: OpenID Connect, code flow with PKCE.
//!
//! The identity token comes straight from Google over https, which is what
//! vouches for it (OpenID Connect Core 3.1.3.7), so its signature isn't
//! checked again. What it says is.

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use url::Url;

use crate::accounts::{find_invite, taken, use_invite, Way};
use crate::config::Google;
use crate::session;
use crate::store::now;
use crate::{bad, secrets, Answer, App, Error, Shared};

const COOKIE: &str = "google";
const TEN_MINUTES: i64 = 10 * 60;

fn return_address(app: &App) -> String {
    format!("{}/auth/google/callback", app.config.origin())
}

#[derive(Deserialize)]
pub struct Start {
    /// Accepting this invite.
    #[serde(default)]
    invite: Option<String>,
    /// Adding Google to the account that's signed in.
    #[serde(default)]
    add: bool,
}

/// Where to send the browser. The cookie ties the answer to this browser.
pub async fn start(State(app): State<Shared>, headers: HeaderMap, Json(s): Json<Start>) -> Answer<impl IntoResponse> {
    let google = app.config.google.as_ref().ok_or_else(|| bad("signing in with Google isn't set up here"))?;
    let invite_hash = s.invite.as_deref().map(secrets::hash);
    if let Some(hash) = &invite_hash {
        if find_invite(&app, hash).await?.reset {
            return Err(bad("that link is for setting a password"));
        }
    }
    let user_id = match s.add {
        true => Some(session::find(&app, &headers).await?.ok_or_else(|| bad("sign in first"))?.id),
        false => None,
    };
    let (state, nonce, verifier) = (secrets::token(), secrets::token(), secrets::token());
    sqlx::query("DELETE FROM google_attempts WHERE expires < ?1").bind(now()).execute(&app.accounts).await?;
    sqlx::query("INSERT INTO google_attempts (state_hash, nonce, verifier, invite_hash, user_id, expires) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
        .bind(secrets::hash(&state))
        .bind(&nonce)
        .bind(&verifier)
        .bind(invite_hash)
        .bind(user_id)
        .bind(now() + TEN_MINUTES)
        .execute(&app.accounts)
        .await?;
    let url = Url::parse_with_params(
        &google.auth_url,
        [
            ("client_id", google.client_id.as_str()),
            ("redirect_uri", &return_address(&app)),
            ("response_type", "code"),
            ("scope", "openid email"),
            ("state", &state),
            ("nonce", &nonce),
            // the S256 of RFC 7636 is what `hash` does
            ("code_challenge", &secrets::hash(&verifier)),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ],
    )
    .map_err(crate::broken)?;
    Ok(([session::cookie(&app.config, COOKIE, &state, TEN_MINUTES)], Json(json!({ "url": url.as_str() }))))
}

#[derive(Deserialize)]
pub struct Back {
    #[serde(default)]
    state: String,
    #[serde(default)]
    code: String,
}

/// Back from Google. Problems go to the sign-in page as one of a few words,
/// so a made-up link can't put text on it.
pub async fn callback(State(app): State<Shared>, headers: HeaderMap, Query(b): Query<Back>) -> Response {
    let forget = session::cookie(&app.config, COOKIE, "", 0);
    match finish(&app, &headers, b).await {
        Ok((Some(cookie), to)) => (axum::response::AppendHeaders([forget, cookie]), Redirect::to(to)).into_response(),
        Ok((None, to)) => ([forget], Redirect::to(to)).into_response(),
        Err(word) => ([forget], Redirect::to(&format!("/signin?problem={word}"))).into_response(),
    }
}

type Done = (Option<(axum::http::HeaderName, axum::http::HeaderValue)>, &'static str);

fn failed(e: Error) -> &'static str {
    match e.0.as_u16() {
        404 => "invite",
        409 => "taken",
        _ => "google",
    }
}

async fn finish(app: &App, headers: &HeaderMap, b: Back) -> Result<Done, &'static str> {
    let google = app.config.google.as_ref().ok_or("google")?;
    let ours = session::read_cookie(&app.config, headers, COOKIE);
    if b.state.is_empty() || ours.as_deref() != Some(b.state.as_str()) {
        return Err("google");
    }
    let row = sqlx::query("DELETE FROM google_attempts WHERE state_hash = ?1 AND expires > ?2 RETURNING nonce, verifier, invite_hash, user_id")
        .bind(secrets::hash(&b.state))
        .bind(now())
        .fetch_optional(&app.accounts)
        .await
        .map_err(|e| failed(e.into()))?
        .ok_or("google")?;
    let get = |name: &str| row.try_get::<Option<String>, _>(name).ok().flatten();
    if b.code.is_empty() {
        // they pressed cancel
        return Err("cancelled");
    }
    let who = identity(app, google, &b.code, &get("verifier").ok_or("google")?, &get("nonce").ok_or("google")?).await.map_err(|e| {
        eprintln!("error: signing in with Google: {e}");
        "google"
    })?;
    if let Some(invite) = get("invite_hash") {
        let id = use_invite(app, &invite, Way::Google { sub: who.sub, email: who.email }).await.map_err(failed)?;
        return Ok((Some(session::begin(app, &id).await.map_err(failed)?), "/"));
    }
    if let Some(user_id) = get("user_id") {
        let user = session::find(app, headers).await.map_err(failed)?;
        if user.map(|u| u.id) != Some(user_id.clone()) {
            return Err("google");
        }
        sqlx::query("UPDATE users SET google_sub = ?1, google_email = ?2 WHERE id = ?3")
            .bind(&who.sub)
            .bind(&who.email)
            .bind(&user_id)
            .execute(&app.accounts)
            .await
            .map_err(|e| failed(taken(e)))?;
        return Ok((None, "/account"));
    }
    let id: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE google_sub = ?1 AND disabled = 0")
        .bind(&who.sub)
        .fetch_optional(&app.accounts)
        .await
        .map_err(|e| failed(e.into()))?;
    let id = id.ok_or("unknown")?;
    Ok((Some(session::begin(app, &id).await.map_err(failed)?), "/"))
}

struct Identity {
    sub: String,
    email: String,
}

async fn identity(app: &App, google: &Google, code: &str, verifier: &str, nonce: &str) -> Result<Identity, String> {
    let answer = app
        .http
        .post(&google.token_url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", &google.client_id),
            ("client_secret", &google.client_secret),
            ("redirect_uri", &return_address(app)),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if !answer.status().is_success() {
        return Err(format!("Google answered {}", answer.status()));
    }
    let answer: Value = answer.json().await.map_err(|e| e.without_url().to_string())?;
    let token = answer.get("id_token").and_then(Value::as_str).ok_or("no id_token in the answer")?;
    let claims = token.split('.').nth(1).and_then(|p| URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok()).ok_or("not a token")?;
    check(&serde_json::from_slice(&claims).map_err(|e| e.to_string())?, &google.client_id, nonce, now())
}

/// It has to be from Google, for this site, still good, and the answer to the
/// question this browser asked.
fn check(claims: &Value, client_id: &str, nonce: &str, now: i64) -> Result<Identity, String> {
    let text = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or_default();
    if !matches!(text("iss"), "https://accounts.google.com" | "accounts.google.com") {
        return Err("the token isn't from Google".into());
    }
    if text("aud") != client_id {
        return Err("the token is for another site".into());
    }
    if claims.get("exp").and_then(Value::as_i64).unwrap_or(0) <= now {
        return Err("the token has expired".into());
    }
    if text("nonce") != nonce {
        return Err("the token answers another request".into());
    }
    if text("sub").is_empty() {
        return Err("the token doesn't say who it is".into());
    }
    Ok(Identity { sub: text("sub").into(), email: text("email").into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_claim_is_checked() {
        let good = json!({"iss": "https://accounts.google.com", "aud": "me", "exp": 100, "nonce": "n", "sub": "7", "email": "a@b.c"});
        assert_eq!(check(&good, "me", "n", 50).unwrap().sub, "7");
        assert!(check(&good, "me", "n", 100).is_err());
        for (key, value) in [("iss", json!("https://evil.example")), ("aud", json!("other")), ("nonce", json!("x")), ("sub", json!("")), ("exp", json!("100"))] {
            let mut wrong = good.clone();
            wrong[key] = value;
            assert!(check(&wrong, "me", "n", 50).is_err(), "{key}");
        }
    }
}
