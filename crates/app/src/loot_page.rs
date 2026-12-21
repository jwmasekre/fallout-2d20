//! The loot tables (3.3.0): every table from the books, with each result's
//! chance, searchable for where something turns up. Rolling comes in 3.4.0.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::loot::{chance, LootRow, LootTable};
use fallout_core::rules::matches;
use fallout_db::{Db, ItemNames};
use tokio::runtime::Runtime;

use crate::books;
use crate::scale::px;
use crate::widgets::header;

/// The categories in the order they're listed: (key, heading).
const CATEGORIES: [(&str, &str); 5] = [
    ("loot", "LOOT"),
    ("publications", "BOOKS AND MAGAZINES"),
    ("legendary", "LEGENDARY PROPERTIES"),
    ("junk", "JUNK"),
    ("places", "PLACES"),
];

#[derive(Default)]
pub struct LootPage {
    loaded: bool,
    tables: Vec<LootTable>,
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

fn percent(p: f64) -> String {
    let p = p * 100.0;
    if p < 1.0 {
        format!("{p:.2}%")
    } else if p < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

impl LootPage {
    /// Another database: read it again.
    pub fn forget(&mut self) {
        self.loaded = false;
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.loot_tables().await?, db.load_item_names().await?, db.load_item_details().await?)) }) {
            Ok((tables, names, details)) => {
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
                self.tables = tables;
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
        let item = self.item_name(r);
        let mut text = if r.label.is_empty() { item.clone().unwrap_or_default() } else { r.label.clone() };
        match r.kind.as_str() {
            "caps" => text = format!("{} caps", r.quantity),
            "prewar" => text = format!("Pre-war money worth {} caps", r.quantity),
            _ if !r.quantity.is_empty() && r.quantity != "1" => text.push_str(&format!(" x {}", r.quantity)),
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
        let mut stay = true;
        ui.horizontal_wrapped(|ui| {
            if ui.button("< main menu").clicked() {
                stay = false;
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
            let w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                if let Some(t) = self.path.last().and_then(|id| self.tables.iter().find(|t| t.id == *id)) {
                    self.table_ui(ui, t, &search, &mut open, &mut back);
                }
            });
        });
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

    /// `open` gets a table's id, with ">" in front when a result leads to it.
    fn table_ui(&self, ui: &mut egui::Ui, t: &LootTable, search: &str, open: &mut Option<String>, back: &mut bool) {
        ui.horizontal_wrapped(|ui| {
            if self.path.len() > 1 {
                let from = &self.path[self.path.len() - 2];
                let name = self.tables.iter().find(|x| x.id == *from).map(|x| x.name.to_lowercase()).unwrap_or_default();
                if ui.button(format!("< {name}")).clicked() {
                    *back = true;
                }
            }
            ui.label(egui::RichText::new(&t.name).heading());
            if t.d20s > 0 {
                ui.label(egui::RichText::new(format!("roll {}d20", t.d20s)).strong());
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
}
