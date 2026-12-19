//! Which mod slots a weapon or piece of apparel has, which mods fit each,
//! and which of the mods a character carries can go in a slot.

/// One slot of an item and the mods that fit it, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotOptions {
    pub slot_id: i64,
    pub mods: Vec<i64>,
}

/// A mod in the inventory, not attached to anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedMod {
    pub mod_id: i64,
    /// The item it was picked for, if any (only used to label it).
    pub for_id: Option<i64>,
    pub quantity: u32,
}

/// Builds an item's slots from the slots the database lists for it and the
/// mods available to it, as (mod id, slot id). A slot that only shows up
/// through an available mod is still a slot, and a listed slot with no
/// mods is kept (empty). Slots and their mods are in id order.
pub fn build_slots(listed: &[i64], available: &[(i64, i64)]) -> Vec<SlotOptions> {
    let mut slots: Vec<SlotOptions> = Vec::new();
    let ensure = |slots: &mut Vec<SlotOptions>, slot_id: i64| -> usize {
        match slots.iter().position(|s| s.slot_id == slot_id) {
            Some(i) => i,
            None => {
                slots.push(SlotOptions { slot_id, mods: Vec::new() });
                slots.len() - 1
            }
        }
    };
    for slot in listed {
        ensure(&mut slots, *slot);
    }
    for (mod_id, slot) in available {
        let i = ensure(&mut slots, *slot);
        if !slots[i].mods.contains(mod_id) {
            slots[i].mods.push(*mod_id);
        }
    }
    slots.sort_by_key(|s| s.slot_id);
    for s in &mut slots {
        s.mods.sort_unstable();
    }
    slots
}

/// The carried mods that fit `slot` of `item_id`, in inventory order
/// (empty stacks left out). A mod is made for one item: a 10mm Pistol's
/// receiver does not go on an Assault Rifle, even when both list the same
/// mod. A mod with no item recorded (from an old export) fits any item
/// that lists it.
pub fn carried_for_slot<'a>(slot: &SlotOptions, item_id: i64, carried: &'a [CarriedMod]) -> Vec<&'a CarriedMod> {
    carried
        .iter()
        .filter(|c| c.quantity > 0 && slot.mods.contains(&c.mod_id))
        .filter(|c| c.for_id.is_none_or(|f| f == item_id))
        .collect()
}

/// The attached mod (if any) that sits in `slot`.
pub fn attached_in_slot(slot: &SlotOptions, attached: &[i64], slot_of: impl Fn(i64) -> Option<i64>) -> Option<i64> {
    attached
        .iter()
        .copied()
        .find(|m| slot_of(*m) == Some(slot.slot_id) || (slot_of(*m).is_none() && slot.mods.contains(m)))
}

/// Slots that stay closed until a mod that allows them is on ("Allows
/// Muzzle mods" on a bracketed barrel). A slot is closed when some mod the
/// item can take allows it and none of the attached mods does. Returned as
/// slot ids; `slot_name` names a slot, `effects_of` gives a mod's effects.
pub fn closed_slots<'a>(
    slots: &[SlotOptions],
    attached: &[i64],
    effects_of: impl Fn(i64) -> &'a [String],
    slot_name: impl Fn(i64) -> Option<String>,
) -> Vec<i64> {
    let allowed_by = |mods: &mut dyn Iterator<Item = i64>| -> Vec<String> {
        let mut names = Vec::new();
        for m in mods {
            for e in effects_of(m) {
                if let crate::ModEffect::AllowsSlot(name) = crate::parse_mod_effect(e) {
                    names.push(name.to_lowercase());
                }
            }
        }
        names
    };
    let lockable = allowed_by(&mut slots.iter().flat_map(|s| s.mods.iter().copied()));
    let open = allowed_by(&mut attached.iter().copied());
    slots
        .iter()
        .map(|s| s.slot_id)
        .filter(|id| {
            let name = slot_name(*id).unwrap_or_default().to_lowercase();
            lockable.contains(&name) && !open.contains(&name)
        })
        .collect()
}

/// The weapon (by name) attaching this mod adds to the inventory, if any.
pub fn weapon_added_by(effects: &[String]) -> Option<String> {
    effects.iter().find_map(|e| match crate::parse_mod_effect(e) {
        crate::ModEffect::AddsWeapon(name) => Some(name),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_come_from_both_lists() {
        // slot 2 is listed with no mods; slot 7 only shows up through a mod
        let slots = build_slots(&[2, 1], &[(5, 1), (3, 1), (40, 7), (5, 1)]);
        assert_eq!(
            slots,
            vec![
                SlotOptions { slot_id: 1, mods: vec![3, 5] },
                SlotOptions { slot_id: 2, mods: vec![] },
                SlotOptions { slot_id: 7, mods: vec![40] },
            ]
        );
    }

    #[test]
    fn only_carried_mods_that_fit_are_offered() {
        let slot = SlotOptions { slot_id: 1, mods: vec![3, 5] };
        let carried = vec![
            CarriedMod { mod_id: 5, for_id: Some(9), quantity: 1 },
            CarriedMod { mod_id: 6, for_id: None, quantity: 2 },
            CarriedMod { mod_id: 3, for_id: None, quantity: 0 },
            // the same mod, made for another weapon
            CarriedMod { mod_id: 5, for_id: Some(12), quantity: 1 },
            CarriedMod { mod_id: 3, for_id: None, quantity: 1 },
        ];
        let offered = carried_for_slot(&slot, 9, &carried);
        let ids: Vec<(i64, Option<i64>)> = offered.iter().map(|c| (c.mod_id, c.for_id)).collect();
        assert_eq!(ids, vec![(5, Some(9)), (3, None)]);
        assert_eq!(carried_for_slot(&slot, 12, &carried).len(), 2);
        assert_eq!(carried_for_slot(&slot, 40, &carried).len(), 1);
    }

    #[test]
    fn finds_what_is_in_a_slot() {
        let slot = SlotOptions { slot_id: 2, mods: vec![10, 11] };
        let slot_of = |m: i64| match m {
            1 => Some(1),
            10 => Some(2),
            _ => None,
        };
        assert_eq!(attached_in_slot(&slot, &[1, 10], slot_of), Some(10));
        assert_eq!(attached_in_slot(&slot, &[1], slot_of), None);
    }

    #[test]
    fn a_muzzle_stays_closed_until_a_barrel_allows_it() {
        // slot 2 barrel: 20 plain, 21 bracketed; slot 7 muzzle: 70
        let slots = vec![
            SlotOptions { slot_id: 2, mods: vec![20, 21] },
            SlotOptions { slot_id: 7, mods: vec![70] },
        ];
        let plain: Vec<String> = vec!["+1 Range".into()];
        let bracketed: Vec<String> = vec!["Allows Muzzle mods".into()];
        let none: Vec<String> = Vec::new();
        let effects = |m: i64| -> &[String] {
            match m {
                20 => &plain,
                21 => &bracketed,
                _ => &none,
            }
        };
        let name = |s: i64| Some(if s == 7 { "Muzzle" } else { "Barrel" }.to_string());
        assert_eq!(closed_slots(&slots, &[], effects, name), vec![7]);
        assert_eq!(closed_slots(&slots, &[20], effects, name), vec![7]);
        assert!(closed_slots(&slots, &[21], effects, name).is_empty());
        // an item no mod opens anything on has nothing closed
        let other = vec![SlotOptions { slot_id: 7, mods: vec![70] }];
        assert!(closed_slots(&other, &[], effects, name).is_empty());
    }

    #[test]
    fn bayonets_bring_a_weapon() {
        assert_eq!(weapon_added_by(&["Add Bayonet weapon".to_string()]), Some("Bayonet".to_string()));
        assert_eq!(weapon_added_by(&["+1CD Dam".to_string()]), None);
    }
}
