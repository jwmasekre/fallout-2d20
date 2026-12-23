//! The loot tables (3.3.0): every table from the books, with each result's
//! chance, searchable for where something turns up. A roll (3.4.0) lands in
//! the list of what was found, to give to a character.

#[path = "leavings.rs"]
pub(crate) mod leavings;

use std::collections::HashMap;

use eframe::egui;
use fallout_core::loot::{chance, Drop, LootRow, LootTable, LootTables, Outcome};
use fallout_core::custom_tables::CUSTOM;
use fallout_core::rules::matches;
use fallout_core::{Perk, Rng};
use fallout_db::{CharacterSummary, Db, Gift, ItemDetails, ItemNames, Lying, StackKind};
use serde_json::json;
use tokio::runtime::Runtime;

use crate::books;
use crate::scale::px;
use crate::table_editor::{percent, Edit, LootEditor};
use crate::widgets::header;

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

/// Perks that change what a search turns up: Can Do!, Fortune Finder,
/// Pharma Farma, Scrounger, Community Organizer.
const LOOT_PERKS: [i64; 5] = [16, 33, 67, 81, 98];

/// The categories in the order they're listed: (key, heading).
const CATEGORIES: [(&str, &str); 6] = [
    ("custom", "YOUR OWN"),
    ("loot", "LOOT"),
    ("publications", "BOOKS AND MAGAZINES"),
    ("legendary", "LEGENDARY PROPERTIES"),
    ("junk", "JUNK"),
    ("places", "PLACES"),
];

/// One thing found, with its number open to change (a perk, spent Luck).
#[derive(Debug, Clone)]
struct Item {
    row: LootRow,
    quantity: u32,
    /// Who has it now.
    given: Option<String>,
}

/// What one roll turned up.
struct Haul {
    /// The table rolled on.
    table: String,
    outcome: Outcome,
    items: Vec<Item>,
}

pub struct LootPage {
    loaded: bool,
    tables: Vec<LootTable>,
    /// The same tables by id, for rolling.
    by_id: LootTables,
    details: ItemDetails,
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
    names: ItemNames,
    /// Weapon mods as "long barrel", by id.
    mods: HashMap<i64, String>,
    /// Legendary properties: (table, id) -> (name, effect).
    legendary: HashMap<(&'static str, i64), (String, String)>,
    /// Table ids, as opened: the last is showing, "back" returns to the
    /// one that led here.
    path: Vec<String>,
    search: String,
    error: Option<String>,
    /// One of the GM's own, being made or changed.
    editor: Option<LootEditor>,
    /// About saving a table.
    said: Option<(bool, String)>,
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
            by_id: LootTables::default(),
            details: ItemDetails::default(),
            perks: Vec::new(),
            rng: Rng::from_time(),
            rolls: 1,
            found: Vec::new(),
            characters: None,
            target: None,
            target_perks: Vec::new(),
            message: None,
            names: ItemNames::default(),
            mods: HashMap::new(),
            legendary: HashMap::new(),
            path: Vec::new(),
            search: String::new(),
            error: None,
            editor: None,
            said: None,
        }
    }
}

/// This many of a weapon.
pub(crate) fn weapon_gifts(details: &ItemDetails, names: &ItemNames, id: i64, n: u32, mods: &[i64]) -> Vec<Gift> {
    let own_ammo = details.weapons.get(&id).and_then(|w| {
        let ammo = w.ammo_id?;
        (names.ammo.get(&ammo)? == &w.name).then_some(ammo)
    });
    match own_ammo {
        // grenades, knives: one line in the weapons, counted as ammo
        Some(ammo) => vec![Gift::WeaponOnce(id), Gift::Stack(StackKind::Ammo, ammo, n)],
        None => (0..n).map(|_| Gift::Weapon { id, mods: mods.to_vec() }).collect(),
    }
}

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

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.loot_tables().await?, db.load_item_names().await?, db.load_item_details().await?, db.load_perks().await?)) }) {
            Ok((tables, names, details, perks)) => {
                self.legendary = details
                    .weapon_legendary
                    .iter()
                    .map(|l| ("weapon_legendary", l))
                    .chain(details.armor_legendary.iter().map(|l| ("armor_legendary", l)))
                    .map(|(kind, l)| ((kind, l.id), (l.name.clone(), l.effect.clone())))
                    .collect();
                if self.path.is_empty() {
                    self.path.extend(tables.first().map(|t| t.id.clone()));
                }
                self.mods = details
                    .mods
                    .iter()
                    .map(|(id, m)| {
                        let name = m.name.split(" (").next().unwrap_or(&m.name);
                        let slot = m.slot.and_then(|s| details.weapon_slot_names.get(&s));
                        (*id, slot.map(|s| format!("{name} {s}")).unwrap_or_else(|| name.to_string()).to_lowercase())
                    })
                    .collect();
                self.by_id = LootTables { tables: tables.iter().map(|t| (t.id.clone(), t.clone())).collect() };
                self.tables = tables;
                self.details = details;
                self.perks = perks;
                self.names = names;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("could not read the loot tables: {e}")),
        }
    }

    /// The item's own name, before any label.
    fn item_name(&self, r: &LootRow) -> Option<String> {
        let id = r.item?;
        let map = match r.kind.as_str() {
            "consumables" => &self.names.consumables,
            "ammo" => &self.names.ammo,
            "gear" => &self.names.gear,
            "weapons" => &self.names.weapons,
            "apparel" => &self.names.apparel,
            "robot_modules" => &self.names.robot_modules,
            kind => return self.legendary.iter().find(|((k, i), _)| *k == kind && *i == id).map(|(_, (n, _))| n.clone()),
        };
        map.get(&id).cloned()
    }

    /// What a row gives, and a quieter remark about it.
    fn describe(&self, r: &LootRow) -> (String, String) {
        self.describe_as(r, &r.quantity)
    }

    /// The same with this for the quantity ("4", or "2+1CD").
    fn describe_as(&self, r: &LootRow, quantity: &str) -> (String, String) {
        let item = self.item_name(r);
        let mut text = if r.label.is_empty() { item.clone().unwrap_or_default() } else { r.label.clone() };
        match r.kind.as_str() {
            "caps" => text = format!("{quantity} caps"),
            "prewar" => text = format!("Pre-war money worth {quantity} caps"),
            _ if !quantity.is_empty() && quantity != "1" => text.push_str(&format!(" x {quantity}")),
            _ => {}
        }
        let mut remark: Vec<String> = Vec::new();
        if !r.mods.is_empty() {
            let mods: Vec<&str> = r.mods.iter().filter_map(|m| self.mods.get(m)).map(String::as_str).collect();
            remark.push(format!("{} with {}", item.clone().unwrap_or_default(), mods.join(", ")));
        } else if !r.label.is_empty() && !r.one_of {
            // what the app calls it, when the book's name is another
            if let Some(i) = item.filter(|i| matches!(r.kind.as_str(), "weapons") && !i.eq_ignore_ascii_case(&r.label)) {
                remark.push(i);
            }
        }
        if let Some((_, effect)) = r.item.and_then(|id| self.legendary.iter().find(|((k, i), _)| *k == r.kind && *i == id)).map(|(_, v)| v) {
            remark.push(effect.clone());
        }
        if !r.note.is_empty() {
            remark.push(r.note.clone());
        }
        (text, remark.join("; "))
    }

    fn row_matches(&self, r: &LootRow, search: &str) -> bool {
        let (text, remark) = self.describe(r);
        let item = self.item_name(r).unwrap_or_default();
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
            if ui.add(crate::widgets::inverted(ui, "< gm tools")).clicked() {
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
            self.editor = Some(LootEditor::new(table, from.is_some_and(|(_, copy)| copy), &self.names));
            self.said = None;
        }
        if let Some(id) = roll {
            for _ in 0..self.rolls {
                let mut rng = self.rng.clone();
                let outcome = self.by_id.outcome(&id, &mut rng);
                let items = self.items_of(&outcome, &mut rng);
                self.rng = rng;
                self.found.insert(0, Haul { table: id.clone(), outcome, items });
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
        let edit = editor.show(ui, &self.tables, &|r| self.describe_as(r, "").0);
        let (id, name) = (editor.table.id.clone(), editor.table.name.clone());
        let done = match edit {
            Some(Edit::Cancel) => {
                self.said = None;
                return;
            }
            Some(Edit::Save) => runtime.block_on(db.save_loot_table(&editor.table)),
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

    pub(crate) fn name_of(&self, table: &str) -> String {
        self.table_name(table).to_string()
    }

    /// The name of something lying somewhere, with its number.
    pub(crate) fn lying_name(&self, l: &Lying) -> String {
        let row = LootRow { kind: l.kind.clone(), item: l.ids.first().copied(), label: l.label.clone(), ..Default::default() };
        let many = if !l.dice.is_empty() {
            l.dice.replace("CD", " CD")
        } else if l.quantity == 1 { String::new() } else { l.quantity.to_string() };
        match l.kind.as_str() {
            "prewar" if l.quantity == 0 => format!("Pre-war money worth {} caps", l.label),
            _ => self.describe_as(&row, &many).0,
        }
    }

    /// One roll on a table goes on the list; `quantity` instead of the
    /// table's own when it isn't empty.
    pub(crate) fn find_on(&mut self, table: &str, quantity: &str) {
        let mut rng = self.rng.clone();
        let outcome = self.by_id.outcome(table, &mut rng);
        let mut items = self.items_of(&outcome, &mut rng);
        if !quantity.is_empty() {
            if let Some(first) = items.first_mut() {
                first.quantity = fallout_core::roll_quantity(&mut rng, quantity);
            }
        }
        self.rng = rng;
        self.found.insert(0, Haul { table: table.to_string(), outcome, items });
    }

    /// Something that was lying there goes on the list.
    pub(crate) fn find_lying(&mut self, table: &str, l: &Lying) {
        let item = (!l.ids.is_empty()).then(|| l.ids[self.rng.below(l.ids.len() as u32) as usize]);
        let dice = l.kind == "prewar" && l.quantity == 0;
        let quantity = match (dice, l.dice.as_str()) {
            (true, _) => fallout_core::roll_quantity(&mut self.rng, &l.label),
            (_, "") => l.quantity,
            (_, text) => fallout_core::roll_quantity(&mut self.rng, text),
        };
        let row = LootRow {
            kind: l.kind.clone(),
            item,
            label: if dice { String::new() } else { l.label.clone() },
            mods: l.mods.clone(),
            one_of: l.ids.len() > 1,
            ..Default::default()
        };
        self.found.insert(0, Haul { table: table.to_string(), outcome: Outcome::default(), items: vec![Item { row, quantity, given: None }] });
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
        let haul = |h: &Haul| {
            json!({
                "table": h.table,
                "steps": h.outcome.steps.iter().map(|s| json!([s.table, s.dice, s.value])).collect::<Vec<_>>(),
                "items": h.items.iter().map(|i| json!({
                    "kind": i.row.kind, "item": i.row.item, "label": i.row.label, "note": i.row.note, "mods": i.row.mods,
                    "one_of": i.row.one_of, "quantity": i.quantity, "given": i.given,
                })).collect::<Vec<_>>(),
            })
        };
        self.found.iter().map(haul).collect()
    }

    pub(crate) fn import_finds(&mut self, finds: &serde_json::Value) {
        let text = |v: &serde_json::Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
        let step = |s: &serde_json::Value| fallout_core::loot::Step {
            table: s[0].as_str().unwrap_or_default().to_string(),
            dice: s[1].as_array().into_iter().flatten().filter_map(|d| d.as_u64()).map(|d| d as u32).collect(),
            value: s[2].as_u64().unwrap_or(0) as u32,
        };
        let item = |i: &serde_json::Value| Item {
            row: LootRow {
                kind: text(i, "kind"),
                item: i["item"].as_i64(),
                label: text(i, "label"),
                note: text(i, "note"),
                mods: i["mods"].as_array().into_iter().flatten().filter_map(|m| m.as_i64()).collect(),
                one_of: i["one_of"].as_bool().unwrap_or(false),
                ..Default::default()
            },
            quantity: i["quantity"].as_u64().unwrap_or(1) as u32,
            given: i["given"].as_str().map(String::from),
        };
        let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
        self.found = list(finds)
            .iter()
            .map(|h| Haul {
                table: text(h, "table"),
                outcome: Outcome { steps: list(&h["steps"]).iter().map(step).collect(), drops: Vec::new() },
                items: list(&h["items"]).iter().map(item).collect(),
            })
            .collect();
        self.message = None;
    }

    fn items_of(&self, outcome: &Outcome, rng: &mut Rng) -> Vec<Item> {
        let item = |d: &Drop| Item { row: d.row.clone(), quantity: d.quantity, given: None };
        let mut items: Vec<Item> = outcome.drops.iter().map(item).collect();
        // ranged weapons come with their ammunition's standard quantity
        if outcome.steps.iter().any(|s| s.table == "core_ranged") {
            let ammo: Vec<Item> = outcome
                .drops
                .iter()
                .filter_map(|d| self.details.weapons.get(&d.row.item.filter(|_| d.row.kind == "weapons")?)?.ammo_id)
                .filter_map(|a| self.by_id.tables.get("core_ammo")?.rows.iter().find(|r| r.item == Some(a)))
                .map(|r| Item {
                    row: LootRow { note: "comes with it".into(), ..r.clone() },
                    quantity: fallout_core::roll_quantity(rng, &r.quantity),
                    given: None,
                })
                .collect();
            items.extend(ammo);
        }
        items
    }

    /// What giving this adds to a character; `None` for what can't be given
    /// (nothing found, a legendary property).
    fn gifts(&self, item: &Item) -> Option<Vec<Gift>> {
        let (r, n) = (&item.row, item.quantity);
        let many = |text: &str| if n > 1 { format!("{text} x{n}") } else { text.to_string() };
        Some(match (r.kind.as_str(), r.item) {
            ("consumables", Some(id)) => vec![Gift::Stack(StackKind::Consumable, id, n)],
            ("gear", Some(id)) => vec![Gift::Stack(StackKind::Gear, id, n)],
            ("ammo", Some(id)) => vec![Gift::Stack(StackKind::Ammo, id, n)],
            ("weapons", Some(id)) => weapon_gifts(&self.details, &self.names, id, n, &r.mods),
            ("apparel", Some(id)) => (0..n).map(|_| Gift::Apparel(id)).collect(),
            ("robot_modules", Some(id)) => (0..n).map(|_| Gift::Module(id)).collect(),
            ("caps", _) => vec![Gift::Caps(n)],
            ("prewar", _) => vec![Gift::Misc(format!("Pre-war money: {n}"))],
            // coal, from the ore table
            ("materials", _) if fallout_core::junk::Material::named(&r.label).is_some() => vec![Gift::Material(fallout_core::junk::Material::named(&r.label)?, n)],
            ("materials", _) => {
                let slot = ["Common", "Uncommon", "Rare"].iter().position(|w| r.label.starts_with(w))?;
                vec![Gift::Junk(slot, n)]
            }
            ("junk", _) if r.label == "Junk" => vec![Gift::Junk(0, n)],
            ("junk" | "text", _) if r.label != "empty" => vec![Gift::Misc(many(&r.label))],
            _ => return None,
        })
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db) {
        match ask {
            Ask::Clear => self.found.clear(),
            Ask::Drop(i) => {
                self.found.remove(i);
            }
            Ask::Shift(i, by) => {
                let haul = &self.found[i];
                let value = haul.outcome.steps.first().map(|s| i64::from(s.value)).unwrap_or(0) + by;
                let mut rng = self.rng.clone();
                let mut outcome = self.by_id.outcome_at(&haul.table, value.max(0) as u32, &mut rng);
                // the dice stay as they fell
                if let (Some(new), Some(old)) = (outcome.steps.first_mut(), haul.outcome.steps.first()) {
                    new.dice = old.dice.clone();
                }
                let items = self.items_of(&outcome, &mut rng);
                self.rng = rng;
                self.found[i] = Haul { table: haul.table.clone(), outcome, items };
            }
            Ask::Target(id) => {
                self.target_perks.clear();
                match runtime.block_on(db.load_character(&id)) {
                    Ok(r) => {
                        for p in self.perks.iter().filter(|p| LOOT_PERKS.contains(&p.id)) {
                            if let Some((_, rank)) = r.perks.iter().find(|(id, _)| *id == p.id) {
                                self.target_perks.push(format!("{} {rank}: {}", p.name, fallout_core::render_description(&p.description, *rank as u32)));
                            }
                        }
                    }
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
            if let Some(g) = self.gifts(&self.found[*i].items[*k]) {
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

    fn table_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.by_id.tables.get(id).map(|t| t.name.as_str()).unwrap_or(id)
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
            let left = self.found.iter().flat_map(|h| &h.items).any(|x| x.given.is_none() && self.gifts(x).is_some());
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
        let untouched = haul.items.iter().all(|x| x.given.is_none());
        let first = haul.outcome.steps.first();
        let value = first.map(|s| s.value).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("x").on_hover_text("take this off the list").clicked() {
                *ask = Some(Ask::Drop(i));
            }
            ui.strong(self.table_name(&haul.table));
            if let Some(t) = self.by_id.tables.get(&haul.table).filter(|t| t.d20s > 0 && first.is_some()) {
                let dice = first.map(|s| s.dice.iter().map(u32::to_string).collect::<Vec<_>>().join(" + ")).unwrap_or_default();
                let rolled: u32 = first.map(|s| s.dice.iter().sum()).unwrap_or(0);
                let tip = "move the result: 1 Luck point moves it by up to the location's level (legendary and junk tables: by your LCK)";
                if ui.add_enabled(untouched && value > t.d20s, egui::Button::new("-").small()).on_hover_text(tip).clicked() {
                    *ask = Some(Ask::Shift(i, -1));
                }
                ui.strong(value.to_string());
                if ui.add_enabled(untouched && value < t.d20s * 20, egui::Button::new("+").small()).on_hover_text(tip).clicked() {
                    *ask = Some(Ask::Shift(i, 1));
                }
                ui.weak(if value == rolled { format!("({dice})") } else { format!("(rolled {rolled}: {dice})") });
            }
        });
        for s in haul.outcome.steps.iter().skip(1) {
            ui.weak(format!("then {}: {}", self.table_name(&s.table).to_lowercase(), s.value));
        }
        if haul.items.is_empty() {
            ui.label("nothing");
        }
        for k in 0..haul.items.len() {
            let gifts = self.gifts(&haul.items[k]);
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
                let shown = if item.given.is_some() && !matches!(item.row.kind.as_str(), "caps" | "prewar") { item.quantity.to_string() } else { String::new() };
                let (text, remark) = match item.row.kind.as_str() {
                    "caps" if item.given.is_none() => ("caps".to_string(), String::new()),
                    "prewar" if item.given.is_none() => ("caps' worth of pre-war money".to_string(), String::new()),
                    "caps" | "prewar" => self.describe_as(&item.row, &item.quantity.to_string()),
                    _ => self.describe_as(&item.row, &shown),
                };
                let main = egui::RichText::new(text);
                let label = ui.label(if item.given.is_some() { main.weak() } else { main.strong() });
                if let Some(id) = item.row.item {
                    books::source(label, &item.row.kind, id);
                }
                // which piece of armor it is
                if item.row.one_of {
                    if let Some(piece) = self.item_name(&item.row) {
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
            let (text, mut remark) = self.describe(r);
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
        LootPage { names, mods, tables: vec![t], ..Default::default() }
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
        assert_eq!(p.describe(&t.rows[2]), ("Laser rifle".to_string(), "Laser Gun with long barrel, standard stock".to_string()));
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
        p.by_id.tables.insert("x".into(), p.tables[0].clone());
        p.find_on("x", "3");
        // the base is always there; the dice only add to it
        p.find_lying("", &Lying { kind: "ammo".into(), ids: vec![2], dice: "8+4CD".into(), ..Default::default() });
        assert!((8..=16).contains(&p.found[0].items[0].quantity));
        p.found.remove(0);
        p.find_lying("", &Lying { kind: "prewar".into(), label: "2d20".into(), ..Default::default() });
        p.find_lying("", &Lying { kind: "apparel".into(), ids: vec![1, 2], quantity: 1, label: "Synth armor".into(), ..Default::default() });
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
        p.names.ammo.insert(7, "Javelin".into());
        p.names.ammo.insert(8, "Fusion Cell".into());
        let weapon = |name: &str, ammo| fallout_db::WeaponDetail { name: name.into(), ammo_id: Some(ammo), ..Default::default() };
        p.details.weapons.insert(5, weapon("Javelin", 7));
        p.details.weapons.insert(1, weapon("Laser Gun", 8));
        // thrown weapons count as their own ammunition
        assert_eq!(p.gifts(&found("weapons", Some(5), "", 3)), Some(vec![Gift::WeaponOnce(5), Gift::Stack(StackKind::Ammo, 7, 3)]));
        let mut rifle = found("weapons", Some(1), "Laser rifle", 2);
        rifle.row.mods = vec![18, 48];
        assert_eq!(p.gifts(&rifle), Some(vec![Gift::Weapon { id: 1, mods: vec![18, 48] }; 2]));
        assert_eq!(p.gifts(&found("materials", None, "Uncommon materials", 4)), Some(vec![Gift::Junk(1, 4)]));
        assert_eq!(p.gifts(&found("junk", None, "Junk", 2)), Some(vec![Gift::Junk(0, 2)]));
        assert_eq!(p.gifts(&found("text", None, "Note or holotape", 1)), Some(vec![Gift::Misc("Note or holotape".into())]));
        assert_eq!(p.gifts(&found("caps", None, "", 12)), Some(vec![Gift::Caps(12)]));
        // a property goes on something already owned
        assert_eq!(p.gifts(&found("legendary", Some(3), "", 1)), None);
    }
}
