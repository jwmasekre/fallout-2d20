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
pub mod merge;
pub mod player_sync;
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
pub use server::{settlement_view, shop_view, Host, HostState, OfferState, Trade, TradeState};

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

// Characters changed by syncing, so open pages can reload them.
static CHANGED: Mutex<Option<(u64, HashMap<String, u64>)>> = Mutex::new(None);

/// Note that a character was changed by the other side.
pub fn mark_changed(id: &str) {
    let mut guard = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    let (gen, map) = guard.get_or_insert_with(|| (0, HashMap::new()));
    *gen += 1;
    map.insert(id.to_string(), *gen);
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
    fn change_marks() {
        let g = generation();
        mark_changed("a");
        assert!(changed_after("a", g));
        assert!(!changed_after("a", generation()));
        assert!(!changed_after("b", g));
    }
}
