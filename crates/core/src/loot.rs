//! The random loot tables a background can roll on.
//!
//! Which dice each table uses follows from the roll values in the database
//! (food, beverage, chem, aid and ammo hold 2..=40, so 2d20; foraging,
//! trinkets and the outcast table are one d20; the oddity table is 3d20).

use std::collections::BTreeMap;

use crate::dice::{roll_d20s, roll_quantity, trinket, Rng};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RollTable {
    Trinket,
    Food,
    Forage,
    Beverage,
    Chem,
    Ammo,
    Aid,
    Odd,
    Outcast,
}

impl RollTable {
    pub const ALL: [RollTable; 9] = [
        RollTable::Trinket,
        RollTable::Food,
        RollTable::Forage,
        RollTable::Beverage,
        RollTable::Chem,
        RollTable::Ammo,
        RollTable::Aid,
        RollTable::Odd,
        RollTable::Outcast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RollTable::Trinket => "trinket",
            RollTable::Food => "food",
            RollTable::Forage => "foraged food",
            RollTable::Beverage => "beverage",
            RollTable::Chem => "chem",
            RollTable::Ammo => "ammo",
            RollTable::Aid => "aid",
            RollTable::Odd => "oddity",
            RollTable::Outcast => "outcast",
        }
    }

    pub fn dice(self) -> u32 {
        match self {
            RollTable::Trinket | RollTable::Forage | RollTable::Outcast => 1,
            RollTable::Odd => 3,
            _ => 2,
        }
    }
}

/// Something a roll turned up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Text(String),
    Consumable { id: i64, quantity: u32 },
    Gear { id: i64, quantity: u32 },
    Ammo { id: i64, quantity: u32, note: String },
    Money { prewar: bool, amount: u32 },
    RobotModule(i64),
    Weapon(i64),
    Apparel(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rolled {
    pub value: u32,
    pub found: Vec<Found>,
}

/// An entry of the outcast table (a d20); ids are database ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcastEntry {
    Gear(i64),
    Consumable(i64),
    Weapon(i64),
    Apparel(i64),
    Text(&'static str),
    RobotModule(i64),
}

pub fn outcast_entry(roll: u32) -> Option<OutcastEntry> {
    Some(match roll {
        1 => OutcastEntry::Gear(4),
        2 => OutcastEntry::Gear(8),
        6 => OutcastEntry::Gear(17),
        13 => OutcastEntry::Gear(2),
        20 => OutcastEntry::Gear(16),
        3 => OutcastEntry::Consumable(233),
        4 => OutcastEntry::Consumable(159),
        9 => OutcastEntry::Consumable(185),
        16 => OutcastEntry::Consumable(182),
        5 => OutcastEntry::Weapon(66),
        14 => OutcastEntry::Weapon(33),
        15 => OutcastEntry::Weapon(17),
        17 => OutcastEntry::Weapon(9),
        18 => OutcastEntry::Weapon(56),
        7 => OutcastEntry::Apparel(90),
        10 => OutcastEntry::Apparel(93),
        11 => OutcastEntry::Apparel(91),
        19 => OutcastEntry::Apparel(95),
        8 => OutcastEntry::Text("A map to an old world survivalist cache"),
        12 => OutcastEntry::RobotModule(11),
        _ => return None,
    })
}

/// One row of a loot table. A result is every row the roll falls in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LootRow {
    pub low: u32,
    pub high: u32,
    /// The database table `item` is in, or "caps" / "prewar" (`quantity` in
    /// caps), "materials", "junk", "text", "table" (roll on `target`),
    /// "reroll".
    pub kind: String,
    pub item: Option<i64>,
    /// See `parse_quantity`; empty is one.
    pub quantity: String,
    /// Shown in place of the item's name.
    pub label: String,
    pub note: String,
    /// `weapon_mods` ids the item comes with.
    pub mods: Vec<i64>,
    /// Only one of the rows with this roll is found (a piece of armor).
    pub one_of: bool,
    pub target: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LootTable {
    pub id: String,
    pub name: String,
    pub category: String,
    pub sourcebook_id: i64,
    pub page: Option<i64>,
    /// How many d20s; 0 for one that isn't rolled on (junk).
    pub d20s: u32,
    pub note: String,
    pub rows: Vec<LootRow>,
}

impl LootTable {
    pub fn at(&self, roll: u32) -> impl Iterator<Item = &LootRow> {
        self.rows.iter().filter(move |r| r.low <= roll && roll <= r.high)
    }
}

/// The chance that `d20s` d20s add up to between `low` and `high`.
pub fn chance(d20s: u32, low: u32, high: u32) -> f64 {
    let mut ways = vec![1.0_f64];
    for _ in 0..d20s {
        let mut next = vec![0.0; ways.len() + 20];
        for (sum, w) in ways.iter().enumerate() {
            for face in 1..=20 {
                next[sum + face] += w / 20.0;
            }
        }
        ways = next;
    }
    ways.iter().enumerate().filter(|(sum, _)| (low as usize..=high as usize).contains(sum)).map(|(_, w)| w).sum()
}

/// Every loot table, by id.
#[derive(Debug, Clone, Default)]
pub struct LootTables {
    pub tables: BTreeMap<String, LootTable>,
}

/// A roll made on the way to a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub table: String,
    pub dice: Vec<u32>,
    pub value: u32,
}

/// A row that was found, with its quantity rolled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drop {
    pub row: LootRow,
    pub quantity: u32,
}

impl Drop {
    fn found(&self) -> Found {
        let (r, quantity) = (&self.row, self.quantity);
        match (r.kind.as_str(), r.item) {
            ("consumables", Some(id)) => Found::Consumable { id, quantity },
            ("gear", Some(id)) => Found::Gear { id, quantity },
            ("ammo", Some(id)) => Found::Ammo { id, quantity, note: r.note.clone() },
            ("robot_modules", Some(id)) => Found::RobotModule(id),
            ("weapons", Some(id)) => Found::Weapon(id),
            ("apparel", Some(id)) => Found::Apparel(id),
            ("caps", _) => Found::Money { prewar: false, amount: quantity },
            ("prewar", _) => Found::Money { prewar: true, amount: quantity },
            _ if r.quantity.is_empty() => Found::Text(r.label.clone()),
            _ => Found::Text(format!("{} x{quantity}", r.label)),
        }
    }
}

/// Everything one roll led to. The first step is the roll itself; the others
/// are "roll again" and the tables it sent you to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub steps: Vec<Step>,
    pub drops: Vec<Drop>,
}

/// Tables that send you to another, and "roll again", stop after this many.
const MAX_ROLLS: usize = 20;

impl LootTables {
    /// Rolls once on a table; a result on another table is rolled there. A
    /// table that isn't loaded finds nothing.
    pub fn outcome(&self, id: &str, rng: &mut Rng) -> Outcome {
        let mut out = Outcome::default();
        self.follow(id, None, rng, &mut out);
        out
    }

    /// The result for a number, as when Luck moves a roll.
    pub fn outcome_at(&self, id: &str, value: u32, rng: &mut Rng) -> Outcome {
        let mut out = Outcome::default();
        self.follow(id, Some(value), rng, &mut out);
        out
    }

    fn follow(&self, id: &str, value: Option<u32>, rng: &mut Rng, out: &mut Outcome) {
        let Some(table) = self.tables.get(id).filter(|_| out.steps.len() < MAX_ROLLS) else {
            return;
        };
        let dice: Vec<u32> = if value.is_some() { Vec::new() } else { (0..table.d20s).map(|_| roll_d20s(rng, 1)).collect() };
        let value = value.unwrap_or_else(|| dice.iter().sum());
        out.steps.push(Step { table: id.to_string(), dice, value });
        let mut rows: Vec<&LootRow> = table.at(value).collect();
        if rows.iter().any(|r| r.kind == "reroll") {
            return self.follow(id, None, rng, out);
        }
        let choices: Vec<&LootRow> = rows.iter().copied().filter(|r| r.one_of).collect();
        if !choices.is_empty() {
            let pick = choices[rng.below(choices.len() as u32) as usize];
            rows.retain(|r| !r.one_of || std::ptr::eq(*r, pick));
        }
        for r in rows {
            match &r.target {
                Some(target) if r.kind == "table" => self.follow(target, None, rng, out),
                _ => out.drops.push(Drop { row: r.clone(), quantity: roll_quantity(rng, &r.quantity) }),
            }
        }
    }

    /// The same as items for a starting inventory.
    pub fn roll_on(&self, id: &str, rng: &mut Rng) -> Rolled {
        let out = self.outcome(id, rng);
        Rolled { value: out.steps.first().map(|s| s.value).unwrap_or(0), found: out.drops.iter().map(Drop::found).collect() }
    }

    /// Rolls on one of the tables a background uses.
    pub fn roll(&self, table: RollTable, rng: &mut Rng) -> Rolled {
        let id = match table {
            RollTable::Food => "core_food",
            RollTable::Forage => "core_foraging",
            RollTable::Beverage => "core_beverages",
            RollTable::Chem | RollTable::Aid => "core_chems",
            RollTable::Ammo => "core_ammo",
            RollTable::Odd => "core_oddities",
            RollTable::Trinket => {
                let value = roll_d20s(rng, 1);
                return Rolled { value, found: vec![Found::Text(trinket(value).to_string())] };
            }
            RollTable::Outcast => {
                let value = roll_d20s(rng, 1);
                let found = outcast_entry(value).map(|e| match e {
                    OutcastEntry::Gear(id) => Found::Gear { id, quantity: 1 },
                    OutcastEntry::Consumable(id) => Found::Consumable { id, quantity: 1 },
                    OutcastEntry::Weapon(id) => Found::Weapon(id),
                    OutcastEntry::Apparel(id) => Found::Apparel(id),
                    OutcastEntry::Text(text) => Found::Text(text.to_string()),
                    OutcastEntry::RobotModule(id) => Found::RobotModule(id),
                });
                return Rolled { value, found: found.into_iter().collect() };
            }
        };
        self.roll_on(id, rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outcast_table_covers_every_d20_result() {
        for roll in 1..=20 {
            assert!(outcast_entry(roll).is_some(), "no entry for {roll}");
        }
        assert_eq!(outcast_entry(8), Some(OutcastEntry::Text("A map to an old world survivalist cache")));
        assert_eq!(outcast_entry(12), Some(OutcastEntry::RobotModule(11)));
        assert_eq!(outcast_entry(21), None);
    }

    #[test]
    fn each_table_uses_its_dice() {
        assert_eq!(RollTable::Trinket.dice(), 1);
        assert_eq!(RollTable::Forage.dice(), 1);
        assert_eq!(RollTable::Food.dice(), 2);
        assert_eq!(RollTable::Aid.dice(), 2);
        assert_eq!(RollTable::Odd.dice(), 3);
    }

    fn row(low: u32, high: u32, kind: &str, item: i64) -> LootRow {
        LootRow { low, high, kind: kind.into(), item: Some(item), ..Default::default() }
    }

    fn tables(list: Vec<(&str, u32, Vec<LootRow>)>) -> LootTables {
        let tables = list
            .into_iter()
            .map(|(id, d20s, rows)| (id.to_string(), LootTable { id: id.into(), d20s, rows, ..Default::default() }))
            .collect();
        LootTables { tables }
    }

    #[test]
    fn a_roll_finds_its_row() {
        let rows = (2..=40).map(|r| row(r, r, "consumables", 100 + i64::from(r))).collect();
        let t = tables(vec![("core_food", 2, rows)]);
        let mut rng = Rng::new(11);
        for _ in 0..50 {
            let r = t.roll(RollTable::Food, &mut rng);
            assert!((2..=40).contains(&r.value));
            assert_eq!(r.found, vec![Found::Consumable { id: 100 + i64::from(r.value), quantity: 1 }]);
        }
        // a table that isn't there finds nothing
        assert!(t.roll(RollTable::Forage, &mut rng).found.is_empty());
    }

    #[test]
    fn quantities_are_rolled() {
        let ammo = LootRow { quantity: "10+5CD".into(), note: "note".into(), ..row(1, 20, "ammo", 7) };
        let caps = LootRow { quantity: "5d20".into(), kind: "caps".into(), item: None, ..row(1, 20, "caps", 0) };
        let glass = LootRow { quantity: "1+2CD".into(), label: "Glass bottles".into(), item: None, ..row(1, 20, "junk", 0) };
        let t = tables(vec![("a", 1, vec![ammo, caps, glass])]);
        let mut rng = Rng::new(5);
        for _ in 0..50 {
            // several rows for one roll are all found
            match &t.roll_on("a", &mut rng).found[..] {
                [Found::Ammo { id: 7, quantity, note }, Found::Money { prewar: false, amount }, Found::Text(text)] => {
                    assert!((10..=20).contains(quantity));
                    assert_eq!(note, "note");
                    assert!((5..=100).contains(amount));
                    assert!(text.starts_with("Glass bottles x"));
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    }

    #[test]
    fn armor_gives_one_piece() {
        let rows = (1..=6).map(|i| LootRow { one_of: true, ..row(1, 20, "apparel", i) }).collect();
        let t = tables(vec![("armor", 1, rows)]);
        let mut rng = Rng::new(3);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            match &t.roll_on("armor", &mut rng).found[..] {
                [Found::Apparel(id)] => seen.insert(*id),
                other => panic!("unexpected {other:?}"),
            };
        }
        assert_eq!(seen.len(), 6);
    }

    #[test]
    fn other_tables_and_rolling_again() {
        let to_magazine = LootRow { kind: "table".into(), item: None, target: Some("magazine".into()), ..row(1, 20, "", 0) };
        let again = LootRow { kind: "reroll".into(), item: None, ..row(1, 19, "", 0) };
        let t = tables(vec![("core_oddities", 3, vec![LootRow { low: 3, high: 60, ..to_magazine }]), ("magazine", 1, vec![row(20, 20, "consumables", 9), again])]);
        let mut rng = Rng::new(8);
        let hits = (0..200).filter(|_| t.roll(RollTable::Odd, &mut rng).found == vec![Found::Consumable { id: 9, quantity: 1 }]).count();
        assert!(hits > 80, "{hits}");
        // a table that only sends you back to itself stops
        let round = LootRow { kind: "table".into(), item: None, target: Some("round".into()), ..row(1, 20, "", 0) };
        assert!(tables(vec![("round", 1, vec![round])]).roll_on("round", &mut rng).found.is_empty());
    }

    #[test]
    fn a_moved_roll_gives_that_row() {
        let to_magazine = LootRow { kind: "table".into(), item: None, target: Some("magazine".into()), ..row(15, 15, "", 0) };
        let t = tables(vec![
            ("odd", 3, vec![row(3, 14, "gear", 1), to_magazine, row(16, 60, "gear", 2)]),
            ("magazine", 1, vec![row(1, 20, "consumables", 9)]),
        ]);
        let mut rng = Rng::new(2);
        let rolled = t.outcome("odd", &mut rng);
        assert_eq!(rolled.steps[0].dice.len(), 3);
        assert_eq!(rolled.steps[0].dice.iter().sum::<u32>(), rolled.steps[0].value);
        assert_eq!(t.outcome_at("odd", 14, &mut rng).drops[0].row.item, Some(1));
        let magazine = t.outcome_at("odd", 15, &mut rng);
        assert_eq!(magazine.drops[0].row.item, Some(9));
        let path: Vec<&str> = magazine.steps.iter().map(|s| s.table.as_str()).collect();
        assert_eq!(path, ["odd", "magazine"]);
    }

    #[test]
    fn trinkets_are_always_found() {
        let mut rng = Rng::new(1);
        let r = LootTables::default().roll(RollTable::Trinket, &mut rng);
        assert_eq!(r.found, vec![Found::Text(trinket(r.value).to_string())]);
    }

    #[test]
    fn chances_add_up() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(chance(1, 1, 5), 0.25));
        assert!(close(chance(2, 2, 2), 1.0 / 400.0));
        assert!(close(chance(2, 21, 21), 20.0 / 400.0));
        assert!(close(chance(2, 2, 40), 1.0));
        assert!(close(chance(3, 3, 60), 1.0));
        assert!(close(chance(3, 60, 60), 1.0 / 8000.0));
    }

    #[test]
    fn outcast_rolls_give_the_listed_item() {
        let t = LootTables::default();
        let mut rng = Rng::new(21);
        for _ in 0..100 {
            let r = t.roll(RollTable::Outcast, &mut rng);
            assert_eq!(r.found.len(), 1);
            match (outcast_entry(r.value).unwrap(), &r.found[0]) {
                (OutcastEntry::Gear(a), Found::Gear { id, quantity: 1 }) => assert_eq!(a, *id),
                (OutcastEntry::Consumable(a), Found::Consumable { id, .. }) => assert_eq!(a, *id),
                (OutcastEntry::Weapon(a), Found::Weapon(id)) => assert_eq!(a, *id),
                (OutcastEntry::Apparel(a), Found::Apparel(id)) => assert_eq!(a, *id),
                (OutcastEntry::Text(a), Found::Text(text)) => assert_eq!(a, text),
                (OutcastEntry::RobotModule(a), Found::RobotModule(id)) => assert_eq!(a, *id),
                (entry, found) => panic!("{entry:?} vs {found:?}"),
            }
        }
    }
}
