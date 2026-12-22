//! Which materials a recipe takes with specific junk (5.4.0).
//!
//! The books only say how many common, uncommon and rare materials, so these
//! are PLACEHOLDERS: a guess from the workbench, the category and the name. A
//! recipe with rows in the `recipe_materials` table uses those instead.

use crate::crafting::Station;
use crate::junk::{Known, Material};

struct Row {
    station: Station,
    /// Any when empty.
    category: &'static str,
    /// Any of these in the name; anything when empty.
    words: &'static str,
    /// "common | uncommon | rare", the main material of each first.
    uses: &'static str,
}

const fn row(station: Station, category: &'static str, words: &'static str, uses: &'static str) -> Row {
    Row { station, category, words, uses }
}

use Station::{Armor, Chemistry, Cooking, PowerArmor, Robot, Weapons};

/// The first that fits counts. Each workbench ends with one for the rest,
/// which repairs use too.
const ROWS: &[Row] = &[
    // ---- armor workbench
    row(Armor, "Armor upgrades", "Lead Lined", "Leather, Cloth | Lead, Adhesive | Asbestos"),
    row(Armor, "Armor upgrades", "Asbestos", "Cloth, Leather | Adhesive, Fiberglass | Asbestos"),
    row(Armor, "Armor upgrades", "BioCommMesh", "Cloth, Plastic | Copper, Adhesive | Circuitry, Fiber Optics"),
    row(Armor, "Armor upgrades", "Pneumatic, Braced, Stabilized", "Steel, Rubber | Spring, Screw | Circuitry"),
    row(Armor, "Armor upgrades", "", "Leather, Cloth | Adhesive, Screw | Ballistic Fiber"),
    row(Armor, "Ballistic weave", "", "Cloth | Adhesive | Ballistic Fiber"),
    row(Armor, "Combat armor", "", "Plastic, Rubber | Fiberglass, Adhesive | Ballistic Fiber"),
    row(Armor, "Scout armor", "", "Plastic, Rubber | Fiberglass, Adhesive | Ballistic Fiber"),
    row(Armor, "Leather armor", "", "Leather, Cloth | Adhesive, Oil | Ballistic Fiber"),
    row(Armor, "Legion armor", "", "Leather, Iron | Adhesive, Oil | Ballistic Fiber"),
    row(Armor, "Marine armor", "", "Steel, Plastic | Aluminum, Adhesive | Ballistic Fiber"),
    row(Armor, "Metal and robot armor", "", "Steel, Iron | Aluminum, Screw | Circuitry"),
    row(Armor, "Raider armor", "", "Steel, Leather | Screw, Adhesive | Ballistic Fiber"),
    row(Armor, "Synth armor", "", "Plastic, Rubber | Fiberglass, Adhesive | Fiber Optics, Circuitry"),
    row(Armor, "Underarmor suit", "", "Cloth, Rubber | Adhesive, Fiberglass | Asbestos, Ballistic Fiber"),
    row(Armor, "Vault suit lining", "", "Cloth, Rubber | Adhesive, Fiberglass | Asbestos, Ballistic Fiber"),
    row(Armor, "Wood armor", "", "Wood, Cloth | Adhesive, Screw | Ballistic Fiber"),
    row(Armor, "", "", "Leather, Cloth | Adhesive, Screw | Ballistic Fiber"),
    // ---- power armor station
    row(PowerArmor, "Power armor plating", "Lead", "Steel, Iron | Lead, Screw | Nuclear Material"),
    row(PowerArmor, "Power armor plating", "Photovoltaic, Prism", "Steel, Plastic | Glass, Silver | Crystal"),
    row(PowerArmor, "Power armor plating", "Winterized", "Steel, Rubber | Fiberglass, Adhesive | Asbestos"),
    row(PowerArmor, "Power armor plating", "Explosive", "Steel, Iron | Fertilizer, Oil | Circuitry"),
    row(PowerArmor, "Power armor plating", "EMP", "Steel, Rubber | Copper, Lead | Circuitry"),
    row(PowerArmor, "Power armor plating", "", "Steel, Iron | Aluminum, Screw | Circuitry"),
    row(PowerArmor, "Power armor systems", "Rebar, Knuckles, Reactive", "Steel, Iron | Screw, Aluminum | Circuitry"),
    row(PowerArmor, "Power armor systems", "Servos, Shocks, Hydraulic, Optimized", "Steel, Rubber | Gear, Oil | Circuitry"),
    row(PowerArmor, "Power armor systems", "Medic, Blood, Rad Scrubber", "Plastic, Rubber | Glass, Copper | Antiseptic, Circuitry"),
    row(PowerArmor, "Power armor systems", "Tesla, Core, Dynamo", "Steel, Rubber | Copper, Silver | Nuclear Material, Circuitry"),
    row(PowerArmor, "Power armor systems", "Stealth, Targeting", "Plastic, Steel | Glass, Copper | Fiber Optics, Circuitry"),
    row(PowerArmor, "Power armor systems", "Jetpack, Vent", "Steel, Rubber | Oil, Aluminum | Nuclear Material, Circuitry"),
    row(PowerArmor, "Power armor systems", "", "Plastic, Steel | Copper, Screw | Circuitry"),
    row(PowerArmor, "Raider power armor", "", "Steel, Iron | Screw, Gear | Circuitry"),
    row(PowerArmor, "X-01 upgrades", "", "Steel, Plastic | Aluminum, Copper | Nuclear Material, Circuitry"),
    row(PowerArmor, "", "", "Steel, Rubber | Aluminum, Screw | Circuitry"),
    // ---- robot workbench
    row(Robot, "Voltaic frame", "", "Steel, Rubber | Copper, Aluminum | Circuitry"),
    row(Robot, "Hydraulic frame", "", "Steel, Rubber | Oil, Gear | Circuitry"),
    row(Robot, "Actuated frame", "", "Steel, Rubber | Gear, Spring | Circuitry"),
    row(Robot, "Noxious plate", "", "Steel, Plastic | Lead, Glass | Acid"),
    row(Robot, "Toxic plate", "", "Steel, Plastic | Lead, Glass | Acid, Nuclear Material"),
    row(Robot, "Serrated plate", "", "Steel, Iron | Screw, Aluminum | Circuitry"),
    row(Robot, "Primal plate", "", "Bone, Leather | Screw, Adhesive | Circuitry"),
    row(Robot, "Robot mods", "Radiation", "Steel, Plastic | Copper, Lead | Nuclear Material, Circuitry"),
    row(Robot, "Robot mods", "Field, Coils", "Steel, Plastic | Copper, Glass | Crystal, Circuitry"),
    row(Robot, "Robot mods", "", "Plastic, Steel | Copper, Screw | Circuitry, Fiber Optics"),
    row(Robot, "Robot body parts", "Head, Eye", "Steel, Plastic | Copper, Glass | Circuitry, Fiber Optics"),
    row(Robot, "Robot body parts", "", "Steel, Rubber | Gear, Oil, Screw | Circuitry"),
    row(Robot, "Robot weapons", "Shock, Stun, Cryojet", "Steel, Rubber | Copper, Aluminum | Circuitry"),
    row(Robot, "", "", "Steel, Rubber | Gear, Screw | Circuitry"),
    // ---- weapons workbench: what's mounted on energy weapons
    row(Weapons, "Assaultron head laser", "", "Plastic, Steel | Copper, Glass | Crystal, Circuitry"),
    row(Weapons, "Energy weapon barrels", "", "Plastic, Steel | Copper, Glass | Fiber Optics, Crystal"),
    row(Weapons, "Energy weapon capacitors", "", "Plastic, Rubber | Copper, Silver | Circuitry, Nuclear Material"),
    row(Weapons, "Energy weapon muzzles", "", "Plastic, Steel | Glass, Copper | Crystal, Fiber Optics"),
    row(Weapons, "Gatling laser", "Reflex", "Steel, Plastic | Glass, Screw | Circuitry, Fiber Optics"),
    row(Weapons, "Gatling laser", "Focuser", "Plastic, Steel | Glass, Copper | Crystal, Fiber Optics"),
    row(Weapons, "Gatling laser", "", "Plastic, Rubber | Copper, Silver | Circuitry, Nuclear Material"),
    row(Weapons, "Gamma gun", "", "Steel, Plastic | Copper, Aluminum | Nuclear Material, Circuitry"),
    row(Weapons, "Gauss minigun", "Tesla", "Steel, Rubber | Copper, Silver | Circuitry, Nuclear Material"),
    row(Weapons, "Laser RCW recycler", "", "Plastic, Steel | Copper, Glass | Circuitry"),
    row(Weapons, "Plasma caster", "", "Plastic, Steel | Copper, Glass | Nuclear Material, Circuitry"),
    // sights
    row(Weapons, "", "Iron Sights, Front Sight", "Steel | Screw | Circuitry"),
    row(Weapons, "", "Glow Sights", "Steel, Plastic | Screw, Glass | Nuclear Material"),
    row(Weapons, "", "Night Vision, Recon, Targeting Computer", "Plastic, Steel | Glass, Screw | Circuitry, Fiber Optics"),
    row(Weapons, "Sights", "", "Steel, Plastic | Glass, Screw | Fiber Optics, Crystal"),
    row(Weapons, "", "Scope", "Steel, Plastic | Glass, Screw | Fiber Optics, Crystal"),
    // close combat
    row(Weapons, "", "Electrified, Electrification, Stun, Overcharge, Unstable Energy", "Steel, Rubber | Copper, Aluminum | Circuitry"),
    row(Weapons, "", "Burning, Flame, Ignition", "Steel, Rubber | Oil, Copper | Asbestos"),
    row(Weapons, "", "Poisoned", "Steel, Plastic | Glass, Adhesive | Acid"),
    row(Weapons, "", "Lead Lining, Heavy (Lead", "Leather, Steel | Lead, Adhesive | Circuitry"),
    row(Weapons, "Blades", "", "Steel, Leather | Screw, Adhesive | Circuitry"),
    row(Weapons, "Blunt weapons", "", "Steel, Wood | Screw, Adhesive | Circuitry"),
    row(Weapons, "Unarmed weapons", "", "Steel, Leather | Screw, Adhesive | Circuitry"),
    row(Weapons, "New Vegas melee weapons", "", "Steel, Leather | Screw, Adhesive | Circuitry"),
    row(Weapons, "Assaultron blade and auto axe", "", "Steel, Rubber | Gear, Oil | Circuitry"),
    row(Weapons, "Chainsaw", "", "Steel, Rubber | Gear, Oil | Circuitry"),
    row(Weapons, "Bow and crossbow", "", "Wood, Leather | Spring, Screw | Fiber Optics"),
    row(Weapons, "Flamer", "", "Steel, Rubber | Oil, Aluminum | Asbestos"),
    row(Weapons, "K9000 cyberdog gun", "", "Steel, Bone | Copper, Screw | Circuitry"),
    // guns
    row(Weapons, "Grips", "", "Wood, Rubber | Adhesive, Screw | Ballistic Fiber"),
    row(Weapons, "Stocks", "", "Wood, Plastic | Spring, Screw | Ballistic Fiber"),
    row(Weapons, "", "Comfort", "Rubber, Leather | Adhesive, Screw | Ballistic Fiber"),
    row(Weapons, "Magazines", "", "Steel, Plastic | Spring, Aluminum | Circuitry"),
    row(Weapons, "Small gun muzzles", "", "Steel, Plastic | Aluminum, Screw | Ballistic Fiber"),
    row(Weapons, "Small gun barrels", "", "Steel, Iron | Aluminum, Screw | Circuitry"),
    row(Weapons, "Small gun receivers", "", "Steel, Rubber | Gear, Spring, Screw | Circuitry"),
    // ammunition (Ammosmith)
    row(Weapons, AMMO, "Arrow, Bolt, Harpoon", "Wood, Steel | Adhesive, Aluminum | Ballistic Fiber"),
    row(Weapons, AMMO, "Mini-Nuke, Nuclear, Gamma", "Steel, Plastic | Lead, Copper | Nuclear Material"),
    row(Weapons, AMMO, "Cryo, Acid", "Plastic, Steel | Glass, Copper | Acid"),
    row(Weapons, AMMO, "Plasma, Pulse", "Plastic, Steel | Copper, Glass | Nuclear Material"),
    row(Weapons, AMMO, "Cell, Core, Module, Alien, 2mm EC", "Plastic, Steel | Copper, Aluminum | Nuclear Material"),
    row(Weapons, AMMO, "Grenade, Missile, Explosive", "Steel, Plastic | Fertilizer, Oil | Circuitry"),
    row(Weapons, AMMO, "Fuel, Flaming, Incendiary, Dragon", "Plastic, Steel | Oil, Fertilizer | Acid"),
    row(Weapons, AMMO, "Bean Bag", "Cloth, Plastic | Lead, Fertilizer | Ballistic Fiber"),
    row(Weapons, AMMO, "Coin", "Plastic, Steel | Silver, Fertilizer | Gold"),
    row(Weapons, AMMO, "Shell, Slug, Flechette", "Plastic, Steel | Lead, Fertilizer | Acid"),
    row(Weapons, AMMO, "Syringe, Tranquilizer", "Plastic, Rubber | Glass, Copper | Antiseptic"),
    row(Weapons, AMMO, "Railway, Cannonball", "Iron, Steel | Lead, Fertilizer | Acid"),
    row(Weapons, AMMO, "Juggling", "Wood, Plastic | Adhesive, Cork | Ballistic Fiber"),
    row(Weapons, AMMO, "", "Steel, Coal | Lead, Copper, Fertilizer | Acid"),
    row(Weapons, "", "", "Steel, Rubber | Screw, Gear | Circuitry"),
    // ---- chemistry station: only what the recipe names a rarity for
    row(Chemistry, "", "Molotov", "Cloth, Plastic | Oil, Glass | Acid"),
    row(Chemistry, "", "Baseball", "Leather, Steel | Fertilizer, Spring | Acid"),
    row(Chemistry, "Explosives", "Plasma, Pulse, Nuke", "Steel, Plastic | Copper, Aluminum | Nuclear Material, Circuitry"),
    row(Chemistry, "Explosives", "", "Steel, Plastic | Fertilizer, Spring, Oil | Acid"),
    row(Chemistry, "Syringer ammunition", "", "Plastic, Rubber | Glass, Copper | Antiseptic, Acid"),
    row(Chemistry, "", "Robot Repair", "Steel, Plastic | Gear, Oil | Circuitry"),
    row(Chemistry, "", "Blood Pack, RadAway, Refreshing", "Plastic, Rubber | Glass, Copper | Antiseptic"),
    row(Chemistry, "", "Jet", "Plastic, Rubber | Fertilizer, Glass | Acid"),
    row(Chemistry, "", "Stimpak", "Steel, Plastic | Glass, Copper | Antiseptic"),
    row(Chemistry, "", "", "Plastic, Rubber | Glass, Fertilizer | Antiseptic, Acid"),
    // ---- cooking station
    row(Cooking, "", "", "Wood, Coal | Oil | Antiseptic"),
];

const AMMO: &str = "Ammunition (Ammosmith)";

/// The placeholder materials for a recipe that takes these many of each
/// rarity.
pub fn placeholder(station: Station, category: &str, name: &str, amounts: &[u32; 3]) -> Known {
    let lower = name.to_lowercase();
    let fits = |r: &&Row| {
        r.station == station
            && (r.category.is_empty() || r.category == category)
            && (r.words.is_empty() || r.words.split(", ").any(|w| lower.contains(&w.to_lowercase())))
    };
    let mut out = Known::new();
    let Some(row) = ROWS.iter().find(fits) else { return out };
    for (list, n) in row.uses.split('|').zip(amounts) {
        let list: Vec<Material> = list.split(',').filter_map(Material::named).collect();
        // shared out, the main one first
        for m in list.iter().cycle().take(if list.is_empty() { 0 } else { *n as usize }) {
            *out.entry(*m).or_insert(0) += 1;
        }
    }
    out
}

/// And for a repair at this workbench.
pub fn repair(station: Station, rarity: u32) -> Known {
    placeholder(station, "", "", &crate::crafting::repair_materials(rarity))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_names_materials_of_the_right_rarity() {
        for r in ROWS {
            let lists: Vec<&str> = r.uses.split('|').collect();
            assert_eq!(lists.len(), 3, "{} {}", r.category, r.words);
            for (rarity, list) in lists.iter().enumerate() {
                for name in list.split(',') {
                    let m = Material::named(name).unwrap_or_else(|| panic!("no material {name}"));
                    assert_eq!(m.rarity(), rarity, "{name} in {} {}", r.category, r.words);
                }
            }
        }
        for s in Station::ALL {
            assert!(ROWS.iter().any(|r| r.station == s && r.category.is_empty() && r.words.is_empty()), "{}", s.name());
        }
    }

    #[test]
    fn placeholders_keep_the_books_amounts() {
        let k = placeholder(Weapons, "Small gun receivers", "Hardened", &[5, 3, 1]);
        assert_eq!(crate::junk::text(&k), "2 Rubber, 3 Steel, 1 Gear, 1 Screw, 1 Spring, 1 Circuitry");
        assert_eq!([0, 1, 2].map(|r| crate::junk::known(&k, r)), [5, 3, 1]);
        assert_eq!(crate::junk::text(&repair(Armor, 2)), "1 Cloth, 1 Leather, 1 Adhesive");
    }
}
