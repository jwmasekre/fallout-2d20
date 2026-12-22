//! What a beaten NPC leaves behind (6.2.0), read from its stat block: the
//! inventory lines ("Leather Leg x2", "10+5CD .38 Ammo", "Wealth 2") and
//! the sentences about butchering, salvaging and searching it ("This yields
//! 2CD portions of angler meat..."). Core rulebook p. 335.

use crate::combat::roll_combat_dice_detail;
use crate::dice::{parse_quantity, roll_quantity};
use crate::Rng;

/// One line of an inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// This many d20 caps.
    Wealth(u32),
    Item {
        /// "2", "6+3CD", "2d20"; empty when it doesn't say.
        quantity: String,
        name: String,
    },
}

/// A quantity at the start of the text, and what's left: "10+ 5CD 9mm ammo"
/// -> ("10+5CD", "9mm ammo"). A caliber isn't one ("10mm", ".308").
fn leading_quantity(text: &str) -> Option<(String, &str)> {
    let bytes = text.as_bytes();
    let digits = |from: usize| from + bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let spaces = |from: usize| from + bytes[from..].iter().take_while(|b| **b == b' ').count();
    let word_end = |at: usize| bytes.get(at).is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'.');
    // the length of "CD" or "d20" there
    let dice = |at: usize| {
        let rest = text.get(at..).unwrap_or_default().to_ascii_lowercase();
        ["cd", "d20"].iter().find(|d| rest.starts_with(**d) && word_end(at + d.len())).map(|d| d.len())
    };
    let first = digits(0);
    if first == 0 {
        return None;
    }
    if let Some(n) = dice(spaces(first)) {
        let end = spaces(first) + n;
        return Some((text[..end].replace(' ', ""), text[end..].trim_start()));
    }
    let plus = spaces(first);
    if bytes.get(plus) == Some(&b'+') {
        let from = spaces(plus + 1);
        let second = digits(from);
        if second > from {
            if let Some(n) = dice(spaces(second)) {
                let end = spaces(second) + n;
                return Some((text[..end].replace(' ', ""), text[end..].trim_start()));
            }
        }
    }
    // "2x Stimpaks"
    if bytes.get(first).is_some_and(|b| matches!(b, b'x' | b'X')) && bytes.get(first + 1) == Some(&b' ') {
        return Some((text[..first].to_string(), text[first + 1..].trim_start()));
    }
    // "3 Frag Grenades"
    (bytes.get(first) == Some(&b' ')).then(|| (text[..first].to_string(), text[first..].trim_start()))
}

/// Reads one line of an inventory.
pub fn line(text: &str) -> Line {
    // "x2 Antidote"
    let text = text.trim();
    let text = text.strip_prefix('x').filter(|t| t.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(text);
    if let Some(rest) = text.strip_prefix("Wealth").or_else(|| text.strip_prefix("wealth")) {
        let rest = rest.trim();
        if rest.is_empty() {
            return Line::Wealth(1);
        }
        if let Ok(n) = rest.parse() {
            return Line::Wealth(n);
        }
    }
    if let Some((quantity, name)) = leading_quantity(text).filter(|(_, name)| !name.is_empty()) {
        let name = name.strip_prefix("rounds of ").or_else(|| name.strip_prefix("doses of ")).unwrap_or(name);
        return Line::Item { quantity, name: name.to_string() };
    }
    // "Leather Leg x2"
    if let Some((name, n)) = text.rsplit_once(" x") {
        if n.parse::<u32>().is_ok() {
            return Line::Item { quantity: n.to_string(), name: name.trim().to_string() };
        }
    }
    // "Fusion cells, 6+3CD shots", "Shotgun Shells 3 + 6CD"
    for (at, _) in text.char_indices().filter(|(at, c)| *at > 0 && c.is_ascii_digit() && text[..*at].ends_with(' ')) {
        if let Some((quantity, rest)) = leading_quantity(&text[at..]) {
            let dice = quantity.to_ascii_lowercase().contains('d');
            if dice && matches!(rest, "" | "shots" | "rounds") {
                return Line::Item { quantity, name: text[..at].trim().trim_end_matches(',').to_string() };
            }
        }
    }
    Line::Item { quantity: String::new(), name: text.to_string() }
}

/// What a sentence says someone gets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Yields {
    /// (quantity, what)
    pub things: Vec<(String, String)>,
    pub effect: Option<PerEffect>,
}

/// What an Effect on the dice adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerEffect {
    pub quantity: u32,
    pub what: String,
    /// For every Effect, not just once.
    pub each: bool,
}

const NUMBERS: [(&str, &str); 6] = [("a ", "1"), ("an ", "1"), ("one ", "1"), ("two ", "2"), ("three ", "3"), ("five ", "5")];

/// "2CD portions of angler meat" -> ("2CD", "angler meat")
fn amount_of(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let word = NUMBERS.iter().find(|(w, _)| lower.starts_with(w)).map(|(w, n)| (n.to_string(), text[w.len()..].trim_start()));
    // "with a 1 Common material"
    let (quantity, mut what) = match word {
        Some((_, rest)) if leading_quantity(rest).is_some() => leading_quantity(rest)?,
        Some(w) => w,
        None => leading_quantity(text)?,
    };
    for start in ["units of ", "unit of ", "portions of ", "portion of ", "portions ", "shots worth of ", "units ", "rounds of ", "of "] {
        if what.to_ascii_lowercase().starts_with(start) {
            what = &what[start.len()..];
        }
    }
    let lower = what.to_ascii_lowercase();
    if let Some(at) = lower.find("for the number of ") {
        what = &what[at + "for the number of ".len()..];
    }
    let lower = what.to_ascii_lowercase();
    let end = [" that ", " which ", " can be", " found", " (", " per ", " for each", " for every", " if ", " when ", " on ", " as well"].iter().filter_map(|s| lower.find(s)).min().unwrap_or(what.len());
    let what = what[..end].trim().trim_end_matches(['.', ',']);
    let useful = !what.is_empty() && !what.starts_with('+') && !what.to_ascii_lowercase().starts_with("weapon");
    useful.then(|| (quantity, what.to_string()))
}

/// Reads "This yields..." and "Roll 4d20 for the number of caps...".
pub fn yields(text: &str) -> Yields {
    let lower = text.to_ascii_lowercase();
    // the test before it has numbers of its own
    let from = ["this yields ", "success yields ", " yields ", " yield ", "salvaged for ", "roll "].iter().filter_map(|s| lower.find(s).map(|at| at + s.len())).min().unwrap_or(0);
    let mut out = Yields::default();
    // "if an Effect is rolled, it also yields..."
    let mut effect: Option<bool> = None;
    let body = text[from..].replace(" with ", "|").replace(" and ", "|").replace(" if an effect", "|if an effect").replace(". ", "|.").replace([',', ';'], "|");
    for part in body.split('|') {
        let sentence = part.starts_with('.');
        let part = part.trim_start_matches('.').trim();
        let low = part.to_ascii_lowercase();
        if sentence {
            effect = None;
        }
        if part.is_empty() || part.starts_with('+') || low.contains("ap spent") || low.contains("two effects") || low.contains(" test ") {
            continue;
        }
        if low.contains("effect") {
            effect = Some(low.contains("each") || low.contains("per effect") || low.contains("every"));
        }
        // the thing comes last: "each Effect rolled yields 1 uncommon material"
        let at = ["yields ", "yielding ", "yield ", "gain ", "providing ", "found: "].iter().filter_map(|s| low.rfind(s).map(|at| at + s.len())).max();
        let start = at.unwrap_or_else(|| if low.starts_with("roll ") { 5 } else { 0 });
        let Some((quantity, what)) = amount_of(&part[start..]) else { continue };
        match effect {
            Some(each) => {
                if out.effect.is_none() {
                    out.effect = parse_quantity(&quantity).map(|q| PerEffect { quantity: q.base.max(1), what, each });
                }
            }
            None => out.things.push((quantity, what)),
        }
    }
    out
}

impl Yields {
    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }

    /// Rolls all of it. The Effects of every combat die count.
    pub fn roll(&self, rng: &mut Rng) -> Vec<(u32, String)> {
        let mut effects = 0;
        let mut out = Vec::new();
        for (quantity, what) in &self.things {
            let n = match parse_quantity(quantity) {
                Some(q) if q.dice > 0 => {
                    let (total, e) = roll_combat_dice_detail(rng, i64::from(q.dice));
                    effects += e as u32;
                    q.multiplier * (q.base + total as u32)
                }
                _ => roll_quantity(rng, quantity),
            };
            if n > 0 {
                out.push((n, what.clone()));
            }
        }
        if let Some(e) = self.effect.as_ref().filter(|_| effects > 0) {
            out.push((if e.each { effects * e.quantity } else { e.quantity }, e.what.clone()));
        }
        out
    }
}

// ------------------------------------------------------ finding the item

/// A name to compare by: small letters, no hyphens or apostrophes, every
/// word in the singular, and the books' other names for the same gun.
pub fn plain(name: &str) -> String {
    let lower: String = name.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’' | '"')).map(|c| if c.is_alphanumeric() || c == '.' { c } else { ' ' }).collect();
    let words: Vec<String> = lower
        .split_whitespace()
        .map(|w| match w.trim_end_matches('.') {
            "barreled" | "barrelled" => "barrel".to_string(),
            "knives" => "knife".to_string(),
            w if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") => w[..w.len() - 1].to_string(),
            w => w.to_string(),
        })
        .collect();
    let mut s = format!(" {} ", words.join(" "));
    for (from, to) in [
        (" anti material ", " anti materiel "),
        (" bolt action pipe rifle ", " pipe bolt action "),
        (" pipe rifle ", " pipe gun "),
        (" institute laser rifle ", " institute laser "),
        (" institute laser pistol ", " institute laser "),
        (" laser rifle ", " laser gun "),
        (" laser pistol ", " laser gun "),
        (" plasma rifle ", " plasma gun "),
        (" plasma pistol ", " plasma gun "),
        (" rocket launcher ", " missile launcher "),
        (" 10mm auto pistol ", " auto 10mm pistol "),
        (" 10mm submachine gun ", " 10mm smg "),
        (" 9mm submachine gun ", " 9mm smg "),
        (" .44 magnum revolver ", " .44 pistol "),
        (" chestpiece ", " chest piece "),
        (" t 51b ", " t 51 "),
        (" t 51 b ", " t 51 "),
        (" t 60j ", " t 60 "),
        (" brotherhood of steel ", " bos "),
        (" brotherhood scribe ", " bos scribe "),
        (" labcoat ", " lab coat "),
        (" casual clothe ", " casual clothing "),
        (" boomer outfit ", " boomer jumpsuit "),
        (" power suit frame ", " power armor frame "),
        (" flashbang grenade ", " flash bang "),
        (" napalmer ", " napalmer flamer "),
        (" dose of mentat ", " mentat "),
        (" whiskey bottle ", " whiskey "),
        (" 20 gauge ", " "),
        (" .556 ", " 5.56mm "),
    ] {
        s = s.replace(from, to);
    }
    s.trim().to_string()
}

fn has_words(text: &str, part: &str) -> bool {
    !part.is_empty() && format!(" {text} ").contains(&format!(" {part} "))
}

/// The item with exactly this name (the oldest, so the core rulebook's).
pub fn exact<'a>(name: &str, catalog: impl Iterator<Item = (i64, &'a str)>) -> Option<i64> {
    let name = plain(name);
    catalog.filter(|(_, n)| plain(n) == name).map(|(id, _)| id).min()
}

/// The item whose name is somewhere in this one; the longest wins:
/// "Improved Long Laser Rifle" is a Laser Gun.
pub fn within<'a>(name: &str, catalog: impl Iterator<Item = (i64, &'a str)>) -> Option<i64> {
    let name = plain(name);
    catalog
        .map(|(id, n)| (id, plain(n)))
        .filter(|(_, n)| has_words(&name, n))
        .max_by_key(|(id, n)| (n.len(), std::cmp::Reverse(*id)))
        .map(|(id, _)| id)
}

/// Ammunition: "5.56 rounds", "Fusion Cells", ".308 ammo".
pub fn ammo<'a>(name: &str, catalog: impl Iterator<Item = (i64, &'a str)>) -> Option<i64> {
    let list: Vec<(i64, String)> = catalog.map(|(id, n)| (id, plain(n))).collect();
    let mut name = plain(name.split(" (").next().unwrap_or(name));
    let find = |name: &str| list.iter().filter(|(_, n)| n == name).map(|(id, _)| *id).min();
    if let Some(id) = find(&name) {
        return Some(id);
    }
    for end in [" round", " ammo", " ammunition", " shot", " bullet", " canister"] {
        if let Some(n) = name.strip_suffix(end) {
            name = n.trim().to_string();
            break;
        }
    }
    [name.clone(), format!("{name}mm"), format!("{name} magnum"), format!("{name} shell"), format!("{name} round"), name.replace("syringer", "syringe")].iter().find_map(|n| find(n))
}

const PLACES: [(&str, &str); 6] = [(" head", "head"), (" torso", "torso"), (" left arm", "arm"), (" right arm", "arm"), (" left leg", "leg"), (" right leg", "leg")];

/// The pieces of armor a line means: "Heavy Raider Arm x2" is both arms,
/// "Combat Armor (Helmet, Chestpiece)" two pieces, "Full Suit of T-60 Power
/// Armor" all six.
pub fn armor<'a>(name: &str, quantity: u32, catalog: impl Iterator<Item = (i64, &'a str)>) -> Vec<i64> {
    let text = plain(name);
    // (words of the set, place, id)
    let pieces: Vec<(String, &str, i64)> = catalog
        .filter_map(|(id, n)| {
            let n = plain(n);
            PLACES.iter().find_map(|(end, place)| Some((n.strip_suffix(end)?.replace(" armor", ""), *place, id)))
        })
        .collect();
    let fits = |set: &str| set.split(' ').all(|w| has_words(&text, w));
    let Some(set) = pieces.iter().map(|(s, _, _)| s).filter(|s| fits(s)).max_by_key(|s| (s.split(' ').count(), std::cmp::Reverse(s.len()))).cloned() else {
        return Vec::new();
    };
    let says = |words: &[&str]| words.iter().any(|w| has_words(&text, w));
    let (head, torso) = (says(&["helmet", "head", "helm"]), says(&["chest", "torso"]));
    let (arm, leg) = (says(&["arm"]), says(&["leg"]));
    let all = !(head || torso || arm || leg);
    // only a whole suit is meant when it says so
    if all && !says(&["full", "suit", "set", "armor"]) {
        return Vec::new();
    }
    let several = all || [head, torso, arm, leg].iter().filter(|x| **x).count() > 1 || quantity > 1 || name.to_lowercase().contains("arms") || name.to_lowercase().contains("legs");
    let mut out: Vec<(&str, i64)> = Vec::new();
    for (s, place, id) in &pieces {
        let wanted = all || matches!((*place, head, torso, arm, leg), ("head", true, ..) | ("torso", _, true, ..) | ("arm", _, _, true, _) | ("leg", _, _, _, true));
        let most = if matches!(*place, "arm" | "leg") && several { 2 } else { 1 };
        // the same set can be in two books
        if *s == set && wanted && out.iter().filter(|(p, _)| p == place).count() < most {
            out.push((place, *id));
        }
    }
    out.into_iter().map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(q: &str, n: &str) -> Line {
        Line::Item { quantity: q.into(), name: n.into() }
    }

    #[test]
    fn inventory_lines() {
        assert_eq!(line("Wealth 3"), Line::Wealth(3));
        assert_eq!(line("x2 Antidote"), item("2", "Antidote"));
        assert_eq!(line("Wealth"), Line::Wealth(1));
        assert_eq!(line("Leather Leg x2"), item("2", "Leather Leg"));
        assert_eq!(line("2x Stimpaks"), item("2", "Stimpaks"));
        assert_eq!(line("10+ 5CD 9mm ammo"), item("10+5CD", "9mm ammo"));
        assert_eq!(line("14 + 7CD Fusion Cells"), item("14+7CD", "Fusion Cells"));
        assert_eq!(line("5CD .308 ammo"), item("5CD", ".308 ammo"));
        assert_eq!(line("2d20 10mm rounds"), item("2d20", "10mm rounds"));
        assert_eq!(line("Fusion cells, 6+3CD shots"), item("6+3CD", "Fusion cells"));
        assert_eq!(line("Shotgun Shells 3 + 6CD"), item("3+6CD", "Shotgun Shells"));
        assert_eq!(line("10mm Pistol"), item("", "10mm Pistol"));
        assert_eq!(line("1st Recon Beret and Sunglasses (Casual Hat)"), item("", "1st Recon Beret and Sunglasses (Casual Hat)"));
        assert_eq!(line("3 Frag Grenades"), item("3", "Frag Grenades"));
    }

    fn got(text: &str) -> (Vec<(String, String)>, Option<(u32, String, bool)>) {
        let y = yields(text);
        (y.things, y.effect.map(|e| (e.quantity, e.what, e.each)))
    }

    #[test]
    fn sentences() {
        let t = |list: &[(&str, &str)]| list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(
            got("Scavengers can butcher a dead angler with a successful END + Survival test with a difficulty of 1. This yields 2CD portions of angler meat with a 1 Common material for each Effect rolled."),
            (t(&[("2CD", "angler meat")]), Some((1, "Common material".into(), true)))
        );
        assert_eq!(
            got("Scavengers can salvage from a destroyed Mister Gutsy with a successful INT + Science test with a difficulty of 1. This yields 2d20 flamer fuel, 2d20 10mm ammunition, 2CD units of common materials with +1CD per AP spent, and each Effect yields 1 uncommon materials."),
            (t(&[("2d20", "flamer fuel"), ("2d20", "10mm ammunition"), ("2CD", "common materials")]), Some((1, "uncommon materials".into(), true)))
        );
        assert_eq!(
            got("Scavengers can butcher a dead yao guai with a successful END + Survival test with a difficulty of 1. This yields 2CD portions of yao guai meat; if an Effect is rolled, it also yields 2 common materials."),
            (t(&[("2CD", "yao guai meat")]), Some((2, "common materials".into(), false)))
        );
        assert_eq!(got("2CD junk items can be found on a dead ghoul's body, which can be salvaged as normal."), (t(&[("2CD", "junk items")]), None));
        assert_eq!(
            got("Upon the behemoth's death the players can find several items and caps among its body. Roll 3d20 for the number of caps that can be found, and 4CD for the number of junk items found. The body may also contain up to two weapons."),
            (t(&[("3d20", "caps"), ("4CD", "junk items")]), None)
        );
        assert_eq!(
            got("Salvage: a successful INT + Science test with a difficulty of 1. This yields 3d20 5.56mm rounds. Salvage also yields 2CD uncommon materials."),
            (t(&[("3d20", "5.56mm rounds"), ("2CD", "uncommon materials")]), None)
        );
        assert_eq!(got("Mothman disintegrates on death, leaving nothing but dust.").0, t(&[]));
    }

    #[test]
    fn names() {
        let guns = [(1, "Laser Gun"), (2, "Pipe Gun"), (3, "Combat Knife"), (4, "Institute Laser"), (5, "Double-Barrel Shotgun"), (6, "Pipe Bolt-Action")];
        let gun = |n: &str| within(n, guns.iter().copied());
        assert_eq!(gun("Agitated Improved Long Laser Rifle"), Some(1));
        assert_eq!(gun("Institute Laser Gun (Photon Exciter, Improved Barrel)"), Some(4));
        assert_eq!(gun("Double-Barrelled Shotgun"), Some(5));
        assert_eq!(gun("Pipe Bolt-Action Rifle"), Some(6));
        assert_eq!(gun("Combat Armor Helmet"), None);
        let ammos = [(1, ".38"), (2, "10mm"), (3, "Shotgun Shell"), (4, "Fusion Cell"), (5, "5.56mm"), (6, ".44 Magnum"), (7, "Gamma Round")];
        let shot = |n: &str| ammo(n, ammos.iter().copied());
        assert_eq!([".38 Ammo", "10mm rounds", "shotgun rounds", "Fusion Cells", ".556 ammo", "5.56 rounds", ".44 rounds", "Gamma Rounds"].map(shot), [Some(1), Some(2), Some(3), Some(4), Some(5), Some(5), Some(6), Some(7)]);
        let mut set = Vec::new();
        for (k, s) in ["Raider", "Raider, Heavy", "Raider Power Armor", "T-51"].iter().enumerate() {
            for (i, p) in ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"].iter().enumerate() {
                set.push(((k * 10 + i) as i64, format!("{s} {p}")));
            }
        }
        let worn = |n: &str, q: u32| armor(n, q, set.iter().map(|(i, n)| (*i, n.as_str())));
        assert_eq!(worn("Heavy Raider Arm", 2), [12, 13]);
        assert_eq!(worn("Raider Chest Piece", 1), [1]);
        assert_eq!(worn("Raider Power Armor (Head, Torso, Arms, Legs)", 1), [20, 21, 22, 23, 24, 25]);
        assert_eq!(worn("Full Suit of T-51b Power Armor", 1).len(), 6);
        assert_eq!(worn("Raider", 1), [0i64; 0]);
    }
}
