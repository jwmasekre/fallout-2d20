//! Dice for the loot tables: a small seedable random generator, sums of d20s,
//! combat dice, and the quantity expressions the database uses
//! (`10+5CD`, `8+4 CD`, `10x(12+6CD)`, `20`).

/// A small xorshift generator. Plenty for dice; seed it for repeatable tests.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn from_time() -> Rng {
        #[cfg(not(target_arch = "wasm32"))]
        use std::time::{SystemTime, UNIX_EPOCH};
        #[cfg(target_arch = "wasm32")]
        use web_time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Rng::new(nanos ^ 0xA076_1D64_78BD_642F)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `0..n` (`n` must be above 0).
    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next_u64() >> 32) % n.max(1) as u64) as u32
    }
}

/// The sum of `count` twenty-sided dice, each 1..=20 (so `count..=20*count`).
pub fn roll_d20s(rng: &mut Rng, count: u32) -> u32 {
    (0..count).map(|_| rng.below(20) + 1).sum()
}

/// What each face of a combat die is worth: 1, 2, blank, blank, effect, effect
/// (an effect face counts as 1).
pub const COMBAT_DIE_FACES: [u32; 6] = [1, 2, 0, 0, 1, 1];

pub fn roll_combat_dice(rng: &mut Rng, count: u32) -> u32 {
    (0..count)
        .map(|_| COMBAT_DIE_FACES[rng.below(6) as usize])
        .sum()
}

/// `multiplier x (base + dice CD)`, or `d20s` d20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Quantity {
    pub multiplier: u32,
    pub base: u32,
    pub dice: u32,
    pub d20s: u32,
}

pub fn parse_quantity(expr: &str) -> Option<Quantity> {
    let s: String = expr
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some(d20s) = s.strip_suffix("d20") {
        return Some(Quantity { multiplier: 1, d20s: d20s.parse().ok()?, ..Quantity::default() });
    }
    let (multiplier, inner) = match s.split_once("x(") {
        Some((m, rest)) if rest.ends_with(')') => (m.parse::<u32>().ok()?, &rest[..rest.len() - 1]),
        _ => (1, s.as_str()),
    };
    let (base, dice) = match (inner.split_once('+'), inner.strip_suffix("cd")) {
        (Some((base, dice)), _) => (base.parse().ok()?, dice.strip_suffix("cd")?.parse().ok()?),
        (None, Some(dice)) => (0, dice.parse().ok()?),
        (None, None) => (inner.parse().ok()?, 0),
    };
    Some(Quantity { multiplier, base, dice, d20s: 0 })
}

/// Rolls a quantity expression. Empty or unreadable text means 1.
pub fn roll_quantity(rng: &mut Rng, expr: &str) -> u32 {
    match parse_quantity(expr) {
        Some(q) => q.multiplier * (q.base + roll_combat_dice(rng, q.dice) + roll_d20s(rng, q.d20s)),
        None => 1,
    }
}

/// The trinket table (a d20).
pub fn trinket(roll: u32) -> &'static str {
    match roll {
        1 => "A gold pocket watch",
        2 => "A garbled holodisk",
        3 => "A brightly colored bandanna",
        4 => "A silver locket",
        5 => "Medal",
        6 => "Potted plant",
        7 => "Tickets to a pre-war event",
        8 => "Wedding ring",
        9 => "Pre-war party invitation",
        10 => "An engraved flip lighter",
        11 => "Loaded casino dice",
        12 => "Id card",
        13 => "Cosmetics case",
        14 => "Musical Instrument",
        15 => "Broken eyeglasses",
        16 => "Necklace made of junk",
        17 => "Pages of an unfinished story",
        18 => "Overdue library book",
        19 => "A postcard with an address",
        20 => "A pre-war neck-tie",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_rolls() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..20 {
            assert_eq!(a.below(20), b.below(20));
        }
        assert_ne!(Rng::new(0).next_u64(), 0);
    }

    #[test]
    fn d20_sums_stay_in_range_and_reach_the_ends() {
        let mut rng = Rng::new(7);
        let mut seen_low = false;
        let mut seen_high = false;
        for _ in 0..5000 {
            let v = roll_d20s(&mut rng, 1);
            assert!((1..=20).contains(&v));
            seen_low |= v == 1;
            seen_high |= v == 20;
        }
        assert!(seen_low && seen_high);
        for _ in 0..500 {
            let v = roll_d20s(&mut rng, 3);
            assert!((3..=60).contains(&v));
        }
        assert_eq!(roll_d20s(&mut rng, 0), 0);
    }

    #[test]
    fn combat_dice_are_worth_zero_to_two_each() {
        let mut rng = Rng::new(9);
        for _ in 0..500 {
            assert!(roll_combat_dice(&mut rng, 5) <= 10);
        }
        assert_eq!(COMBAT_DIE_FACES.iter().sum::<u32>(), 5);
    }

    #[test]
    fn quantities_in_every_format_the_db_uses() {
        assert_eq!(
            parse_quantity("10+5CD"),
            Some(Quantity { multiplier: 1, base: 10, dice: 5, d20s: 0 })
        );
        assert_eq!(
            parse_quantity("8+4 CD"),
            Some(Quantity { multiplier: 1, base: 8, dice: 4, d20s: 0 })
        );
        assert_eq!(
            parse_quantity("10x(12+6CD)"),
            Some(Quantity { multiplier: 10, base: 12, dice: 6, d20s: 0 })
        );
        assert_eq!(
            parse_quantity("10x(8+4 CD)"),
            Some(Quantity { multiplier: 10, base: 8, dice: 4, d20s: 0 })
        );
        assert_eq!(
            parse_quantity("20"),
            Some(Quantity { multiplier: 1, base: 20, dice: 0, d20s: 0 })
        );
        assert_eq!(parse_quantity("3CD"), Some(Quantity { multiplier: 1, base: 0, dice: 3, d20s: 0 }));
        assert_eq!(parse_quantity("5d20"), Some(Quantity { multiplier: 1, base: 0, dice: 0, d20s: 5 }));
        assert_eq!(parse_quantity(""), None);
        assert_eq!(parse_quantity("lots"), None);
    }

    #[test]
    fn rolled_quantities_respect_their_bounds() {
        let mut rng = Rng::new(3);
        assert_eq!(roll_quantity(&mut rng, "20"), 20);
        assert_eq!(roll_quantity(&mut rng, ""), 1);
        for _ in 0..300 {
            let v = roll_quantity(&mut rng, "10+5CD");
            assert!((10..=20).contains(&v));
            let w = roll_quantity(&mut rng, "10x(2+1CD)");
            assert!((20..=40).contains(&w));
        }
    }

    #[test]
    fn the_trinket_table_is_complete() {
        for roll in 1..=20 {
            assert!(!trinket(roll).is_empty());
        }
        assert_eq!(trinket(0), "");
        assert_eq!(trinket(5), "Medal");
    }
}
