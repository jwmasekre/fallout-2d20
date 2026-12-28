//! What rolls on the loot tables turn up, until it's handed out: for the
//! desktop app's loot page and places to scavenge, and the web (8.13.0).

use std::collections::HashMap;

use fallout_core::junk::Material;
use fallout_core::loot::{Drop, LootRow, LootTables, Outcome, Step};
use fallout_core::{roll_quantity, CharacterRecord, Perk, Rng};
use serde_json::{json, Value};

use crate::{Gift, ItemDetails, ItemNames, Lying, StackKind};

/// Perks that change what a search turns up: Can Do!, Fortune Finder,
/// Pharma Farma, Scrounger, Community Organizer.
const LOOT_PERKS: [i64; 5] = [16, 33, 67, 81, 98];

/// One thing found, with its number open to change (a perk, spent Luck).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub row: LootRow,
    pub quantity: u32,
    /// Who has it now.
    pub given: Option<String>,
}

/// What one roll turned up.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Haul {
    /// The table rolled on.
    pub table: String,
    /// The roll, and those it led to.
    pub steps: Vec<Step>,
    pub items: Vec<Item>,
}

impl Haul {
    pub fn untouched(&self) -> bool {
        self.items.iter().all(|x| x.given.is_none())
    }
}

/// The tables, and what the things on them are.
#[derive(Debug, Clone, Default)]
pub struct Loot {
    pub tables: LootTables,
    pub names: ItemNames,
    pub details: ItemDetails,
    /// Weapon mods as "long barrel", by id.
    pub mods: HashMap<i64, String>,
    /// Legendary properties: (table, id) -> (name, effect).
    pub legendary: HashMap<(&'static str, i64), (String, String)>,
}

/// This many of a weapon.
pub fn weapon_gifts(details: &ItemDetails, names: &ItemNames, id: i64, n: u32, mods: &[i64]) -> Vec<Gift> {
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

/// A character's perks for looting, as lines.
pub fn loot_perks(perks: &[Perk], r: &CharacterRecord) -> Vec<String> {
    let line = |p: &Perk| {
        let (_, rank) = r.perks.iter().find(|(id, _)| *id == p.id)?;
        Some(format!("{} {rank}: {}", p.name, fallout_core::render_description(&p.description, *rank as u32)))
    };
    perks.iter().filter(|p| LOOT_PERKS.contains(&p.id)).filter_map(line).collect()
}

impl Loot {
    pub fn new(tables: LootTables, names: ItemNames, details: ItemDetails) -> Loot {
        let legendary = details
            .weapon_legendary
            .iter()
            .map(|l| ("weapon_legendary", l))
            .chain(details.armor_legendary.iter().map(|l| ("armor_legendary", l)))
            .map(|(kind, l)| ((kind, l.id), (l.name.clone(), l.effect.clone())))
            .collect();
        let mods = details
            .mods
            .iter()
            .map(|(id, m)| {
                let name = m.name.split(" (").next().unwrap_or(&m.name);
                let slot = m.slot.and_then(|s| details.weapon_slot_names.get(&s));
                (*id, slot.map(|s| format!("{name} {s}")).unwrap_or_else(|| name.to_string()).to_lowercase())
            })
            .collect();
        Loot { tables, names, details, mods, legendary }
    }

    pub fn table_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.tables.tables.get(id).map(|t| t.name.as_str()).unwrap_or(id)
    }

    /// The item's own name, before any label.
    pub fn item_name(&self, r: &LootRow) -> Option<String> {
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
    pub fn describe(&self, r: &LootRow) -> (String, String) {
        self.describe_as(r, &r.quantity)
    }

    /// The same with this for the quantity ("4", or "2+1CD").
    pub fn describe_as(&self, r: &LootRow, quantity: &str) -> (String, String) {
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

    /// The name of something lying somewhere, with its number.
    pub fn lying_name(&self, l: &Lying) -> String {
        let row = LootRow { kind: l.kind.clone(), item: l.ids.first().copied(), label: l.label.clone(), ..Default::default() };
        let many = if !l.dice.is_empty() {
            l.dice.replace("CD", " CD")
        } else if l.quantity == 1 {
            String::new()
        } else {
            l.quantity.to_string()
        };
        match l.kind.as_str() {
            "prewar" if l.quantity == 0 => format!("Pre-war money worth {} caps", l.label),
            _ => self.describe_as(&row, &many).0,
        }
    }

    fn haul(&self, table: &str, outcome: Outcome, rng: &mut Rng) -> Haul {
        let item = |d: &Drop| Item { row: d.row.clone(), quantity: d.quantity, given: None };
        let mut items: Vec<Item> = outcome.drops.iter().map(item).collect();
        // ranged weapons come with their ammunition's standard quantity
        if outcome.steps.iter().any(|s| s.table == "core_ranged") {
            let ammo: Vec<Item> = outcome
                .drops
                .iter()
                .filter_map(|d| self.details.weapons.get(&d.row.item.filter(|_| d.row.kind == "weapons")?)?.ammo_id)
                .filter_map(|a| self.tables.tables.get("core_ammo")?.rows.iter().find(|r| r.item == Some(a)))
                .map(|r| Item { row: LootRow { note: "comes with it".into(), ..r.clone() }, quantity: roll_quantity(rng, &r.quantity), given: None })
                .collect();
            items.extend(ammo);
        }
        Haul { table: table.into(), steps: outcome.steps, items }
    }

    /// One roll on a table; `quantity` instead of the table's own when it isn't
    /// empty.
    pub fn find_on(&self, table: &str, quantity: &str, rng: &mut Rng) -> Haul {
        let outcome = self.tables.outcome(table, rng);
        let mut haul = self.haul(table, outcome, rng);
        if let Some(first) = haul.items.first_mut().filter(|_| !quantity.is_empty()) {
            first.quantity = roll_quantity(rng, quantity);
        }
        haul
    }

    /// Something that was lying there.
    pub fn find_lying(&self, table: &str, l: &Lying, rng: &mut Rng) -> Haul {
        let item = (!l.ids.is_empty()).then(|| l.ids[rng.below(l.ids.len() as u32) as usize]);
        let dice = l.kind == "prewar" && l.quantity == 0;
        let quantity = match (dice, l.dice.as_str()) {
            (true, _) => roll_quantity(rng, &l.label),
            (_, "") => l.quantity,
            (_, text) => roll_quantity(rng, text),
        };
        let row = LootRow {
            kind: l.kind.clone(),
            item,
            label: if dice { String::new() } else { l.label.clone() },
            mods: l.mods.clone(),
            one_of: l.ids.len() > 1,
            ..Default::default()
        };
        Haul { table: table.into(), steps: Vec::new(), items: vec![Item { row, quantity, given: None }] }
    }

    /// The same roll, moved up or down the table by a Luck point.
    pub fn moved(&self, haul: &Haul, by: i64, rng: &mut Rng) -> Haul {
        let value = haul.steps.first().map_or(0, |s| i64::from(s.value)) + by;
        let mut outcome = self.tables.outcome_at(&haul.table, value.max(0) as u32, rng);
        // the dice stay as they fell
        if let (Some(new), Some(old)) = (outcome.steps.first_mut(), haul.steps.first()) {
            new.dice = old.dice.clone();
        }
        self.haul(&haul.table, outcome, rng)
    }

    /// How far a roll can still be moved: (down, up).
    pub fn movable(&self, haul: &Haul) -> (bool, bool) {
        let table = self.tables.tables.get(&haul.table).filter(|t| t.d20s > 0 && haul.untouched());
        match (table, haul.steps.first()) {
            (Some(t), Some(s)) => (s.value > t.d20s, s.value < t.d20s * 20),
            _ => (false, false),
        }
    }

    /// What giving this adds to a character; `None` for what can't be given
    /// (nothing found, a legendary property).
    pub fn gifts(&self, item: &Item) -> Option<Vec<Gift>> {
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
            ("materials", _) if Material::named(&r.label).is_some() => vec![Gift::Material(Material::named(&r.label)?, n)],
            ("materials", _) => {
                let slot = ["Common", "Uncommon", "Rare"].iter().position(|w| r.label.starts_with(w))?;
                vec![Gift::Junk(slot, n)]
            }
            ("junk", _) if r.label == "Junk" => vec![Gift::Junk(0, n)],
            ("junk" | "text", _) if r.label != "empty" => vec![Gift::Misc(many(&r.label))],
            _ => return None,
        })
    }

    /// What it's called on the list of finds, beside its number while that can
    /// still change, and a quieter remark.
    pub fn found_name(&self, item: &Item) -> (String, String) {
        let kind = item.row.kind.as_str();
        match (kind, item.given.is_none()) {
            ("caps", true) => ("caps".into(), String::new()),
            ("prewar", true) => ("caps' worth of pre-war money".into(), String::new()),
            ("caps" | "prewar", false) => self.describe_as(&item.row, &item.quantity.to_string()),
            (_, true) => self.describe_as(&item.row, ""),
            (_, false) => self.describe_as(&item.row, &item.quantity.to_string()),
        }
    }
}

/// Finds as json, to keep.
pub fn finds_json(found: &[Haul]) -> Value {
    let haul = |h: &Haul| {
        json!({
            "table": h.table,
            "steps": h.steps.iter().map(|s| json!([s.table, s.dice, s.value])).collect::<Vec<_>>(),
            "items": h.items.iter().map(|i| json!({
                "kind": i.row.kind, "item": i.row.item, "label": i.row.label, "note": i.row.note, "mods": i.row.mods,
                "one_of": i.row.one_of, "quantity": i.quantity, "given": i.given,
            })).collect::<Vec<_>>(),
        })
    };
    found.iter().map(haul).collect()
}

pub fn finds_from(finds: &Value) -> Vec<Haul> {
    let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let step = |s: &Value| Step {
        table: s[0].as_str().unwrap_or_default().to_string(),
        dice: s[1].as_array().into_iter().flatten().filter_map(|d| d.as_u64()).map(|d| d as u32).collect(),
        value: s[2].as_u64().unwrap_or(0) as u32,
    };
    let item = |i: &Value| Item {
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
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    list(finds)
        .iter()
        .map(|h| Haul { table: text(h, "table"), steps: list(&h["steps"]).iter().map(step).collect(), items: list(&h["items"]).iter().map(item).collect() })
        .collect()
}
