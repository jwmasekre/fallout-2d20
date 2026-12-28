//! Trading with a store (3.7.0): the basket a player (or the GM for them)
//! fills, the GM's review with haggling, and the window that shows players'
//! requests over any page while hosting.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use eframe::egui;
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::store::{Goods, Stock};
use fallout_core::trade::{haggle, haggler, sell_value, sellables, settle};
use fallout_core::{CharacterRecord, Rng};
#[cfg(not(target_arch = "wasm32"))]
use fallout_db::Db;
use fallout_db::{Deal, Store};
#[cfg(not(target_arch = "wasm32"))]
use fallout_net::Host;
use fallout_net::{shop_view, ShopView, Trade};
#[cfg(not(target_arch = "wasm32"))]
use tokio::runtime::Runtime;

use crate::books;
use crate::dice_window::{list, test_dice};
use crate::scale::{px, px_ctx};
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);

/// Something a character could sell.
pub struct Owned {
    pub key: String,
    pub kind: String,
    pub item: Option<i64>,
    pub name: String,
    pub quantity: u32,
    /// The books' value of one.
    pub value: i64,
}

pub fn owned(record: &CharacterRecord, goods: &Goods) -> Vec<Owned> {
    let of = |s: &Stock| Owned {
        key: s.key(),
        kind: s.kind.clone(),
        item: s.item,
        name: goods.stock_name(s),
        quantity: s.quantity,
        value: goods.book_price(s),
    };
    let mut out: Vec<Owned> = sellables(record, goods).iter().map(of).collect();
    out.sort_by_key(|o| o.name.to_lowercase());
    out
}

/// What's picked to buy and to sell, by `Stock::key`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Basket {
    pub(crate) buy: BTreeMap<String, u32>,
    sell: BTreeMap<String, u32>,
}

fn picked(map: &BTreeMap<String, u32>) -> Vec<(String, u32)> {
    map.iter().filter(|(_, n)| **n > 0).map(|(k, n)| (k.clone(), *n)).collect()
}

impl Basket {
    pub fn is_empty(&self) -> bool {
        picked(&self.buy).is_empty() && picked(&self.sell).is_empty()
    }

    pub fn only_buys(&self) -> bool {
        picked(&self.sell).is_empty()
    }

    pub fn parts(&self) -> (Vec<(String, u32)>, Vec<(String, u32)>) {
        (picked(&self.buy), picked(&self.sell))
    }

    /// Nothing more than there is now.
    pub fn fit(&mut self, shop: &ShopView, owned: &[Owned]) {
        self.buy.retain(|k, n| {
            *n = (*n).min(shop.lines.iter().find(|l| l.key == *k).map(|l| l.quantity).unwrap_or(0));
            *n > 0
        });
        self.sell.retain(|k, n| {
            *n = (*n).min(owned.iter().find(|o| o.key == *k).map(|o| o.quantity).unwrap_or(0));
            *n > 0
        });
    }

    /// (price of what's bought, the books' value of what's sold)
    pub fn totals(&self, shop: &ShopView, owned: &[Owned]) -> (i64, i64) {
        let buy = self.buy.iter().filter_map(|(k, n)| shop.lines.iter().find(|l| l.key == *k).map(|l| l.price * i64::from(*n))).sum();
        let sell = self.sell.iter().filter_map(|(k, n)| owned.iter().find(|o| o.key == *k).map(|o| o.value * i64::from(*n))).sum();
        (buy, sell)
    }
}

/// "pays 45 caps", "gets 12 caps"
pub fn caps_text(caps: i64) -> String {
    match caps {
        0 => "no caps change hands".into(),
        n if n > 0 => format!("pays {n} caps"),
        n => format!("gets {} caps", -n),
    }
}

/// The sum in words, before haggling.
pub fn sum_text((buy, sell): (i64, i64)) -> String {
    let mut parts = Vec::new();
    if buy > 0 {
        parts.push(format!("buying for {buy}"));
    }
    if sell > 0 {
        parts.push(format!("selling for {} (a quarter of {sell})", sell_value(sell)));
    }
    parts.join(", ")
}

struct Row<'a> {
    key: &'a str,
    kind: &'a str,
    item: Option<i64>,
    name: &'a str,
    quantity: u32,
    about: String,
}

/// How many of a line, between - and +.
fn rows_ui<'a>(ui: &mut egui::Ui, rows: impl Iterator<Item = Row<'a>>, picks: &mut BTreeMap<String, u32>) {
    let mut any = false;
    for r in rows {
        any = true;
        ui.push_id(r.key, |ui| {
            ui.horizontal_wrapped(|ui| {
                let had = picks.get(r.key).copied().unwrap_or(0);
                let mut n = had;
                if ui.add_enabled(n > 0, egui::Button::new("-").small()).clicked() {
                    n -= 1;
                }
                ui.add(egui::DragValue::new(&mut n).range(0..=r.quantity));
                if ui.add_enabled(n < r.quantity, egui::Button::new("+").small()).clicked() {
                    n += 1;
                }
                if n != had {
                    picks.insert(r.key.to_string(), n);
                }
                let mut name = egui::RichText::new(r.name);
                if n > 0 {
                    name = name.strong();
                }
                let label = ui.label(name);
                if let Some(id) = r.item.filter(|_| r.kind != "materials") {
                    books::source(label, r.kind, id);
                }
                ui.weak(&r.about);
            });
        });
    }
    if !any {
        ui.weak("nothing");
    }
}

/// The store's goods and the character's things, to pick from.
pub fn basket_ui(ui: &mut egui::Ui, shop: &ShopView, mine: &[Owned], who: &str, basket: &mut Basket) {
    let goods = |ui: &mut egui::Ui, basket: &mut Basket| {
        ui.label(header(ui, &shop.name.to_uppercase()));
        let mut kinds: Vec<&str> = Vec::new();
        for l in &shop.lines {
            if !kinds.contains(&l.kind.as_str()) {
                kinds.push(&l.kind);
            }
        }
        if kinds.is_empty() {
            ui.weak("sold out");
        }
        for (kind, label) in crate::store_page::KINDS.iter().filter(|(k, _)| kinds.contains(k)) {
            ui.weak(*label);
            let mut lines: Vec<_> = shop.lines.iter().filter(|l| l.kind == *kind).collect();
            lines.sort_by_key(|l| l.name.to_lowercase());
            let rows = lines.into_iter().map(|l| Row {
                key: &l.key,
                kind: &l.kind,
                item: l.item,
                name: &l.name,
                quantity: l.quantity,
                about: if l.quantity > 1 { format!("{} caps, {} left", l.price, l.quantity) } else { format!("{} caps", l.price) },
            });
            rows_ui(ui, rows, &mut basket.buy);
        }
    };
    let things = |ui: &mut egui::Ui, basket: &mut Basket| {
        let whose = if who == "you" { "YOUR THINGS".to_string() } else { format!("{}'S THINGS", who.to_uppercase()) };
        ui.label(header(ui, &whose));
        ui.weak("a store pays a quarter of what they're worth; worn, installed, damaged and legendary things aren't listed");
        let rows = mine.iter().map(|o| Row {
            key: &o.key,
            kind: &o.kind,
            item: o.item,
            name: &o.name,
            quantity: o.quantity,
            about: if o.quantity > 1 { format!("worth {}, {} held", o.value, o.quantity) } else { format!("worth {}", o.value) },
        });
        rows_ui(ui, rows, &mut basket.sell);
    };
    let full = ui.available_width();
    if full >= px(ui, 720.0) {
        let w = (full - px(ui, 20.0)) / 2.0;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(w);
                goods(ui, basket);
            });
            ui.add_space(px(ui, 10.0));
            ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(w);
                things(ui, basket);
            });
        });
    } else {
        goods(ui, basket);
        ui.add_space(px(ui, 8.0));
        things(ui, basket);
    }
}

/// The GM's side of a trade: what's in it, haggling, and the last word.
pub struct Review {
    /// A player's request; `None` when the GM trades for a character.
    pub trade: Option<Trade>,
    pub store_id: String,
    pub character_id: String,
    who: String,
    caps: i64,
    shop: ShopView,
    mine: Vec<Owned>,
    pub basket: Basket,
    test: Test,
    trader: Test,
    master: bool,
    haggle: i64,
    collector: bool,
    /// The GM's own price, over the sum; below 0 the character gets it.
    own_price: Option<i64>,
    perks: Vec<&'static str>,
    ease: bool,
    count: u32,
    dice: Vec<u32>,
    trader_dice: Vec<u32>,
    pub message: String,
    pub error: Option<String>,
}

pub enum Answer {
    Approve(Deal),
    Decline,
    Close,
}

impl Review {
    pub fn new(trade: Option<Trade>, store: &Store, record: &CharacterRecord, goods: &Goods) -> Review {
        let them = haggler(record);
        let (shop, mine) = (shop_view(store, goods), owned(record, goods));
        let mut basket = Basket::default();
        if let Some(t) = &trade {
            basket.buy = t.buy.iter().cloned().collect();
            basket.sell = t.sell.iter().cloned().collect();
            basket.fit(&shop, &mine);
        }
        let test = |target: i64, critical: i64| Test {
            target: target.max(0) as u32,
            critical: critical.max(1) as u32,
            complication: 20,
            difficulty: 0,
        };
        Review {
            store_id: store.id.clone(),
            character_id: record.id.clone(),
            who: record.name.clone(),
            caps: record.caps,
            test: test(them.target, them.critical),
            trader: test(store.haggle_target, store.haggle_critical),
            master: store.master_trader,
            haggle: 0,
            own_price: None,
            collector: them.collector,
            perks: them.perks,
            ease: them.ease,
            count: 2,
            dice: Vec::new(),
            trader_dice: Vec::new(),
            message: String::new(),
            error: None,
            trade,
            shop,
            mine,
            basket,
        }
    }

    fn successes(&self) -> (u32, u32) {
        let trader = self.trader.result(&self.trader_dice).successes + u32::from(self.master);
        (self.test.result(&self.dice).successes, trader.saturating_sub(u32::from(self.ease)))
    }

    /// What the character pays.
    fn total(&self) -> i64 {
        if let Some(own) = self.own_price {
            return own;
        }
        let (buy, sell) = self.basket.totals(&self.shop, &self.mine);
        settle(buy - sell_value(sell), self.haggle, self.collector)
    }

    /// The goods to pick from, for the GM trading on a page.
    pub fn basket_ui(&mut self, ui: &mut egui::Ui) {
        basket_ui(ui, &self.shop, &self.mine, &self.who, &mut self.basket);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, rng: &mut Rng) -> Option<Answer> {
        let mut answer = None;
        if let Some(t) = &self.trade {
            ui.label(format!("{} ({}) at {}", t.character, t.player, t.store));
            if !t.note.is_empty() {
                ui.label(egui::RichText::new(format!("\"{}\"", t.note)).italics());
            }
        }
        ui.label(header(ui, "THE TRADE"));
        if self.basket.is_empty() {
            ui.weak("nothing in it yet");
        }
        let mut change: Option<(bool, String, u32)> = None;
        for (buying, map) in [(true, &self.basket.buy), (false, &self.basket.sell)] {
            for (key, n) in map.iter().filter(|(_, n)| **n > 0) {
                let (name, most, each) = if buying {
                    let Some(l) = self.shop.lines.iter().find(|l| l.key == *key) else { continue };
                    (&l.name, l.quantity, l.price)
                } else {
                    let Some(o) = self.mine.iter().find(|o| o.key == *key) else { continue };
                    (&o.name, o.quantity, o.value)
                };
                ui.push_id((buying, key), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("x").on_hover_text("leave it out").clicked() {
                            change = Some((buying, key.clone(), 0));
                        }
                        ui.weak(if buying { "buys" } else { "sells" });
                        let mut many = *n;
                        if ui.add(egui::DragValue::new(&mut many).range(1..=most)).changed() {
                            change = Some((buying, key.clone(), many));
                        }
                        ui.label(name);
                        let total = each * i64::from(*n);
                        ui.weak(if buying { format!("{total} caps") } else { format!("worth {total}") });
                    });
                });
            }
        }
        if let Some((buying, key, n)) = change {
            if buying { &mut self.basket.buy } else { &mut self.basket.sell }.insert(key, n);
        }
        if self.trade.is_some() {
            egui::CollapsingHeader::new("add something else").id_salt("trade_more").show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("trade_more_list").max_height(px(ui, 220.0)).show(ui, |ui| self.basket_ui(ui));
            });
        }
        ui.add_space(px(ui, 6.0));
        self.haggle_ui(ui, rng);
        ui.add_space(px(ui, 6.0));
        let totals = self.basket.totals(&self.shop, &self.mine);
        let total = self.total();
        if !self.basket.is_empty() {
            ui.weak(sum_text(totals));
            ui.label(egui::RichText::new(match total {
                0 => caps_text(0),
                n => format!("{} {}", self.who, caps_text(n)),
            }).strong());
        }
        ui.horizontal_wrapped(|ui| {
            let mut own = self.own_price.is_some();
            if ui.checkbox(&mut own, "set the price yourself").changed() {
                self.own_price = own.then_some(total);
            }
            if let Some(n) = &mut self.own_price {
                ui.add(egui::DragValue::new(n).suffix(" caps")).on_hover_text("below 0 the store pays the character");
            }
        });
        let mut fine = !self.basket.is_empty();
        if self.caps < total {
            fine = false;
            ui.colored_label(WARN, format!("they only have {} caps", self.caps));
        } else {
            ui.weak(format!("they have {} caps", self.caps));
        }
        if self.shop.caps < -total {
            fine = false;
            ui.colored_label(WARN, format!("the store only has {} caps", self.shop.caps));
        }
        if self.trade.is_some() {
            ui.add(egui::TextEdit::singleline(&mut self.message).id_salt("trade_message").hint_text("a word to the player").desired_width(f32::INFINITY));
        }
        if let Some(e) = &self.error {
            ui.colored_label(WARN, e);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(fine, egui::Button::new("make the trade")).clicked() {
                let (buy, sell) = self.basket.parts();
                answer = Some(Answer::Approve(Deal {
                    store_id: self.store_id.clone(),
                    character_id: self.character_id.clone(),
                    buy,
                    sell,
                    caps: total,
                }));
            }
            if self.trade.is_some() {
                if ui.button("decline").clicked() {
                    answer = Some(Answer::Decline);
                }
                if ui.add(crate::widgets::inverted(ui, "later")).on_hover_text("the request keeps waiting").clicked() {
                    answer = Some(Answer::Close);
                }
            } else if ui.add(crate::widgets::inverted(ui, "done trading")).clicked() {
                answer = Some(Answer::Close);
            }
        });
        answer
    }

    fn haggle_ui(&mut self, ui: &mut egui::Ui, rng: &mut Rng) {
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "HAGGLING"));
            for (percent, label) in [(0, "none"), (10, "10% better"), (20, "20% better"), (-10, "10% worse")] {
                ui.selectable_value(&mut self.haggle, percent, label);
            }
            books::page_link(ui, 1, 85);
        });
        let mut rolled = false;
        ui.horizontal_wrapped(|ui| {
            for n in 2..=5 {
                ui.selectable_value(&mut self.count, n, format!("{n}d20"));
            }
            if ui.button("roll it").on_hover_text("CHA + Barter, opposed: the trader first, then the character").clicked() {
                self.trader_dice = d20s(rng, 2);
                self.dice = d20s(rng, self.count);
                rolled = true;
            }
        });
        let auto = if self.master { ", 1 automatic success" } else { "" };
        ui.weak(format!("{} TN {}, trader TN {}{auto}", self.who, self.test.target, self.trader.target));
        for p in &self.perks {
            ui.weak(*p);
        }
        if self.dice.is_empty() {
            return;
        }
        if let Some(i) = test_dice(ui, &self.test, &self.dice) {
            self.dice[i] = d20s(rng, 1)[0];
            rolled = true;
        }
        let (mine, theirs) = self.successes();
        ui.weak(format!("{mine} against {theirs} for the trader ({})", list(&self.trader_dice)));
        if rolled {
            self.haggle = haggle(mine, theirs);
        }
    }
}

/// Where requests come from: this network, or the web server (8.7.0).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
pub enum Counter<'a> {
    Lan(&'a Host),
    #[cfg(computer)]
    Web(&'a fallout_net::web_sync::WebSync),
}

#[cfg(not(target_arch = "wasm32"))]
impl Counter<'_> {
    fn pending(self) -> Vec<Trade> {
        match self {
            Counter::Lan(h) => h.pending_trades(),
            #[cfg(computer)]
            Counter::Web(w) => w.pending_trades(),
        }
    }

    fn approve(self, runtime: &Runtime, id: u64, deal: &Deal, goods: &Goods, message: &str) -> Result<(), String> {
        match self {
            Counter::Lan(h) => h.approve_trade(runtime, id, deal, goods, message),
            #[cfg(computer)]
            Counter::Web(w) => w.answer_trade(runtime, id, Some(deal), message),
        }
    }

    fn decline(self, runtime: &Runtime, id: u64, message: &str) -> Result<(), String> {
        match self {
            Counter::Lan(h) => {
                h.decline_trade(id, message);
                Ok(())
            }
            #[cfg(computer)]
            Counter::Web(w) => w.answer_trade(runtime, id, None, message),
        }
    }
}

/// Players' requests, shown over any page while hosting.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct TradeDesk {
    goods: Option<Arc<Goods>>,
    review: Option<Review>,
    rng: Option<Rng>,
    /// Why the last answer didn't arrive.
    error: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl TradeDesk {
    /// Another database.
    pub fn forget(&mut self) {
        *self = TradeDesk::default();
    }

    pub fn show(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db, host: Counter) {
        // requests come in while nothing else happens
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let pending = host.pending();
        let gone = self.review.as_ref().and_then(|r| r.trade.as_ref()).is_some_and(|t| !pending.iter().any(|p| p.id == t.id));
        if gone {
            // taken back, or asked again with other goods
            self.review = None;
        }
        if pending.is_empty() {
            return;
        }
        let goods = match &self.goods {
            Some(g) => g.clone(),
            None => {
                let g = Arc::new(runtime.block_on(db.load_goods()).unwrap_or_default());
                self.goods = Some(g.clone());
                g
            }
        };
        let rng = self.rng.get_or_insert_with(Rng::from_time);
        if let Some(review) = &mut self.review {
            let mut answer = None;
            egui::Window::new("a player wants to trade")
                .collapsible(false)
                .resizable([true, false])
                .default_width(px_ctx(ctx, 520.0))
                .max_height(ctx.screen_rect().height() - px_ctx(ctx, 60.0))
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(ctx.screen_rect().center())
                .vscroll(true)
                .show(ctx, |ui| answer = review.ui(ui, rng));
            let id = review.trade.as_ref().map(|t| t.id).unwrap_or(0);
            match answer {
                Some(Answer::Approve(deal)) => match host.approve(runtime, id, &deal, &goods, &review.message) {
                    Ok(()) => self.review = None,
                    Err(e) => review.error = Some(e),
                },
                Some(Answer::Decline) => match host.decline(runtime, id, &review.message) {
                    Ok(()) => self.review = None,
                    Err(e) => review.error = Some(e),
                },
                Some(Answer::Close) => self.review = None,
                None => {}
            }
            return;
        }
        let mut open: Option<Trade> = None;
        let mut decline: Option<u64> = None;
        egui::Window::new("trade requests")
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-px_ctx(ctx, 12.0), -px_ctx(ctx, 12.0)])
            .show(ctx, |ui| {
                ui.set_max_width(px(ui, 340.0));
                if let Some(e) = &self.error {
                    ui.colored_label(WARN, e);
                }
                for t in &pending {
                    ui.label(egui::RichText::new(format!("{} at {}", t.character, t.store)).strong());
                    ui.weak(&t.summary);
                    ui.horizontal(|ui| {
                        if ui.button("look at it").clicked() {
                            open = Some(t.clone());
                        }
                        if ui.button("decline").clicked() {
                            decline = Some(t.id);
                        }
                    });
                }
            });
        if let Some(id) = decline {
            self.error = host.decline(runtime, id, "").err();
        }
        if let Some(t) = open {
            self.error = None;
            let read = runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.store(&t.store_id).await?, db.load_character(&t.character_id).await?)) });
            match read {
                Ok((store, record)) => self.review = Some(Review::new(Some(t), &store, &record, &goods)),
                // the store or the character was deleted
                Err(e) => self.error = host.decline(runtime, t.id, &e.to_string()).err(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_net::ShopLine;

    #[test]
    fn a_basket_adds_up_and_fits() {
        let shop = ShopView {
            id: "s".into(),
            name: "Moe's".into(),
            keeper: String::new(),
            about: String::new(),
            caps: 50,
            free: false,
            lines: vec![ShopLine { key: "a".into(), kind: "gear".into(), item: Some(1), name: "Torch".into(), rarity: Some(0), quantity: 3, price: 10 }],
        };
        let mine = vec![Owned { key: "b".into(), kind: "ammo".into(), item: Some(1), name: ".38".into(), quantity: 10, value: 1 }];
        let mut b = Basket { buy: [("a".to_string(), 5), ("gone".to_string(), 1)].into(), sell: [("b".to_string(), 10)].into() };
        b.fit(&shop, &mine);
        assert_eq!(b.parts(), (vec![("a".to_string(), 3)], vec![("b".to_string(), 10)]));
        assert_eq!(b.totals(&shop, &mine), (30, 10));
        assert_eq!(sum_text((30, 10)), "buying for 30, selling for 2 (a quarter of 10)");
        assert_eq!(caps_text(-4), "gets 4 caps");
        b.sell.insert("b".into(), 0);
        assert!(b.only_buys() && !b.is_empty());
    }
}
