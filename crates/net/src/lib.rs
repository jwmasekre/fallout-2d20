//! LAN play (2.6.0): a GM hosts one or more parties from their app; players
//! on the same network find them, join with the party's join code, pick (or
//! make) a player on the GM's database, and get that player's characters.
//!
//! * Discovery: a UDP broadcast to port 47620; hosts answer with what they
//!   host (party names, not codes).
//! * Requests: one JSON line per TCP connection to port 47621, one JSON line
//!   back.
//! * Characters travel whole, in the character file format. The GM's copy
//!   wins during a session: a player's changes are pushed as they happen,
//!   the GM's (damage, XP) come back on the next poll, and if both changed
//!   the GM's is kept. Changes a player makes offline (a level up between
//!   sessions) are offered to the GM, who accepts or rejects them.
//! * Both sides must run the same app version: characters refer to the
//!   catalog (perks, items) by id.

// a browser has no sockets
#[cfg(not(target_arch = "wasm32"))]
pub mod client;
#[cfg(not(target_arch = "wasm32"))]
pub mod protocol;
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
pub mod gm_sync;
pub mod merge;
pub mod player_sync;
mod run;
mod shop;
#[cfg(not(target_arch = "wasm32"))]
pub mod updates;
pub mod web;
// the GM's app is on a computer
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub mod web_sync;

use std::collections::HashMap;
use std::sync::Mutex;

#[cfg(not(target_arch = "wasm32"))]
pub use client::{ask_address, discover, trade_line, Found, Session};
#[cfg(not(target_arch = "wasm32"))]
pub use protocol::*;
#[cfg(not(target_arch = "wasm32"))]
pub use server::{faction_view, settlement_view, settlement_views, Host, HostState, OfferState};
pub use shop::*;

#[cfg(not(target_arch = "wasm32"))]
/// This computer's address on the local network, as players would type it
/// (the one used to reach other networks; nothing is sent).
pub fn local_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

/// This app's version; host and players must match.
pub fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "8.0.2" as numbers, to see which of two is newer.
pub fn version_number(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(a), Some(b), Some(c), None) => Some((a?, b?, c?)),
        _ => None,
    }
}

/// What a player is told when their version isn't the host's: which each has,
/// and who has to update. `None` when they're the same.
pub fn mismatch(host: &str, player: &str) -> Option<String> {
    if host == player {
        return None;
    }
    // the other side's can be any text
    let short = |t: &str| t.chars().filter(|c| !c.is_control()).take(20).collect::<String>();
    let has = format!("the host has version {}, you have version {}", short(host), short(player));
    Some(match (version_number(host), version_number(player)) {
        (Some(h), Some(p)) if h > p => format!("{has}: update this app to {host} to join"),
        (Some(h), Some(p)) if h < p => format!("{has}: the GM has to update to {player} before you can join"),
        _ => format!("{has}: both need the same version"),
    })
}

// Characters changed by syncing, so open pages can reload them.
static CHANGED: Mutex<Option<(u64, HashMap<String, u64>)>> = Mutex::new(None);

/// Stands for the GM's own items, in `mark_changed`: there are new ones (8.17.0).
pub const ITEMS: &str = "own items";
/// And for their own NPCs in the codex (8.20.0).
pub const NPCS: &str = "own npcs";
/// And for their loot and encounter tables (8.21.0).
pub const TABLES: &str = "own tables";
/// And for their vehicle models and mods (8.22.0).
pub const MODELS: &str = "own vehicle models";
/// And there are other players or parties, or other names for them (8.24.0).
pub const OWNERS: &str = "players and parties";

/// Note that a character was changed by the other side.
pub fn mark_changed(id: &str) {
    let mut guard = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    let (gen, map) = guard.get_or_insert_with(|| (0, HashMap::new()));
    *gen += 1;
    map.insert(id.to_string(), *gen);
}

/// The party plays with other rules now: that goes for every sheet, too.
pub(crate) async fn mark_party(db: &fallout_db::Db, party: &str) -> Result<(), fallout_db::DbError> {
    mark_changed(party);
    db.list_characters().await?.iter().filter(|c| c.party_id == party).for_each(|c| mark_changed(&c.id));
    Ok(())
}

/// Goes up each time a character is changed by syncing.
pub fn generation() -> u64 {
    CHANGED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(g, _)| *g).unwrap_or(0)
}

/// Was this character changed by syncing after generation `since`?
pub fn changed_after(id: &str, since: u64) -> bool {
    CHANGED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|(_, m)| m.get(id).copied())
        .is_some_and(|g| g > since)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_has_to_update() {
        assert_eq!(mismatch("8.0.2", "8.0.2"), None);
        assert_eq!(mismatch("8.0.10", "8.0.9").unwrap(), "the host has version 8.0.10, you have version 8.0.9: update this app to 8.0.10 to join");
        assert_eq!(mismatch("8.0.1", "8.0.2").unwrap(), "the host has version 8.0.1, you have version 8.0.2: the GM has to update to 8.0.2 before you can join");
        assert!(mismatch(&"9".repeat(500), "8.0.2").unwrap().len() < 120);
        for odd in ["", "8.0", "8.0.2.1", "+8.0.2", "8.0.x", "v8.0.2"] {
            assert_eq!(version_number(odd), None, "{odd}");
        }
    }

    #[test]
    fn change_marks() {
        let g = generation();
        mark_changed("a");
        assert!(changed_after("a", g));
        assert!(!changed_after("a", generation()));
        assert!(!changed_after("b", g));
    }
}
