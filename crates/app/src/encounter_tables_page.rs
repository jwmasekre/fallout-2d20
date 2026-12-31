//! Random encounter tables (4.1.0), on the manage-campaign page: roll on a
//! table (or draw from the encounter deck), settle who turns up and how
//! many, and send them to the encounter tracker.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::dice_pool::{combat_dice, combat_total};
use fallout_core::encounter_tables::{difficulty_text, follow, roll, EncounterRow, EncounterTable, Group, Hit, HowMany};
use fallout_core::custom_tables::CUSTOM;
use fallout_core::loot::chance;
use fallout_core::rules::matches;
use fallout_core::Rng;
use fallout_db::casting::{self, Codex, Found, CHECKED};
use fallout_net::web::TableEdit;
use fallout_db::{OwnTable, Db, DbError, Encounter, NpcKind, NpcSummary};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::scale::px;
use crate::table_editor::{percent, Edit, EncounterEditor, TableWish};
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

const CATEGORIES: [(&str, &str); 5] =
    [("custom", "YOUR OWN"), ("travel", "ON THE ROAD"), ("camp", "CAMPS AND STRANGERS"), ("places", "PLACES"), ("complications", "JOURNEYS")];

/// What goes to the tracker.
pub struct Fight {
    pub name: String,
    pub notes: String,
    pub npcs: Vec<(NpcKind, String, String, i64)>,
    /// An encounter to add to; `None` makes a new one.
    pub into: Option<String>,
    pub with_party: bool,
}

pub struct TablesTab {
    party_id: String,
    loaded: bool,
    tables: Vec<EncounterTable>,
    npcs: Codex,
    /// The party's encounters that haven't ended.
    encounters: Vec<Encounter>,
    /// Cards out of the encounter deck.
    out: Vec<u32>,
    open: String,
    found: Vec<Found>,
    draws: u32,
    into: Option<String>,
    with_party: bool,
    rng: Rng,
    search: String,
    message: Option<(bool, String)>,
    /// One of the GM's own, being made or changed.
    editor: Option<EncounterEditor>,
    /// `fallout_net::generation()` when the tables were read.
    generation: u64,
    /// In a browser: for the server, and whether it's waiting for the answer.
    wish: Option<TableWish>,
    waits: bool,
    web: bool,
}

enum Ask {
    Open(String),
    /// Roll or draw; `true` keeps what's there.
    Roll(bool),
    /// See if anything happens first.
    Check,
    /// The GM picks a result.
    Use(u32),
    Drop(usize),
    /// A card in or out of the deck.
    Aside(u32),
    Back(u32),
    Shuffle,
    Clear,
    Send,
    /// Make a table: from scratch, or from this one; `true` for a copy.
    Edit(Option<(String, bool)>),
}

/// The party, as far as a fight's difficulty goes: (how many, level).
pub(crate) fn party_size(members: &[Member]) -> (i64, i64) {
    casting::party_size(&members.iter().filter(|m| m.facts.is_some()).map(|m| i64::from(m.record.level as i32)).collect::<Vec<_>>())
}

pub(crate) use fallout_db::casting::kind_of;

pub(crate) fn ref_kind(kind: NpcKind) -> &'static str {
    match kind {
        NpcKind::Creature => "npc_creatures",
        NpcKind::Character => "npc_characters",
    }
}

impl TablesTab {
    pub fn new(party_id: &str) -> TablesTab {
        TablesTab {
            party_id: party_id.to_string(),
            loaded: false,
            tables: Vec::new(),
            npcs: HashMap::new(),
            encounters: Vec::new(),
            out: Vec::new(),
            open: String::new(),
            found: Vec::new(),
            draws: 1,
            into: None,
            with_party: true,
            rng: Rng::from_time(),
            search: String::new(),
            message: None,
            editor: None,
            generation: 0,
            wish: None,
            waits: false,
            web: crate::platform::web(),
        }
    }

    pub fn table_wish(&mut self) -> Option<TableWish> {
        self.wish.take()
    }

    /// How the last wish went. The table itself comes with the next news.
    pub fn table_done(&mut self, how: Result<String, String>) {
        if !std::mem::take(&mut self.waits) {
            return;
        }
        match how {
            Ok(says) => {
                if let Some(e) = self.editor.take() {
                    self.open = e.table.id;
                }
                self.found.clear();
                self.search.clear();
                self.message = Some((true, says));
            }
            Err(why) => self.message = Some((false, why)),
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    /// The party's encounters may have changed since the page was last up.
    pub fn refresh(&mut self) {
        self.loaded = false;
    }

    /// Opens a table and rolls on it, for another page.
    pub fn roll_on(&mut self, runtime: &Runtime, db: &Db, id: &str, members: &[Member]) {
        self.load(runtime, db);
        self.editor = None;
        self.search.clear();
        self.open = id.to_string();
        self.answer(Ask::Roll(false), runtime, db, party_size(members));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        self.generation = fallout_net::generation();
        let read = runtime.block_on(async {
            Ok::<_, DbError>((db.encounter_tables().await?, db.list_npcs().await?, db.encounters(&self.party_id).await?, db.deck_out(&self.party_id).await?))
        });
        match read {
            Ok((tables, npcs, encounters, out)) => {
                if self.open.is_empty() {
                    self.open = tables.first().map(|t| t.id.clone()).unwrap_or_default();
                }
                // (the open one was deleted)
                if self.table(&self.open).is_some() && !tables.iter().any(|t| t.id == self.open) {
                    self.open = tables.first().map(|t| t.id.clone()).unwrap_or_default();
                }
                self.tables = tables;
                self.npcs = npcs.into_iter().map(|n| ((n.kind, n.id.clone()), n)).collect();
                self.encounters = encounters.into_iter().filter(|e| !e.ended).collect();
                self.out = out;
                if !self.encounters.iter().any(|e| Some(&e.id) == self.into.as_ref()) {
                    self.into = None;
                }
            }
            Err(e) => self.message = Some((false, format!("could not read the encounter tables: {e}"))),
        }
    }

    fn table(&self, id: &str) -> Option<&EncounterTable> {
        self.tables.iter().find(|t| t.id == id)
    }

    fn npc(&self, group: &Group, pick: usize) -> Option<&NpcSummary> {
        casting::npc(&self.npcs, group, pick)
    }

    fn who_text(&self, row: &EncounterRow) -> String {
        casting::who_text(&self.npcs, row)
    }

    fn table_matches(&self, t: &EncounterTable, search: &str) -> bool {
        matches(search, &[t.name.as_str()]) || t.rows.iter().any(|r| self.row_matches(r, search))
    }

    fn row_matches(&self, r: &EncounterRow, search: &str) -> bool {
        matches(search, &[r.title.as_str(), r.text.as_str(), self.who_text(r).as_str()])
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) -> Option<Fight> {
        if !self.loaded || (self.editor.is_none() && fallout_net::changed_after(fallout_net::TABLES, self.generation)) {
            self.load(runtime, db);
        }
        if self.editor.is_some() {
            self.editor_ui(ui, runtime, db);
            return None;
        }
        let party = party_size(members);
        let mut ask: Option<Ask> = None;
        let search = self.search.trim().to_string();
        let shown: Vec<usize> = (0..self.tables.len()).filter(|i| self.table_matches(&self.tables[*i], &search)).collect();
        if !search.is_empty() && !shown.iter().any(|i| self.tables[*i].id == self.open) {
            if let Some(i) = shown.first() {
                self.open = self.tables[*i].id.clone();
            }
        }
        let full = ui.available_width();
        let height = ui.available_height();
        let list_w = px(ui, 215.0);
        let listed = full >= px(ui, 890.0);
        // always a line, so the page doesn't jump
        ui.horizontal(|ui| {
            if !listed {
                let name = self.table(&self.open).map(|t| t.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("enc_tables").selected_text(name).width(px(ui, 240.0)).height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                    for t in shown.iter().map(|i| &self.tables[*i]) {
                        if ui.selectable_label(t.id == self.open, t.name.as_str()).clicked() {
                            ask = Some(Ask::Open(t.id.clone()));
                        }
                    }
                });
            }
            ui.add(egui::TextEdit::singleline(&mut self.search).id_salt("enc_tables_find").hint_text("find").desired_width(px(ui, 150.0)));
            if ui.button("new table").on_hover_text("one of your own, from scratch; or open a table to copy it").clicked() {
                ask = Some(Ask::Edit(None));
            }
            match &self.message {
                Some((ok, text)) => {
                    ui.add(egui::Label::new(egui::RichText::new(text).color(if *ok { OK } else { WARN })).truncate());
                }
                None => {
                    ui.label(if shown.is_empty() { "nothing matches that" } else { " " });
                }
            }
        });
        let height = height - px(ui, 30.0);
        ui.horizontal_top(|ui| {
            if listed {
                ui.allocate_ui_with_layout(egui::vec2(list_w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_size(egui::vec2(list_w, height));
                    egui::ScrollArea::vertical().id_salt("enc_tables_list").auto_shrink([false, false]).show(ui, |ui| {
                        for (key, title) in CATEGORIES {
                            let mut first = true;
                            for t in shown.iter().map(|i| &self.tables[*i]).filter(|t| t.category == key) {
                                if std::mem::take(&mut first) {
                                    ui.add_space(px(ui, 4.0));
                                    ui.label(header(ui, title));
                                }
                                if ui.selectable_label(t.id == self.open, t.name.as_str()).clicked() {
                                    ask = Some(Ask::Open(t.id.clone()));
                                }
                            }
                        }
                    });
                });
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            }
            // what came up: beside the table, or above it when narrow
            let w = ui.available_width();
            let found_w = px(ui, 480.0);
            let beside = !self.found.is_empty() && w - found_w >= px(ui, 400.0);
            let table_w = if beside { w - found_w - px(ui, 20.0) } else { w };
            ui.allocate_ui_with_layout(egui::vec2(table_w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_max_width(table_w);
                if !beside && !self.found.is_empty() {
                    self.found_ui(ui, height * 0.68, party, &mut ask);
                    ui.separator();
                }
                self.table_ui(ui, &search, &mut ask);
            });
            if beside {
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    self.found_ui(ui, height, party, &mut ask);
                });
            }
        });
        self.answer(ask?, runtime, db, party)
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text),
            None => ui.label(" "),
        };
        let Some(editor) = &mut self.editor else { return };
        let waits = self.waits;
        let edit = ui.add_enabled_ui(!waits, |ui| editor.show(ui, &self.tables)).inner;
        let Some(edit) = edit.filter(|_| !waits) else { return };
        let (id, name) = (editor.table.id.clone(), editor.table.name.clone());
        let own = OwnTable::Encounters(editor.table.clone());
        let was = editor.was.clone().map(OwnTable::Encounters);
        if self.web && !matches!(edit, Edit::Cancel) {
            self.wish = Some(if matches!(edit, Edit::Save) { TableWish::Save(Box::new(TableEdit { table: own, was })) } else { TableWish::Delete(own) });
            self.waits = true;
            self.message = Some((true, "sending...".into()));
            return;
        }
        let done = match edit {
            Edit::Cancel => {
                self.editor = None;
                self.message = None;
                return;
            }
            Edit::Save => runtime.block_on(db.save_table_over(&own, was.as_ref())),
            Edit::Delete => runtime.block_on(db.delete_encounter_table(&id)),
        };
        match done {
            Ok(()) => {
                self.editor = None;
                // what was rolled may not be there any more
                self.found.clear();
                self.search.clear();
                self.load(runtime, db);
                let saved = self.table(&id).is_some();
                self.open = if saved { id } else { self.tables.first().map(|t| t.id.clone()).unwrap_or_default() };
                self.message = Some((true, format!("{} {name}", if saved { "saved" } else { "deleted" })));
            }
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    fn table_ui(&mut self, ui: &mut egui::Ui, search: &str, ask: &mut Option<Ask>) {
        let Some(t) = self.tables.iter().find(|t| t.id == self.open).cloned() else { return };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&t.name).heading());
            if t.deck {
                let left = 52 - self.out.len().min(52);
                let label = if self.draws == 1 { "draw a card".to_string() } else { format!("draw {} cards", self.draws) };
                if ui.add_enabled(left > 0, egui::Button::new(egui::RichText::new(label).strong())).clicked() {
                    *ask = Some(Ask::Roll(true));
                }
                ui.add(egui::DragValue::new(&mut self.draws).range(1..=5));
                ui.weak(format!("{left} of 52 left"));
                if ui.add_enabled(left < 52, egui::Button::new("shuffle them all back")).clicked() {
                    *ask = Some(Ask::Shuffle);
                }
            } else {
                if t.id == CHECKED && ui.button(egui::RichText::new("does anything happen? (1 CD)").strong()).clicked() {
                    *ask = Some(Ask::Check);
                }
                if ui.button(egui::RichText::new(format!("roll {}d20", t.d20s.max(1))).strong()).clicked() {
                    *ask = Some(Ask::Roll(false));
                }
                if !self.found.is_empty() && ui.button("roll one more").on_hover_text("and keep what's there").clicked() {
                    *ask = Some(Ask::Roll(true));
                }
            }
            if t.sourcebook_id == CUSTOM && ui.button("edit").clicked() {
                *ask = Some(Ask::Edit(Some((t.id.clone(), false))));
            }
            if ui.button("copy and edit").on_hover_text("make a table of your own from this one").clicked() {
                *ask = Some(Ask::Edit(Some((t.id.clone(), true))));
            }
            if let Some(page) = t.page {
                books::page_link(ui, t.sourcebook_id, page);
            }
        });
        if !t.note.is_empty() {
            ui.weak(&t.note);
        }
        ui.add_space(px(ui, 4.0));
        // a search for the table itself doesn't pick out rows
        let picking = !search.is_empty() && !matches(search, &[t.name.as_str()]);
        egui::ScrollArea::vertical().id_salt(("enc_table", &t.id)).auto_shrink([false, false]).show(ui, |ui| {
            let first_w = if t.deck { px(ui, 245.0) } else if t.d20s > 1 { px(ui, 130.0) } else { px(ui, 60.0) };
            let result_w = (ui.available_width() - first_w - px(ui, 20.0)).max(px(ui, 180.0));
            egui::Grid::new(("enc_grid", &t.id)).num_columns(2).striped(true).min_col_width(first_w).spacing([px(ui, 10.0), px(ui, 5.0)]).show(ui, |ui| {
                for r in &t.rows {
                    let gone = t.deck && self.out.contains(&r.low);
                    let dim = gone || (picking && !self.row_matches(r, search));
                    ui.horizontal(|ui| {
                        let label = match (t.deck, r.low == r.high) {
                            (true, _) => t.value_name(r.low),
                            (_, true) => r.low.to_string(),
                            _ => format!("{}-{}", r.low, r.high),
                        };
                        if ui.button(label).on_hover_text("use this result").clicked() {
                            *ask = Some(Ask::Use(r.low));
                        }
                        if !t.deck && t.d20s > 1 {
                            ui.weak(percent(chance(t.d20s, r.low, r.high)));
                        }
                        if gone {
                            if ui.small_button("put back").clicked() {
                                *ask = Some(Ask::Back(r.low));
                            }
                        } else if t.deck && ui.small_button("set aside").on_hover_text("take it out of the deck").clicked() {
                            *ask = Some(Ask::Aside(r.low));
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_max_width(result_w);
                        let title = egui::RichText::new(&r.title);
                        ui.label(if dim { title.weak() } else { title.strong() });
                        if !r.text.is_empty() {
                            let text = egui::RichText::new(&r.text);
                            ui.label(if dim { text.weak() } else { text });
                        }
                        let who = self.who_text(r);
                        if !who.is_empty() {
                            ui.weak(who);
                        }
                        if let Some(next) = r.target.as_ref().and_then(|x| self.table(x)).filter(|x| x.id != t.id) {
                            if ui.link(format!("> {}", next.name.to_lowercase())).clicked() {
                                *ask = Some(Ask::Open(next.id.clone()));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }

    fn found_ui(&mut self, ui: &mut egui::Ui, height: f32, party: (i64, i64), ask: &mut Option<Ask>) {
        let top = ui.cursor().top();
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHAT HAPPENS"));
            if ui.button("clear").clicked() {
                *ask = Some(Ask::Clear);
            }
        });
        let fighting = self.found.iter().flat_map(|f| &f.cast).any(|c| c.on && c.n > 0);
        // room for the lines below the list
        let below = px(ui, if fighting { 124.0 } else { 40.0 });
        let room = (height - (ui.cursor().top() - top) - below).max(px(ui, 90.0));
        let mut found = std::mem::take(&mut self.found);
        egui::ScrollArea::vertical().id_salt("enc_found").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            for (i, f) in found.iter_mut().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.one_ui(ui, i, f, party, ask);
                });
            }
        });
        let xp = casting::worth(&self.npcs, &found);
        self.found = found;
        ui.add_space(px(ui, 4.0));
        if xp > 0 {
            ui.label(difficulty_text(xp, party));
        }
        if fighting {
            // the picker doesn't wrap, so it starts the row
            ui.horizontal_wrapped(|ui| {
                let into = self.into.as_ref().and_then(|id| self.encounters.iter().find(|e| e.id == *id)).map(|e| e.name.clone());
                egui::ComboBox::from_id_salt("enc_into").selected_text(into.unwrap_or_else(|| "a new encounter".into())).width(px(ui, 190.0)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.into, None, "a new encounter");
                    for e in &self.encounters {
                        ui.selectable_value(&mut self.into, Some(e.id.clone()), e.name.as_str());
                    }
                });
                ui.checkbox(&mut self.with_party, "with the party");
                if ui.button(egui::RichText::new("to the tracker").strong()).on_hover_text("the ticked NPCs, and what's happening as its notes").clicked() {
                    *ask = Some(Ask::Send);
                }
            });
        }
    }

    fn one_ui(&self, ui: &mut egui::Ui, i: usize, f: &mut Found, party: (i64, i64), ask: &mut Option<Ask>) {
        let Some((t, row)) = self.table(f.hit.table()).and_then(|t| Some((t, t.at(f.hit.value())?))) else { return };
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("x").on_hover_text("take this off the list").clicked() {
                *ask = Some(Ask::Drop(i));
            }
            ui.label(egui::RichText::new(&row.title).strong());
            let steps: Vec<String> = f.hit.path.iter().filter_map(|(id, v)| Some((self.table(id)?, v))).map(|(t, v)| format!("{} {}", t.name.to_lowercase(), t.value_name(*v))).collect();
            ui.weak(steps.join(" > "));
            if t.deck && self.out.contains(&f.hit.value()) && ui.small_button("put back").on_hover_text("into the deck (the book: 2 AP for any number, after the scene)").clicked() {
                *ask = Some(Ask::Back(f.hit.value()));
            }
        });
        if !row.text.is_empty() {
            ui.label(&row.text);
        }
        let mut refill = false;
        for (k, c) in f.cast.iter_mut().enumerate() {
            ui.push_id((i, k), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut c.on, "");
                    if ui.add(egui::DragValue::new(&mut c.n).range(0..=60)).changed() {
                        c.touched = true;
                        refill = true;
                    }
                    let Some(npc) = self.npc(&c.group, c.pick) else { return };
                    if c.group.npcs.len() > 1 {
                        egui::ComboBox::from_id_salt("who").selected_text(npc.name.as_str()).width(px(ui, 170.0)).show_ui(ui, |ui| {
                            for (j, n) in (0..c.group.npcs.len()).filter_map(|j| Some((j, self.npc(&c.group, j)?))) {
                                if ui.selectable_label(c.pick == j, format!("{} (level {}, {} XP)", n.name, n.level, n.xp)).clicked() {
                                    c.pick = j;
                                    refill = true;
                                }
                            }
                        });
                    } else {
                        let label = ui.label(npc.name.as_str());
                        books::source(label, ref_kind(npc.kind), &npc.id);
                    }
                    let mut about = format!("level {}, {} XP", npc.level, npc.xp);
                    if c.group.friendly {
                        about.push_str("; not looking for a fight");
                    }
                    ui.weak(about);
                    match c.how {
                        HowMany::Book(_) => {}
                        _ if c.touched => {}
                        HowMany::Fit => {
                            ui.weak("(enough for an average fight)");
                        }
                        HowMany::Ours(_) => {
                            ui.weak("(number is ours)");
                        }
                    }
                });
            });
        }
        if refill {
            casting::fill(&self.npcs, f, party);
        }
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db, party: (i64, i64)) -> Option<Fight> {
        self.message = None;
        let before = self.out.clone();
        let mut fight = None;
        match ask {
            Ask::Open(id) => self.open = id,
            Ask::Roll(keep) => {
                if !keep {
                    self.found.clear();
                }
                let deck = self.table(&self.open).is_some_and(|t| t.deck);
                for _ in 0..if deck { self.draws } else { 1 } {
                    let hits = roll(&self.tables, &self.open, &mut self.out, &mut self.rng);
                    self.add(hits, party);
                }
            }
            Ask::Check => {
                let face = combat_dice(&mut self.rng, 1);
                self.found.clear();
                if combat_total(&face).1 > 0 {
                    let hits = roll(&self.tables, &self.open, &mut self.out, &mut self.rng);
                    self.add(hits, party);
                    self.message = Some((true, "an Effect: something happens".into()));
                } else {
                    self.message = Some((true, "no Effect: nothing happens".into()));
                }
            }
            Ask::Use(value) => {
                let deck = self.table(&self.open).is_some_and(|t| t.deck);
                if deck {
                    if !self.out.contains(&value) {
                        self.out.push(value);
                    }
                    self.found.retain(|f| (f.hit.table(), f.hit.value()) != (self.open.as_str(), value));
                } else {
                    self.found.clear();
                }
                let hits = follow(&self.tables, vec![(self.open.clone(), value)], &mut self.out, &mut self.rng);
                self.add(hits, party);
            }
            Ask::Drop(i) => {
                self.found.remove(i);
            }
            Ask::Aside(card) => self.out.push(card),
            Ask::Back(card) => {
                self.out.retain(|c| *c != card);
                let deck = |id: &str| self.tables.iter().any(|t| t.deck && t.id == id);
                self.found.retain(|f| !(deck(f.hit.table()) && f.hit.value() == card));
            }
            Ask::Shuffle => self.out.clear(),
            Ask::Clear => self.found.clear(),
            Ask::Send => fight = Some(self.fight()),
            Ask::Edit(from) => {
                let table = from.as_ref().and_then(|(id, _)| self.table(id)).cloned();
                self.editor = Some(EncounterEditor::new(table.as_ref(), from.is_some_and(|(_, copy)| copy), &mut self.npcs.values()));
            }
        }
        if self.out != before {
            if let Err(e) = runtime.block_on(db.set_deck_out(&self.party_id, &self.out)) {
                self.message = Some((false, format!("the deck wasn't saved: {e}")));
            }
        }
        fight
    }

    fn add(&mut self, hits: Vec<Hit>, party: (i64, i64)) {
        if hits.is_empty() {
            let deck = self.table(&self.open).is_some_and(|t| t.deck);
            self.message = Some((false, if deck { "the deck is empty: put some cards back" } else { "nothing on the table for that roll" }.into()));
        }
        for hit in hits {
            let found = casting::found_of(&self.tables, &self.npcs, hit, party, &mut self.rng);
            self.found.extend(found);
        }
    }

    fn fight(&self) -> Fight {
        let (name, notes) = casting::scene(&self.tables, &self.found);
        let npcs = casting::fighters(&self.npcs, &self.found);
        Fight { name, notes, npcs, into: self.into.clone(), with_party: self.with_party }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a browser the server saves; it's there with the news.
    #[test]
    #[ignore]
    fn encounter_tables_on_the_web() {
        let path = std::env::temp_dir().join(format!("fallout_web_tables_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        let runtime = Runtime::new().unwrap();
        runtime.block_on(fallout_db::migrate(&path)).unwrap();
        let db = runtime.block_on(Db::open(&path)).unwrap();
        let mut tab = TablesTab::new("nobody");
        tab.web = true;
        let ctx = egui::Context::default();
        let mut text: Vec<(String, egui::Pos2)> = Vec::new();
        let mut frame = |tab: &mut TablesTab, events: Vec<egui::Event>| {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, 4000.0)));
            let out = ctx.run(egui::RawInput { screen_rect, events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| drop(tab.show(ui, &runtime, &db, &[])));
            });
            let shown = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect().center())) } else { None });
            text = shown.collect();
            text.clone()
        };
        let mut click = |tab: &mut TablesTab, label: &str| {
            frame(tab, vec![]);
            let all = frame(tab, vec![]);
            let pos = all.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("no {label:?} in {all:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            for e in [egui::Event::PointerMoved(pos), button(true), button(false)] {
                frame(tab, vec![e]);
            }
            frame(tab, vec![])
        };
        let own = || runtime.block_on(db.gm_tables()).unwrap().every_own();
        let saves = |tab: &mut TablesTab| match tab.table_wish() {
            Some(TableWish::Save(e)) => *e,
            _ => panic!("nothing to save"),
        };

        // a copy of a book's; no answer keeps it open
        click(&mut tab, "copy and edit");
        click(&mut tab, "save");
        let first = saves(&mut tab);
        assert!(first.was.is_none() && first.table.name().ends_with("(mine)") && own().is_empty());
        // (nothing goes twice while it waits)
        click(&mut tab, "save");
        assert!(tab.table_wish().is_none());
        tab.table_done(Err("no answer".into()));
        assert!(tab.editor.is_some());
        click(&mut tab, "save");
        assert_eq!(saves(&mut tab), first);
        tab.table_done(Ok("saved it".into()));
        assert!(tab.editor.is_none());
        runtime.block_on(db.save_table_over(&first.table, None)).unwrap();
        fallout_net::mark_changed(fallout_net::TABLES);
        assert!(click(&mut tab, "edit").iter().any(|(t, _)| t == "changing"));
        tab.editor.as_mut().unwrap().table.note = "mine now".into();
        click(&mut tab, "save");
        let e = saves(&mut tab);
        assert_eq!((e.was.as_ref(), e.table.id()), (own().first(), first.table.id()));
        tab.table_done(Ok("saved it".into()));

        click(&mut tab, "edit");
        click(&mut tab, "delete");
        click(&mut tab, "yes, delete it");
        assert!(matches!(tab.table_wish(), Some(TableWish::Delete(t)) if t.id() == first.table.id()));
        tab.table_done(Ok("deleted it".into()));
        runtime.block_on(db.delete_own_table(&first.table)).unwrap();
        fallout_net::mark_changed(fallout_net::TABLES);
        // (another table shows)
        assert!(!click(&mut tab, "copy and edit").is_empty() && tab.open != first.table.id());
        runtime.block_on(db.pool().close());
        let _ = std::fs::remove_file(path);
    }
}
