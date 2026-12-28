//! A character's things on the web (8.2.0): what there is to add, and what
//! mods and legendary effects go on an item. `play.rs` makes the changes.

use std::collections::HashMap;

use fallout_core::junk::{self, Material};
use fallout_core::{attached_in_slot, carried_for_slot, CarriedMod, Skill, SlotOptions};
use serde::Serialize;

use crate::play::{consumable_text, Rulebook, Stack, Told};
use crate::rows::{self, ammo_groups, apparel_group, APPAREL_GROUPS};
use crate::{ItemDetails, ModKind};

// ------------------------------------------------------------------- shelves

/// One kind of thing to add, in groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelf {
    /// As in `Change::Add` and `Change::Stack`.
    pub kind: &'static str,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    /// Empty for what has no group.
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub text: String,
    /// It takes mods.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mods: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MaterialKind {
    pub name: &'static str,
    /// 0 common, 1 uncommon, 2 rare
    pub rarity: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Catalog {
    pub shelves: Vec<Shelf>,
    pub materials: Vec<MaterialKind>,
    /// By the perk each teaches.
    pub publications: Vec<Item>,
}

pub(crate) fn by_name(items: &mut [Item]) {
    items.sort_by_cached_key(|i| (i.name.to_lowercase(), i.id));
}

/// Puts items in groups by title, in the order of `order`, else by name; the
/// ones without a group come last.
fn grouped(items: impl Iterator<Item = (Vec<String>, Item)>, order: &[&str]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (titles, item) in items {
        let titles = if titles.is_empty() { vec![String::new()] } else { titles };
        for name in titles {
            match groups.iter_mut().find(|g| g.name == name) {
                Some(g) => g.items.push(item.clone()),
                None => groups.push(Group { name, items: vec![item.clone()] }),
            }
        }
    }
    for g in &mut groups {
        by_name(&mut g.items);
    }
    let place = |name: &str| order.iter().position(|o| *o == name).unwrap_or(order.len());
    groups.sort_by_cached_key(|g| (g.name.is_empty(), place(&g.name), g.name.to_lowercase()));
    groups
}

pub(crate) fn resistances(p: i32, e: i32, r: i32) -> String {
    [(p, "phys"), (e, "energy"), (r, "rad")].iter().filter(|(n, _)| *n != 0).map(|(n, what)| format!("{what} {n}")).collect::<Vec<_>>().join(", ")
}

fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

impl Rulebook {
    /// Everything that can be added in a party. `gm`: with what only the GM
    /// hands out.
    pub fn catalog(&self, gm: bool, party: &str) -> Catalog {
        let d = &self.details;
        let n = &self.names;
        let named = |list: &[(String, Option<i64>)]| {
            list.iter().map(|(name, v)| v.map_or_else(|| name.clone(), |v| format!("{name} {v}"))).collect::<Vec<_>>().join(", ")
        };
        let weapons = d.weapons.values().map(|w| {
            let group = Skill::from_id(w.skill_id).map_or("other", |s| s.name());
            let text = joined([
                format!("{} {}", w.damage, w.damage_type).trim().to_string(),
                rows::range_name(&w.range).to_string(),
                named(&w.effects),
                named(&w.qualities),
            ]);
            (vec![group.to_string()], Item { id: w.id, name: w.name.clone(), text, mods: d.weapon_mod_slots.contains_key(&w.id) })
        });
        let apparel = n.apparel.iter().map(|(id, name)| {
            let piece = d.apparel.get(id);
            let text = piece.map(|p| {
                let covers = p.covers.iter().map(|l| l.name()).collect::<Vec<_>>().join(", ");
                joined([resistances(p.physical, p.energy, p.radiation), covers])
            });
            let item = Item { id: *id, name: name.clone(), text: text.unwrap_or_default(), mods: d.apparel_mod_slots.contains_key(id) };
            (vec![APPAREL_GROUPS[apparel_group(d, *id)].to_string()], item)
        });
        let plain = |map: &HashMap<i64, String>, text: &dyn Fn(i64) -> String, group: &dyn Fn(i64) -> Vec<String>| {
            let items: Vec<_> = map.iter().map(|(id, name)| (group(*id), Item { id: *id, name: name.clone(), text: text(*id), mods: false })).collect();
            grouped(items.into_iter(), &[])
        };
        let nothing = |_: i64| String::new();
        let alone = |_: i64| Vec::new();
        let skills: Vec<&str> = Skill::ALL.iter().map(|s| s.name()).collect();
        let mut shelves = vec![
            Shelf { kind: "weapon", groups: grouped(weapons, &skills) },
            Shelf { kind: "apparel", groups: grouped(apparel, &APPAREL_GROUPS) },
            Shelf {
                kind: "consumable",
                groups: plain(
                    &n.consumables,
                    &|id| self.consumables.get(&id).map(consumable_text).unwrap_or_default(),
                    &|id| d.consumable_type.get(&id).cloned().into_iter().collect(),
                ),
            },
            Shelf { kind: "ammo", groups: plain(&n.ammo, &|id| d.ammo.get(&id).map(|a| a.effects.join(", ")).unwrap_or_default(), &|id| ammo_groups(d, id)) },
            Shelf { kind: "gear", groups: plain(&n.gear, &nothing, &alone) },
            Shelf { kind: "module", groups: plain(&n.robot_modules, &nothing, &alone) },
        ];
        if !gm || !d.only_in.is_empty() {
            for shelf in &mut shelves {
                let table = match shelf.kind {
                    "weapon" => "weapons",
                    "consumable" => "consumables",
                    "module" => "robot_modules",
                    same => same,
                };
                for g in &mut shelf.groups {
                    g.items.retain(|i| (gm || !d.secret.contains(&(table.to_string(), i.id))) && d.offered(table, i.id, party));
                }
                shelf.groups.retain(|g| !g.items.is_empty());
            }
        }
        Catalog { publications: crate::play::publications(&self.perks, &self.consumables), shelves, materials: Material::all().map(|m| MaterialKind { name: m.name(), rarity: m.rarity() }).collect() }
    }

    /// The mods and legendary effects that go on an item; `None` when there's
    /// no such item.
    pub fn fits(&self, kind: ModKind, item: i64, party: &str) -> Option<Fits> {
        let d = &self.details;
        let table = if kind == ModKind::Weapon { "weapon_mods" } else { "apparel_mods" };
        let (name, slots) = match kind {
            ModKind::Weapon => (self.names.weapons.get(&item)?, d.weapon_mod_slots.get(&item)),
            ModKind::Apparel => (self.names.apparel.get(&item)?, d.apparel_mod_slots.get(&item)),
        };
        let slots = slots.map(Vec::as_slice).unwrap_or_default();
        let named = |s: &SlotOptions| SlotMods {
            id: s.slot_id,
            name: slot_name(d, kind, Some(s.slot_id)),
            needs: if kind == ModKind::Weapon { rows::openers(d, slots, s.slot_id) } else { Vec::new() },
            mods: s.mods.iter().filter(|m| d.offered(table, **m, party)).map(|m| Item { id: *m, name: mod_name(d, kind, *m), text: mod_text(d, kind, *m), mods: false }).collect(),
        };
        let legendary = d.legendary_options(kind == ModKind::Weapon, item);
        Some(Fits {
            name: name.clone(),
            slots: slots.iter().map(named).collect(),
            legendary: legendary.iter().map(|l| Item { id: l.id, name: l.name.clone(), text: l.effect.clone(), mods: false }).collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fits {
    pub name: String,
    pub slots: Vec<SlotMods>,
    pub legendary: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlotMods {
    pub id: i64,
    pub name: String,
    /// Closed until one of these is on.
    pub needs: Vec<String>,
    pub mods: Vec<Item>,
}

// ------------------------------------------------------------ on an own item

/// A slot of something they have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub id: i64,
    pub name: String,
    pub on: Option<Stack>,
    /// Closed: one of these has to be on first.
    pub needs: Vec<String>,
    pub closed: bool,
    /// Carried mods that go in it.
    pub carried: Vec<Carried>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Carried {
    pub kind: ModKind,
    pub id: i64,
    /// The item it was made for.
    pub for_id: Option<i64>,
    pub name: String,
    pub have: u32,
    pub text: String,
}

fn slot_name(d: &ItemDetails, kind: ModKind, slot: Option<i64>) -> String {
    match kind {
        ModKind::Weapon => rows::weapon_slot_name(d, slot),
        ModKind::Apparel => rows::apparel_slot_name(d, slot),
    }
}

fn mod_name(d: &ItemDetails, kind: ModKind, id: i64) -> String {
    match kind {
        ModKind::Weapon => rows::weapon_mod_name(d, id),
        ModKind::Apparel => rows::apparel_mod_name(d, id),
    }
}

fn mod_text(d: &ItemDetails, kind: ModKind, id: i64) -> String {
    match kind {
        ModKind::Weapon => rows::weapon_mod_summary(d, id),
        ModKind::Apparel => d.apparel_mods.get(&id).map(rows::apparel_mod_summary).unwrap_or_default(),
    }
}

fn mod_slot(d: &ItemDetails, kind: ModKind, id: i64) -> Option<i64> {
    match kind {
        ModKind::Weapon => d.mods.get(&id).and_then(|m| m.slot),
        ModKind::Apparel => d.apparel_mods.get(&id).and_then(|m| m.slot),
    }
}

/// The slots of an item with these mods on, and the mods on it that none of
/// its slots are for.
pub(crate) fn slots(d: &ItemDetails, kind: ModKind, item: i64, on: &[i64], carried: &[CarriedMod]) -> (Vec<Slot>, Vec<Stack>) {
    let (options, closed) = match kind {
        ModKind::Weapon => (d.weapon_mod_slots.get(&item), rows::closed_weapon_slots(d, item, on)),
        ModKind::Apparel => (d.apparel_mod_slots.get(&item), Vec::new()),
    };
    let options = options.map(Vec::as_slice).unwrap_or_default();
    let slot_of = |m: i64| mod_slot(d, kind, m);
    let one = |m: i64| Stack { id: m, name: mod_name(d, kind, m), have: 1, text: mod_text(d, kind, m) };
    let list = options.iter().map(|s| Slot {
        id: s.slot_id,
        name: slot_name(d, kind, Some(s.slot_id)),
        on: attached_in_slot(s, on, slot_of).map(one),
        closed: closed.contains(&s.slot_id),
        needs: if closed.contains(&s.slot_id) { rows::openers(d, options, s.slot_id) } else { Vec::new() },
        carried: carried_for_slot(s, item, carried)
            .into_iter()
            .map(|m| Carried { kind, id: m.mod_id, for_id: m.for_id, name: mod_name(d, kind, m.mod_id), have: m.quantity, text: mod_text(d, kind, m.mod_id) })
            .collect(),
    });
    let stray = on.iter().copied().filter(|m| !options.iter().any(|s| attached_in_slot(s, &[*m], slot_of).is_some())).map(one);
    (list.collect(), stray.collect())
}

/// Why a carried mod can't go on, if it can't.
pub(crate) fn blocked(d: &ItemDetails, kind: ModKind, item: i64, on: &[i64], mod_id: i64) -> Option<String> {
    let options = match kind {
        ModKind::Weapon => d.weapon_mod_slots.get(&item),
        ModKind::Apparel => d.apparel_mod_slots.get(&item),
    };
    let options = options.map(Vec::as_slice).unwrap_or_default();
    let Some(slot) = options.iter().find(|s| s.mods.contains(&mod_id)) else {
        return Some("that mod doesn't go on this".into());
    };
    let closed = kind == ModKind::Weapon && rows::closed_weapon_slots(d, item, on).contains(&slot.slot_id);
    closed.then(|| format!("{} is closed: it needs {} on first", slot_name(d, kind, Some(slot.slot_id)), rows::openers(d, options, slot.slot_id).join(" or ")))
}

pub(crate) fn legendary(d: &ItemDetails, kind: ModKind, id: Option<i64>) -> Option<Told> {
    let (list, table) = if kind == ModKind::Weapon { (&d.weapon_legendary, "weapon_legendary") } else { (&d.armor_legendary, "armor_legendary") };
    list.iter().find(|l| Some(l.id) == id).map(|l| Told { name: l.name.clone(), text: l.effect.clone(), of: Some((table, l.id)) })
}

// --------------------------------------------------------------------- junk

/// One of their own things, by its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Misc {
    pub text: String,
    /// A junk item, with specific junk: what breaking it down gives, a line
    /// for each way.
    pub ways: Vec<String>,
}

pub(crate) fn misc(text: &str, specific_junk: bool) -> Misc {
    let item = fallout_core::crafting::split_misc(text).0;
    let ways = if specific_junk { junk::parts(&item).iter().map(|p| p.text()).collect() } else { Vec::new() };
    Misc { text: text.to_string(), ways }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MaterialLine {
    pub name: &'static str,
    pub rarity: usize,
    pub have: u32,
}
