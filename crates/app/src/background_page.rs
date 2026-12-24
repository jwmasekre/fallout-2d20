//! The background page: pick a background for the origin, settle its
//! either/or items, and roll on its loot tables. The either/or logic lives in
//! `fallout_core::choices`, the tables in `fallout_core::loot`.

use std::collections::{BTreeMap, HashMap};

use eframe::egui;

use crate::scale::px;
use fallout_core::choices::{ChoiceItem, ResolvedChoices};
use fallout_core::{roll_quantity, Found, Inventory, LootTables, RollTable, Rolled, Rng};
use fallout_db::{
    BackgroundExtras, BackgroundItems, BackgroundRow, Db, DbError, ItemNames, SourcebookRow,
};
use tokio::runtime::Runtime;

/// Indexes into `Loaded::picks`.
const WEAPONS: usize = 0;
const APPAREL: usize = 1;
const CONSUMABLES: usize = 2;
const MODULES: usize = 3;

struct Slot {
    table: RollTable,
    rolled: Option<Rolled>,
}

struct Loaded {
    row: BackgroundRow,
    weapons: ResolvedChoices,
    apparel: ResolvedChoices,
    consumables: ResolvedChoices,
    modules: ResolvedChoices,
    extras: BackgroundExtras,
    /// One entry per choice group of each category.
    picks: [Vec<Option<usize>>; 4],
    slots: Vec<Slot>,
}

/// What was saved, to tell later whether the page changed.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundSnapshot {
    selected: Option<i64>,
    picks: [Vec<Option<usize>>; 4],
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

fn name_of(map: &HashMap<i64, String>, id: i64, kind: &str) -> String {
    map.get(&id).cloned().unwrap_or_else(|| format!("{kind} {id}"))
}

fn found_label(names: &ItemNames, found: &Found) -> String {
    match found {
        Found::Text(text) => text.clone(),
        Found::Consumable { id, quantity } => {
            format!("{} x{}", name_of(&names.consumables, *id, "consumable"), quantity)
        }
        Found::Gear { id, quantity } => format!("{} x{}", name_of(&names.gear, *id, "gear"), quantity),
        Found::Ammo { id, quantity, note } => {
            let mut text = format!("{} {}", quantity, name_of(&names.ammo, *id, "ammo"));
            if !note.is_empty() {
                text.push_str(&format!(" ({note})"));
            }
            text
        }
        Found::Money { prewar: false, amount } => format!("{amount} caps"),
        Found::Money { prewar: true, amount } => format!("pre-war money: {amount}"),
        Found::RobotModule(id) => name_of(&names.robot_modules, *id, "module"),
        Found::Weapon(id) => name_of(&names.weapons, *id, "weapon"),
        Found::Apparel(id) => name_of(&names.apparel, *id, "apparel"),
    }
}

fn chosen_items(d: &Loaded, which: usize) -> Option<Vec<ChoiceItem>> {
    let resolved = match which {
        WEAPONS => &d.weapons,
        APPAREL => &d.apparel,
        CONSUMABLES => &d.consumables,
        _ => &d.modules,
    };
    let picks: Option<Vec<usize>> = d.picks[which].iter().copied().collect();
    resolved.apply(&picks?).ok()
}

/// A background is offered for the origin, and, when it is tied to a trait,
/// only to characters with that trait.
pub fn offered(b: &BackgroundRow, origin_id: i64, trait_ids: &[i64]) -> bool {
    b.origin_id == origin_id && b.trait_id.map(|t| trait_ids.contains(&t)).unwrap_or(true)
}

/// What a background gives, one line per item or choice, for showing before
/// it is picked ("one of: A / B and C").
pub fn equipment_summary(runtime: &Runtime, db: &Db, row: &BackgroundRow, names: &ItemNames) -> Result<Vec<String>, DbError> {
    let (weapons, apparel, consumables, modules, extras) = runtime.block_on(async {
        Ok::<_, DbError>((
            db.load_background_choices(BackgroundItems::Weapons, row.id).await?,
            db.load_background_choices(BackgroundItems::Apparel, row.id).await?,
            db.load_background_choices(BackgroundItems::Consumables, row.id).await?,
            db.load_background_choices(BackgroundItems::RobotModules, row.id).await?,
            db.load_background_extras(row.id).await?,
        ))
    })?;
    let weapon_text = |item: &ChoiceItem| {
        let mut text = name_of(&names.weapons, item.item_id, "weapon");
        for r in &item.row_ids {
            if let Some(m) = extras.weapon_mods.get(r) {
                text = format!("{text} ({})", name_of(&names.weapon_mods, *m, "mod"));
            }
            for (ammo, q) in extras.weapon_ammo.get(r).into_iter().flatten() {
                text.push_str(&format!(" with {q} {}", name_of(&names.ammo, *ammo, "ammo")));
            }
        }
        text
    };
    fn plain<'m>(map: &'m HashMap<i64, String>, kind: &'static str) -> impl Fn(&ChoiceItem) -> String + 'm {
        move |item: &ChoiceItem| {
            let name = name_of(map, item.item_id, kind);
            if item.quantity > 1 { format!("{name} x{}", item.quantity) } else { name }
        }
    }
    let mut lines = Vec::new();
    let mut add = |resolved: &ResolvedChoices, text: &dyn Fn(&ChoiceItem) -> String| {
        for item in &resolved.fixed {
            lines.push(text(item));
        }
        for group in &resolved.groups {
            let options: Vec<String> = group
                .options
                .iter()
                .map(|o| o.items.iter().map(text).collect::<Vec<_>>().join(" and "))
                .collect();
            lines.push(format!("one of: {}", options.join(" / ")));
        }
    };
    add(&weapons, &weapon_text);
    add(&apparel, &plain(&names.apparel, "apparel"));
    add(&consumables, &plain(&names.consumables, "consumable"));
    add(&modules, &plain(&names.robot_modules, "module"));
    for g in &extras.gear {
        lines.push(name_of(&names.gear, *g, "gear"));
    }
    if row.caps > 0 {
        lines.push(format!("{} caps", row.caps));
    }
    lines.extend(row.misc.iter().cloned());
    for (count, table) in [
        (row.trinket, "trinket"),
        (row.food, "food"),
        (row.forage, "forage"),
        (row.beverage, "beverage"),
        (row.chem, "chem"),
        (row.ammo, "ammo"),
        (row.aid, "aid"),
        (row.odd, "oddity"),
        (row.outcast, "outcast"),
    ] {
        if count > 0 {
            lines.push(format!("{count} {table} roll{}", if count > 1 { "s" } else { "" }));
        }
    }
    Ok(lines)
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
        let loaded = runtime.block_on(async {
            Ok::<_, DbError>((
                db.load_background_choices(BackgroundItems::Weapons, row.id).await?,
                db.load_background_choices(BackgroundItems::Apparel, row.id).await?,
                db.load_background_choices(BackgroundItems::Consumables, row.id).await?,
                db.load_background_choices(BackgroundItems::RobotModules, row.id).await?,
                db.load_background_extras(row.id).await?,
            ))
        });
        match loaded {
            Ok((weapons, apparel, consumables, modules, extras)) => {
                let counts = [
                    (RollTable::Trinket, row.trinket),
                    (RollTable::Food, row.food),
                    (RollTable::Forage, row.forage),
                    (RollTable::Beverage, row.beverage),
                    (RollTable::Chem, row.chem),
                    (RollTable::Ammo, row.ammo),
                    (RollTable::Aid, row.aid),
                    (RollTable::Odd, row.odd),
                    (RollTable::Outcast, row.outcast),
                ];
                let mut slots = Vec::new();
                for (table, count) in counts {
                    for _ in 0..count {
                        slots.push(Slot { table, rolled: None });
                    }
                }
                let picks = [
                    vec![None; weapons.groups.len()],
                    vec![None; apparel.groups.len()],
                    vec![None; consumables.groups.len()],
                    vec![None; modules.groups.len()],
                ];
                self.data = Some(Loaded {
                    row: row.clone(),
                    weapons,
                    apparel,
                    consumables,
                    modules,
                    extras,
                    picks,
                    slots,
                });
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
        let mut wanted: Vec<((i64, usize), String)> = Vec::new();
        if let Some(d) = self.data.as_ref() {
            if let Some(weapons) = chosen_items(d, WEAPONS) {
                for item in &weapons {
                    for row in &item.row_ids {
                        for (i, (_, expr)) in d.extras.weapon_ammo.get(row).into_iter().flatten().enumerate() {
                            wanted.push(((*row, i), expr.clone()));
                        }
                    }
                }
            }
        }
        for (key, expr) in wanted {
            if !self.ammo_rolls.contains_key(&key) {
                let quantity = roll_quantity(&mut self.rng, &expr);
                self.ammo_rolls.insert(key, quantity);
            }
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
        let weapons = chosen_items(d, WEAPONS)?;
        let apparel = chosen_items(d, APPAREL)?;
        let consumables = chosen_items(d, CONSUMABLES)?;
        let modules = chosen_items(d, MODULES)?;

        let mut inv = Inventory {
            caps: d.row.caps,
            misc: d.row.misc.clone(),
            junk: d.row.junk,
            ..Inventory::default()
        };
        for item in &weapons {
            for row in &item.row_ids {
                inv.add_weapon(item.item_id, d.extras.weapon_mods.get(row).copied());
                for (i, (ammo_id, _)) in d.extras.weapon_ammo.get(row).into_iter().flatten().enumerate() {
                    let quantity = self.ammo_rolls.get(&(*row, i)).copied().unwrap_or(0);
                    inv.add_ammo(*ammo_id, quantity);
                }
            }
        }
        for item in &apparel {
            inv.apparel.push(item.item_id);
        }
        for item in &consumables {
            inv.add_consumable(item.item_id, item.quantity);
        }
        for item in &modules {
            inv.robot_modules.push(item.item_id);
        }
        for gear_id in &d.extras.gear {
            inv.add_gear(*gear_id, 1);
        }
        for slot in &d.slots {
            if let Some(rolled) = &slot.rolled {
                for found in &rolled.found {
                    inv.add_found(found);
                }
            }
        }
        Some(inv)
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
            if self.selected.is_none() && available.len() == 1 && available[0].trait_id.is_some() {
                let row = available[0].clone();
                if view.party_books.contains(&row.sourcebook_id) {
                    self.select(runtime, db, &row);
                }
            }
        }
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
        let Some(d) = self.data.as_mut() else {
            return;
        };
        ui.add_space(px(ui, 8.0));
        ui.label(d.row.description.as_str());
        crate::books::line(ui, "backgrounds", d.row.id);

        // ---- money and loose items
        ui.add_space(px(ui, 8.0));
        ui.label(egui::RichText::new("you start with").strong());
        ui.label(format!("{} caps", d.row.caps));
        for text in &d.row.misc {
            ui.label(text.as_str());
        }
        if d.row.junk > 0 {
            ui.label(format!("{} junk", d.row.junk));
        }
        for gear_id in &d.extras.gear {
            ui.label(name_of(&names.gear, *gear_id, "gear"));
        }

        // ---- items, with the either/or choices
        let extras = &d.extras;
        let weapon_label = |item: &ChoiceItem| -> String {
            let mut text = name_of(&names.weapons, item.item_id, "weapon");
            for row in &item.row_ids {
                if let Some(mod_id) = extras.weapon_mods.get(row) {
                    text.push_str(&format!(" ({})", name_of(&names.weapon_mods, *mod_id, "mod")));
                }
            }
            text
        };
        let apparel_label = |item: &ChoiceItem| name_of(&names.apparel, item.item_id, "apparel");
        let consumable_label = |item: &ChoiceItem| {
            format!("{} x{}", name_of(&names.consumables, item.item_id, "consumable"), item.quantity)
        };
        let module_label = |item: &ChoiceItem| name_of(&names.robot_modules, item.item_id, "module");

        choice_section(ui, "weapons", &d.weapons, &mut d.picks[WEAPONS], &weapon_label);
        choice_section(ui, "apparel", &d.apparel, &mut d.picks[APPAREL], &apparel_label);
        choice_section(ui, "consumables", &d.consumables, &mut d.picks[CONSUMABLES], &consumable_label);
        choice_section(ui, "robot modules", &d.modules, &mut d.picks[MODULES], &module_label);

        // ---- ammo that comes with the chosen weapons
        let mut ammo_lines: Vec<String> = Vec::new();
        if let Some(weapons) = chosen_items(d, WEAPONS) {
            for item in &weapons {
                for row in &item.row_ids {
                    for (i, (ammo_id, expr)) in d.extras.weapon_ammo.get(row).into_iter().flatten().enumerate() {
                        let quantity = self.ammo_rolls.get(&(*row, i)).copied().unwrap_or(0);
                        ammo_lines.push(format!(
                            "{} {} (rolled from {})",
                            quantity,
                            name_of(&names.ammo, *ammo_id, "ammo"),
                            expr
                        ));
                    }
                }
            }
        }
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
                        let found: Vec<String> = rolled.found.iter().map(|f| found_label(names, f)).collect();
                        let text = if found.is_empty() {
                            format!("rolled {}: nothing", rolled.value)
                        } else {
                            format!("rolled {}: {}", rolled.value, found.join(", "))
                        };
                        ui.label(text);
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
