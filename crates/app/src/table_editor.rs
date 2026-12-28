//! Making the GM's own encounter and loot tables (4.5.2), from scratch or
//! from a copy. The pages that list them save and delete.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::custom_tables::{check, d20s_for, span, spread, CATEGORY, CUSTOM, MOST_D20S};
use fallout_core::encounter_tables::{EncounterRow, EncounterTable, Group, HowMany};
use fallout_core::loot::{chance, LootRow, LootTable};
use fallout_core::{parse_quantity, Rng};
use fallout_net::web::TableEdit;
use fallout_db::{new_id, OwnTable, ItemNames, NpcKind, NpcSummary};

use crate::scale::px;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);

/// In a browser (8.21.0) the server saves and deletes; the page's
/// `table_done` hears how it went.
pub enum TableWish {
    Save(Box<TableEdit>),
    Delete(OwnTable),
}

pub enum Edit {
    Save,
    Cancel,
    Delete,
}

pub(crate) fn percent(p: f64) -> String {
    let p = p * 100.0;
    if p <= 0.0 {
        "never".into()
    } else if p < 1.0 {
        format!("{p:.2}%")
    } else if p < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

/// What both editors have at the top. Returns what to do, and whether the
/// results should be spread over the dice.
struct Head {
    new: bool,
    confirm: bool,
}

impl Head {
    #[allow(clippy::too_many_arguments)]
    fn ui(&mut self, ui: &mut egui::Ui, name: &mut String, d20s: &mut u32, note: &mut String, ranges: &[(u32, u32)], first: bool, missing: Option<&str>) -> (Option<Edit>, bool) {
        let (mut edit, mut even) = (None, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(if self.new { "a new table" } else { "changing" }).heading());
            ui.add(egui::TextEdit::singleline(name).id_salt("table_name").hint_text("name").desired_width(px(ui, 260.0)));
            if ui.add_enabled(!name.trim().is_empty() && missing.is_none(), egui::Button::new(egui::RichText::new("save").strong())).clicked() {
                edit = Some(Edit::Save);
            }
            if ui.add(crate::widgets::inverted(ui, "cancel")).on_hover_text("without saving").clicked() {
                edit = Some(Edit::Cancel);
            }
            if !self.new {
                if self.confirm {
                    if ui.button(egui::RichText::new("yes, delete it").color(WARN)).clicked() {
                        edit = Some(Edit::Delete);
                    }
                    if ui.button("keep").clicked() {
                        self.confirm = false;
                    }
                } else if ui.button("delete").clicked() {
                    self.confirm = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("roll");
            ui.add(egui::DragValue::new(d20s).range(1..=MOST_D20S).suffix("d20")).on_hover_text("added up: more dice give more results, with the middle ones likelier");
            let (low, high) = span(*d20s);
            ui.weak(format!("{low} to {high}, {} totals", high - low + 1));
            let fits = ranges.len() <= (high - low + 1) as usize;
            if ui.add_enabled(fits && !ranges.is_empty(), egui::Button::new("spread the results out")).on_hover_text("new numbers for all of them, in this order, about as likely as each other").clicked() {
                even = true;
            }
            if !fits {
                ui.colored_label(WARN, format!("too many results for that: {}d20 has room", d20s_for(ranges.len())));
            }
        });
        ui.add(egui::TextEdit::singleline(note).id_salt("table_note").hint_text("a note: when to roll on it").desired_width(ui.available_width()));
        // always one line, so the page doesn't jump
        let text = missing.map(str::to_string).into_iter().chain(check(*d20s, ranges, first)).collect::<Vec<_>>().join("; ");
        ui.add(egui::Label::new(egui::RichText::new(if text.is_empty() { " " } else { &text }).color(WARN)).truncate());
        (edit, even)
    }
}

/// "3 to 7, 12%"; returns whether it was moved or removed.
enum RowAsk {
    Remove,
    Up,
}

fn range_ui(ui: &mut egui::Ui, d20s: u32, low: &mut u32, high: &mut u32, can_up: bool) -> Option<RowAsk> {
    let mut ask = None;
    let most = span(d20s).1;
    ui.horizontal(|ui| {
        if ui.small_button("x").on_hover_text("take this result out").clicked() {
            ask = Some(RowAsk::Remove);
        }
        if ui.add_enabled(can_up, egui::Button::new("^").small()).on_hover_text("swap with the one above").clicked() {
            ask = Some(RowAsk::Up);
        }
        let single = low == high;
        if ui.add(egui::DragValue::new(low).range(1..=most)).on_hover_text("from").changed() && (single || *high < *low) {
            *high = *low;
        }
        ui.label("to");
        ui.add(egui::DragValue::new(high).range(*low..=most));
        ui.weak(percent(chance(d20s.max(1), *low, *high)));
    });
    ask
}

/// The next number after the last result.
fn next_free(d20s: u32, ranges: impl Iterator<Item = u32>) -> u32 {
    let (low, high) = span(d20s);
    ranges.max().map(|h| h + 1).unwrap_or(low).clamp(low, high)
}

/// A menu with a box to search in; returns what's picked.
pub(crate) fn search_menu<T: Clone>(ui: &mut egui::Ui, label: &str, find: &mut String, list: &[(String, T)]) -> Option<T> {
    let mut picked = None;
    ui.menu_button(label, |ui| {
        ui.set_min_width(px(ui, 300.0));
        ui.add(egui::TextEdit::singleline(find).id_salt("menu_find").hint_text("find").desired_width(px(ui, 280.0)));
        let want = find.trim().to_lowercase();
        let shown: Vec<&(String, T)> = list.iter().filter(|(n, _)| want.is_empty() || n.to_lowercase().contains(&want)).collect();
        if shown.is_empty() {
            ui.weak("nothing like that");
        }
        let line = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical().max_height(px(ui, 380.0)).show_rows(ui, line, shown.len(), |ui, range| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (name, value) in &shown[range] {
                if ui.selectable_label(false, name.as_str()).clicked() {
                    picked = Some(value.clone());
                    ui.close_menu();
                }
            }
        });
    });
    if picked.is_some() {
        find.clear();
    }
    picked
}

// ------------------------------------------------------------- encounters

pub struct EncounterEditor {
    pub table: EncounterTable,
    /// As it was when it was opened; None for a new one.
    pub was: Option<EncounterTable>,
    head: Head,
    find: String,
    npcs: Vec<(String, (String, String))>,
    names: HashMap<(String, String), String>,
}

/// (how it's written, what it says)
const COUNTS: [(&str, &str); 7] = [
    ("1", "a number, or dice"),
    ("1+1CD", "1+1 CD"),
    ("2+2CD", "2+2 CD"),
    ("pcs", "as many as the party"),
    ("pcs+1", "one more than the party"),
    ("3xpcs", "three times the party"),
    ("~fit", "enough for an average fight"),
];

impl EncounterEditor {
    /// `from`: the table to start from; one of the GM's own is changed
    /// itself unless it's to be a copy.
    pub fn new(from: Option<&EncounterTable>, copy: bool, npcs: &mut dyn Iterator<Item = &NpcSummary>) -> EncounterEditor {
        let mut table = from.cloned().unwrap_or_else(|| EncounterTable { d20s: 1, ..Default::default() });
        let new = copy || from.is_none();
        if new {
            table.id = new_id();
            if from.is_some() {
                table.name = format!("{} (mine)", table.name);
            }
            table.category = CATEGORY.into();
            table.sourcebook_id = CUSTOM;
            table.page = None;
            // cards become numbers
            if std::mem::take(&mut table.deck) {
                table.d20s = d20s_for(table.rows.len());
                let ranges = spread(table.d20s, table.rows.len()).unwrap_or_default();
                for (r, (low, high)) in table.rows.iter_mut().zip(ranges) {
                    (r.low, r.high) = (low, high);
                }
            }
            // the numbers are the GM's now
            for g in table.rows.iter_mut().flat_map(|r| &mut r.who) {
                if let Some(n) = g.count.strip_prefix('~').filter(|n| *n != "fit") {
                    g.count = n.to_string();
                }
            }
        }
        let mut list: Vec<(String, (String, String))> = npcs
            .map(|n| (format!("{} (level {}, {})", n.name, n.level, n.sourcebook), (if n.kind == NpcKind::Creature { "creature" } else { "character" }.to_string(), n.id.clone())))
            .collect();
        list.sort_by_key(|(n, _)| n.to_lowercase());
        let names = list.iter().map(|(n, k)| (k.clone(), n.split(" (level").next().unwrap_or(n).to_string())).collect();
        EncounterEditor { table, was: from.filter(|_| !new).cloned(), head: Head { new, confirm: false }, find: String::new(), npcs: list, names }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tables: &[EncounterTable]) -> Option<Edit> {
        let t = &mut self.table;
        let mut test = Rng::new(1);
        let bad = |g: &Group, rng: &mut Rng| g.npcs.is_empty() || HowMany::read(g.count.trim(), 4, rng).is_none();
        let ready = !t.rows.is_empty() && t.rows.iter().all(|r| !r.title.trim().is_empty() && !r.who.iter().any(|g| bad(g, &mut test)));
        let ranges: Vec<(u32, u32)> = t.rows.iter().map(|r| (r.low, r.high)).collect();
        let (edit, even) = self.head.ui(ui, &mut t.name, &mut t.d20s, &mut t.note, &ranges, true, (!ready).then_some("to save it, every result needs a title"));
        if even {
            for (r, (low, high)) in t.rows.iter_mut().zip(spread(t.d20s, ranges.len()).unwrap_or_default()) {
                (r.low, r.high) = (low, high);
            }
        }
        ui.separator();
        let mut todo = None;
        let (find, npcs, names) = (&mut self.find, &self.npcs, &self.names);
        egui::ScrollArea::vertical().id_salt("encounter_editor").auto_shrink([false, false]).show(ui, |ui| {
            let wide = ui.available_width() - px(ui, 16.0);
            for (i, r) in t.rows.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(wide);
                        if let Some(a) = range_ui(ui, t.d20s, &mut r.low, &mut r.high, i > 0) {
                            todo = Some((i, a));
                        }
                        let w = ui.available_width();
                        ui.add(egui::TextEdit::singleline(&mut r.title).id_salt("title").hint_text("what it is").desired_width(w));
                        ui.add(egui::TextEdit::multiline(&mut r.text).id_salt("text").hint_text("what happens").desired_rows(1).desired_width(w));
                        encounter_row(ui, r, &t.id, tables, npcs, names, find);
                    });
                });
            }
            if ui.button(egui::RichText::new("+ a result").strong()).clicked() {
                let low = next_free(t.d20s, t.rows.iter().map(|r| r.high));
                t.rows.push(EncounterRow { low, high: low, times: 1, ..Default::default() });
            }
        });
        match todo {
            Some((i, RowAsk::Remove)) => {
                t.rows.remove(i);
            }
            Some((i, RowAsk::Up)) => {
                // the numbers stay, what happens moves
                let (a, b) = ((t.rows[i - 1].low, t.rows[i - 1].high), (t.rows[i].low, t.rows[i].high));
                t.rows.swap(i - 1, i);
                (t.rows[i - 1].low, t.rows[i - 1].high) = a;
                (t.rows[i].low, t.rows[i].high) = b;
            }
            None => {}
        }
        if matches!(edit, Some(Edit::Save)) {
            for g in t.rows.iter_mut().flat_map(|r| &mut r.who) {
                g.count = g.count.trim().to_string();
            }
            t.rows.sort_by_key(|r| r.low);
        }
        edit
    }
}

fn encounter_row(
    ui: &mut egui::Ui,
    r: &mut EncounterRow,
    own: &str,
    tables: &[EncounterTable],
    npcs: &[(String, (String, String))],
    names: &HashMap<(String, String), String>,
    find: &mut String,
) {
    let mut gone = None;
    for (k, g) in r.who.iter_mut().enumerate() {
        ui.push_id(("who", k), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("x").on_hover_text("take them out").clicked() {
                    gone = Some(k);
                }
                // a number or dice is typed, the rest are phrases
                let phrase = COUNTS.iter().find(|(count, _)| *count == g.count && count.contains(['p', '~'])).map(|(_, text)| *text);
                if phrase.is_none() {
                    let ok = HowMany::read(g.count.trim(), 4, &mut Rng::new(1)).is_some();
                    let mut field = egui::TextEdit::singleline(&mut g.count).id_salt("count").desired_width(px(ui, 80.0));
                    if !ok {
                        field = field.text_color(WARN);
                    }
                    ui.add(field).on_hover_text("how many: 3, 2+1CD or 1+1d6");
                }
                ui.menu_button(phrase.unwrap_or("how many"), |ui| {
                    for (count, text) in COUNTS {
                        if ui.button(text).clicked() {
                            g.count = count.into();
                            ui.close_menu();
                        }
                    }
                });
                let mut out = None;
                for (j, n) in g.npcs.iter().enumerate() {
                    if j > 0 {
                        ui.weak("or");
                    }
                    ui.label(names.get(n).map(String::as_str).unwrap_or("someone who's gone"));
                    if g.npcs.len() > 1 && ui.small_button("x").clicked() {
                        out = Some(j);
                    }
                }
                if let Some(j) = out {
                    g.npcs.remove(j);
                }
                if let Some(n) = search_menu(ui, "+ or another", find, npcs) {
                    g.npcs.push(n);
                }
                ui.checkbox(&mut g.friendly, "not looking for a fight").on_hover_text("left out of how hard it is");
            });
        });
    }
    if let Some(k) = gone {
        r.who.remove(k);
    }
    ui.horizontal_wrapped(|ui| {
        ui.push_id("add_who", |ui| {
            if let Some(n) = search_menu(ui, "+ who", find, npcs) {
                r.who.push(Group { npcs: vec![n], count: "1".into(), friendly: false });
            }
        });
        let list: Vec<(String, Option<String>)> =
            [("nothing more".to_string(), None)].into_iter().chain(tables.iter().map(|t| (t.name.clone(), Some(t.id.clone()))).filter(|(_, id)| id.as_deref() != Some(own))).collect();
        let to = r.target.as_ref().map(|id| tables.iter().find(|t| t.id == *id).map(|t| t.name.as_str()).unwrap_or("a table that's gone"));
        ui.push_id("then", |ui| {
            let label = to.map(|n| format!("then: {n}")).unwrap_or_else(|| "then roll on...".into());
            if let Some(id) = search_menu(ui, &label, find, &list) {
                r.target = id;
            }
        });
        if r.target.is_some() {
            let suffix = if r.times == 1 { " time" } else { " times" };
            ui.add(egui::DragValue::new(&mut r.times).range(1..=6).suffix(suffix));
            if r.times > 1 {
                ui.checkbox(&mut r.repeats, "the same twice is fine");
            }
        }
    });
}

// ------------------------------------------------------------------ loot

/// Everything a roll finds.
struct Result {
    low: u32,
    high: u32,
    rows: Vec<LootRow>,
}

pub struct LootEditor {
    pub table: LootTable,
    pub was: Option<LootTable>,
    results: Vec<Result>,
    head: Head,
    find: String,
    /// The names of what can be found, by kind.
    items: Vec<(&'static str, &'static str, Vec<(String, i64)>)>,
}

/// The kinds without an item of their own: (kind, label, what it's called)
const PLAIN: [(&str, &str, &str); 10] = [
    ("text", "empty", "nothing"),
    ("caps", "", "caps"),
    ("prewar", "", "pre-war money"),
    ("junk", "Junk", "junk"),
    ("materials", "Common materials", "common materials"),
    ("materials", "Uncommon materials", "uncommon materials"),
    ("materials", "Rare materials", "rare materials"),
    ("text", "", "something else"),
    ("table", "", "another table"),
    ("reroll", "roll again", "roll again"),
];

impl LootEditor {
    pub fn new(from: Option<&LootTable>, copy: bool, names: &ItemNames) -> LootEditor {
        let mut table = from.cloned().unwrap_or_else(|| LootTable { d20s: 1, ..Default::default() });
        let new = copy || from.is_none();
        if new {
            table.id = new_id();
            if from.is_some() {
                table.name = format!("{} (mine)", table.name);
            }
            table.category = CATEGORY.into();
            table.sourcebook_id = CUSTOM;
            table.page = None;
        }
        let mut results: Vec<Result> = Vec::new();
        for r in std::mem::take(&mut table.rows) {
            match results.last_mut() {
                Some(g) if (g.low, g.high) == (r.low, r.high) => g.rows.push(r),
                _ => results.push(Result { low: r.low, high: r.high, rows: vec![r] }),
            }
        }
        // one that isn't rolled on in the book
        if table.d20s == 0 {
            table.d20s = 1;
            for r in &mut results {
                (r.low, r.high) = span(1);
            }
        }
        let sorted = |map: &HashMap<i64, String>| {
            let mut v: Vec<(String, i64)> = map.iter().map(|(id, n)| (n.clone(), *id)).collect();
            v.sort_by_key(|(n, id)| (n.to_lowercase(), *id));
            v
        };
        let items = vec![
            ("weapons", "weapon", sorted(&names.weapons)),
            ("ammo", "ammo", sorted(&names.ammo)),
            ("apparel", "apparel", sorted(&names.apparel)),
            ("consumables", "consumable", sorted(&names.consumables)),
            ("gear", "gear", sorted(&names.gear)),
            ("robot_modules", "robot module", sorted(&names.robot_modules)),
        ];
        LootEditor { table, was: from.filter(|_| !new).cloned(), results, head: Head { new, confirm: false }, find: String::new(), items }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tables: &[LootTable], name: &dyn Fn(&LootRow) -> String) -> Option<Edit> {
        let t = &mut self.table;
        let whole = |r: &LootRow| {
            (r.quantity.trim().is_empty() || parse_quantity(&r.quantity).is_some())
                && match r.kind.as_str() {
                    "text" => !r.label.trim().is_empty(),
                    "table" => r.target.is_some(),
                    "caps" | "prewar" => !r.quantity.trim().is_empty(),
                    _ => true,
                }
        };
        let ready = !self.results.is_empty() && self.results.iter().all(|g| !g.rows.is_empty() && g.rows.iter().all(whole));
        let ranges: Vec<(u32, u32)> = self.results.iter().map(|r| (r.low, r.high)).collect();
        let (edit, even) = self.head.ui(ui, &mut t.name, &mut t.d20s, &mut t.note, &ranges, false, (!ready).then_some("to save it, every result needs something in it, with a number that reads"));
        if even {
            for (r, (low, high)) in self.results.iter_mut().zip(spread(t.d20s, ranges.len()).unwrap_or_default()) {
                (r.low, r.high) = (low, high);
            }
        }
        ui.separator();
        let mut todo = None;
        let (find, items) = (&mut self.find, &self.items);
        let results = &mut self.results;
        egui::ScrollArea::vertical().id_salt("loot_editor").auto_shrink([false, false]).show(ui, |ui| {
            let wide = ui.available_width() - px(ui, 16.0);
            for (i, g) in results.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(wide);
                        if let Some(a) = range_ui(ui, t.d20s, &mut g.low, &mut g.high, i > 0) {
                            todo = Some((i, a));
                        }
                        let mut gone = None;
                        let many = g.rows.len() > 1;
                        for (k, r) in g.rows.iter_mut().enumerate() {
                            ui.push_id(k, |ui| {
                                if loot_row(ui, r, many, whole(r), &t.id, tables, name, find) {
                                    gone = Some(k);
                                }
                            });
                        }
                        if let Some(k) = gone {
                            g.rows.remove(k);
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(if g.rows.is_empty() { "add" } else { "and" });
                            for (kind, label, list) in items {
                                ui.push_id(*kind, |ui| {
                                    if let Some(id) = search_menu(ui, label, find, list) {
                                        g.rows.push(LootRow { kind: kind.to_string(), item: Some(id), ..Default::default() });
                                    }
                                });
                            }
                            ui.menu_button("other", |ui| {
                                for (kind, label, text) in PLAIN {
                                    if ui.button(text).clicked() {
                                        let quantity = if matches!(kind, "caps" | "prewar") { "1d20" } else { "" };
                                        g.rows.push(LootRow { kind: kind.into(), label: label.into(), quantity: quantity.into(), ..Default::default() });
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    });
                });
            }
            if ui.button(egui::RichText::new("+ a result").strong()).clicked() {
                let low = next_free(t.d20s, results.iter().map(|r| r.high));
                results.push(Result { low, high: low, rows: Vec::new() });
            }
        });
        match todo {
            Some((i, RowAsk::Remove)) => {
                results.remove(i);
            }
            Some((i, RowAsk::Up)) => {
                let (up, down) = results.split_at_mut(i);
                std::mem::swap(&mut up[i - 1].rows, &mut down[0].rows);
            }
            None => {}
        }
        if matches!(edit, Some(Edit::Save)) {
            results.sort_by_key(|r| r.low);
            t.rows = results.iter().flat_map(|g| g.rows.iter().map(|r| LootRow { low: g.low, high: g.high, ..r.clone() })).collect();
        }
        edit
    }
}

/// One thing in a result; `true` to take it out.
#[allow(clippy::too_many_arguments)]
fn loot_row(ui: &mut egui::Ui, r: &mut LootRow, many: bool, whole: bool, own: &str, tables: &[LootTable], name: &dyn Fn(&LootRow) -> String, find: &mut String) -> bool {
    let mut gone = false;
    ui.horizontal_wrapped(|ui| {
        gone = ui.small_button("x").on_hover_text("take it out").clicked();
        match r.kind.as_str() {
            "text" => {
                ui.add(egui::TextEdit::singleline(&mut r.label).id_salt("label").hint_text("what it is").desired_width(px(ui, 260.0)));
            }
            "table" => {
                let list: Vec<(String, (String, String))> = tables.iter().filter(|t| t.id != own).map(|t| (t.name.clone(), (t.id.clone(), t.name.clone()))).collect();
                let now = r.target.as_ref().map(|id| tables.iter().find(|t| t.id == *id).map(|t| t.name.as_str()).unwrap_or("a table that's gone"));
                let label = now.map(|n| format!("roll on: {n}")).unwrap_or_else(|| "pick a table".into());
                if let Some((id, name)) = search_menu(ui, &label, find, &list) {
                    r.target = Some(id);
                    r.label = name;
                }
                return;
            }
            "reroll" => {
                ui.label("roll again");
                return;
            }
            "caps" => {
                ui.label("caps");
            }
            "prewar" => {
                ui.label("pre-war money, worth in caps");
            }
            _ => {
                ui.label(name(r));
            }
        }
        let mut field = egui::TextEdit::singleline(&mut r.quantity).id_salt("quantity").hint_text("1").desired_width(px(ui, 90.0));
        if !whole {
            field = field.text_color(WARN);
        }
        ui.label("x");
        ui.add(field).on_hover_text("how many: 3, 2+1CD, 10x(2+1CD) or 2d20; empty is one");
        ui.add(egui::TextEdit::singleline(&mut r.note).id_salt("note").hint_text("a note").desired_width(px(ui, 200.0)));
        if many || r.one_of {
            ui.checkbox(&mut r.one_of, "only one of these").on_hover_text("of the things in this result with this ticked, one is found; those without always are");
        }
    });
    gone
}
