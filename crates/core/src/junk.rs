//! Specific junk (5.3.0): the materials behind common, uncommon and rare,
//! what each junk item breaks down into, and saying which materials a pile of
//! generic junk is. Wanderer's Guide pp. 120-126, with core p. 208.
//!
//! The three totals (`CharacterRecord::junk`) always count everything. What
//! part of them is known to be something is kept beside them (`Known`); the
//! rest is generic. A party can go back and forth and nothing is lost.

use std::collections::BTreeMap;

use crate::combat::roll_combat_dice_detail;
use crate::dice::Rng;

struct Kind {
    name: &'static str,
    /// 0 common, 1 uncommon, 2 rare
    rarity: usize,
    /// Caps each.
    cost: i64,
    /// Pounds for ten.
    tenths: i64,
}

/// By rarity, then name. Wanderer's Guide p. 126; Coal, Iron, Crystal and
/// Gold are from mining (p. 94) and the junk tables, at core's price for
/// their rarity.
const KINDS: [Kind; 33] = [
    Kind { name: "Bone", rarity: 0, cost: 1, tenths: 10 },
    Kind { name: "Ceramic", rarity: 0, cost: 1, tenths: 1 },
    Kind { name: "Cloth", rarity: 0, cost: 1, tenths: 1 },
    Kind { name: "Coal", rarity: 0, cost: 1, tenths: 1 },
    Kind { name: "Concrete", rarity: 0, cost: 1, tenths: 30 },
    Kind { name: "Iron", rarity: 0, cost: 1, tenths: 2 },
    Kind { name: "Leather", rarity: 0, cost: 2, tenths: 1 },
    Kind { name: "Plastic", rarity: 0, cost: 1, tenths: 1 },
    Kind { name: "Rubber", rarity: 0, cost: 2, tenths: 1 },
    Kind { name: "Steel", rarity: 0, cost: 1, tenths: 2 },
    Kind { name: "Wood", rarity: 0, cost: 1, tenths: 2 },
    Kind { name: "Adhesive", rarity: 1, cost: 8, tenths: 1 },
    Kind { name: "Aluminum", rarity: 1, cost: 3, tenths: 1 },
    Kind { name: "Copper", rarity: 1, cost: 4, tenths: 1 },
    Kind { name: "Cork", rarity: 1, cost: 1, tenths: 1 },
    Kind { name: "Fertilizer", rarity: 1, cost: 1, tenths: 1 },
    Kind { name: "Fiberglass", rarity: 1, cost: 5, tenths: 1 },
    Kind { name: "Gear", rarity: 1, cost: 3, tenths: 2 },
    Kind { name: "Glass", rarity: 1, cost: 2, tenths: 1 },
    Kind { name: "Lead", rarity: 1, cost: 1, tenths: 3 },
    Kind { name: "Oil", rarity: 1, cost: 4, tenths: 1 },
    Kind { name: "Screw", rarity: 1, cost: 2, tenths: 1 },
    Kind { name: "Silver", rarity: 1, cost: 6, tenths: 1 },
    Kind { name: "Spring", rarity: 1, cost: 3, tenths: 1 },
    Kind { name: "Acid", rarity: 2, cost: 2, tenths: 1 },
    Kind { name: "Antiseptic", rarity: 2, cost: 3, tenths: 1 },
    Kind { name: "Asbestos", rarity: 2, cost: 6, tenths: 1 },
    Kind { name: "Ballistic Fiber", rarity: 2, cost: 5, tenths: 1 },
    Kind { name: "Circuitry", rarity: 2, cost: 5, tenths: 3 },
    Kind { name: "Crystal", rarity: 2, cost: 5, tenths: 1 },
    Kind { name: "Fiber Optics", rarity: 2, cost: 6, tenths: 1 },
    Kind { name: "Gold", rarity: 2, cost: 5, tenths: 1 },
    Kind { name: "Nuclear Material", rarity: 2, cost: 10, tenths: 1 },
];

/// One of the materials, in the order of `KINDS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Material(u8);

impl Material {
    pub fn all() -> impl Iterator<Item = Material> {
        (0..KINDS.len() as u8).map(Material)
    }

    pub fn of(rarity: usize) -> impl Iterator<Item = Material> {
        Material::all().filter(move |m| m.rarity() == rarity)
    }

    /// By name, in any case.
    pub fn named(name: &str) -> Option<Material> {
        Material::all().find(|m| m.name().eq_ignore_ascii_case(name.trim()))
    }

    pub fn name(self) -> &'static str {
        KINDS[self.0 as usize].name
    }

    pub fn rarity(self) -> usize {
        KINDS[self.0 as usize].rarity
    }

    pub fn cost(self) -> i64 {
        KINDS[self.0 as usize].cost
    }

    /// Pounds for ten of them.
    pub fn tenths(self) -> i64 {
        KINDS[self.0 as usize].tenths
    }
}

/// The part of someone's junk that's known to be something.
pub type Known = BTreeMap<Material, u32>;

/// How much of a rarity is known.
pub fn known(k: &Known, rarity: usize) -> u32 {
    k.iter().filter(|(m, _)| m.rarity() == rarity).map(|(_, n)| n).sum()
}

/// And how much isn't.
pub fn generic(totals: &[i64; 3], k: &Known, rarity: usize) -> u32 {
    let total = totals.get(rarity).copied().unwrap_or(0).clamp(0, i64::from(u32::MAX)) as u32;
    total.saturating_sub(known(k, rarity))
}

/// Takes `n` of a rarity off what's known, from whatever there's most of.
pub fn trim(k: &mut Known, rarity: usize, n: u32) {
    for _ in 0..n {
        let Some(m) = k.iter().filter(|(m, n)| m.rarity() == rarity && **n > 0).max_by_key(|(m, n)| (**n, std::cmp::Reverse(**m))).map(|(m, _)| *m) else {
            break;
        };
        if let Some(have) = k.get_mut(&m) {
            *have -= 1;
        }
    }
    k.retain(|_, n| *n > 0);
}

/// A guess at what `n` generic junk of a rarity is: each unit something at
/// random.
pub fn guess(rng: &mut Rng, rarity: usize, n: u32) -> Known {
    // ore isn't lying about in the ruins
    let list: Vec<Material> = Material::of(rarity).filter(|m| !matches!(m.name(), "Coal" | "Iron" | "Gold")).collect();
    let mut out = Known::new();
    for _ in 0..n {
        *out.entry(list[rng.below(list.len() as u32) as usize]).or_insert(0) += 1;
    }
    out
}

/// Pounds of what's known, rounded up.
pub fn pounds(k: &Known) -> i64 {
    (k.iter().map(|(m, n)| m.tenths() * i64::from(*n)).sum::<i64>() + 9) / 10
}

/// "3 Steel, 1 Gear"
pub fn text(k: &Known) -> String {
    k.iter().map(|(m, n)| format!("{n} {}", m.name())).collect::<Vec<_>>().join(", ")
}

/// What the junk items break down into: "|" between alternatives, "!" before
/// what an Effect adds.
const ITEMS: &[(&str, &str)] = &[
    ("Abraxo cleaner", "1 acid, 2 antiseptic, 1 fiberglass"),
    ("Alarm clock", "2 aluminum, 1 glass, 1 nuclear material, 1 spring"),
    ("Animal hide", "3CD leather"),
    ("Ashtray", "1 ceramic"),
    ("Auto parts", "2CD steel"),
    ("Bag of cement", "5 concrete"),
    ("Bag of fertilizer", "1 acid, 4 fertilizer"),
    ("Bandages", "2 cloth"),
    ("Baseball", "2 cork, 1 leather"),
    ("Baseball base", "2 cloth, 2 plastic"),
    ("Baseball glove", "3 leather"),
    ("Basketball", "3 rubber"),
    ("Battery", "3 lead, 3 acid, 1 plastic"),
    ("Blood sac", "1CD antiseptic ! 1 fiberglass"),
    ("Blowtorch", "2 steel, 1 oil"),
    ("Bone saw", "1 rubber, 2 steel"),
    ("Bones and teeth", "3CD bone"),
    ("Bowling ball", "7 plastic"),
    ("Bowling pin", "2 plastic, 2 wood"),
    ("Bread box", "3 plastic"),
    ("Broom", "1 plastic, 2 wood"),
    ("Bucket", "2 steel"),
    ("Camera", "2 gear, 2 spring, 2 crystal"),
    ("Can", "2 aluminum | 2 steel"),
    ("Chalk", "2 asbestos"),
    ("Chessboard", "2 wood"),
    ("Cigar box", "3 cloth, 1 fiberglass, 2 wood"),
    ("Cigar or cigarettes", "1 cloth"),
    ("Cigarette carton", "2 plastic, 4 cloth, 2 asbestos"),
    ("Circuit board", "4CD circuitry, 1CD plastic"),
    ("Clipboard", "1 spring, 1 wood"),
    ("Clothes hanger", "2 spring, 1 wood"),
    ("Clothing iron", "2 steel, 1 plastic"),
    ("Cooking oil", "1 plastic, 3 oil"),
    ("Cookware", "2 steel"),
    ("Coolant", "2 acid, 1 plastic"),
    ("Cotton yarn", "1 cloth"),
    ("Crockery and tableware", "2CD ceramic | 2CD plastic | 1CD silver"),
    ("Crystal decanter", "1 cork, 4 crystal"),
    ("Cutlery", "1 plastic | 1 steel | 1 silver"),
    ("Cutting board", "2 wood"),
    ("Cutting fluid", "3 oil, 1 steel"),
    ("Desk fan", "2 gear, 2 screw, 2 steel"),
    ("Dishrag", "1 cloth"),
    ("Dog bowl", "2 plastic"),
    ("Duct tape", "1 adhesive, 1 cloth | 1 ballistic fiber, 1 adhesive"),
    ("Dumbbells, barbells and weights", "5CD lead"),
    ("Electrical cable", "2 copper, 3 steel"),
    ("Empty blood pack or IV bag", "1 plastic"),
    ("Extinguisher", "2 asbestos, 2 rubber, 4 steel"),
    ("Feather duster", "2 plastic, 1 cloth"),
    ("Flag", "4 cloth, 2 wood"),
    ("Fuse", "1 copper, 1 glass"),
    ("Giddyup Buttercup parts", "2CD spring, 1CD steel, 2CD gear, 1CD screw"),
    ("Glass bottle", "3CD glass"),
    ("Glassware", "4CD glass"),
    ("Globe", "1 screw, 2 cork, 2 plastic"),
    ("Hairbrush", "2 plastic | 1 plastic, 1 silver"),
    ("High-powered magnet", "3 copper, 1 ceramic, 1 nuclear material"),
    ("High-powered microscope", "2 crystal, 1 fiber optics, 2 gear, 2 glass"),
    ("High-tech gadget", "1CD fiber optics, 1CD asbestos, 1 glass, 2 circuitry ! 1 nuclear material"),
    ("Hot plate", "2 circuitry, 1 copper, 1 screw"),
    ("Hubcap", "2 screw, 2 aluminum"),
    ("Kickball", "3 rubber"),
    ("Kitchen scale", "3 steel, 3 spring"),
    ("Lab equipment", "2 aluminum | 2 wood | 2 copper | 2 steel"),
    ("Lab glassware", "1 glass"),
    ("Ladle", "2 steel"),
    ("Lamp", "1CD copper, 2CD glass"),
    ("Life preserver", "3 plastic, 1 spring"),
    ("Light bulb", "1 copper, 1 glass"),
    ("Magnifying glass", "2 glass, 1 copper, 2 crystal"),
    ("Metal ingot", "10 copper | 10 gold | 10 silver"),
    ("Metal tools", "1+1CD steel ! 1 wood | 1+1CD steel ! 1 gear"),
    ("Microscope", "2 gear, 2 glass, 2 crystal, 1 fiber optics"),
    ("Military ammo bag", "2 ballistic fiber"),
    ("Mop", "2 wood, 2 cloth"),
    ("Mutated viscera", "1CD acid ! 1 nuclear material"),
    ("Newspaper", "2 cloth"),
    ("Oil can", "1 aluminum, 4 oil"),
    ("Oven mitt", "1 asbestos, 2 cloth"),
    ("Paint", "2 oil, 2 steel"),
    ("Paintbrush", "1 cloth, 1 wood"),
    ("Pen", "1 plastic"),
    ("Pencil", "1 lead, 1 wood"),
    ("Picture frame", "2 wood"),
    ("Pillow", "2CD cloth"),
    ("Plastic decorations", "1CD plastic"),
    ("Plunger", "2 rubber, 1 wood"),
    ("Pool ball", "2 plastic"),
    ("Radio", "1 circuitry, 1 copper, 2 plastic, 2 rubber"),
    ("Radscorpion stinger", "1CD nuclear material"),
    ("Rat poison", "1 steel, 1 asbestos, 2 fiberglass"),
    ("Scalpel", "1 steel"),
    ("Scissors", "1 plastic, 2 steel"),
    ("Sensor", "1 aluminum, 1 nuclear material"),
    ("Shopping basket", "3 steel, 1 plastic"),
    ("Shovel", "3 steel, 3 wood"),
    ("Soap", "1 oil"),
    ("Solvent", "3 steel, 4 antiseptic"),
    ("Spatula", "1 rubber, 1 steel"),
    ("Stinger or proboscis", "1 acid"),
    ("Stuffed toy", "1 leather, 2CD cloth ! 1 fiberglass"),
    ("Suprathaw antifreeze", "4 acid, 3 plastic"),
    ("Tea or coffee cup", "2 ceramic"),
    ("Tea or coffee pot", "2 plastic, 2 steel, 1 asbestos | 5 ceramic, 1 asbestos"),
    ("Telephone", "2 circuitry, 1 copper, 2 fiberglass"),
    ("Toaster", "2 spring, 2 steel"),
    ("Toothbrush", "1 plastic"),
    ("Toothpaste", "1 plastic, 2 antiseptic"),
    ("Toy alien", "2 plastic, 1 rubber"),
    ("Toy vehicle", "1 screw, 2CD aluminum ! 1 plastic | 1 screw, 2CD wood ! 1 plastic"),
    ("Tray", "1CD wood | 1CD aluminum | 1CD plastic"),
    ("Turpentine", "2 steel, 2 antiseptic"),
    ("Tweezers", "1 aluminum"),
    ("Typewriter", "3 gear, 2 screw, 3 spring"),
    ("Umbrella", "2 plastic, 2 spring"),
    ("Vacuum tube", "1 copper, 2 glass"),
    ("Vase", "2 ceramic | 2 glass"),
    ("Watch", "2 gear, 2 silver, 1 spring | 2 gear, 2 gold, 1 spring"),
    ("Wonderglue", "2 adhesive"),
    ("Wooden spoon", "2 wood"),
    ("Wooden toy", "1CD wood"),
];

/// One way a junk item comes apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// (fixed number, combat dice, material)
    pub list: Vec<(u32, i64, Material)>,
    /// Once, if any of the dice roll an Effect.
    pub effect: Option<(u32, Material)>,
}

fn part(text: &str) -> Option<(u32, i64, Material)> {
    let (n, name) = text.trim().split_once(' ')?;
    let material = Material::named(name)?;
    let (fixed, dice) = match n.split_once('+') {
        Some((a, b)) => (a, b),
        None if n.ends_with("CD") => ("0", n),
        None => (n, "0CD"),
    };
    Some((fixed.parse().ok()?, dice.strip_suffix("CD")?.parse().ok()?, material))
}

impl Parts {
    fn parse(text: &str) -> Option<Parts> {
        let (list, effect) = match text.split_once('!') {
            Some((l, e)) => (l, Some(part(e)?)),
            None => (text, None),
        };
        Some(Parts { list: list.split(',').map(part).collect::<Option<_>>()?, effect: effect.map(|(n, _, m)| (n, m)) })
    }

    /// "1 Screw, 2CD Wood (Effect: 1 Plastic)"
    pub fn text(&self) -> String {
        let one = |(fixed, dice, m): &(u32, i64, Material)| match (fixed, dice) {
            (n, 0) => format!("{n} {}", m.name()),
            (0, d) => format!("{d}CD {}", m.name()),
            (n, d) => format!("{n}+{d}CD {}", m.name()),
        };
        let mut out = self.list.iter().map(one).collect::<Vec<_>>().join(", ");
        if let Some((n, m)) = self.effect {
            out.push_str(&format!(" (Effect: {n} {})", m.name()));
        }
        out
    }

    pub fn roll(&self, rng: &mut Rng) -> Known {
        let mut out = Known::new();
        let mut effects = 0;
        for (fixed, dice, m) in &self.list {
            let (n, e) = roll_combat_dice_detail(rng, *dice);
            effects += e;
            *out.entry(*m).or_insert(0) += fixed + n as u32;
        }
        if let Some((n, m)) = self.effect.filter(|_| effects > 0) {
            *out.entry(m).or_insert(0) += n;
        }
        out.retain(|_, n| *n > 0);
        out
    }
}

/// How a junk item can come apart; none for something that isn't one.
pub fn parts(item: &str) -> Vec<Parts> {
    let found = ITEMS.iter().find(|(n, _)| n.eq_ignore_ascii_case(item.trim()));
    found.map(|(_, p)| p.split('|').filter_map(Parts::parse).collect()).unwrap_or_default()
}

/// A junk item's name as the books have it.
pub fn item_name(name: &str) -> Option<&'static str> {
    ITEMS.iter().map(|(n, _)| *n).find(|n| n.eq_ignore_ascii_case(name.trim()))
}

pub fn is_junk_item(name: &str) -> bool {
    item_name(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str) -> Material {
        Material::named(name).unwrap()
    }

    #[test]
    fn the_materials() {
        assert_eq!([0, 1, 2].map(|r| Material::of(r).count()), [11, 13, 9]);
        assert_eq!((m("nuclear material").rarity(), m("Nuclear Material").cost()), (2, 10));
        // sorted, so they list by rarity
        assert!(KINDS.windows(2).all(|w| (w[0].rarity, w[0].name) < (w[1].rarity, w[1].name)));
        assert_eq!(pounds(&Known::from([(m("Concrete"), 2), (m("Cloth"), 1)])), 7);
    }

    #[test]
    fn every_junk_item_comes_apart() {
        for (name, text) in ITEMS {
            let ways = parts(name);
            assert_eq!(ways.len(), text.split('|').count(), "{name}: {text}");
            assert!(ways.iter().all(|w| !w.list.is_empty()));
        }
        assert_eq!(parts("toy VEHICLE")[1].text(), "1 Screw, 2CD Wood (Effect: 1 Plastic)");
        assert_eq!(parts("Metal tools")[0].list, [(1, 1, m("Steel"))]);
        assert!(parts("Stimpak").is_empty());
        let mut rng = Rng::new(3);
        for _ in 0..50 {
            let got = parts("Toy vehicle")[0].roll(&mut rng);
            assert_eq!(got[&m("Screw")], 1);
            assert!(got.get(&m("Aluminum")).copied().unwrap_or(0) <= 4);
        }
    }

    #[test]
    fn generic_is_what_is_left() {
        let mut k = Known::from([(m("Steel"), 5), (m("Wood"), 3), (m("Gear"), 1)]);
        assert_eq!([0, 1, 2].map(|r| generic(&[10, 1, 4], &k, r)), [2, 0, 4]);
        // never below nothing
        assert_eq!(generic(&[4, 0, 0], &k, 0), 0);
        trim(&mut k, 0, 4);
        assert_eq!((k[&m("Steel")], k[&m("Wood")], k[&m("Gear")]), (2, 2, 1));
        trim(&mut k, 0, 99);
        assert_eq!(k, Known::from([(m("Gear"), 1)]));
        let g = guess(&mut Rng::new(1), 2, 30);
        assert_eq!((known(&g, 2), g.len() > 3), (30, true));
    }
}
