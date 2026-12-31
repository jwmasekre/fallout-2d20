//! The loot tables (3.3.0): every table from the books, with each result's
//! chance, searchable for where something turns up. A roll (3.4.0) lands in
//! the list of what was found, to give to a character.

#[path = "leavings.rs"]
pub(crate) mod leavings;

use std::collections::HashMap;

use eframe::egui;
use fallout_core::loot::{chance, LootRow, LootTable, LootTables};
use fallout_core::custom_tables::CUSTOM;
use fallout_core::rules::matches;
use fallout_core::{Perk, Rng};
use fallout_db::finds::{finds_from, finds_json, loot_perks, Haul, Item, Loot};
use fallout_net::web::TableEdit;
use fallout_db::{CharacterSummary, Db, OwnTable};
use tokio::runtime::Runtime;

use crate::books;
use crate::scale::px;
use crate::table_editor::{percent, Edit, LootEditor, TableWish};
use crate::widgets::header;

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

/// The categories in the order they're listed: (key, heading).
const CATEGORIES: [(&str, &str); 6] = [
    ("custom", "YOUR OWN"),
    ("loot", "LOOT"),
    ("publications", "BOOKS AND MAGAZINES"),
    ("legendary", "LEGENDARY PROPERTIES"),
    ("junk", "JUNK"),
    ("places", "PLACES"),
];

pub struct LootPage {
    loaded: bool,
    tables: Vec<LootTable>,
    /// For rolling on them, and what the things are.
    pub(crate) loot: Loot,
    perks: Vec<Perk>,
    rng: Rng,
    rolls: u32,
    /// Newest first.
    found: Vec<Haul>,
    /// Read again each time the page opens.
    characters: Option<Vec<CharacterSummary>>,
    target: Option<String>,
    /// The target's perks for looting, as lines.
    target_perks: Vec<String>,
    message: Option<(bool, String)>,
    /// Table ids, as opened: the last is showing, "back" returns to the
    /// one that led here.
    path: Vec<String>,
    search: String,
    error: Option<String>,
    /// One of the GM's own, being made or changed.
    editor: Option<LootEditor>,
    /// About saving a table.
    said: Option<(bool, String)>,
    /// `fallout_net::generation()` when the tables were read.
    generation: u64,
    /// In a browser: for the server, and whether it's waiting for the answer.
    wish: Option<TableWish>,
    waits: bool,
    pub(crate) web: bool,
}

/// Rows with the same roll, as one result.
struct Group<'a> {
    low: u32,
    high: u32,
    rows: Vec<&'a LootRow>,
}

fn groups(table: &LootTable) -> Vec<Group<'_>> {
    let mut out: Vec<Group> = Vec::new();
    for r in &table.rows {
        match out.last_mut() {
            Some(g) if (g.low, g.high) == (r.low, r.high) => g.rows.push(r),
            _ => out.push(Group { low: r.low, high: r.high, rows: vec![r] }),
        }
    }
    out
}

impl Default for LootPage {
    fn default() -> Self {
        LootPage {
            loaded: false,
            tables: Vec::new(),
            loot: Loot::default(),
            perks: Vec::new(),
            rng: Rng::from_time(),
            rolls: 1,
            found: Vec::new(),
            characters: None,
            target: None,
            target_perks: Vec::new(),
            message: None,
            path: Vec::new(),
            search: String::new(),
            error: None,
            editor: None,
            said: None,
            generation: 0,
            wish: None,
            waits: false,
            web: crate::platform::web(),
        }
    }
}

pub(crate) use fallout_db::finds::weapon_gifts;

/// What the found list asks for.
enum Ask {
    Give(usize, usize),
    GiveAll,
    /// Move the roll up or down the table.
    Shift(usize, i64),
    Drop(usize),
    Clear,
    Target(String),
}

impl LootPage {
    /// Another database: read it again.
    pub fn forget(&mut self) {
        *self = LootPage::default();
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
                    self.path = vec![e.table.id];
                }
                self.search.clear();
                self.said = Some((true, says));
            }
            Err(why) => self.said = Some((false, why)),
        }
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        let changed = self.editor.is_none() && fallout_net::changed_after(fallout_net::TABLES, self.generation);
        if self.loaded && !changed {
            return;
        }
        self.loaded = true;
        self.generation = fallout_net::generation();
        match runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.loot_tables().await?, db.load_item_names().await?, db.load_item_details().await?, db.load_perks().await?)) }) {
            Ok((tables, names, details, perks)) => {
                // (what was open may be deleted)
                let was = std::mem::take(&mut self.tables);
                self.path.retain(|id| tables.iter().any(|t| t.id == *id) || !was.iter().any(|t| t.id == *id));
                if self.path.is_empty() {
                    self.path.extend(tables.first().map(|t| t.id.clone()));
                }
                self.loot = Loot::new(LootTables { tables: tables.iter().map(|t| (t.id.clone(), t.clone())).collect() }, names, details);
                self.tables = tables;
                self.perks = perks;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("could not read the loot tables: {e}")),
        }
    }

    fn row_matches(&self, r: &LootRow, search: &str) -> bool {
        let (text, remark) = self.loot.describe(r);
        let item = self.loot.item_name(r).unwrap_or_default();
        matches(search, &[text.as_str(), remark.as_str(), item.as_str()])
    }

    /// Does the search fit the table's name, or something in it?
    fn table_matches(&self, t: &LootTable, search: &str) -> bool {
        matches(search, &[t.name.as_str()]) || t.rows.iter().any(|r| self.row_matches(r, search))
    }

    /// `false`: back to the main menu.
    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> bool {
        self.load(runtime, db);
        if self.characters.is_none() {
            let mut list = runtime.block_on(db.list_characters()).unwrap_or_default();
            list.retain(|c| c.accepted);
            list.sort_by_key(|c| (c.party.to_lowercase(), c.name.to_lowercase()));
            if self.target.as_ref().is_some_and(|t| !list.iter().any(|c| c.id == *t)) {
                self.target = None;
                self.target_perks.clear();
            }
            self.characters = Some(list);
        }
        if self.editor.is_some() {
            self.editor_ui(ui, runtime, db);
            return true;
        }
        let mut stay = true;
        // make a table: from scratch, or from one; `true` for a copy
        let mut edit: Option<Option<(String, bool)>> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, if self.web { "< back" } else { "< gm tools" })).clicked() {
                stay = false;
                // who there is, and what they have, may be different next time
                self.characters = None;
            }
            ui.heading("loot tables");
            ui.add_space(px(ui, 12.0));
            ui.label("find");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id_salt("loot_search")
                    .hint_text("a table or an item")
                    .desired_width(px(ui, 320.0)),
            );
            if ui.add_enabled(!self.search.is_empty(), egui::Button::new("clear")).clicked() {
                self.search.clear();
            }
            if ui.button("new table").on_hover_text("one of your own, from scratch; or open a table to copy it").clicked() {
                edit = Some(None);
            }
            if let Some((ok, text)) = &self.said {
                ui.colored_label(if *ok { OK } else { WARN }, text);
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.separator();
        let search = self.search.trim().to_string();
        let shown: Vec<usize> = (0..self.tables.len()).filter(|i| self.table_matches(&self.tables[*i], &search)).collect();
        // a search shows its first table rather than one without a match
        if !search.is_empty() && !shown.iter().any(|i| self.path.last() == Some(&self.tables[*i].id)) {
            if let Some(i) = shown.first() {
                self.path = vec![self.tables[*i].id.clone()];
            }
        }
        let mut open: Option<String> = None;
        let mut back = false;
        let mut roll: Option<String> = None;
        let mut ask: Option<Ask> = None;
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            let list_w = px(ui, 270.0);
            ui.allocate_ui_with_layout(egui::vec2(list_w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_min_size(egui::vec2(list_w, height));
                egui::ScrollArea::vertical().id_salt("loot_list").auto_shrink([false, false]).show(ui, |ui| {
                    if shown.is_empty() {
                        ui.label("nothing matches that");
                    }
                    for (key, title) in CATEGORIES {
                        let mut first = true;
                        for t in shown.iter().map(|i| &self.tables[*i]).filter(|t| t.category == key) {
                            if std::mem::take(&mut first) {
                                ui.add_space(px(ui, 4.0));
                                ui.label(header(ui, title));
                            }
                            let on = self.path.last() == Some(&t.id);
                            if ui.selectable_label(on, t.name.as_str()).clicked() {
                                open = Some(t.id.clone());
                                back = false;
                            }
                        }
                    }
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            // what was found: beside the table, or above it when narrow
            let w = ui.available_width();
            let found_w = px(ui, 430.0);
            let beside = !self.found.is_empty() && w - found_w >= px(ui, 480.0);
            let table_w = if beside { w - found_w - px(ui, 20.0) } else { w };
            ui.allocate_ui_with_layout(egui::vec2(table_w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_max_width(table_w);
                if !beside && !self.found.is_empty() {
                    self.found_ui(ui, height * 0.5, &mut ask);
                    ui.separator();
                }
                let mut rolls = self.rolls;
                if let Some(t) = self.path.last().and_then(|id| self.tables.iter().find(|t| t.id == *id)) {
                    self.table_ui(ui, t, &search, &mut open, &mut back, &mut roll, &mut rolls, &mut edit);
                }
                self.rolls = rolls;
            });
            if beside {
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    self.found_ui(ui, height, &mut ask);
                });
            }
        });
        if let Some(from) = edit {
            let table = from.as_ref().and_then(|(id, _)| self.tables.iter().find(|t| t.id == *id));
            self.editor = Some(LootEditor::new(table, from.is_some_and(|(_, copy)| copy), &self.loot.names));
            self.said = None;
        }
        if let Some(id) = roll {
            for _ in 0..self.rolls {
                let haul = self.loot.find_on(&id, "", &mut self.rng);
                self.found.insert(0, haul);
            }
            self.found.truncate(100);
            self.message = None;
        }
        if let Some(ask) = ask {
            self.answer(ask, runtime, db);
        }
        if back {
            self.path.pop();
        }
        if let Some(id) = open {
            // from the list it starts over; a result adds to the path
            if let Some(id) = id.strip_prefix('>') {
                self.path.push(id.to_string());
                // the search was for the table that led here
                self.search.clear();
            } else {
                self.path = vec![id];
            }
        }
        stay
    }

    /// The GM's own tables, for a page that rolls on some of these.
    pub(crate) fn own_tables(&self) -> Vec<String> {
        self.tables.iter().filter(|t| t.sourcebook_id == CUSTOM).map(|t| t.id.clone()).collect()
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        match &self.said {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text),
            None => ui.label(" "),
        };
        let Some(mut editor) = self.editor.take() else { return };
        let waits = self.waits;
        let edit = ui.add_enabled_ui(!waits, |ui| editor.show(ui, &self.tables, &|r| self.loot.describe_as(r, "").0)).inner.filter(|_| !waits);
        let (id, name) = (editor.table.id.clone(), editor.table.name.clone());
        let own = OwnTable::Loot(editor.table.clone());
        let was = editor.was.clone().map(OwnTable::Loot);
        if self.web && matches!(edit, Some(Edit::Save | Edit::Delete)) {
            self.wish = Some(if matches!(edit, Some(Edit::Save)) { TableWish::Save(Box::new(TableEdit { table: own, was })) } else { TableWish::Delete(own) });
            self.waits = true;
            self.said = Some((true, "sending...".into()));
            self.editor = Some(editor);
            return;
        }
        let done = match edit {
            Some(Edit::Cancel) => {
                self.said = None;
                return;
            }
            Some(Edit::Save) => runtime.block_on(db.save_table_over(&own, was.as_ref())),
            Some(Edit::Delete) => runtime.block_on(db.delete_loot_table(&id)),
            None => {
                self.editor = Some(editor);
                return;
            }
        };
        match done {
            Ok(()) => {
                self.loaded = false;
                self.load(runtime, db);
                self.search.clear();
                let saved = self.tables.iter().any(|t| t.id == id);
                self.path = if saved { vec![id] } else { self.tables.first().map(|t| t.id.clone()).into_iter().collect() };
                self.said = Some((true, format!("{} {name}", if saved { "saved" } else { "deleted" })));
            }
            Err(e) => {
                self.said = Some((false, e.to_string()));
                self.editor = Some(editor);
            }
        }
    }

    /// `open` gets a table's id, with ">" in front when a result leads to it.
    #[allow(clippy::too_many_arguments)]
    fn table_ui(
        &self,
        ui: &mut egui::Ui,
        t: &LootTable,
        search: &str,
        open: &mut Option<String>,
        back: &mut bool,
        roll: &mut Option<String>,
        rolls: &mut u32,
        edit: &mut Option<Option<(String, bool)>>,
    ) {
        ui.horizontal_wrapped(|ui| {
            if self.path.len() > 1 {
                let from = &self.path[self.path.len() - 2];
                let name = self.tables.iter().find(|x| x.id == *from).map(|x| x.name.to_lowercase()).unwrap_or_default();
                if ui.add(crate::widgets::inverted(ui, format!("< {name}"))).clicked() {
                    *back = true;
                }
            }
            ui.label(egui::RichText::new(&t.name).heading());
            let dice = if t.d20s > 0 { format!("roll {}d20", t.d20s) } else { "roll".to_string() };
            if ui.button(egui::RichText::new(dice).strong()).clicked() {
                *roll = Some(t.id.clone());
            }
            let times = if *rolls == 1 { " time" } else { " times" };
            ui.add(egui::DragValue::new(rolls).range(1..=20).suffix(times));
            if t.sourcebook_id == CUSTOM && ui.button("edit").clicked() {
                *edit = Some(Some((t.id.clone(), false)));
            }
            if ui.button("copy and edit").on_hover_text("make a table of your own from this one").clicked() {
                *edit = Some(Some((t.id.clone(), true)));
            }
            if let Some(page) = t.page {
                books::page_link(ui, t.sourcebook_id, page);
            }
        });
        if !t.note.is_empty() {
            ui.label(&t.note);
        }
        let groups = groups(t);
        // a search for the table itself doesn't pick out rows
        let picking = !search.is_empty() && !matches(search, &[t.name.as_str()]);
        let hit = |g: &Group| g.rows.iter().any(|r| self.row_matches(r, search));
        if picking && t.d20s > 0 {
            let total: f64 = groups.iter().filter(|g| hit(g)).map(|g| chance(t.d20s, g.low, g.high)).sum();
            ui.label(egui::RichText::new(format!("\"{search}\": {} of rolls on this table", percent(total))).strong());
        }
        ui.add_space(px(ui, 4.0));
        egui::ScrollArea::vertical().id_salt(("loot_table", &t.id)).auto_shrink([false, false]).show(ui, |ui| {
            let result_w = (ui.available_width() - px(ui, 170.0)).max(px(ui, 200.0));
            egui::Grid::new(("loot_grid", &t.id)).num_columns(3).striped(true).spacing([px(ui, 12.0), px(ui, 3.0)]).show(ui, |ui| {
                if t.d20s > 0 {
                    ui.label(header(ui, "roll"));
                    ui.label(header(ui, "chance"));
                    ui.label(header(ui, "result"));
                    ui.end_row();
                }
                for g in &groups {
                    let dim = picking && !hit(g);
                    if t.d20s > 0 {
                        let roll = if g.low == g.high { g.low.to_string() } else { format!("{}-{}", g.low, g.high) };
                        let quiet = |text: String| if dim { egui::RichText::new(text).weak() } else { egui::RichText::new(text) };
                        ui.label(quiet(format!(" {roll}")));
                        ui.label(quiet(format!(" {}", percent(chance(t.d20s, g.low, g.high)))));
                    }
                    ui.vertical(|ui| {
                        ui.set_max_width(result_w);
                        self.result_ui(ui, g, dim, open);
                    });
                    ui.end_row();
                }
            });
        });
    }

    /// For another page's finds (a place that's searched, 4.2.0): reads the
    /// tables, and who in the party can be given things.
    pub(crate) fn ready(&mut self, runtime: &Runtime, db: &Db, party_id: &str) {
        self.load(runtime, db);
        if self.characters.is_none() {
            let mut list = runtime.block_on(db.list_characters()).unwrap_or_default();
            list.retain(|c| c.accepted && c.party_id == party_id);
            list.sort_by_key(|c| c.name.to_lowercase());
            self.characters = Some(list);
        }
    }

    /// The party changed: read again who there is.
    pub(crate) fn new_people(&mut self) {
        self.characters = None;
    }

    /// Something found elsewhere goes on the list.
    pub(crate) fn add(&mut self, haul: Haul) {
        self.found.insert(0, haul);
    }

    /// What was found on this one, while it's on the list.
    pub(crate) fn haul(&self, table: &str) -> Option<&Haul> {
        self.found.iter().find(|h| h.table == table)
    }

    /// It goes by another name now.
    pub(crate) fn rename(&mut self, was: &str, now: &str) {
        self.found.iter_mut().filter(|h| h.table == was).for_each(|h| h.table = now.to_string());
    }

    /// The list of finds, to hand out.
    pub(crate) fn finds_ui(&mut self, ui: &mut egui::Ui, height: f32, runtime: &Runtime, db: &Db) {
        let mut ask = None;
        // its own area: the list takes what's left of `height`
        ui.vertical(|ui| self.found_ui(ui, height, &mut ask));
        if let Some(ask) = ask {
            self.answer(ask, runtime, db);
        }
    }

    pub(crate) fn any_found(&self) -> bool {
        !self.found.is_empty()
    }

    /// The list as json, to keep with the place.
    pub(crate) fn export_finds(&self) -> serde_json::Value {
        finds_json(&self.found)
    }

    pub(crate) fn import_finds(&mut self, finds: &serde_json::Value) {
        self.found = finds_from(finds);
        self.message = None;
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db) {
        match ask {
            Ask::Clear => self.found.clear(),
            Ask::Drop(i) => {
                self.found.remove(i);
            }
            Ask::Shift(i, by) => self.found[i] = self.loot.moved(&self.found[i], by, &mut self.rng),
            Ask::Target(id) => {
                self.target_perks.clear();
                match runtime.block_on(db.load_character(&id)) {
                    Ok(r) => self.target_perks = loot_perks(&self.perks, &r),
                    Err(e) => self.message = Some((false, e.to_string())),
                }
                self.target = Some(id);
            }
            Ask::Give(i, k) => self.give(&[(i, k)], runtime, db),
            Ask::GiveAll => {
                let all: Vec<(usize, usize)> = self
                    .found
                    .iter()
                    .enumerate()
                    .flat_map(|(i, h)| h.items.iter().enumerate().filter(|(_, x)| x.given.is_none()).map(move |(k, _)| (i, k)))
                    .collect();
                self.give(&all, runtime, db);
            }
        }
    }

    fn give(&mut self, which: &[(usize, usize)], runtime: &Runtime, db: &Db) {
        let Some((id, name)) = self.target.as_ref().and_then(|t| self.characters.iter().flatten().find(|c| c.id == *t)).map(|c| (c.id.clone(), c.name.clone())) else {
            self.message = Some((false, "choose who to give it to first".into()));
            return;
        };
        let mut gifts = Vec::new();
        let mut given = Vec::new();
        for (i, k) in which {
            if let Some(g) = self.loot.gifts(&self.found[*i].items[*k]) {
                gifts.extend(g);
                given.push((*i, *k));
            }
        }
        if gifts.is_empty() {
            return;
        }
        match runtime.block_on(db.give(&id, &gifts)) {
            Ok(()) => {
                // an open sheet or campaign page reads them again
                fallout_net::mark_changed(&id);
                self.message = Some((true, if given.len() == 1 { format!("given to {name}") } else { format!("{} things given to {name}", given.len()) }));
                for (i, k) in given {
                    self.found[i].items[k].given = Some(name.clone());
                }
            }
            Err(e) => self.message = Some((false, format!("could not give that: {e}"))),
        }
    }

    fn found_ui(&mut self, ui: &mut egui::Ui, height: f32, ask: &mut Option<Ask>) {
        ui.label(header(ui, "FOUND"));
        ui.horizontal_wrapped(|ui| {
            ui.label("give to");
            let label = |c: &CharacterSummary| if c.party.is_empty() { c.name.clone() } else { format!("{} ({})", c.name, c.party) };
            let list = self.characters.as_deref().unwrap_or_default();
            let current = list.iter().find(|c| Some(&c.id) == self.target.as_ref()).map(label).unwrap_or_else(|| "a character".into());
            egui::ComboBox::from_id_salt("loot_target").selected_text(current).width(px(ui, 220.0)).show_ui(ui, |ui| {
                for c in list {
                    if ui.selectable_label(self.target.as_ref() == Some(&c.id), label(c)).clicked() {
                        *ask = Some(Ask::Target(c.id.clone()));
                    }
                }
            });
            let left = self.found.iter().flat_map(|h| &h.items).any(|x| x.given.is_none() && self.loot.gifts(x).is_some());
            if ui.add_enabled(left && self.target.is_some(), egui::Button::new("give all")).clicked() {
                *ask = Some(Ask::GiveAll);
            }
            if ui.button("clear").on_hover_text("empty this list; what was given stays given").clicked() {
                *ask = Some(Ask::Clear);
            }
        });
        for p in &self.target_perks {
            ui.weak(p);
        }
        // always a line, so the list doesn't jump
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text),
            None => ui.label(" "),
        };
        let mut found = std::mem::take(&mut self.found);
        let room = (height - ui.min_rect().height()).max(px(ui, 120.0));
        egui::ScrollArea::vertical().id_salt("loot_found").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            for (i, haul) in found.iter_mut().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.haul_ui(ui, i, haul, ask);
                });
            }
        });
        self.found = found;
    }

    fn haul_ui(&self, ui: &mut egui::Ui, i: usize, haul: &mut Haul, ask: &mut Option<Ask>) {
        let (down, up) = self.loot.movable(haul);
        let first = haul.steps.first();
        let value = first.map(|s| s.value).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("x").on_hover_text("take this off the list").clicked() {
                *ask = Some(Ask::Drop(i));
            }
            ui.strong(self.loot.table_name(&haul.table));
            if self.loot.tables.tables.get(&haul.table).is_some_and(|t| t.d20s > 0 && first.is_some()) {
                let dice = first.map(|s| s.dice.iter().map(u32::to_string).collect::<Vec<_>>().join(" + ")).unwrap_or_default();
                let rolled: u32 = first.map(|s| s.dice.iter().sum()).unwrap_or(0);
                let tip = "move the result: 1 Luck point moves it by up to the location's level (legendary and junk tables: by your LCK)";
                if ui.add_enabled(down, egui::Button::new("-").small()).on_hover_text(tip).clicked() {
                    *ask = Some(Ask::Shift(i, -1));
                }
                ui.strong(value.to_string());
                if ui.add_enabled(up, egui::Button::new("+").small()).on_hover_text(tip).clicked() {
                    *ask = Some(Ask::Shift(i, 1));
                }
                ui.weak(if value == rolled { format!("({dice})") } else { format!("(rolled {rolled}: {dice})") });
            }
        });
        for s in haul.steps.iter().skip(1) {
            ui.weak(format!("then {}: {}", self.loot.table_name(&s.table).to_lowercase(), s.value));
        }
        if haul.items.is_empty() {
            ui.label("nothing");
        }
        for k in 0..haul.items.len() {
            let gifts = self.loot.gifts(&haul.items[k]);
            let item = &mut haul.items[k];
            ui.horizontal_wrapped(|ui| {
                match &item.given {
                    Some(_) => {}
                    None if gifts.is_some() => {
                        if ui.add_enabled(self.target.is_some(), egui::Button::new("give").small()).on_disabled_hover_text("choose who to give it to").clicked() {
                            *ask = Some(Ask::Give(i, k));
                        }
                        ui.add(egui::DragValue::new(&mut item.quantity).range(1..=9999)).on_hover_text("change it for a perk or spent Luck");
                    }
                    None => {}
                }
                let (text, remark) = self.loot.found_name(item);
                let main = egui::RichText::new(text);
                let label = ui.label(if item.given.is_some() { main.weak() } else { main.strong() });
                if let Some(id) = item.row.item {
                    books::source(label, &item.row.kind, id);
                }
                // which piece of armor it is
                if item.row.one_of {
                    if let Some(piece) = self.loot.item_name(&item.row) {
                        ui.weak(format!("- {piece}"));
                    }
                }
                if let Some(who) = &item.given {
                    ui.weak(format!("- given to {who}"));
                } else if !remark.is_empty() {
                    ui.weak(format!("- {remark}"));
                }
            });
        }
    }

    fn result_ui(&self, ui: &mut egui::Ui, g: &Group, dim: bool, open: &mut Option<String>) {
        // pieces of the same armor are one line
        let pieces = g.rows.iter().filter(|r| r.one_of).count();
        let mut listed = false;
        for r in &g.rows {
            if r.one_of && std::mem::replace(&mut listed, true) {
                continue;
            }
            let (text, mut remark) = self.loot.describe(r);
            if r.one_of && pieces > 1 {
                let any = format!("one of {pieces} pieces");
                remark = if remark.is_empty() { any } else { format!("{any}; {remark}") };
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(target) = &r.target {
                    let note = self.tables.iter().find(|t| t.id == *target).map(|t| format!("roll on {}", t.name.to_lowercase()));
                    if ui.link(egui::RichText::new(text).underline()).on_hover_text("open that table").clicked() {
                        *open = Some(format!(">{target}"));
                    }
                    ui.weak(note.unwrap_or_default());
                    return;
                }
                let main = egui::RichText::new(text);
                let label = ui.label(if dim || r.kind == "reroll" { main.weak() } else { main.strong() });
                if let Some(id) = r.item {
                    books::source(label, &r.kind, id);
                }
                if !remark.is_empty() {
                    ui.weak(format!("- {remark}"));
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_db::{Gift, ItemNames, Lying, StackKind};

    fn page() -> LootPage {
        let row = |low, high, item, label: &str| LootRow { low, high, kind: "consumables".into(), item: Some(item), label: label.into(), ..Default::default() };
        let armor = |item| LootRow { low: 40, high: 40, kind: "apparel".into(), item: Some(item), label: "Heavy synth armor".into(), one_of: true, ..Default::default() };
        let rifle = LootRow { low: 39, high: 39, kind: "weapons".into(), item: Some(1), label: "Laser rifle".into(), mods: vec![18, 48], ..Default::default() };
        let mut names = ItemNames::default();
        names.consumables.insert(1, "Stimpak".into());
        names.consumables.insert(2, "RadAway".into());
        names.apparel.insert(1, "Synth, Heavy Head".into());
        names.apparel.insert(2, "Synth, Heavy Torso".into());
        names.weapons.insert(1, "Laser Gun".into());
        let mods = HashMap::from([(18, "long barrel".to_string()), (48, "standard stock".to_string())]);
        let t = LootTable {
            id: "x".into(),
            name: "Chems".into(),
            d20s: 2,
            rows: vec![row(2, 20, 1, ""), row(21, 38, 2, ""), rifle, armor(1), armor(2)],
            ..Default::default()
        };
        LootPage { loot: Loot { names, mods, ..Default::default() }, tables: vec![t], ..Default::default() }
    }

    #[test]
    fn rows_with_one_roll_are_one_result() {
        let p = page();
        let g = groups(&p.tables[0]);
        assert_eq!(g.len(), 4);
        assert_eq!(g[3].rows.len(), 2);
    }

    #[test]
    fn things_are_found_by_either_name() {
        let p = page();
        let t = &p.tables[0];
        assert!(p.table_matches(t, "stim"));
        assert!(p.table_matches(t, "chems"));
        assert!(p.table_matches(t, "laser gun"));
        assert!(p.table_matches(t, "laser rifle"));
        assert!(p.table_matches(t, "heavy torso"));
        assert!(!p.table_matches(t, "minigun"));
        assert_eq!(p.loot.describe(&t.rows[2]), ("Laser rifle".to_string(), "Laser Gun with long barrel, standard stock".to_string()));
    }

    #[test]
    fn small_chances_are_not_nothing() {
        assert_eq!(percent(1.0 / 8000.0), "0.01%");
        assert_eq!(percent(1.0 / 400.0), "0.25%");
        assert_eq!(percent(0.05), "5.0%");
        assert_eq!(percent(0.25), "25%");
    }

    fn found(kind: &str, item: Option<i64>, label: &str, quantity: u32) -> Item {
        Item { row: LootRow { kind: kind.into(), item, label: label.into(), ..Default::default() }, quantity, given: None }
    }

    #[test]
    fn finds_are_kept() {
        let mut p = page();
        p.loot.tables.tables.insert("x".into(), p.tables[0].clone());
        let found = p.loot.find_on("x", "3", &mut p.rng);
        p.add(found);
        // the base is always there; the dice only add to it
        let found = p.loot.find_lying("", &Lying { kind: "ammo".into(), ids: vec![2], dice: "8+4CD".into(), ..Default::default() }, &mut p.rng);
        p.add(found);
        assert!((8..=16).contains(&p.found[0].items[0].quantity));
        p.found.remove(0);
        let found = p.loot.find_lying("", &Lying { kind: "prewar".into(), label: "2d20".into(), ..Default::default() }, &mut p.rng);
        p.add(found);
        let found = p.loot.find_lying("", &Lying { kind: "apparel".into(), ids: vec![1, 2], quantity: 1, label: "Synth armor".into(), ..Default::default() }, &mut p.rng);
        p.add(found);
        p.found[1].items[0].given = Some("Ada".into());
        let kept = p.export_finds();
        assert_eq!(p.found[2].items[0].quantity, 3);
        assert!((2..=40).contains(&p.found[1].items[0].quantity));
        let mut q = page();
        q.import_finds(&kept);
        assert_eq!(q.export_finds(), kept);
        assert!(q.found[0].items[0].row.one_of && q.found[1].items[0].given.is_some());
    }

    #[test]
    fn finds_become_what_a_character_can_own() {
        let mut p = page();
        p.loot.names.ammo.insert(7, "Javelin".into());
        p.loot.names.ammo.insert(8, "Fusion Cell".into());
        let weapon = |name: &str, ammo| fallout_db::WeaponDetail { name: name.into(), ammo_id: Some(ammo), ..Default::default() };
        p.loot.details.weapons.insert(5, weapon("Javelin", 7));
        p.loot.details.weapons.insert(1, weapon("Laser Gun", 8));
        // thrown weapons count as their own ammunition
        assert_eq!(p.loot.gifts(&found("weapons", Some(5), "", 3)), Some(vec![Gift::WeaponOnce(5), Gift::Stack(StackKind::Ammo, 7, 3)]));
        let mut rifle = found("weapons", Some(1), "Laser rifle", 2);
        rifle.row.mods = vec![18, 48];
        assert_eq!(p.loot.gifts(&rifle), Some(vec![Gift::Weapon { id: 1, mods: vec![18, 48] }; 2]));
        assert_eq!(p.loot.gifts(&found("materials", None, "Uncommon materials", 4)), Some(vec![Gift::Junk(1, 4)]));
        assert_eq!(p.loot.gifts(&found("junk", None, "Junk", 2)), Some(vec![Gift::Junk(0, 2)]));
        assert_eq!(p.loot.gifts(&found("text", None, "Note or holotape", 1)), Some(vec![Gift::Misc("Note or holotape".into())]));
        assert_eq!(p.loot.gifts(&found("caps", None, "", 12)), Some(vec![Gift::Caps(12)]));
        // a property goes on something already owned
        assert_eq!(p.loot.gifts(&found("legendary", Some(3), "", 1)), None);
    }
}
