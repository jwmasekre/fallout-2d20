//! Storefronts (3.6.0), on the manage-campaign page: the party's stores, each
//! with a type, size, caps and stock. The stock is rolled, then changed by
//! hand. Players buying and selling comes in 3.7.0.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::loot::LootTables;
use fallout_core::store::{add_stock, availability, roll_stock, services, special_item, Goods, Good, Source, Stock, StoreKind, StoreSize};
use fallout_core::{Attribute, Rng};
use fallout_db::{keeper_ref, Db, DbError, ItemDetails, ItemNames, NpcDraft, NpcKind, NpcSummary, PartyNpc, Store};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::crafting_page::fits;
use crate::scale::px;
use crate::trade_ui::{Answer, Review};
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// The kinds of goods, in the order a store lists them.
pub(crate) const KINDS: [(&str, &str); 10] = [
    ("weapons", "weapons"),
    ("ammo", "ammo"),
    ("apparel", "apparel"),
    ("consumables", "consumables"),
    ("gear", "gear"),
    ("robot_modules", "robot modules"),
    ("weapon_mods", "weapon mods"),
    ("apparel_mods", "apparel mods"),
    ("materials", "materials"),
    ("text", "other"),
];

pub struct StoreTab {
    party_id: String,
    loaded: bool,
    books: Vec<i64>,
    goods: Goods,
    tables: LootTables,
    weapon_fits: HashMap<i64, Vec<i64>>,
    apparel_fits: HashMap<i64, Vec<i64>>,
    stores: Vec<Store>,
    open: Option<usize>,
    dirty: bool,
    rng: Rng,
    message: Option<(bool, String)>,
    confirm_delete: Option<String>,
    // a new store
    new_name: String,
    new_kind: StoreKind,
    new_size: StoreSize,
    // adding stock
    lines: u32,
    source: Source,
    luck: u32,
    kind: &'static str,
    search: String,
    /// Only what this type of store deals in, up to its rarity.
    usual: bool,
    text: String,
    confirm_clear: bool,
    /// Who could run a store: the party's npcs, then the codex.
    npcs: Vec<NpcSummary>,
    party_npcs: Vec<PartyNpc>,
    find_npc: String,
    /// The open store's npc, as last looked up.
    keeper: Option<(String, Option<NpcDraft>)>,
    show_keeper: bool,
    /// Just picked: take over their haggling.
    set_haggling: bool,
    /// Treating someone at the open store.
    clinic: Option<crate::clinic_window::ClinicWindow>,
    conditions: fallout_db::Conditions,
    /// Trading for a character at the open store.
    review: Option<Review>,
    /// `fallout_net::generation()` when the stores were read.
    generation: u64,
}

/// What a click asks for, done once the page is drawn.
enum Ask {
    Create { rolled: bool },
    Open(usize),
    Close,
    Copy(usize),
    Delete(usize),
    Roll,
    Special,
    Add(Stock),
    Remove(usize),
    Clear,
    TradeFor(String),
}

/// The price list as text, to read out or paste.
fn price_list(goods: &Goods, store: &Store) -> String {
    let mut out = store.name.clone();
    if !store.keeper.is_empty() {
        out.push_str(&format!(" ({})", store.keeper));
    }
    for (kind, label) in KINDS {
        let rows: Vec<&Stock> = store.stock.iter().filter(|s| s.kind == kind && s.quantity > 0).collect();
        if rows.is_empty() {
            continue;
        }
        out.push_str(&format!("\n\n{}", label.to_uppercase()));
        for s in rows {
            let each = if s.quantity > 1 { " each" } else { "" };
            let many = if s.quantity > 1 { format!(" x{}", s.quantity) } else { String::new() };
            out.push_str(&format!("\n{}{many}: {} caps{each}", goods.stock_name(s), goods.price(s, store.price_percent)));
        }
    }
    out
}

impl StoreTab {
    pub fn new(party_id: &str, books: &[i64]) -> StoreTab {
        StoreTab {
            party_id: party_id.to_string(),
            loaded: false,
            books: books.to_vec(),
            goods: Goods::default(),
            tables: LootTables::default(),
            weapon_fits: HashMap::new(),
            apparel_fits: HashMap::new(),
            stores: Vec::new(),
            open: None,
            dirty: false,
            rng: Rng::from_time(),
            message: None,
            confirm_delete: None,
            new_name: String::new(),
            new_kind: StoreKind::General,
            new_size: StoreSize::Shop,
            lines: StoreSize::Shop.lines(),
            source: Source::LootTables,
            luck: 5,
            kind: "weapons",
            search: String::new(),
            usual: true,
            text: String::new(),
            confirm_clear: false,
            npcs: Vec::new(),
            party_npcs: Vec::new(),
            find_npc: String::new(),
            keeper: None,
            show_keeper: false,
            set_haggling: false,
            review: None,
            clinic: None,
            conditions: Default::default(),
            generation: 0,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    fn load(&mut self, runtime: &Runtime, db: &Db, details: &ItemDetails, names: &ItemNames) {
        self.loaded = true;
        self.generation = fallout_net::generation();
        self.weapon_fits = fits(&details.weapon_mod_slots, &names.weapons);
        self.apparel_fits = fits(&details.apparel_mod_slots, &names.apparel);
        let read = runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.load_goods().await?, db.load_loot_tables().await?, db.stores(&self.party_id).await?, db.list_npcs().await?, db.party_npcs(&self.party_id).await?)) });
        match read {
            Ok((goods, tables, stores, mut npcs, party_npcs)) => {
                npcs.sort_by_key(|n| n.name.to_lowercase());
                self.npcs = npcs;
                self.party_npcs = party_npcs;
                self.goods = goods;
                self.tables = tables;
                self.stores = stores;
            }
            Err(e) => self.message = Some((false, format!("could not read the stores: {e}"))),
        }
        self.conditions = runtime.block_on(db.load_conditions()).unwrap_or_default();
    }

    /// Writes the open store if it changed.
    fn save(&mut self, runtime: &Runtime, db: &Db) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if let Some(s) = self.open.and_then(|i| self.stores.get(i)) {
            match runtime.block_on(db.save_store(s)) {
                Ok(rev) => {
                    if let Some(s) = self.open.and_then(|i| self.stores.get_mut(i)) {
                        s.rev = rev;
                    }
                }
                Err(DbError::Conflict) => {
                    self.reread(runtime, db);
                    self.message = Some((false, "a trade came in at the same time: your last change wasn't kept, make it again".into()));
                }
                Err(e) => self.message = Some((false, format!("not saved: {e}"))),
            }
        }
    }

    /// There may be other ones now, unless something here isn't saved yet.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        if self.loaded && !self.dirty {
            self.reread(runtime, db);
        }
    }

    /// The stores as they are now, with the same one open.
    fn reread(&mut self, runtime: &Runtime, db: &Db) {
        self.generation = fallout_net::generation();
        let open = self.open.and_then(|i| self.stores.get(i)).map(|s| s.id.clone());
        match runtime.block_on(db.stores(&self.party_id)) {
            Ok(stores) => {
                self.stores = stores;
                self.open = open.and_then(|id| self.stores.iter().position(|s| s.id == id));
            }
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], details: &ItemDetails, names: &ItemNames) {
        if !self.loaded {
            self.load(runtime, db, details, names);
        }
        // players may have bought something
        if !self.dirty && self.stores.iter().any(|s| fallout_net::changed_after(&s.id, self.generation)) {
            self.reread(runtime, db);
        }
        let mut ask = None;
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text),
            None => ui.label(" "),
        };
        match self.open {
            Some(i) if i < self.stores.len() && self.review.is_some() => self.trade_ui(ui, runtime, db),
            Some(i) if i < self.stores.len() => {
                let tied = self.stores[i].keeper_npc.clone();
                if let Some(k) = tied.filter(|k| self.keeper.as_ref().map(|(x, _)| x) != Some(k)) {
                    let found = runtime.block_on(db.store_keeper(&self.stores[i])).unwrap_or_default();
                    self.keeper = Some((k, found));
                }
                self.store_ui(ui, i, members, &mut ask);
                self.keeper_window(ui.ctx(), i);
                self.clinic_ui(ui.ctx(), i, members, runtime, db);
            }
            _ => {
                egui::ScrollArea::vertical().id_salt("stores").auto_shrink([false, false]).show(ui, |ui| self.list_ui(ui, &mut ask));
            }
        }
        if let Some(ask) = ask {
            self.answer(ask, runtime, db);
        }
        // not at every step of dragging a number
        if self.dirty && !ui.input(|i| i.pointer.any_down()) {
            self.save(runtime, db);
        }
    }

    fn clinic_ui(&mut self, ctx: &egui::Context, i: usize, members: &[Member], runtime: &Runtime, db: &Db) {
        use crate::clinic_window::Outcome;
        let store = &self.stores[i];
        let Some(c) = fallout_core::clinic::clinic(store.size).filter(|_| store.kind == StoreKind::Medical) else {
            self.clinic = None;
            return;
        };
        let Some(w) = &mut self.clinic else { return };
        match w.show(ctx, &store.name, &c, members, &self.conditions, &mut self.rng) {
            Outcome::Open => {}
            Outcome::Close => self.clinic = None,
            Outcome::Treat(id, t, text) => {
                let store = store.id.clone();
                // what was changed here first, since the till changes too
                self.save(runtime, db);
                let done = runtime.block_on(db.treat(&id, &store, &t));
                // the campaign page, an open sheet and joined players read them again
                fallout_net::mark_changed(&id);
                self.reread(runtime, db);
                if let Some(w) = &mut self.clinic {
                    w.said = Some(match done {
                        Ok(()) => (true, format!("{text} (-{} caps)", t.caps)),
                        Err(e) => (false, e.to_string()),
                    });
                }
            }
        }
    }

    /// Trading for one of the party's characters.
    fn trade_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        let Some(review) = &mut self.review else { return };
        let mut answer = None;
        let (full, height) = (ui.available_width(), ui.available_height());
        let side = px(ui, 430.0);
        if full - side >= px(ui, 400.0) {
            ui.horizontal_top(|ui| {
                let w = full - side - px(ui, 20.0);
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_size(egui::vec2(w, height));
                    ui.set_max_width(w);
                    egui::ScrollArea::vertical().id_salt("trade_goods").auto_shrink([false, false]).show(ui, |ui| review.basket_ui(ui));
                });
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    egui::ScrollArea::vertical().id_salt("trade_review").auto_shrink([false, false]).show(ui, |ui| answer = review.ui(ui, &mut self.rng));
                });
            });
        } else {
            egui::ScrollArea::vertical().id_salt("trade_narrow").auto_shrink([false, false]).show(ui, |ui| {
                answer = review.ui(ui, &mut self.rng);
                ui.separator();
                review.basket_ui(ui);
            });
        }
        match answer {
            Some(Answer::Approve(deal)) => match runtime.block_on(db.trade(&deal, &self.goods)) {
                Ok(()) => {
                    // the campaign page, an open sheet and joined players read them again
                    fallout_net::mark_changed(&deal.character_id);
                    let id = deal.character_id.clone();
                    self.reread(runtime, db);
                    self.message = Some((true, format!("traded: {}", crate::trade_ui::caps_text(deal.caps))));
                    self.trade_for(&id, runtime, db);
                }
                Err(e) => review.error = Some(e.to_string()),
            },
            Some(_) => self.review = None,
            None => {}
        }
    }

    fn trade_for(&mut self, character: &str, runtime: &Runtime, db: &Db) {
        let Some(store) = self.open.and_then(|i| self.stores.get(i)) else { return };
        match runtime.block_on(db.load_character(character)) {
            Ok(r) => self.review = Some(Review::new(None, store, &r, &self.goods)),
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            ui.label("new store");
            let name = ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("store_new").hint_text("name").desired_width(px(ui, 220.0)));
            kind_combo(ui, "store_new_kind", &mut self.new_kind);
            size_combo(ui, "store_new_size", self.new_kind, &mut self.new_size);
            let enter = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("create with rolled stock").clicked() || enter {
                *ask = Some(Ask::Create { rolled: true });
            }
            if ui.button("create empty").clicked() {
                *ask = Some(Ask::Create { rolled: false });
            }
        });
        ui.add_space(px(ui, 8.0));
        if self.stores.is_empty() {
            ui.weak("no stores yet");
            return;
        }
        for (i, s) in self.stores.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("open").clicked() {
                    *ask = Some(Ask::Open(i));
                }
                if ui.button("copy").on_hover_text("another store with the same stock").clicked() {
                    *ask = Some(Ask::Copy(i));
                }
                if self.confirm_delete.as_deref() == Some(s.id.as_str()) {
                    if ui.button(egui::RichText::new("really delete").color(WARN)).clicked() {
                        *ask = Some(Ask::Delete(i));
                    }
                    if ui.button("keep").clicked() {
                        self.confirm_delete = None;
                    }
                } else if ui.button("delete").clicked() {
                    self.confirm_delete = Some(s.id.clone());
                }
                ui.strong(&s.name);
                let mut about = format!("{}, {}", s.kind.name(), s.size.name(s.kind));
                if !s.keeper.is_empty() {
                    about.push_str(&format!(", run by {}", s.keeper));
                }
                ui.weak(format!("{about}; {} caps, {} goods", s.caps, s.stock.len()));
                if s.visible {
                    ui.colored_label(OK, if s.free { "open to players, buying freely" } else { "open to players" });
                }
            });
        }
    }

    fn store_ui(&mut self, ui: &mut egui::Ui, i: usize, members: &[Member], ask: &mut Option<Ask>) {
        let mut store = self.stores[i].clone();
        let full = ui.available_width();
        self.head_ui(ui, &mut store, members, ask);
        ui.separator();
        let height = ui.available_height();
        let side = px(ui, 430.0);
        if full - side >= px(ui, 460.0) {
            ui.horizontal_top(|ui| {
                let w = full - side - px(ui, 20.0);
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_size(egui::vec2(w, height));
                    ui.set_max_width(w);
                    egui::ScrollArea::vertical().id_salt("store_stock").auto_shrink([false, false]).show(ui, |ui| self.stock_ui(ui, &mut store, ask));
                });
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    self.add_ui(ui, &store, members, ask);
                });
            });
        } else {
            egui::ScrollArea::vertical().id_salt("store_narrow").auto_shrink([false, false]).show(ui, |ui| {
                self.stock_ui(ui, &mut store, ask);
                ui.separator();
                self.add_ui(ui, &store, members, ask);
            });
        }
        if store != self.stores[i] {
            self.stores[i] = store;
            self.dirty = true;
        }
    }

    fn head_ui(&mut self, ui: &mut egui::Ui, store: &mut Store, members: &[Member], ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< storefronts")).clicked() {
                *ask = Some(Ask::Close);
            }
            ui.add(egui::TextEdit::singleline(&mut store.name).id_salt("store_name").desired_width(px(ui, 240.0)));
            ui.label("run by");
            ui.add(egui::TextEdit::singleline(&mut store.keeper).id_salt("store_keeper").hint_text("nobody yet").desired_width(px(ui, 180.0)));
            self.keeper_ui(ui, store);
        });
        // pickers don't wrap, so they start a row
        ui.horizontal_wrapped(|ui| {
            let (kind, size) = (store.kind, store.size);
            kind_combo(ui, "store_kind", &mut store.kind);
            size_combo(ui, "store_size", store.kind, &mut store.size);
            if (kind, size) != (store.kind, store.size) {
                // the standard for what it is now
                store.max_rarity = store.size.max_rarity(store.kind);
                self.lines = store.size.lines();
            }
            ui.label("sells up to rarity");
            ui.add(egui::DragValue::new(&mut store.max_rarity).range(0..=6));
            if store.size != StoreSize::Merchant {
                ui.checkbox(&mut store.office, "has an office").on_hover_text("counts as one Income higher (Settler's Guide p. 49)");
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("caps");
            ui.add(egui::DragValue::new(&mut store.caps).range(0..=99_999));
            let (base, dice) = store.size.caps_dice(store.office);
            let dice = if base > 0 { format!("roll {base}+{dice}d20") } else { format!("roll {dice}d20") };
            if ui.button(dice).on_hover_text("the caps it has for buying from the players").clicked() {
                store.caps = store.size.roll_caps(store.office, &mut self.rng);
            }
            ui.separator();
            ui.label("prices");
            ui.add(egui::DragValue::new(&mut store.price_percent).range(1..=1000).suffix("%")).on_hover_text("of the book's prices");
            if ui.button("copy price list").on_hover_text("as text, to paste somewhere").clicked() {
                ui.ctx().copy_text(price_list(&self.goods, store));
                self.message = Some((true, "price list copied".into()));
            }
        });
        // the picker doesn't wrap, so it starts the row
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("store_trade_for").selected_text("trade for...").width(px(ui, 150.0)).show_ui(ui, |ui| {
                for m in members {
                    if ui.selectable_label(false, format!("{} ({} caps)", m.record.name, m.record.caps)).clicked() {
                        *ask = Some(Ask::TradeFor(m.record.id.clone()));
                    }
                }
            });
            if store.kind == StoreKind::Medical && fallout_core::clinic::clinic(store.size).is_some() && ui.button("treat someone").on_hover_text("healing, rads and addictions, for caps").clicked() {
                self.clinic = Some(Default::default());
            }
            ui.checkbox(&mut store.visible, "open to players").on_hover_text("players in a hosted game, and on the web, see it and can ask to trade");
            ui.add_enabled(store.visible, egui::Checkbox::new(&mut store.free, "they can buy without asking"))
                .on_hover_text("purchases go through at the listed prices, without haggling; selling still comes to you");
        });
        egui::CollapsingHeader::new("notes and services").id_salt("store_notes").show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut store.notes).id_salt("store_notes_text").desired_rows(2).desired_width(f32::INFINITY));
            ui.horizontal_wrapped(|ui| {
                ui.label("haggling: the keeper's CHA + Barter");
                ui.add(egui::DragValue::new(&mut store.haggle_target).range(0..=20));
                ui.label("critical up to");
                ui.add(egui::DragValue::new(&mut store.haggle_critical).range(1..=20));
                ui.checkbox(&mut store.master_trader, "Master Trader").on_hover_text("one automatic success on opposed Barter tests (core p. 396)");
            });
            for s in services(store.kind, store.size) {
                ui.weak(s);
            }
            books::page_link(ui, 3, 50);
        });
    }

    /// Tying the store to an npc: their name and haggling, and a look at them.
    fn keeper_ui(&mut self, ui: &mut egui::Ui, store: &mut Store) {
        let mut picked = None;
        let label = if store.keeper_npc.is_some() { "another npc" } else { "pick an npc" };
        ui.menu_button(label, |ui| {
            ui.set_min_width(px(ui, 320.0));
            ui.add(egui::TextEdit::singleline(&mut self.find_npc).id_salt("store_find_npc").hint_text("name or keyword").desired_width(px(ui, 300.0)));
            let find = self.find_npc.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(px(ui, 420.0)).show(ui, |ui| {
                let party: Vec<&PartyNpc> = self.party_npcs.iter().filter(|n| find.is_empty() || n.name().to_lowercase().contains(&find)).collect();
                if !party.is_empty() {
                    ui.weak("the party's npcs");
                }
                for n in party {
                    if ui.selectable_label(false, n.name()).clicked() {
                        picked = Some((format!("party:{}", n.id), n.name().to_string()));
                    }
                }
                ui.weak("the codex");
                // people unless something is typed
                for n in self.npcs.iter().filter(|n| if find.is_empty() { n.kind == NpcKind::Character } else { n.matches(&find) }) {
                    if ui.selectable_label(false, format!("{} (level {}, {})", n.name, n.level, n.sourcebook)).clicked() {
                        picked = Some((keeper_ref(n.kind, &n.id), n.name.clone()));
                    }
                }
            });
            if picked.is_some() {
                ui.close_menu();
            }
        })
        .response
        .on_hover_text("their name, Barter and stat block come along; the name can still be changed");
        if let Some((key, name)) = picked {
            store.keeper_npc = Some(key);
            store.keeper = name;
            self.keeper = None;
            self.find_npc.clear();
            self.set_haggling = true;
            return;
        }
        if store.keeper_npc.is_none() {
            return;
        }
        let Some((_, npc)) = self.keeper.as_ref().filter(|(k, _)| Some(k) == store.keeper_npc.as_ref()) else { return };
        match npc {
            Some(d) => {
                if std::mem::take(&mut self.set_haggling) {
                    (store.haggle_target, store.haggle_critical, store.master_trader) = d.haggling();
                }
                if ui.selectable_label(self.show_keeper, "stat block").clicked() {
                    self.show_keeper = !self.show_keeper;
                }
            }
            None => {
                self.set_haggling = false;
                ui.colored_label(WARN, "that npc is gone");
            }
        }
        if ui.button("untie").on_hover_text("keeps the name and the haggling").clicked() {
            store.keeper_npc = None;
        }
    }

    fn keeper_window(&mut self, ctx: &egui::Context, i: usize) {
        let store = &self.stores[i];
        let Some((k, Some(d))) = &self.keeper else { return };
        if !self.show_keeper || Some(k) != store.keeper_npc.as_ref() {
            return;
        }
        let from = if k.starts_with("party:") { "party NPC" } else { "codex" };
        let shown = egui::Window::new(&d.name)
            .id(egui::Id::new("store_keeper_block"))
            .default_pos([ctx.screen_rect().right() - crate::scale::px_ctx(ctx, 600.0), crate::scale::px_ctx(ctx, 60.0)])
            .open(&mut self.show_keeper)
            .default_size([crate::scale::px_ctx(ctx, 560.0), crate::scale::px_ctx(ctx, 560.0)])
            .max_height(ctx.screen_rect().height() - crate::scale::px_ctx(ctx, 80.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| crate::npc_page::block_ui(ui, &d.to_block(from)));
            });
        crate::widgets::invert_close(ctx, shown.as_ref());
    }

    fn stock_ui(&mut self, ui: &mut egui::Ui, store: &mut Store, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "STOCK"));
            ui.weak(format!("{} goods", store.stock.len()));
            if store.stock.is_empty() {
                return;
            }
            if self.confirm_clear {
                if ui.small_button(egui::RichText::new("really empty it").color(WARN)).clicked() {
                    *ask = Some(Ask::Clear);
                }
                if ui.small_button("keep").clicked() {
                    self.confirm_clear = false;
                }
            } else if ui.small_button("empty").clicked() {
                self.confirm_clear = true;
            }
        });
        if store.stock.is_empty() {
            ui.weak("nothing yet: roll some, or add it by hand");
        }
        let percent = store.price_percent;
        for (kind, label) in KINDS {
            if !store.stock.iter().any(|s| s.kind == kind) {
                continue;
            }
            ui.add_space(px(ui, 4.0));
            ui.label(header(ui, &label.to_uppercase()));
            // by name; the rows keep their place in the stock
            let mut rows: Vec<usize> = (0..store.stock.len()).filter(|i| store.stock[*i].kind == kind).collect();
            rows.sort_by_key(|i| self.goods.plain_name(&store.stock[*i]).to_lowercase());
            for i in rows {
                self.stock_row(ui, i, &mut store.stock[i], percent, ask);
            }
        }
    }

    fn stock_row(&self, ui: &mut egui::Ui, i: usize, s: &mut Stock, percent: i64, ask: &mut Option<Ask>) {
        ui.push_id(("stock", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("x").on_hover_text("take it out of the stock").clicked() {
                    *ask = Some(Ask::Remove(i));
                }
                ui.add_sized([px(ui, 48.0), ui.spacing().interact_size.y], egui::DragValue::new(&mut s.quantity).range(0..=9999))
                    .on_hover_text("how many");
                let mut price = self.goods.price(s, percent);
                let field = ui.add_sized(
                    [px(ui, 80.0), ui.spacing().interact_size.y],
                    egui::DragValue::new(&mut price).range(0..=99_999).suffix(" caps"),
                );
                if field.on_hover_text("each").changed() {
                    s.price = Some(price);
                }
                let mut name = egui::RichText::new(self.goods.stock_name(s));
                if s.quantity == 0 {
                    name = name.weak();
                }
                let label = ui.label(name);
                if let Some(id) = s.item.filter(|_| s.kind != "materials") {
                    books::source(label, &s.kind, id);
                }
                if let Some(r) = self.goods.of(s).and_then(|g| g.rarity) {
                    ui.weak(format!("R{r}"));
                }
                if s.special {
                    ui.colored_label(OK, "special");
                }
                if s.quantity == 0 {
                    ui.colored_label(WARN, "sold out");
                }
                if s.price.is_some() && s.kind != "text" {
                    let usual = self.goods.price(&Stock { price: None, ..s.clone() }, percent);
                    if ui.small_button(format!("back to {usual}")).on_hover_text("the book's price, with the store's percentage").clicked() {
                        s.price = None;
                    }
                } else if price == 0 {
                    ui.colored_label(WARN, "no price in the book");
                }
                self.fit_combo(ui, s);
            });
        });
    }

    /// Which item a loose mod is made for.
    fn fit_combo(&self, ui: &mut egui::Ui, s: &mut Stock) {
        let (map, kind) = match s.kind.as_str() {
            "weapon_mods" => (&self.weapon_fits, "weapons"),
            "apparel_mods" => (&self.apparel_fits, "apparel"),
            _ => return,
        };
        let Some(items) = s.item.and_then(|m| map.get(&m)).filter(|i| i.len() > 1) else { return };
        egui::ComboBox::from_id_salt("fit").selected_text("change").width(px(ui, 90.0)).show_ui(ui, |ui| {
            for item in items {
                let name = self.goods.get(kind, *item).map(|g| g.name.as_str()).unwrap_or_default();
                ui.selectable_value(&mut s.for_item, Some(*item), name);
            }
        });
    }

    fn add_ui(&mut self, ui: &mut egui::Ui, store: &Store, members: &[Member], ask: &mut Option<Ask>) {
        ui.label(header(ui, "ROLL STOCK"));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut self.lines).range(1..=60).suffix(" goods"));
            ui.label("from");
            ui.selectable_value(&mut self.source, Source::LootTables, "the loot tables").on_hover_text("the core rulebook's, so common finds are common here");
            ui.selectable_value(&mut self.source, Source::Anything, "all books").on_hover_text("anything the party's sourcebooks have, each as likely");
            if ui.button("roll").on_hover_text("adds to what's there").clicked() {
                *ask = Some(Ask::Roll);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("availability, LCK");
            ui.add(egui::DragValue::new(&mut self.luck).range(0..=20));
            egui::ComboBox::from_id_salt("store_luck").selected_text("whose").width(px(ui, 100.0)).show_ui(ui, |ui| {
                for m in members {
                    let Some(f) = &m.facts else { continue };
                    let luck = fallout_core::effective_facts(f).special[Attribute::Luck];
                    if ui.selectable_label(false, format!("{} ({luck})", m.record.name)).clicked() {
                        self.luck = luck.max(0) as u32;
                    }
                }
            });
            let times = store.size.income(store.office);
            let tip = if times > 0 { format!("one rare item above its usual rarity; {times} a week here") } else { "one rare item above its usual rarity".into() };
            if ui.button("look for something rare").on_hover_text(tip).clicked() {
                *ask = Some(Ask::Special);
            }
        });
        ui.add_space(px(ui, 8.0));
        ui.label(header(ui, "ADD BY HAND"));
        ui.horizontal_wrapped(|ui| {
            for (k, label) in KINDS {
                if ui.selectable_label(self.kind == k, label).clicked() {
                    self.kind = k;
                }
            }
        });
        if self.kind == "text" {
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut self.text).id_salt("store_text").hint_text("anything else").desired_width(px(ui, 260.0)));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = !self.text.trim().is_empty();
                if ui.add_enabled(ready, egui::Button::new("add")).clicked() || (enter && ready) {
                    let label = std::mem::take(&mut self.text).trim().to_string();
                    *ask = Some(Ask::Add(Stock { kind: "text".into(), label, quantity: 1, price: Some(0), ..Default::default() }));
                }
            });
            ui.weak("set its price in the stock list");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).id_salt("store_search").hint_text("find").desired_width(px(ui, 200.0)));
            ui.checkbox(&mut self.usual, "only what it usually sells").on_hover_text("this type of store's goods, up to its rarity");
        });
        let search = self.search.trim().to_lowercase();
        let rows: Vec<&Good> = self
            .goods
            .list
            .iter()
            .filter(|g| g.kind == self.kind && !g.thrown)
            .filter(|g| search.is_empty() || g.name.to_lowercase().contains(&search))
            .filter(|g| !self.usual || (store.kind.sells(g) && g.cost > 0 && g.rarity.is_none_or(|r| r <= store.max_rarity)))
            .collect();
        if rows.is_empty() {
            ui.weak("nothing like that");
        }
        let line = ui.spacing().interact_size.y;
        // in the narrow layout it's inside another scroll area
        let height = ui.available_height().max(px(ui, 260.0));
        egui::ScrollArea::vertical().id_salt("store_goods").max_height(height).auto_shrink([false, true]).show_rows(ui, line, rows.len(), |ui, range| {
            for g in &rows[range] {
                ui.horizontal(|ui| {
                    if ui.small_button("add").clicked() {
                        *ask = Some(Ask::Add(self.stock_for(g)));
                    }
                    let about = match g.rarity {
                        Some(r) => format!("{} caps R{r}", g.cost),
                        None => format!("{} caps", g.cost),
                    };
                    let label = ui.add(egui::Label::new(&g.name).truncate());
                    if g.kind != "materials" {
                        books::source(label, &g.kind, g.id);
                    }
                    // a custom version of something the books have too
                    ui.weak(if g.book == Some(2) { format!("{about}, custom") } else { about });
                });
            }
        });
    }

    fn stock_for(&self, g: &Good) -> Stock {
        let fits = match g.kind.as_str() {
            "weapon_mods" => self.weapon_fits.get(&g.id),
            "apparel_mods" => self.apparel_fits.get(&g.id),
            _ => None,
        };
        Stock { for_item: fits.and_then(|f| f.first().copied()), ..Stock::of(g, 1) }
    }

    /// Rolls more stock for a store. Returns how many goods.
    fn roll(&mut self, i: usize) -> usize {
        let s = &mut self.stores[i];
        let new = roll_stock(s.kind, s.max_rarity, self.lines, self.source, &self.goods, &self.tables, &self.books, &mut self.rng);
        let n = new.len();
        for stock in new {
            add_stock(&mut s.stock, stock);
        }
        n
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db) {
        self.message = None;
        let i = self.open.unwrap_or(0);
        match ask {
            Ask::Create { rolled } => {
                let name = match self.new_name.trim() {
                    "" => format!("{} {}", self.new_kind.name(), self.new_size.name(self.new_kind)),
                    n => n.to_string(),
                };
                let mut s = Store::new(&self.party_id, &name, self.new_kind, self.new_size);
                s.caps = s.size.roll_caps(false, &mut self.rng);
                self.lines = s.size.lines();
                self.stores.push(s);
                let i = self.stores.len() - 1;
                if rolled {
                    self.roll(i);
                }
                self.new_name.clear();
                self.open = Some(i);
                self.dirty = true;
            }
            Ask::Open(i) => {
                self.open = Some(i);
                // npcs may have come, gone or changed since
                self.keeper = None;
                self.set_haggling = false;
                if let Ok(list) = runtime.block_on(db.party_npcs(&self.party_id)) {
                    self.party_npcs = list;
                }
                self.lines = self.stores[i].size.lines();
                self.confirm_clear = false;
                self.confirm_delete = None;
            }
            Ask::TradeFor(id) => {
                self.save(runtime, db);
                self.trade_for(&id, runtime, db);
            }
            Ask::Close => {
                self.save(runtime, db);
                self.open = None;
                self.clinic = None;
                self.stores.sort_by_key(|s| s.name.to_lowercase());
            }
            Ask::Copy(i) => {
                let mut copy = self.stores[i].copy();
                match runtime.block_on(db.save_store(&copy)) {
                    Ok(rev) => {
                        copy.rev = rev;
                        self.stores.insert(i + 1, copy);
                    }
                    Err(e) => self.message = Some((false, e.to_string())),
                }
            }
            Ask::Delete(i) => match runtime.block_on(db.delete_store(&self.stores[i].id)) {
                Ok(()) => {
                    self.stores.remove(i);
                    self.confirm_delete = None;
                }
                Err(e) => self.message = Some((false, e.to_string())),
            },
            Ask::Roll => {
                let n = self.roll(i);
                self.dirty = true;
                if (n as u32) < self.lines {
                    self.message = Some((n > 0, format!("only {n} different goods fit this store and rarity")));
                }
            }
            Ask::Special => {
                let found = availability(self.luck, &mut self.rng);
                let s = &mut self.stores[i];
                let rolled = format!("LCK {}: up to rarity {found}", self.luck);
                match special_item(s.kind, s.max_rarity, found, &self.goods, &self.books, &mut self.rng) {
                    Some(new) => {
                        self.message = Some((true, format!("{rolled}, found {}", self.goods.stock_name(&new))));
                        add_stock(&mut s.stock, new);
                        self.dirty = true;
                    }
                    None => self.message = Some((false, format!("{rolled}, nothing beyond what it usually has"))),
                }
            }
            Ask::Add(new) => {
                add_stock(&mut self.stores[i].stock, new);
                self.dirty = true;
            }
            Ask::Remove(k) => {
                self.stores[i].stock.remove(k);
                self.dirty = true;
            }
            Ask::Clear => {
                self.stores[i].stock.clear();
                self.confirm_clear = false;
                self.dirty = true;
            }
        }
    }
}

fn kind_combo(ui: &mut egui::Ui, id: &str, kind: &mut StoreKind) {
    crate::widgets::wrap_combo(ui, 150.0);
    egui::ComboBox::from_id_salt(id).selected_text(kind.name()).width(px(ui, 150.0)).show_ui(ui, |ui| {
        for k in StoreKind::ALL {
            ui.selectable_value(kind, k, k.name());
        }
    });
}

fn size_combo(ui: &mut egui::Ui, id: &str, kind: StoreKind, size: &mut StoreSize) {
    crate::widgets::wrap_combo(ui, 160.0);
    egui::ComboBox::from_id_salt(id).selected_text(size.name(kind)).width(px(ui, 160.0)).show_ui(ui, |ui| {
        for s in StoreSize::ALL {
            ui.selectable_value(size, s, s.name(kind));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good(kind: &str, id: i64, name: &str, cost: i64) -> Good {
        Good {
            kind: kind.into(),
            id,
            name: name.into(),
            cost,
            rarity: Some(1),
            class: 0,
            book: Some(1),
            found: String::new(),
            thrown: false,
        }
    }

    #[test]
    fn the_price_list_reads_well() {
        let goods = Goods::new(vec![good("weapons", 1, "Laser Gun", 60), good("weapon_mods", 5, "Long Barrel", 20), good("ammo", 2, "Fusion Cell", 3)]);
        let mut s = Store::new("p", "Arturo's", StoreKind::Weapons, StoreSize::Shop);
        s.keeper = "Arturo".into();
        s.price_percent = 110;
        s.stock = vec![
            Stock { kind: "ammo".into(), item: Some(2), quantity: 14, ..Default::default() },
            Stock { kind: "weapons".into(), item: Some(1), mods: vec![5], quantity: 1, ..Default::default() },
            Stock { kind: "weapon_mods".into(), item: Some(5), for_item: Some(1), quantity: 1, price: Some(12), ..Default::default() },
            Stock { kind: "ammo".into(), item: Some(2), quantity: 0, price: Some(9), ..Default::default() },
        ];
        assert_eq!(
            price_list(&goods, &s),
            "Arturo's (Arturo)\n\nWEAPONS\nLaser Gun with Long Barrel: 88 caps\n\nAMMO\nFusion Cell x14: 3 caps each\n\nWEAPON MODS\nLong Barrel (for Laser Gun): 12 caps"
        );
    }
}
