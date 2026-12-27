//! What a background gives: the items to choose from, the loot tables to
//! roll on and what it all comes to. The app's background page and the web's
//! creation (8.5.0) both use a [`Kit`]; the either/or logic is in
//! `fallout_core::choices`, the tables in `fallout_core::loot`.

use std::collections::HashMap;

use fallout_core::choices::{ChoiceItem, ResolvedChoices};
use fallout_core::{Found, Inventory, RollTable, Rolled};

use crate::{BackgroundExtras, BackgroundItems, BackgroundRow, Db, DbError, ItemNames};

/// Places in [`Kit::parts`] and [`Picks`].
pub const WEAPONS: usize = 0;
pub const APPAREL: usize = 1;
pub const CONSUMABLES: usize = 2;
pub const MODULES: usize = 3;
pub const PART_NAMES: [&str; 4] = ["weapons", "apparel", "consumables", "robot modules"];

/// The option taken in each choice group, by kind of item.
pub type Picks = [Vec<Option<usize>>; 4];

/// One background with everything in it.
#[derive(Debug, Clone)]
pub struct Kit {
    pub row: BackgroundRow,
    pub parts: [ResolvedChoices; 4],
    pub extras: BackgroundExtras,
}

/// Ammunition that comes with a chosen weapon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithAmmo {
    /// (background weapon row, which of its ammo entries)
    pub key: (i64, usize),
    pub ammo_id: i64,
    /// What to roll.
    pub quantity: String,
}

pub fn name_of(map: &HashMap<i64, String>, id: i64, kind: &str) -> String {
    map.get(&id).cloned().unwrap_or_else(|| format!("{kind} {id}"))
}

pub fn found_label(names: &ItemNames, found: &Found) -> String {
    match found {
        Found::Text(text) => text.clone(),
        Found::Consumable { id, quantity } => format!("{} x{quantity}", name_of(&names.consumables, *id, "consumable")),
        Found::Gear { id, quantity } => format!("{} x{quantity}", name_of(&names.gear, *id, "gear")),
        Found::Ammo { id, quantity, note } => {
            let note = if note.is_empty() { String::new() } else { format!(" ({note})") };
            format!("{quantity} {}{note}", name_of(&names.ammo, *id, "ammo"))
        }
        Found::Money { prewar: false, amount } => format!("{amount} caps"),
        Found::Money { prewar: true, amount } => format!("pre-war money: {amount}"),
        Found::RobotModule(id) => name_of(&names.robot_modules, *id, "module"),
        Found::Weapon(id) => name_of(&names.weapons, *id, "weapon"),
        Found::Apparel(id) => name_of(&names.apparel, *id, "apparel"),
    }
}

/// "rolled 12: Stimpak x1"
pub fn rolled_label(names: &ItemNames, rolled: &Rolled) -> String {
    let found: Vec<String> = rolled.found.iter().map(|f| found_label(names, f)).collect();
    format!("rolled {}: {}", rolled.value, if found.is_empty() { "nothing".to_string() } else { found.join(", ") })
}

/// A background is offered for the origin, and, when it is tied to a trait,
/// only to characters with that trait.
pub fn offered(b: &BackgroundRow, origin_id: i64, trait_ids: &[i64]) -> bool {
    b.origin_id == origin_id && b.trait_id.map(|t| trait_ids.contains(&t)).unwrap_or(true)
}

/// A pack tied to a trait (a Three Families pack) is the only one offered, so
/// it's picked for them.
pub fn only_pack<'a>(backgrounds: &'a [BackgroundRow], books: impl Fn(i64) -> bool, origin_id: i64, trait_ids: &[i64]) -> Option<&'a BackgroundRow> {
    let mut list = backgrounds.iter().filter(|b| offered(b, origin_id, trait_ids));
    let first = list.next()?;
    (list.next().is_none() && first.trait_id.is_some() && books(first.sourcebook_id)).then_some(first)
}

impl Kit {
    /// Nothing chosen yet.
    pub fn no_picks(&self) -> Picks {
        self.parts.each_ref().map(|p| vec![None; p.groups.len()])
    }

    /// Every roll it gives, in order.
    pub fn rolls(&self) -> Vec<RollTable> {
        let b = &self.row;
        [
            (RollTable::Trinket, b.trinket),
            (RollTable::Food, b.food),
            (RollTable::Forage, b.forage),
            (RollTable::Beverage, b.beverage),
            (RollTable::Chem, b.chem),
            (RollTable::Ammo, b.ammo),
            (RollTable::Aid, b.aid),
            (RollTable::Odd, b.odd),
            (RollTable::Outcast, b.outcast),
        ]
        .into_iter()
        .flat_map(|(table, count)| (0..count).map(move |_| table))
        .collect()
    }

    /// The items of one kind, once its choices are made.
    pub fn chosen(&self, which: usize, picks: &Picks) -> Option<Vec<ChoiceItem>> {
        let picks: Option<Vec<usize>> = picks[which].iter().copied().collect();
        self.parts[which].apply(&picks?).ok()
    }

    /// The ammunition for the weapons chosen.
    pub fn ammo(&self, picks: &Picks) -> Vec<WithAmmo> {
        let weapons = self.chosen(WEAPONS, picks).unwrap_or_default();
        let rows = weapons.iter().flat_map(|w| &w.row_ids);
        rows.flat_map(|row| {
            let of = self.extras.weapon_ammo.get(row).into_iter().flatten().enumerate();
            of.map(|(i, (ammo_id, quantity))| WithAmmo { key: (*row, i), ammo_id: *ammo_id, quantity: quantity.clone() })
        })
        .collect()
    }

    /// Everything they start with, once every choice is made. `ammo` is what
    /// was rolled for each of [`Kit::ammo`].
    pub fn inventory<'r>(&self, picks: &Picks, rolls: impl IntoIterator<Item = &'r Rolled>, ammo: impl Fn((i64, usize)) -> u32) -> Option<Inventory> {
        let mut inv = Inventory { caps: self.row.caps, misc: self.row.misc.clone(), junk: self.row.junk, ..Inventory::default() };
        for item in &self.chosen(WEAPONS, picks)? {
            for row in &item.row_ids {
                inv.add_weapon(item.item_id, self.extras.weapon_mods.get(row).copied());
            }
        }
        for with in self.ammo(picks) {
            inv.add_ammo(with.ammo_id, ammo(with.key));
        }
        inv.apparel.extend(self.chosen(APPAREL, picks)?.iter().map(|i| i.item_id));
        for item in &self.chosen(CONSUMABLES, picks)? {
            inv.add_consumable(item.item_id, item.quantity);
        }
        inv.robot_modules.extend(self.chosen(MODULES, picks)?.iter().map(|i| i.item_id));
        for gear in &self.extras.gear {
            inv.add_gear(*gear, 1);
        }
        for found in rolls.into_iter().flat_map(|r| &r.found) {
            inv.add_found(found);
        }
        Some(inv)
    }

    /// An item of one kind as the choices show it.
    pub fn label(&self, names: &ItemNames, which: usize, item: &ChoiceItem) -> String {
        match which {
            WEAPONS => {
                let mut text = name_of(&names.weapons, item.item_id, "weapon");
                for m in item.row_ids.iter().filter_map(|r| self.extras.weapon_mods.get(r)) {
                    text.push_str(&format!(" ({})", name_of(&names.weapon_mods, *m, "mod")));
                }
                text
            }
            APPAREL => name_of(&names.apparel, item.item_id, "apparel"),
            CONSUMABLES => format!("{} x{}", name_of(&names.consumables, item.item_id, "consumable"), item.quantity),
            _ => name_of(&names.robot_modules, item.item_id, "module"),
        }
    }

    /// What it gives, one line per item or choice, for showing before it is
    /// picked ("one of: A / B and C").
    pub fn summary(&self, names: &ItemNames) -> Vec<String> {
        let text = |which: usize, item: &ChoiceItem| {
            let mut text = self.label(names, which, item);
            if which == WEAPONS {
                for (ammo, q) in item.row_ids.iter().filter_map(|r| self.extras.weapon_ammo.get(r)).flatten() {
                    text.push_str(&format!(" with {q} {}", name_of(&names.ammo, *ammo, "ammo")));
                }
            }
            text
        };
        let mut lines = Vec::new();
        for (which, part) in self.parts.iter().enumerate() {
            lines.extend(part.fixed.iter().map(|item| text(which, item)));
            for group in &part.groups {
                let options: Vec<String> = group.options.iter().map(|o| o.items.iter().map(|i| text(which, i)).collect::<Vec<_>>().join(" and ")).collect();
                lines.push(format!("one of: {}", options.join(" / ")));
            }
        }
        lines.extend(self.extras.gear.iter().map(|g| name_of(&names.gear, *g, "gear")));
        if self.row.caps > 0 {
            lines.push(format!("{} caps", self.row.caps));
        }
        lines.extend(self.row.misc.iter().cloned());
        let rolls = self.rolls();
        for table in RollTable::ALL {
            match rolls.iter().filter(|t| **t == table).count() {
                0 => {}
                1 => lines.push(format!("1 {} roll", table.label())),
                n => lines.push(format!("{n} {} rolls", table.label())),
            }
        }
        lines
    }
}

impl Db {
    pub async fn load_kit(&self, row: &BackgroundRow) -> Result<Kit, DbError> {
        Ok(Kit {
            parts: [
                self.load_background_choices(BackgroundItems::Weapons, row.id).await?,
                self.load_background_choices(BackgroundItems::Apparel, row.id).await?,
                self.load_background_choices(BackgroundItems::Consumables, row.id).await?,
                self.load_background_choices(BackgroundItems::RobotModules, row.id).await?,
            ],
            extras: self.load_background_extras(row.id).await?,
            row: row.clone(),
        })
    }
}
