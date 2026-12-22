//! The tests for heat and cold at the end of a trip (6.3.0), instead of the
//! core rules' counting of hours (`needs::Climate::fatigue`): Winter of Atom
//! p. 28 for cold, Royal Flush p. 44 for heat, and for cold by night.

/// What changes the difficulty: (what, in the cold, in the heat).
pub const FACTORS: [(&str, i64, i64); 8] = [
    ("badly dressed for it", 1, 1),
    ("particularly extreme, or out in it more than half the time", 1, 1),
    ("difficult ground, or an obstacle to get past", 0, 1),
    ("thirsty or dehydrated", 0, 1),
    ("breaks in shelter, or by a real fire", -1, -1),
    ("hot food or drink", -1, 0),
    ("kept moving: hard travel, or a fight", -1, 0),
    ("hydrated", 0, -1),
];

/// The difficulty of END + Survival after this many hours. `ticked`: the
/// factors that apply, by their place in `FACTORS`.
pub fn difficulty(hot: bool, hours: i64, ticked: impl Iterator<Item = usize>) -> i64 {
    let by: i64 = ticked.filter_map(|k| FACTORS.get(k)).map(|f| if hot { f.2 } else { f.1 }).sum();
    if hot {
        (hours + by).max(0)
    } else {
        (1 + hours / 12 + by).max(1)
    }
}

/// Fatigue for failing: 1 an hour. In the cold, no more than half their HP,
/// rounded up.
pub fn fatigue(hot: bool, hours: i64, health: i64) -> i64 {
    if hot {
        hours.max(0)
    } else {
        hours.clamp(0, (health.max(0) + 1) / 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_and_cold() {
        assert_eq!(difficulty(false, 11, [].into_iter()), 1);
        assert_eq!(difficulty(false, 24, [0, 1, 4].into_iter()), 4);
        assert_eq!(difficulty(false, 5, [4, 5, 6].into_iter()), 1, "never under 1");
        assert_eq!(difficulty(true, 4, [0, 3, 4, 5].into_iter()), 5);
        assert_eq!(difficulty(true, 1, [4, 7].into_iter()), 0);
        assert_eq!((fatigue(false, 12, 9), fatigue(false, 3, 9), fatigue(true, 12, 9)), (5, 3, 12));
    }
}
