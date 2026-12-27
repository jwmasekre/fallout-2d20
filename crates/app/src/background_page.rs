//! The background page: pick a background for the origin, settle its
//! either/or items, and roll on its loot tables. The either/or logic lives in
//! `fallout_core::choices`, the tables in `fallout_core::loot`.

use std::collections::BTreeMap;

use eframe::egui;

use crate::scale::px;
use fallout_core::choices::{ChoiceItem, ResolvedChoices};
use fallout_core::{roll_quantity, Inventory, LootTables, RollTable, Rolled, Rng};
pub use fallout_db::background::offered;
use fallout_db::background::{name_of, only_pack, rolled_label, Kit, Picks, PART_NAMES};
use fallout_db::{BackgroundRow, Db, ItemNames, SourcebookRow};
use tokio::runtime::Runtime;

struct Slot {
    table: RollTable,
    rolled: Option<Rolled>,
}

struct Loaded {
    kit: Kit,
    picks: Picks,
    slots: Vec<Slot>,
}

/// What was saved, to tell later whether the page changed.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundSnapshot {
    selected: Option<i64>,
    picks: Picks,
    rolls: Vec<Option<Rolled>>,
    ammo: BTreeMap<(i64, usize), u32>,
}

pub struct BackgroundView<'a> {
    pub backgrounds: &'a [BackgroundRow],
    pub party_books: &'a [i64],
    pub sourcebooks: &'a [SourcebookRow],
    pub names: &'a ItemNames,
    pub tables: &'a LootTables,
}

pub struct BackgroundPage {
    selected: Option<i64>,
    data: Option<Loaded>,
    /// (background weapon row, ammo entry) -> rolled quantity
    ammo_rolls: BTreeMap<(i64, usize), u32>,
    rng: Rng,
    error: Option<String>,
    /// A saved character's inventory, when the choices that made it are
    /// not stored. Selecting a background again replaces it.
    restored: Option<Inventory>,
    /// They keep this, whichever background they pick (8.0.3).
    carried: Option<Inventory>,
}

impl BackgroundPage {
    pub fn new() -> BackgroundPage {
        BackgroundPage {
            selected: None,
            data: None,
            ammo_rolls: BTreeMap::new(),
            rng: Rng::from_time(),
            error: None,
            restored: None,
            carried: None,
        }
    }

    /// Whether they keep what they have instead of the background's equipment.
    pub fn carry(&mut self, inventory: Option<Inventory>) {
        self.data = None;
        self.ammo_rolls.clear();
        self.restored = inventory.clone().filter(|_| self.selected.is_some());
        // (its choices are still to be made)
        if inventory.is_none() {
            self.selected = None;
        }
        self.carried = inventory;
    }

    /// A background that was already chosen and saved.
    pub fn restored(background_id: i64, inventory: Inventory) -> BackgroundPage {
        let mut page = BackgroundPage::new();
        page.selected = Some(background_id);
        page.restored = Some(inventory);
        page
    }

    pub fn selected(&self) -> Option<i64> {
        self.selected
    }

    #[cfg(test)]
    pub fn pick(&mut self, runtime: &Runtime, db: &Db, row: &BackgroundRow) {
        self.select(runtime, db, row);
    }

    /// Loads a background's items and builds its roll slots.
    fn select(&mut self, runtime: &Runtime, db: &Db, row: &BackgroundRow) {
        if let Some(inventory) = &self.carried {
            self.selected = Some(row.id);
            self.restored = Some(inventory.clone());
            return;
        }
        match runtime.block_on(db.load_kit(row)) {
            Ok(kit) => {
                let slots = kit.rolls().into_iter().map(|table| Slot { table, rolled: None }).collect();
                self.data = Some(Loaded { picks: kit.no_picks(), kit, slots });
                self.selected = Some(row.id);
                self.restored = None;
                self.ammo_rolls.clear();
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Weapons that come with ammo get their quantity rolled once, when the
    /// weapon becomes part of the final selection.
    fn ensure_ammo_rolls(&mut self) {
        for with in self.data.iter().flat_map(|d| d.kit.ammo(&d.picks)) {
            self.ammo_rolls.entry(with.key).or_insert_with(|| roll_quantity(&mut self.rng, &with.quantity));
        }
    }

    /// Every choice made and every table rolled.
    pub fn is_complete(&self) -> bool {
        if self.data.is_none() {
            return self.restored.is_some();
        }
        match &self.data {
            Some(d) => {
                d.picks.iter().all(|p| p.iter().all(|x| x.is_some()))
                    && d.slots.iter().all(|s| s.rolled.is_some())
            }
            None => false,
        }
    }

    pub fn snapshot(&self) -> BackgroundSnapshot {
        let (picks, rolls) = match &self.data {
            Some(d) => (d.picks.clone(), d.slots.iter().map(|s| s.rolled.clone()).collect()),
            None => (Default::default(), Vec::new()),
        };
        BackgroundSnapshot {
            selected: self.selected,
            picks,
            rolls,
            ammo: self.ammo_rolls.clone(),
        }
    }

    /// Everything the character starts with, once the page is complete.
    pub fn inventory(&self) -> Option<Inventory> {
        if self.data.is_none() {
            return self.restored.clone();
        }
        let d = self.data.as_ref()?;
        d.kit.inventory(&d.picks, d.slots.iter().filter_map(|s| s.rolled.as_ref()), |key| self.ammo_rolls.get(&key).copied().unwrap_or(0))
    }

    /// A pack tied to a trait (a Three Families pack) is the only one
    /// offered, so it is picked for the player; a pack that no longer
    /// matches the traits is dropped.
    fn auto_select(&mut self, runtime: &Runtime, db: &Db, view: &BackgroundView, origin_id: i64, trait_ids: &[i64]) {
        let available: Vec<&BackgroundRow> =
            view.backgrounds.iter().filter(|b| offered(b, origin_id, trait_ids)).collect();
        if self.restored.is_none() {
            if let Some(id) = self.selected {
                if !available.iter().any(|b| b.id == id) {
                    self.selected = None;
                    self.data = None;
                    self.ammo_rolls.clear();
                }
            }
            if self.selected.is_none() {
                if let Some(row) = only_pack(view.backgrounds, |book| view.party_books.contains(&book), origin_id, trait_ids) {
                    self.select(runtime, db, row);
                }
            }
        }
    }

    /// The ammunition of the weapons chosen, as rolled.
    fn ammo_lines(&self, names: &ItemNames) -> Vec<String> {
        let list = self.data.iter().flat_map(|d| d.kit.ammo(&d.picks));
        list.map(|with| {
            let n = self.ammo_rolls.get(&with.key).copied().unwrap_or(0);
            format!("{n} {} (rolled from {})", name_of(&names.ammo, with.ammo_id, "ammo"), with.quantity)
        })
        .collect()
    }

    // ------------------------------------------------------------------ UI

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        runtime: &Runtime,
        db: &Db,
        view: &BackgroundView,
        origin_id: i64,
        trait_ids: &[i64],
    ) {
        ui.heading("background select");
        ui.add_space(px(ui, 8.0));

        self.auto_select(runtime, db, view, origin_id, trait_ids);
        let available: Vec<&BackgroundRow> = view
            .backgrounds
            .iter()
            .filter(|b| offered(b, origin_id, trait_ids))
            .collect();
        let selected_text = self
            .selected
            .and_then(|id| available.iter().find(|b| b.id == id))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "select a background".to_string());
        let mut chosen: Option<i64> = None;
        ui.horizontal(|ui| {
            ui.label("background");
            egui::ComboBox::from_id_salt("background_combo")
                .selected_text(selected_text)
                .width(px(ui, 300.0))
                .show_ui(ui, |ui| {
                    for background in &available {
                        let enabled = view.party_books.contains(&background.sourcebook_id);
                        let book = view
                            .sourcebooks
                            .iter()
                            .find(|s| s.id == background.sourcebook_id)
                            .map(|s| s.name.as_str())
                            .unwrap_or("?");
                        let label = if enabled {
                            background.name.clone()
                        } else {
                            format!("{} (disabled: {book} is off for this party)", background.name)
                        };
                        let selected = self.selected == Some(background.id);
                        let response = ui
                            .add_enabled_ui(enabled, |ui| ui.selectable_label(selected, label))
                            .inner;
                        if response.clicked() {
                            chosen = Some(background.id);
                        }
                    }
                });
        });
        if let Some(id) = chosen {
            if self.selected != Some(id) || self.data.is_none() {
                if let Some(row) = view.backgrounds.iter().find(|b| b.id == id) {
                    let row = row.clone();
                    self.select(runtime, db, &row);
                }
            }
        }
        if available.is_empty() {
            ui.label("this origin has no backgrounds");
        }
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(255, 110, 90), error.as_str());
        }

        if self.data.is_none() {
            if self.carried.is_some() {
                let row = self.selected.and_then(|id| view.backgrounds.iter().find(|b| b.id == id));
                if let Some(row) = row {
                    ui.add_space(px(ui, 8.0));
                    ui.label(row.description.as_str());
                    crate::books::line(ui, "backgrounds", row.id);
                }
            } else if self.restored.is_some() {
                ui.add_space(px(ui, 8.0));
                ui.label("this background was chosen and saved earlier; pick it again from the list to redo its choices and rolls");
            }
            return;
        }
        self.ensure_ammo_rolls();

        let names = view.names;
        let ammo_lines = self.ammo_lines(names);
        let Some(d) = self.data.as_mut() else {
            return;
        };
        ui.add_space(px(ui, 8.0));
        ui.label(d.kit.row.description.as_str());
        crate::books::line(ui, "backgrounds", d.kit.row.id);

        // ---- money and loose items
        ui.add_space(px(ui, 8.0));
        ui.label(egui::RichText::new("you start with").strong());
        ui.label(format!("{} caps", d.kit.row.caps));
        for text in &d.kit.row.misc {
            ui.label(text.as_str());
        }
        if d.kit.row.junk > 0 {
            ui.label(format!("{} junk", d.kit.row.junk));
        }
        for gear_id in &d.kit.extras.gear {
            ui.label(name_of(&names.gear, *gear_id, "gear"));
        }

        // ---- items, with the either/or choices
        for (which, title) in PART_NAMES.into_iter().enumerate() {
            choice_section(ui, title, &d.kit.parts[which], &mut d.picks[which], &|item| d.kit.label(names, which, item));
        }

        // ---- ammo that comes with the chosen weapons
        if !ammo_lines.is_empty() {
            ui.add_space(px(ui, 6.0));
            ui.label(egui::RichText::new("ammo for your weapons").strong());
            for line in ammo_lines {
                ui.label(line);
            }
        }

        // ---- table rolls
        if !d.slots.is_empty() {
            ui.add_space(px(ui, 10.0));
            ui.label(egui::RichText::new("rolls").strong());
        }
        let mut roll: Option<usize> = None;
        for (i, slot) in d.slots.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized([px(ui, 110.0), px(ui, 22.0)], egui::Label::new(slot.table.label()));
                let label = if slot.rolled.is_some() { "reroll" } else { "roll" };
                if ui.button(label).clicked() {
                    roll = Some(i);
                }
                match &slot.rolled {
                    Some(rolled) => {
                        ui.label(rolled_label(names, rolled));
                    }
                    None => {
                        ui.label(egui::RichText::new("not rolled yet").weak());
                    }
                }
            });
        }
        if let Some(i) = roll {
            let table = d.slots[i].table;
            d.slots[i].rolled = Some(view.tables.roll(table, &mut self.rng));
        }

        ui.add_space(px(ui, 10.0));
        let complete = d.picks.iter().all(|p| p.iter().all(|x| x.is_some()))
            && d.slots.iter().all(|s| s.rolled.is_some());
        if complete {
            ui.label("everything is chosen and rolled");
        } else {
            ui.label("make every choice and roll every table to continue");
        }
    }
}

fn choice_section(
    ui: &mut egui::Ui,
    title: &str,
    resolved: &ResolvedChoices,
    picks: &mut [Option<usize>],
    label: &dyn Fn(&ChoiceItem) -> String,
) {
    if resolved.fixed.is_empty() && resolved.groups.is_empty() {
        return;
    }
    ui.add_space(px(ui, 8.0));
    ui.label(egui::RichText::new(title).strong());
    for item in &resolved.fixed {
        ui.label(format!("  {}", label(item)));
    }
    for (g, group) in resolved.groups.iter().enumerate() {
        ui.label(egui::RichText::new("choose one:").weak());
        for (i, option) in group.options.iter().enumerate() {
            let parts: Vec<String> = option.items.iter().map(|item| label(item)).collect();
            let selected = picks.get(g).copied().flatten() == Some(i);
            if ui.radio(selected, parts.join(" + ")).clicked() {
                if let Some(slot) = picks.get_mut(g) {
                    *slot = Some(i);
                }
            }
        }
    }
}

#[cfg(computer)]
#[path = "tui/page_background.rs"]
pub(crate) mod tui;
