//! Passwords, tokens and slowing down guesses.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng, RngCore};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

/// 256 random bits, for a link, a cookie or a key.
pub fn token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What is kept of a token. It's random already, so it needs no salt or slow
/// hash.
pub fn hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

pub const PASSWORD_MIN: usize = 10;
const PASSWORD_MAX: usize = 200;

pub fn password_problem(password: &str, username: &str) -> Option<&'static str> {
    if password.chars().count() < PASSWORD_MIN {
        return Some("the password needs at least 10 characters");
    }
    if password.len() > PASSWORD_MAX {
        return Some("that password is too long");
    }
    if password.to_lowercase() == username.to_lowercase() {
        return Some("the password can't be your username");
    }
    None
}

/// Each hash takes ~20 MB and some time: only a few at once.
static HASHING: Semaphore = Semaphore::const_new(2);

pub async fn hash_password(password: String) -> Result<String, String> {
    let _turn = HASHING.acquire().await.map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Without a stored hash it takes as long, so nobody can tell from the time
/// whether a username exists.
pub async fn password_matches(password: String, stored: Option<String>) -> bool {
    if password.len() > PASSWORD_MAX {
        return false;
    }
    let Some(stored) = stored else {
        let _ = hash_password(password).await;
        return false;
    };
    let Ok(_turn) = HASHING.acquire().await else { return false };
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
    })
    .await
    .unwrap_or(false)
}

/// Failed tries, by whatever they're counted for.
#[derive(Default)]
pub struct Throttle(Mutex<HashMap<String, (u32, Instant)>>);

const WINDOW: Duration = Duration::from_secs(15 * 60);

impl Throttle {
    pub fn blocked(&self, key: &str, limit: u32) -> bool {
        let map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        map.get(key).is_some_and(|(n, since)| *n >= limit && since.elapsed() < WINDOW)
    }

    pub fn failed(&self, key: &str) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 10_000 {
            map.retain(|_, (_, since)| since.elapsed() < WINDOW);
        }
        let entry = map.entry(key.to_string()).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= WINDOW {
            *entry = (0, Instant::now());
        }
        entry.0 += 1;
    }

    /// That one wasn't a failure after all.
    pub fn take_back(&self, key: &str) {
        if let Some(entry) = self.0.lock().unwrap_or_else(|e| e.into_inner()).get_mut(key) {
            entry.0 = entry.0.saturating_sub(1);
        }
    }

    pub fn clear(&self, key: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn passwords_are_hashed_and_checked() {
        let h = hash_password("war never changes".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(password_matches("war never changes".into(), Some(h.clone())).await);
        assert!(!password_matches("war always changes".into(), Some(h)).await);
        assert!(!password_matches("war never changes".into(), None).await);
        assert!(password_problem("short", "x").is_some());
        assert!(password_problem("LoneWanderer", "lonewanderer").is_some());
        assert!(password_problem("war never changes", "x").is_none());
    }

    #[test]
    fn guesses_run_out() {
        let t = Throttle::default();
        for _ in 0..5 {
            assert!(!t.blocked("a", 5));
            t.failed("a");
        }
        assert!(t.blocked("a", 5) && !t.blocked("b", 5));
        t.clear("a");
        assert!(!t.blocked("a", 5));
        assert_ne!(token(), token());
    }
}
