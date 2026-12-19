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

/// Which table the 3d20 oddity roll sends you to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OddSource {
    Consumables,
    Gear,
    Misc,
    Money,
    RobotModules,
}

pub fn odd_source(roll: u32) -> Option<OddSource> {
    match roll {
        38 | 46 | 58 | 59 => Some(OddSource::Consumables),
        13..=14 | 20..=23 | 27 | 30 | 33..=35 | 37 | 39..=41 | 45 | 47..=48 | 55..=57 => {
            Some(OddSource::Gear)
        }
        15 | 18 | 36 | 44 | 52..=54 => Some(OddSource::Misc),
        5..=9 | 16..=17 | 24..=25 | 28..=29 | 31..=32 => Some(OddSource::Money),
        3..=4 | 10..=12 | 19 | 26 | 42..=43 | 49..=51 | 60 => Some(OddSource::RobotModules),
        _ => None,
    }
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

/// The `core_*_loot` and `core_random_loot_*` tables, loaded once.
#[derive(Debug, Clone, Default)]
pub struct LootTables {
    pub food: BTreeMap<u32, i64>,
    pub forage: BTreeMap<u32, i64>,
    pub beverage: BTreeMap<u32, i64>,
    /// Also used for aid rolls.
    pub chem: BTreeMap<u32, i64>,
    /// roll -> (ammo id, note)
    pub ammo: BTreeMap<u32, (i64, String)>,
    /// ammo id -> quantity expression
    pub ammo_quantity: BTreeMap<i64, String>,
    pub odd_consumables: BTreeMap<u32, Vec<i64>>,
    /// roll -> (gear id, quantity expression)
    pub odd_gear: BTreeMap<u32, Vec<(i64, String)>>,
    pub odd_misc: BTreeMap<u32, Vec<String>>,
    /// roll -> (pre-war?, number of d20s)
    pub odd_money: BTreeMap<u32, Vec<(bool, u32)>>,
    pub odd_modules: BTreeMap<u32, Vec<i64>>,
}

impl LootTables {
    /// Rolls once on a table. A roll with no matching row finds nothing.
    pub fn roll(&self, table: RollTable, rng: &mut Rng) -> Rolled {
        let value = roll_d20s(rng, table.dice());
        let mut found = Vec::new();
        let single = |map: &BTreeMap<u32, i64>, found: &mut Vec<Found>| {
            if let Some(id) = map.get(&value) {
                found.push(Found::Consumable { id: *id, quantity: 1 });
            }
        };
        match table {
            RollTable::Trinket => found.push(Found::Text(trinket(value).to_string())),
            RollTable::Food => single(&self.food, &mut found),
            RollTable::Forage => single(&self.forage, &mut found),
            RollTable::Beverage => single(&self.beverage, &mut found),
            RollTable::Chem | RollTable::Aid => single(&self.chem, &mut found),
            RollTable::Ammo => {
                if let Some((id, note)) = self.ammo.get(&value) {
                    let expr = self.ammo_quantity.get(id).map(String::as_str).unwrap_or("");
                    found.push(Found::Ammo {
                        id: *id,
                        quantity: roll_quantity(rng, expr),
                        note: note.clone(),
                    });
                }
            }
            RollTable::Odd => match odd_source(value) {
                Some(OddSource::Consumables) => {
                    for id in self.odd_consumables.get(&value).into_iter().flatten() {
                        found.push(Found::Consumable { id: *id, quantity: 1 });
                    }
                }
                Some(OddSource::Gear) => {
                    for (id, expr) in self.odd_gear.get(&value).into_iter().flatten() {
                        found.push(Found::Gear {
                            id: *id,
                            quantity: roll_quantity(rng, expr),
                        });
                    }
                }
                Some(OddSource::Misc) => {
                    for text in self.odd_misc.get(&value).into_iter().flatten() {
                        found.push(Found::Text(text.clone()));
                    }
                }
                Some(OddSource::Money) => {
                    for (prewar, d20s) in self.odd_money.get(&value).into_iter().flatten() {
                        found.push(Found::Money {
                            prewar: *prewar,
                            amount: roll_d20s(rng, *d20s),
                        });
                    }
                }
                Some(OddSource::RobotModules) => {
                    for id in self.odd_modules.get(&value).into_iter().flatten() {
                        found.push(Found::RobotModule(*id));
                    }
                }
                None => {}
            },
            RollTable::Outcast => match outcast_entry(value) {
                Some(OutcastEntry::Gear(id)) => found.push(Found::Gear { id, quantity: 1 }),
                Some(OutcastEntry::Consumable(id)) => found.push(Found::Consumable { id, quantity: 1 }),
                Some(OutcastEntry::Weapon(id)) => found.push(Found::Weapon(id)),
                Some(OutcastEntry::Apparel(id)) => found.push(Found::Apparel(id)),
                Some(OutcastEntry::Text(text)) => found.push(Found::Text(text.to_string())),
                Some(OutcastEntry::RobotModule(id)) => found.push(Found::RobotModule(id)),
                None => {}
            },
        }
        Rolled { value, found }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oddity_table_covers_every_3d20_result() {
        for roll in 3..=60 {
            assert!(odd_source(roll).is_some(), "no source for {roll}");
        }
        assert_eq!(odd_source(2), None);
        assert_eq!(odd_source(61), None);
        assert_eq!(odd_source(38), Some(OddSource::Consumables));
        assert_eq!(odd_source(14), Some(OddSource::Gear));
        assert_eq!(odd_source(36), Some(OddSource::Misc));
        assert_eq!(odd_source(32), Some(OddSource::Money));
        assert_eq!(odd_source(60), Some(OddSource::RobotModules));
    }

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

    fn tables() -> LootTables {
        let mut t = LootTables::default();
        for roll in 2..=40 {
            t.food.insert(roll, 100 + roll as i64);
            t.chem.insert(roll, 200 + roll as i64);
            t.ammo.insert(roll, (7, "note".to_string()));
        }
        t.ammo_quantity.insert(7, "10+5CD".to_string());
        t
    }

    #[test]
    fn simple_tables_return_the_mapped_consumable() {
        let t = tables();
        let mut rng = Rng::new(11);
        for _ in 0..50 {
            let r = t.roll(RollTable::Food, &mut rng);
            assert!((2..=40).contains(&r.value));
            assert_eq!(r.found, vec![Found::Consumable { id: 100 + r.value as i64, quantity: 1 }]);
            let aid = t.roll(RollTable::Aid, &mut rng);
            assert_eq!(aid.found, vec![Found::Consumable { id: 200 + aid.value as i64, quantity: 1 }]);
        }
    }

    #[test]
    fn ammo_rolls_a_quantity() {
        let t = tables();
        let mut rng = Rng::new(5);
        for _ in 0..50 {
            let r = t.roll(RollTable::Ammo, &mut rng);
            match &r.found[0] {
                Found::Ammo { id, quantity, note } => {
                    assert_eq!(*id, 7);
                    assert!((10..=20).contains(quantity));
                    assert_eq!(note, "note");
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    }

    #[test]
    fn trinkets_and_missing_rows() {
        let t = tables();
        let mut rng = Rng::new(1);
        let r = t.roll(RollTable::Trinket, &mut rng);
        assert!((1..=20).contains(&r.value));
        assert_eq!(r.found, vec![Found::Text(trinket(r.value).to_string())]);
        // the forage table above has no rows: nothing is found
        assert!(t.roll(RollTable::Forage, &mut rng).found.is_empty());
    }

    #[test]
    fn odd_rolls_follow_their_source_table() {
        let mut t = LootTables::default();
        for roll in 3..=60 {
            match odd_source(roll).unwrap() {
                OddSource::Consumables => {
                    t.odd_consumables.insert(roll, vec![1]);
                }
                OddSource::Gear => {
                    t.odd_gear.insert(roll, vec![(2, "2".to_string())]);
                }
                OddSource::Misc => {
                    t.odd_misc.insert(roll, vec!["Key".to_string()]);
                }
                OddSource::Money => {
                    t.odd_money.insert(roll, vec![(roll % 2 == 0, 3)]);
                }
                OddSource::RobotModules => {
                    t.odd_modules.insert(roll, vec![4]);
                }
            }
        }
        let mut rng = Rng::new(77);
        for _ in 0..300 {
            let r = t.roll(RollTable::Odd, &mut rng);
            assert_eq!(r.found.len(), 1, "roll {}", r.value);
            match (&r.found[0], odd_source(r.value).unwrap()) {
                (Found::Consumable { id: 1, .. }, OddSource::Consumables) => {}
                (Found::Gear { id: 2, quantity: 2 }, OddSource::Gear) => {}
                (Found::Text(text), OddSource::Misc) => assert_eq!(text, "Key"),
                (Found::Money { amount, .. }, OddSource::Money) => assert!((3..=60).contains(amount)),
                (Found::RobotModule(4), OddSource::RobotModules) => {}
                (found, source) => panic!("roll {} gave {found:?} from {source:?}", r.value),
            }
        }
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
