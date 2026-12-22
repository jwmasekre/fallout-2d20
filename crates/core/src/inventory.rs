//! The starting inventory a background hands out, collected in one place so
//! it can be shown, checked and saved.

use std::collections::BTreeMap;

use crate::loot::Found;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeaponItem {
    pub weapon_id: i64,
    pub mod_ids: Vec<i64>,
    /// `weapon_legendary.id`
    pub legendary_id: Option<i64>,
    /// The ammunition loaded (`ammo.id`); `None` for its usual kind.
    pub ammo_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inventory {
    pub caps: u32,
    /// Trinkets, notes, pre-war money and other loose items.
    pub misc: Vec<String>,
    pub junk: u32,
    pub weapons: Vec<WeaponItem>,
    pub apparel: Vec<i64>,
    pub robot_modules: Vec<i64>,
    pub consumables: BTreeMap<i64, u32>,
    pub gear: BTreeMap<i64, u32>,
    pub ammo: BTreeMap<i64, u32>,
}

impl Inventory {
    /// A weapon listed again with another mod is the same weapon carrying
    /// both mods; a weapon listed again without one is a second weapon.
    pub fn add_weapon(&mut self, weapon_id: i64, mod_id: Option<i64>) {
        if let Some(mod_id) = mod_id {
            if let Some(existing) = self
                .weapons
                .iter_mut()
                .find(|w| w.weapon_id == weapon_id && !w.mod_ids.is_empty() && !w.mod_ids.contains(&mod_id))
            {
                existing.mod_ids.push(mod_id);
                return;
            }
        }
        self.weapons.push(WeaponItem {
            weapon_id,
            mod_ids: mod_id.into_iter().collect(),
            ..Default::default()
        });
    }

    pub fn add_consumable(&mut self, id: i64, quantity: u32) {
        *self.consumables.entry(id).or_insert(0) += quantity;
    }

    pub fn add_gear(&mut self, id: i64, quantity: u32) {
        *self.gear.entry(id).or_insert(0) += quantity;
    }

    pub fn add_ammo(&mut self, id: i64, quantity: u32) {
        *self.ammo.entry(id).or_insert(0) += quantity;
    }

    /// Adds what a table roll found. Pre-war money is a keepsake rather than
    /// caps, so it goes to the loose items.
    pub fn add_found(&mut self, found: &Found) {
        match found {
            Found::Text(text) => {
                if !text.is_empty() {
                    self.misc.push(text.clone());
                }
            }
            Found::Consumable { id, quantity } => self.add_consumable(*id, *quantity),
            Found::Gear { id, quantity } => self.add_gear(*id, *quantity),
            Found::Ammo { id, quantity, .. } => self.add_ammo(*id, *quantity),
            Found::Money { prewar: false, amount } => self.caps += *amount,
            Found::Money { prewar: true, amount } => self.misc.push(format!("Pre-war money: {amount}")),
            Found::RobotModule(id) => self.robot_modules.push(*id),
            Found::Weapon(id) => self.add_weapon(*id, None),
            Found::Apparel(id) => self.apparel.push(*id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_weapon_rows_with_different_mods_are_one_weapon() {
        let mut inv = Inventory::default();
        inv.add_weapon(7, Some(1));
        inv.add_weapon(7, Some(52));
        assert_eq!(inv.weapons.len(), 1);
        assert_eq!(inv.weapons[0].mod_ids, vec![1, 52]);
    }

    #[test]
    fn plain_duplicates_are_separate_weapons() {
        let mut inv = Inventory::default();
        inv.add_weapon(7, None);
        inv.add_weapon(7, None);
        assert_eq!(inv.weapons.len(), 2);
        // the same mod twice is two weapons, not one weapon with it twice
        inv.add_weapon(9, Some(3));
        inv.add_weapon(9, Some(3));
        assert_eq!(inv.weapons.len(), 4);
    }

    #[test]
    fn quantities_add_up() {
        let mut inv = Inventory::default();
        inv.add_consumable(5, 2);
        inv.add_found(&Found::Consumable { id: 5, quantity: 1 });
        inv.add_found(&Found::Gear { id: 3, quantity: 4 });
        inv.add_found(&Found::Ammo { id: 8, quantity: 12, note: String::new() });
        inv.add_ammo(8, 10);
        assert_eq!(inv.consumables[&5], 3);
        assert_eq!(inv.gear[&3], 4);
        assert_eq!(inv.ammo[&8], 22);
    }

    #[test]
    fn money_text_and_items() {
        let mut inv = Inventory::default();
        inv.add_found(&Found::Money { prewar: false, amount: 12 });
        inv.add_found(&Found::Money { prewar: true, amount: 30 });
        inv.add_found(&Found::Text("Medal".to_string()));
        inv.add_found(&Found::Text(String::new()));
        inv.add_found(&Found::RobotModule(11));
        inv.add_found(&Found::Weapon(66));
        inv.add_found(&Found::Apparel(90));
        assert_eq!(inv.caps, 12);
        assert_eq!(inv.misc, vec!["Pre-war money: 30".to_string(), "Medal".to_string()]);
        assert_eq!(inv.robot_modules, vec![11]);
        assert_eq!(inv.weapons.len(), 1);
        assert_eq!(inv.apparel, vec![90]);
    }
}
