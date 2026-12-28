//! Crafting (3.5.0): what a recipe needs, whether a character knows it, the
//! test, and what is used up. Core rulebook p. 209-211.

use crate::dice_pool::{combat_dice, combat_total};
use crate::junk::{Known, Material};
use crate::recipe_junk::{placeholder, repair};
use crate::{CharacterRecord, Rng, Skill};

/// Perks that change crafting (`perks.id`).
pub const AMMOSMITH: i64 = 96;
pub const SUPER_DUPER: i64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Station {
    Armor,
    Chemistry,
    Cooking,
    PowerArmor,
    Robot,
    Weapons,
}

impl Station {
    pub const ALL: [Station; 6] =
        [Station::Armor, Station::Chemistry, Station::Cooking, Station::PowerArmor, Station::Robot, Station::Weapons];

    pub fn name(self) -> &'static str {
        match self {
            Station::Armor => "armor workbench",
            Station::Chemistry => "chemistry station",
            Station::Cooking => "cooking station",
            Station::PowerArmor => "power armor station",
            Station::Robot => "robot workbench",
            Station::Weapons => "weapons workbench",
        }
    }

    pub fn from_key(key: &str) -> Option<Station> {
        Some(match key {
            "armor" => Station::Armor,
            "chemistry" => Station::Chemistry,
            "cooking" => Station::Cooking,
            "power" => Station::PowerArmor,
            "robot" => Station::Robot,
            "weapons" => Station::Weapons,
            _ => return None,
        })
    }

    /// Minutes one item takes, and what each complication adds.
    pub fn minutes(self) -> (u32, u32) {
        if self == Station::Cooking { (20, 10) } else { (60, 30) }
    }

    /// A failed test uses the ingredients up.
    pub fn wastes_on_failure(self) -> bool {
        matches!(self, Station::Cooking | Station::Chemistry)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// Common, uncommon or rare materials (0, 1, 2).
    Material(usize),
    /// With specific junk (5.4.0).
    Specific(Material),
    Consumable(i64),
    Ammo(i64),
    /// Ore (6.4.0).
    Gear(i64),
    /// Something the app has no item for, kept in misc.
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingredient {
    pub need: Need,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub id: i64,
    pub name: String,
    pub station: Station,
    pub category: String,
    /// The table of what it makes.
    pub kind: String,
    pub item: i64,
    pub complexity: u32,
    pub skill: Skill,
    /// 0 common, 1 uncommon, 2 rare.
    pub rarity: u32,
    /// Rare, but its perk teaches it.
    pub taught: bool,
    /// Only for this weapon.
    pub fits: Option<i64>,
    /// (perk id, rank)
    pub perks: Vec<(i64, u32)>,
    /// Empty: the complexity decides.
    pub ingredients: Vec<Ingredient>,
    /// The materials with specific junk; empty: the placeholders.
    pub specific: Known,
    /// (sourcebook id, page)
    pub source: Option<(i64, i64)>,
    pub note: String,
}

/// Common, uncommon and rare materials for a complexity (p. 211). 0 (rarity 0
/// ammunition) counts as 1.
pub fn materials(complexity: u32) -> [u32; 3] {
    match complexity {
        0 | 1 => [2, 0, 0],
        2 => [3, 0, 0],
        3 => [4, 2, 0],
        4 => [5, 3, 0],
        5 => [6, 4, 2],
        6 => [7, 5, 3],
        _ => [8, 6, 4],
    }
}

/// The same for repairing something of this rarity (p. 210).
pub fn repair_materials(rarity: u32) -> [u32; 3] {
    match rarity {
        0 => [1, 0, 0],
        1 => [2, 0, 0],
        2 => [2, 1, 0],
        3 => [2, 2, 0],
        4 => [2, 2, 1],
        _ => [3, 3, 1],
    }
}

/// What a repair takes; with specific junk it goes by the workbench.
pub fn repair_needs(station: Station, rarity: u32, specific: bool) -> Vec<Ingredient> {
    if specific {
        named(&repair(station, rarity))
    } else {
        of_rarity(&repair_materials(rarity))
    }
}

fn of_rarity(m: &[u32; 3]) -> Vec<Ingredient> {
    m.iter().enumerate().filter(|(_, n)| **n > 0).map(|(slot, n)| Ingredient { need: Need::Material(slot), quantity: *n }).collect()
}

fn named(k: &Known) -> Vec<Ingredient> {
    k.iter().map(|(m, n)| Ingredient { need: Need::Specific(*m), quantity: *n }).collect()
}

/// How many of each rarity these are.
pub fn rarities(needs: &[Ingredient]) -> [u32; 3] {
    let mut out = [0; 3];
    for i in needs {
        match i.need {
            Need::Material(slot) => out[slot] += i.quantity,
            Need::Specific(m) => out[m.rarity()] += i.quantity,
            _ => {}
        }
    }
    out
}

/// The complexity less the skill, not below 0.
pub fn difficulty(complexity: u32, skill_rank: i32) -> u32 {
    (complexity as i32 - skill_rank.max(0)).max(0) as u32
}

/// Whether a character can make something, leaving materials aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Knows {
    Yes,
    /// (perk id, rank) still missing.
    Perks(Vec<(i64, u32)>),
    /// A rare recipe they haven't found.
    NotFound,
}

fn perk_rank(r: &CharacterRecord, id: i64) -> u32 {
    r.perks.iter().find(|(p, _)| *p == id).map(|(_, rank)| *rank).unwrap_or(0)
}

/// "Hubflower x3" or "3 Hubflower" as a name and a number.
pub fn split_misc(text: &str) -> (String, u32) {
    let text = text.trim();
    if let Some((name, n)) = text.rsplit_once(" x") {
        if let Ok(n) = n.trim().parse() {
            return (name.trim().to_lowercase(), n);
        }
    }
    if let Some((n, name)) = text.split_once(' ') {
        if let Ok(n) = n.trim_end_matches('x').parse() {
            return (name.trim().to_lowercase(), n);
        }
    }
    (text.to_lowercase(), 1)
}

/// Takes `quantity` of a named thing out of misc; `None` when there isn't
/// enough.
pub fn take_misc(misc: &[String], name: &str, quantity: u32) -> Option<Vec<String>> {
    let wanted = name.to_lowercase();
    let mut left = quantity;
    let mut out = Vec::new();
    for line in misc {
        let (n, have) = split_misc(line);
        if left == 0 || n != wanted {
            out.push(line.clone());
            continue;
        }
        let used = have.min(left);
        left -= used;
        match have - used {
            0 => {}
            1 => out.push(name.to_string()),
            rest => out.push(format!("{name} x{rest}")),
        }
    }
    (left == 0).then_some(out)
}

/// How much of an ingredient a character has.
pub fn have(r: &CharacterRecord, need: &Need) -> u32 {
    let stack = |list: &[(i64, u32)], id: i64| list.iter().filter(|(i, _)| *i == id).map(|(_, q)| *q).sum();
    match need {
        // specific junk: not before it's said what it is
        Need::Material(slot) if r.specific_junk => crate::junk::known(&r.materials, *slot),
        Need::Specific(m) => r.materials.get(m).copied().unwrap_or(0),
        Need::Material(slot) => r.junk.get(*slot).copied().unwrap_or(0).clamp(0, i64::from(u32::MAX)) as u32,
        Need::Consumable(id) => stack(&r.consumables, *id),
        Need::Ammo(id) => stack(&r.ammo, *id),
        Need::Gear(id) => stack(&r.gear, *id),
        Need::Named(name) => {
            let name = name.to_lowercase();
            r.misc.iter().map(|m| split_misc(m)).filter(|(n, _)| *n == name).map(|(_, q)| q).sum()
        }
    }
}

impl Recipe {
    /// Everything it takes. `torso`: made for a power armor chest piece or a
    /// robot's body, which takes one more uncommon.
    /// With `specific` junk it asks for materials by name.
    pub fn needs(&self, torso: bool, specific: bool) -> Vec<Ingredient> {
        let needs = self.by_rarity(torso);
        if !specific {
            return needs;
        }
        let amounts = rarities(&needs);
        let mut k = if self.specific.is_empty() {
            placeholder(self.station, &self.category, &self.name, &amounts)
        } else {
            self.specific.clone()
        };
        if !self.specific.is_empty() && torso {
            // the surcharge goes on their first uncommon material
            let more = amounts[1] - rarities(&self.by_rarity(false))[1];
            let first = k.keys().find(|m| m.rarity() == 1).copied().or_else(|| Material::of(1).next());
            if let (true, Some(m)) = (more > 0, first) {
                *k.entry(m).or_insert(0) += more;
            }
        }
        let mut out = named(&k);
        out.extend(needs.into_iter().filter(|i| !matches!(i.need, Need::Material(_))));
        out
    }

    fn by_rarity(&self, torso: bool) -> Vec<Ingredient> {
        if !self.ingredients.is_empty() {
            return self.ingredients.clone();
        }
        let mut m = materials(self.complexity);
        let robot_plate = self.station == Station::Robot && self.kind == "apparel";
        if torso && (self.station == Station::PowerArmor || robot_plate) {
            m[1] += 1;
        }
        of_rarity(&m)
    }

    pub fn knows(&self, r: &CharacterRecord) -> Knows {
        let missing: Vec<(i64, u32)> = self.perks.iter().copied().filter(|(p, rank)| perk_rank(r, *p) < *rank).collect();
        if self.rarity >= 2 && !self.taught && !r.recipes.contains(&self.id) {
            Knows::NotFound
        } else if !missing.is_empty() {
            Knows::Perks(missing)
        } else {
            Knows::Yes
        }
    }

    pub fn is_ammosmith(&self) -> bool {
        self.id < 0
    }
}

/// A recipe for one round of ammunition with the Ammosmith perk (Settler's
/// Guide): its rarity is the complexity. `None` above rarity 5.
pub fn ammosmith(ammo: i64, name: &str, rarity: u32) -> Option<Recipe> {
    let rank = match rarity {
        0 | 1 => 1,
        2 | 3 => 2,
        4 | 5 => 3,
        _ => return None,
    };
    Some(Recipe {
        // (the GM's own have a negative one already)
        id: -ammo.abs(),
        name: name.to_string(),
        station: Station::Weapons,
        category: "Ammunition (Ammosmith)".into(),
        kind: "ammo".into(),
        item: ammo,
        complexity: rarity,
        skill: Skill::Repair,
        rarity: 1,
        taught: false,
        fits: None,
        perks: vec![(AMMOSMITH, rank)],
        ingredients: Vec::new(),
        specific: Known::new(),
        source: Some((3, 18)),
        note: String::new(),
    })
}

/// How many rounds Ammosmith rank 3 makes: 1, +1 for each hit on (6 less the
/// rarity) CD, doubled for each Effect.
pub fn ammo_made(rng: &mut Rng, rank: u32, rarity: u32) -> u32 {
    if rank < 3 {
        return 1;
    }
    let (hits, effects) = combat_total(&combat_dice(rng, 6u32.saturating_sub(rarity)));
    (1 + hits) << effects
}

/// Materials Super Duper gives back: half of each rarity when any Effect
/// shows on (rank) CD. Specific materials come back one of each in turn, from
/// what was used.
pub fn super_duper(rng: &mut Rng, rank: u32, needs: &[Ingredient]) -> Vec<Ingredient> {
    if rank == 0 || combat_total(&combat_dice(rng, rank)).1 == 0 {
        return Vec::new();
    }
    let mut left = rarities(needs).map(|n| n / 2);
    let mut back: Vec<Ingredient> = Vec::new();
    for i in needs {
        if let Need::Material(slot) = i.need {
            back.push(Ingredient { need: i.need.clone(), quantity: left[slot] });
            left[slot] = 0;
        }
    }
    let mut used: Vec<(Material, u32, u32)> =
        needs.iter().filter_map(|i| if let Need::Specific(m) = i.need { Some((m, i.quantity, 0)) } else { None }).collect();
    while used.iter().any(|(m, n, got)| left[m.rarity()] > 0 && got < n) {
        for (m, n, got) in &mut used {
            if left[m.rarity()] > 0 && *got < *n {
                *got += 1;
                left[m.rarity()] -= 1;
            }
        }
    }
    back.extend(used.iter().map(|(m, _, got)| Ingredient { need: Need::Specific(*m), quantity: *got }));
    back.retain(|i| i.quantity > 0);
    back
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> CharacterRecord {
        CharacterRecord::new("a".into(), "p".into(), "g".into(), 1)
    }

    fn recipe() -> Recipe {
        Recipe {
            id: 5,
            name: "T-45b Chest".into(),
            station: Station::PowerArmor,
            category: String::new(),
            kind: "apparel_mods".into(),
            item: 44,
            complexity: 3,
            skill: Skill::Repair,
            rarity: 1,
            taught: false,
            fits: None,
            perks: vec![(6, 2)],
            ingredients: Vec::new(),
            specific: Known::new(),
            source: None,
            note: String::new(),
        }
    }

    #[test]
    fn materials_come_from_the_complexity() {
        let r = recipe();
        let list = |v: Vec<Ingredient>| v.iter().map(|i| i.quantity).collect::<Vec<_>>();
        assert_eq!(list(r.needs(false, false)), [4, 2]);
        assert_eq!(list(r.needs(true, false)), [4, 3]);
        // ordinary armor has no surcharge
        assert_eq!(list(Recipe { station: Station::Armor, ..recipe() }.needs(true, false)), [4, 2]);
        let own = Recipe { ingredients: vec![Ingredient { need: Need::Named("Hubflower".into()), quantity: 2 }], ..recipe() };
        assert_eq!(own.needs(true, false).len(), 1);
        assert_eq!(materials(9), [8, 6, 4]);
    }

    #[test]
    fn perks_and_found_recipes() {
        let mut p = person();
        assert_eq!(recipe().knows(&p), Knows::Perks(vec![(6, 2)]));
        p.perks = vec![(6, 1)];
        assert_eq!(recipe().knows(&p), Knows::Perks(vec![(6, 2)]));
        p.perks = vec![(6, 3)];
        assert_eq!(recipe().knows(&p), Knows::Yes);
        let rare = Recipe { rarity: 2, ..recipe() };
        assert_eq!(rare.knows(&p), Knows::NotFound);
        assert_eq!(Recipe { taught: true, ..rare.clone() }.knows(&p), Knows::Yes);
        p.recipes = vec![5];
        assert_eq!(rare.knows(&p), Knows::Yes);
    }

    #[test]
    fn difficulty_stops_at_zero() {
        assert_eq!(difficulty(5, 3), 2);
        assert_eq!(difficulty(2, 5), 0);
        assert_eq!(difficulty(2, -1), 2);
    }

    #[test]
    fn named_things_come_out_of_misc() {
        let mut p = person();
        p.misc = vec!["Hubflower x3".into(), "a letter".into(), "hubflower".into(), "2 Bloodleaf".into()];
        assert_eq!(have(&p, &Need::Named("Hubflower".into())), 4);
        assert_eq!(have(&p, &Need::Named("Bloodleaf".into())), 2);
        assert_eq!(take_misc(&p.misc, "Hubflower", 2).unwrap(), ["Hubflower", "a letter", "hubflower", "2 Bloodleaf"]);
        assert_eq!(take_misc(&p.misc, "Hubflower", 4).unwrap(), ["a letter", "2 Bloodleaf"]);
        assert_eq!(take_misc(&p.misc, "Hubflower", 5), None);
    }

    #[test]
    fn ammosmith_ranks_and_amounts() {
        assert_eq!(ammosmith(1, ".38", 0).unwrap().perks, [(AMMOSMITH, 1)]);
        assert_eq!(ammosmith(1, "5mm", 3).unwrap().perks, [(AMMOSMITH, 2)]);
        assert!(ammosmith(1, "Mini-Nuke", 6).is_none());
        let mut rng = Rng::new(3);
        assert_eq!(ammo_made(&mut rng, 2, 1), 1);
        assert!((0..50).any(|_| ammo_made(&mut rng, 3, 1) > 1));
    }

    #[test]
    fn super_duper_gives_half_back() {
        let needs = recipe().needs(true, false);
        let mut rng = Rng::new(1);
        assert!(super_duper(&mut rng, 0, &needs).is_empty());
        let all: Vec<_> = (0..60).map(|_| rarities(&super_duper(&mut rng, 3, &needs))).collect();
        assert!(all.contains(&[2, 1, 0]) && all.contains(&[0; 3]));
        // the same amounts by name, and never more than was used
        let needs = recipe().needs(true, true);
        let all: Vec<_> = (0..60).map(|_| super_duper(&mut rng, 3, &needs)).collect();
        assert!(all.iter().any(|b| rarities(b) == [2, 1, 0]));
        assert!(all.iter().flatten().all(|b| needs.iter().any(|n| n.need == b.need && n.quantity >= b.quantity)));
    }

    #[test]
    fn specific_materials_by_name() {
        let steel = Material::named("Steel").unwrap();
        let lead = Material::named("Lead").unwrap();
        // placeholders keep the amounts, the chest's extra one included
        assert_eq!(rarities(&recipe().needs(true, true)), [4, 3, 0]);
        // a recipe with its own takes those, and the extra one on top
        let r = Recipe { specific: Known::from([(steel, 5), (lead, 1)]), ..recipe() };
        let list = |v: Vec<Ingredient>| v.iter().map(|i| i.quantity).collect::<Vec<_>>();
        assert_eq!(list(r.needs(false, true)), [5, 1]);
        assert_eq!(list(r.needs(true, true)), [5, 2]);
        assert_eq!(list(r.needs(true, false)), [4, 3]);
        // other ingredients stay
        let mixed = vec![Ingredient { need: Need::Consumable(3), quantity: 1 }, Ingredient { need: Need::Material(0), quantity: 2 }];
        let r = Recipe { ingredients: mixed, ..recipe() }.needs(false, true);
        assert!(r.iter().any(|i| i.need == Need::Consumable(3)) && rarities(&r) == [2, 0, 0]);
        // counted by name
        let mut p = person();
        p.specific_junk = true;
        p.junk = [9, 0, 0];
        p.materials = Known::from([(steel, 2)]);
        assert_eq!((have(&p, &Need::Specific(steel)), have(&p, &Need::Specific(lead))), (2, 0));
        assert_eq!(repair_needs(Station::Armor, 2, false).len(), 2);
    }
}
