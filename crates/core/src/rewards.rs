//! XP for quests and challenges (6.2.0): core rulebook p. 329. XP for
//! beaten NPCs is `npc_rules::xp`; every character gets the whole total.

const MINOR: [i64; 20] = [20, 60, 120, 200, 300, 420, 560, 720, 900, 1100, 1320, 1560, 1820, 2100, 2400, 2720, 3060, 3420, 3800, 4200];

/// Difficulty 3, 4 and 5, by level.
const CHALLENGE: [[i64; 3]; 20] = [
    [5, 10, 15],
    [8, 17, 25],
    [12, 24, 36],
    [15, 31, 45],
    [19, 38, 57],
    [22, 45, 67],
    [26, 52, 78],
    [30, 60, 90],
    [33, 67, 100],
    [37, 74, 111],
    [40, 81, 121],
    [44, 88, 132],
    [47, 95, 142],
    [51, 102, 153],
    [54, 109, 163],
    [58, 116, 174],
    [61, 123, 184],
    [65, 130, 195],
    [68, 137, 205],
    [72, 144, 216],
];

/// A quest finished by a party of this level. A minor quest takes one or two
/// sessions, a major one three to five and is worth double. (The book prints
/// 1640 for a major quest at level 11; every other row is double.)
pub fn quest_xp(level: i64, major: bool) -> i64 {
    let level = level.max(1);
    // past 20: the level x 20 more for each one
    let minor = MINOR[(level.min(20) - 1) as usize] + (21..=level).map(|l| l * 20).sum::<i64>();
    if major {
        minor * 2
    } else {
        minor
    }
}

/// A challenge overcome without a fight, difficulty 3 to 5. Easier ones
/// aren't worth XP.
pub fn challenge_xp(level: i64, difficulty: i64) -> i64 {
    if difficulty < 3 {
        return 0;
    }
    let level = level.max(1);
    let k = (difficulty.min(5) - 3) as usize;
    CHALLENGE[(level.min(20) - 1) as usize][k] + (level - 20).max(0) * [4, 7, 11][k]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quests_and_challenges() {
        assert_eq!((quest_xp(1, false), quest_xp(1, true)), (20, 40));
        assert_eq!((quest_xp(11, true), quest_xp(20, false)), (2640, 4200));
        assert_eq!((quest_xp(21, false), quest_xp(21, true)), (4620, 9240));
        assert_eq!([2, 3, 4, 5].map(|d| challenge_xp(7, d)), [0, 26, 52, 78]);
        assert_eq!(challenge_xp(22, 5), 238);
    }
}
