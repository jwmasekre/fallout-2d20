//! A store as players see it, and what they ask for there (3.7.0): on the LAN,
//! on the web, and for the GM in either app.

use std::time::Instant;

use fallout_core::store::{Goods, Stock};
use fallout_db::Store;
use serde::{Deserialize, Serialize};

/// A store the GM has opened to the players (3.7.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopView {
    pub id: String,
    pub name: String,
    pub keeper: String,
    /// "weapons and ammo, shop"
    pub about: String,
    pub caps: i64,
    /// Purchases go through without the GM.
    pub free: bool,
    pub lines: Vec<ShopLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopLine {
    /// `Stock::key`
    pub key: String,
    pub kind: String,
    pub item: Option<i64>,
    pub name: String,
    pub rarity: Option<i64>,
    pub quantity: u32,
    pub price: i64,
}

/// A trade a player asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeStatus {
    pub id: u64,
    pub store: String,
    pub character: String,
    /// "2 Stimpak for Pipe Gun"
    pub summary: String,
    /// "pending", "approved" or "declined"
    pub state: String,
    /// What was paid; below 0, what they got.
    pub caps: i64,
    /// From the GM.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeState {
    Pending,
    Approved,
    Declined,
}

impl TradeState {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            TradeState::Pending => "pending",
            TradeState::Approved => "approved",
            TradeState::Declined => "declined",
        }
    }
}

/// A trade a player asked for (3.7.0). Goods by `Stock::key`.
#[derive(Debug, Clone)]
pub struct Trade {
    pub id: u64,
    pub party_id: String,
    pub store_id: String,
    pub store: String,
    pub character_id: String,
    pub character: String,
    pub player_id: String,
    pub player: String,
    pub buy: Vec<(String, u32)>,
    pub sell: Vec<(String, u32)>,
    /// From the player.
    pub note: String,
    pub summary: String,
    pub state: TradeState,
    pub caps: i64,
    /// From the GM.
    pub message: String,
    pub decided: Option<Instant>,
}

impl Trade {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn status(&self) -> TradeStatus {
        TradeStatus {
            id: self.id,
            store: self.store.clone(),
            character: self.character.clone(),
            summary: self.summary.clone(),
            state: self.state.as_str().into(),
            caps: self.caps,
            message: self.message.clone(),
        }
    }
}

/// How a store looks to the players: no sold out goods.
pub fn shop_view(store: &Store, goods: &Goods) -> ShopView {
    ShopView {
        id: store.id.clone(),
        name: store.name.clone(),
        keeper: store.keeper.clone(),
        about: format!("{}, {}", store.kind.name(), store.size.name(store.kind)),
        caps: store.caps,
        free: store.free,
        lines: store
            .stock
            .iter()
            .filter(|s| s.quantity > 0)
            .map(|s| ShopLine {
                key: s.key(),
                kind: s.kind.clone(),
                item: s.item,
                name: goods.stock_name(s),
                rarity: goods.of(s).and_then(|g| g.rarity),
                quantity: s.quantity,
                price: goods.price(s, store.price_percent),
            })
            .collect(),
    }
}

/// "2 Stimpak, .38 x10 for Pipe Gun"
pub fn trade_summary(stock: &[Stock], owned: &[Stock], goods: &Goods, buy: &[(String, u32)], sell: &[(String, u32)]) -> String {
    let list = |from: &[Stock], want: &[(String, u32)]| {
        want.iter()
            .filter_map(|(key, n)| from.iter().find(|s| s.key() == *key).map(|s| (goods.stock_name(s), *n)))
            .map(|(name, n)| if n > 1 { format!("{name} x{n}") } else { name })
            .collect::<Vec<_>>()
            .join(", ")
    };
    match (list(stock, buy), list(owned, sell)) {
        (b, s) if s.is_empty() => format!("buy {b}"),
        (b, s) if b.is_empty() => format!("sell {s}"),
        (b, s) => format!("buy {b}; sell {s}"),
    }
}

/// "the GM approved Old Faithful: \"have fun\""
pub fn request_line(q: &fallout_db::ItemRequest) -> String {
    let word = if q.answer.is_empty() { String::new() } else { format!(": \"{}\"", q.answer) };
    format!("the GM {} {}{word}", q.state.word(), q.draft.name.trim())
}
