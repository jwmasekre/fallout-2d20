//! Buying, selling and haggling with a store (3.7.0). Core rulebook p. 85-86.

use std::collections::HashSet;

use crate::store::{Goods, Stock};
use crate::{effective_facts, Attribute, CharacterRecord, Skill};

/// Perks that matter to a trade (`perks.id`).
pub const CAP_COLLECTOR: i64 = 17;
pub const JERKY_VENDOR: i64 = 47;
pub const SMOOTH_TALKER: i64 = 86;

/// Caps for things worth this much: a quarter, rounded down. All of them
/// together, so small change isn't lost.
pub fn sell_value(worth: i64) -> i64 {
    worth.max(0) / 4
}

/// What the character pays (or gets, below 0) once the haggling is done.
/// `haggle`: percent in their favor (20, 10, 0 or -10). Cap Collector's 10%
/// comes after it. Fractions are rounded down.
pub fn settle(net: i64, haggle: i64, collector: bool) -> i64 {
    let mut caps = net.abs() * 100;
    let step = |caps: i64, percent: i64| {
        let toward = if net > 0 { 100 - percent } else { 100 + percent };
        caps * toward / 100
    };
    caps = step(caps, haggle);
    if collector {
        caps = step(caps, 10);
    }
    (caps / 100) * net.signum()
}

/// The price change when these successes meet: the trader rolls first, theirs
/// is the difficulty. Beating it by 2 has the AP for 20%; losing by 2 gives
/// the trader the AP for 10% the other way.
pub fn haggle(character: u32, trader: u32) -> i64 {
    match i64::from(character) - i64::from(trader) {
        n if n >= 2 => 20,
        n if n >= 0 => 10,
        n if n > -2 => 0,
        _ => -10,
    }
}

/// What a character brings to haggling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Haggler {
    /// CHA + Barter, and the highest roll that's a critical.
    pub target: i64,
    pub critical: i64,
    /// Cap Collector: 10% better, after haggling.
    pub collector: bool,
    /// Junktown Jerky Vendor: the difficulty is 1 lower.
    pub ease: bool,
    /// The perks that matter, in words.
    pub perks: Vec<&'static str>,
}

pub fn haggler(r: &CharacterRecord) -> Haggler {
    let has = |id: i64| r.perks.iter().any(|(p, _)| *p == id);
    let rank = r.skill_ranks.as_ref().map(|s| s[Skill::Barter]).unwrap_or(0);
    let tagged = r.tags.iter().any(|(s, _)| *s == Skill::Barter);
    let charisma = r.facts(|_| None).map(|f| effective_facts(&f).special[Attribute::Charisma]).unwrap_or(5);
    let perks = [
        (CAP_COLLECTOR, "Cap Collector: 10% better after haggling"),
        (JERKY_VENDOR, "Junktown Jerky Vendor: difficulty 1 lower"),
        (SMOOTH_TALKER, "Smooth Talker: re-roll 1d20"),
    ];
    Haggler {
        target: i64::from(charisma + rank),
        critical: if tagged { i64::from(rank) } else { 1 },
        collector: has(CAP_COLLECTOR),
        ease: has(JERKY_VENDOR),
        perks: perks.into_iter().filter(|(id, _)| has(*id)).map(|(_, text)| text).collect(),
    }
}

/// What a character could sell, with how many. Left out: what's worn or
/// installed, legendary items and power armor frames with pieces on them (for
/// the GM to work out), loose items the app has no price for, and anything
/// the books put no price on.
pub fn sellables(r: &CharacterRecord, goods: &Goods) -> Vec<Stock> {
    // thrown weapons are counted by their ammunition
    let thrown: HashSet<&str> = goods.list.iter().filter(|g| g.thrown).map(|g| g.name.as_str()).collect();
    let mut out: Vec<Stock> = Vec::new();
    let mut add = |s: Stock| {
        if s.quantity == 0 || goods.book_price(&s) <= 0 {
            return;
        }
        match out.iter_mut().find(|o| o.key() == s.key()) {
            Some(o) => o.quantity += s.quantity,
            None => out.push(s),
        }
    };
    let one = |kind: &str, item: i64, mods: &[i64]| {
        let mut mods = mods.to_vec();
        mods.sort_unstable();
        Stock { kind: kind.into(), item: Some(item), mods, quantity: 1, ..Default::default() }
    };
    for w in r.weapons.iter().filter(|w| w.legendary_id.is_none()) {
        if goods.get("weapons", w.weapon_id).is_some_and(|g| !thrown.contains(g.name.as_str())) {
            add(one("weapons", w.weapon_id, &w.mod_ids));
        }
    }
    for (i, a) in r.apparel.iter().enumerate() {
        let loose = !a.equipped && a.on_frame.is_none() && !r.apparel.iter().any(|p| p.on_frame == Some(i));
        // a damaged piece isn't worth the book's price either
        if loose && !a.legendary && a.legendary_id.is_none() && a.health_lost == 0 {
            add(one("apparel", a.apparel_id, &a.mod_ids));
        }
    }
    for m in r.modules.iter().filter(|m| !m.equipped) {
        add(one("robot_modules", m.module_id, &[]));
    }
    for (kind, list) in [("consumables", &r.consumables), ("gear", &r.gear), ("ammo", &r.ammo)] {
        for (item, quantity) in list {
            add(Stock { quantity: *quantity, ..one(kind, *item, &[]) });
        }
    }
    for (kind, list) in [("weapon_mods", &r.weapon_mods), ("apparel_mods", &r.apparel_mods)] {
        for m in list {
            add(Stock { quantity: m.quantity, for_item: m.for_id, ..one(kind, m.mod_id, &[]) });
        }
    }
    for (slot, n) in r.junk.iter().enumerate() {
        // with specific junk, each material by name and then what's left over
        let n = if r.specific_junk { r.generic_junk(slot) } else { (*n).clamp(0, i64::from(u32::MAX)) as u32 };
        add(Stock { quantity: n, ..one("materials", slot as i64, &[]) });
    }
    if r.specific_junk {
        for (m, n) in &r.materials {
            add(Stock::of_material(*m, *n));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Good;
    use crate::{OwnedApparel, WeaponItem};

    #[test]
    fn haggling_moves_the_price() {
        assert_eq!(settle(100, 0, false), 100);
        assert_eq!(settle(100, 10, false), 90);
        assert_eq!(settle(100, 20, true), 72);
        assert_eq!(settle(105, -10, false), 115);
        // selling: more is better
        assert_eq!(settle(-100, 10, false), -110);
        assert_eq!(settle(-100, 0, true), -110);
        assert_eq!(settle(-99, -10, false), -89);
        assert_eq!(settle(0, 20, true), 0);
    }

    #[test]
    fn the_opposed_test_decides() {
        assert_eq!([haggle(3, 1), haggle(2, 1), haggle(2, 2), haggle(1, 2), haggle(0, 2)], [20, 10, 10, 0, -10]);
    }

    #[test]
    fn a_quarter_of_everything_together() {
        assert_eq!(sell_value(10), 2);
        assert_eq!(sell_value(100), 25);
        assert_eq!(sell_value(-4), 0);
    }

    #[test]
    fn what_can_be_sold() {
        let good = |kind: &str, id: i64, name: &str, cost: i64, thrown: bool| Good {
            kind: kind.into(),
            id,
            name: name.into(),
            cost,
            rarity: Some(1),
            class: 0,
            book: Some(1),
            found: String::new(),
            thrown,
        };
        let goods = Goods::new(vec![
            good("weapons", 1, "Pipe Gun", 30, false),
            good("weapons", 2, "Unarmed Strike", 0, false),
            good("weapons", 3, "Frag Grenade", 50, false),
            good("ammo", 9, "Frag Grenade", 50, true),
            good("weapon_mods", 5, "Automatic", 30, false),
            good("apparel", 1, "Harness", 5, false),
            good("materials", 0, "Common materials", 1, false),
        ]);
        let mut r = CharacterRecord::new("a".into(), "p".into(), "g".into(), 1);
        let gun = |mods: Vec<i64>, legendary_id| WeaponItem { weapon_id: 1, mod_ids: mods, legendary_id, ..Default::default() };
        r.weapons = vec![gun(vec![], None), gun(vec![5], None), gun(vec![], None), gun(vec![], Some(2))];
        r.weapons.push(WeaponItem { weapon_id: 2, ..Default::default() });
        r.weapons.push(WeaponItem { weapon_id: 3, ..Default::default() });
        r.ammo = vec![(9, 4)];
        r.apparel = vec![OwnedApparel { apparel_id: 1, equipped: true, ..Default::default() }, OwnedApparel { apparel_id: 1, ..Default::default() }];
        r.junk = [7, 0, 0];
        let got: Vec<_> = sellables(&r, &goods).iter().map(|s| (s.kind.clone(), s.mods.len(), s.quantity, goods.book_price(s))).collect();
        let want = [("weapons", 0, 2, 30), ("weapons", 1, 1, 60), ("apparel", 0, 1, 5), ("ammo", 0, 4, 50), ("materials", 0, 7, 1)];
        assert_eq!(got, want.map(|(k, m, q, p)| (k.to_string(), m, q, p)));
    }
}
