//! Combat rules for the encounter tracker (core rulebook): range bands and
//! their difficulty, hit locations, critical hits and injuries, dying.

/// A weapon's ideal range, or how far a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RangeBand {
    /// Same zone.
    Close,
    /// An adjacent zone.
    Medium,
    /// Two zones away.
    Long,
    /// Three or more zones away.
    Extreme,
}

impl RangeBand {
    pub const ALL: [RangeBand; 4] = [RangeBand::Close, RangeBand::Medium, RangeBand::Long, RangeBand::Extreme];

    pub fn index(self) -> i64 {
        match self {
            RangeBand::Close => 0,
            RangeBand::Medium => 1,
            RangeBand::Long => 2,
            RangeBand::Extreme => 3,
        }
    }

    /// The band for a distance in zones (0 = the same zone).
    pub fn from_zones(zones: i64) -> RangeBand {
        match zones {
            i64::MIN..=0 => RangeBand::Close,
            1 => RangeBand::Medium,
            2 => RangeBand::Long,
            _ => RangeBand::Extreme,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RangeBand::Close => "Close",
            RangeBand::Medium => "Medium",
            RangeBand::Long => "Long",
            RangeBand::Extreme => "Extreme",
        }
    }

    /// The weapon-profile letter: C, M, L, X.
    pub fn letter(self) -> &'static str {
        match self {
            RangeBand::Close => "C",
            RangeBand::Medium => "M",
            RangeBand::Long => "L",
            RangeBand::Extreme => "X",
        }
    }

    /// A weapon's range ("C", "M", "L", "X", or the name).
    pub fn parse(text: &str) -> Option<RangeBand> {
        let t = text.trim().to_uppercase();
        RangeBand::ALL.into_iter().find(|b| t == b.letter() || t == b.name().to_uppercase())
    }
}

/// The difficulty a ranged attack gains: +1 for each band between the
/// target's range and the weapon's ideal range.
pub fn range_difficulty(target: RangeBand, weapon: RangeBand) -> i64 {
    (target.index() - weapon.index()).abs()
}

/// Being in Reach of an enemy adds +2 to any test that isn't a melee attack.
pub const IN_REACH_PENALTY: i64 = 2;

/// Damage (after resistance) in one hit that makes a critical hit.
pub const CRITICAL_DAMAGE: i64 = 5;

/// Which hit location table a combatant uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTable {
    Human,
    Quadruped,
    FlyingInsect,
    /// Mister Handy style robots (optics, three arms, thruster).
    MisterHandy,
}

impl HitTable {
    pub const ALL: [HitTable; 4] = [HitTable::Human, HitTable::Quadruped, HitTable::FlyingInsect, HitTable::MisterHandy];

    pub fn name(self) -> &'static str {
        match self {
            HitTable::Human => "humanoid",
            HitTable::Quadruped => "quadruped",
            HitTable::FlyingInsect => "flying insect",
            HitTable::MisterHandy => "Mister Handy",
        }
    }

    /// (lowest d20, location) rows, lowest first.
    pub fn rows(self) -> [(u32, &'static str); 6] {
        match self {
            HitTable::Human => [
                (1, "Head"),
                (3, "Torso"),
                (9, "Left Arm"),
                (12, "Right Arm"),
                (15, "Left Leg"),
                (18, "Right Leg"),
            ],
            HitTable::Quadruped => [
                (1, "Head"),
                (3, "Torso"),
                (9, "Left Front Leg"),
                (12, "Right Front Leg"),
                (15, "Left Hind Leg"),
                (18, "Right Hind Leg"),
            ],
            HitTable::FlyingInsect => [
                (1, "Head"),
                (3, "Torso"),
                (9, "Left Wing"),
                (12, "Right Wing"),
                (15, "Legs"),
                (18, "Legs"),
            ],
            HitTable::MisterHandy => [
                (1, "Optics"),
                (3, "Body"),
                (9, "Arm 1"),
                (12, "Arm 2"),
                (15, "Arm 3"),
                (18, "Thruster"),
            ],
        }
    }

    /// The location a d20 roll hits.
    pub fn location(self, d20: u32) -> &'static str {
        let rows = self.rows();
        rows.iter().rev().find(|(low, _)| d20 >= *low).map(|(_, l)| *l).unwrap_or(rows[0].1)
    }

    /// Every location on the table, once each, in table order.
    pub fn locations(self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (_, l) in self.rows() {
            if !out.contains(&l) {
                out.push(l);
            }
        }
        out
    }

    /// A good guess from an NPC's keywords and abilities.
    pub fn guess(keywords: &[String], abilities: &[String], creature: bool) -> HitTable {
        let has = |w: &str| keywords.iter().chain(abilities.iter()).any(|k| k.to_lowercase().contains(w));
        if has("mister handy") || has("mr. handy") || has("gutsy") || has("jet propulsion") {
            HitTable::MisterHandy
        } else if !creature || has("robot") || has("human") || has("mutant") || has("synth") {
            HitTable::Human
        } else if has("insect") || has("flying") || has("fly") {
            HitTable::FlyingInsect
        } else if has("mammal") || has("dog") || has("canine") || has("animal") {
            HitTable::Quadruped
        } else {
            HitTable::Human
        }
    }
}

/// What kind of body part a location is, for the injury it causes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjuryKind {
    Head,
    Torso,
    Arm,
    Leg,
}

impl InjuryKind {
    pub fn of(location: &str) -> InjuryKind {
        let l = location.to_lowercase();
        if l.contains("head") || l.contains("optic") {
            InjuryKind::Head
        } else if l.contains("arm") || l.contains("claw") {
            InjuryKind::Arm
        } else if l.contains("leg") || l.contains("wing") || l.contains("thrust") || l.contains("wheel") || l.contains("track") {
            InjuryKind::Leg
        } else {
            InjuryKind::Torso
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            InjuryKind::Arm => {
                "drops anything held in that hand; the arm can't move or be used for any action, alone or with the other arm"
            }
            InjuryKind::Leg => "falls prone; can't Sprint, and Move is a major action",
            InjuryKind::Torso => {
                "bleeding heavily: at the end of each of their turns, suffers 2CD Physical damage ignoring damage resistance"
            }
            InjuryKind::Head => {
                "dazed: loses their normal actions next turn (may still spend AP for extra actions); +2 difficulty to tests that rely on vision"
            }
        }
    }
}

/// The result of one hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitResult {
    /// Damage after resistance.
    pub damage: i64,
    pub critical: bool,
}

/// Damage resistance against one hit: `immune` means none gets through;
/// Piercing X ignores X points of resistance.
pub fn resolve_hit(damage: i64, resistance: i64, immune: bool, piercing: i64) -> HitResult {
    if immune {
        return HitResult { damage: 0, critical: false };
    }
    let dr = (resistance - piercing.max(0)).max(0);
    let taken = (damage - dr).max(0);
    HitResult { damage: taken, critical: taken >= CRITICAL_DAMAGE }
}

/// Injuries a character takes from a hit: one for a critical hit, and one
/// more when the hit drops them to 0 HP; any damage while already dying
/// adds one.
pub fn injuries_from_hit(critical: bool, dropped_to_zero: bool, already_dying: bool, damage: i64) -> i64 {
    let mut n = 0;
    if critical {
        n += 1;
    }
    if dropped_to_zero {
        n += 1;
    }
    if already_dying && damage > 0 {
        n += 1;
    }
    n
}

/// The END + Survival test a dying character makes at the start of each of
/// their turns: (difficulty, lowest complication).
pub fn dying_test(injuries: i64) -> (i64, i64) {
    (injuries.max(0), 19)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_and_difficulty() {
        assert_eq!(RangeBand::from_zones(0), RangeBand::Close);
        assert_eq!(RangeBand::from_zones(5), RangeBand::Extreme);
        // a Long rifle: +2 at Close, +1 at Medium and Extreme
        assert_eq!(range_difficulty(RangeBand::Close, RangeBand::Long), 2);
        assert_eq!(range_difficulty(RangeBand::Extreme, RangeBand::Long), 1);
        // a Close shotgun: +3 at Extreme
        assert_eq!(range_difficulty(RangeBand::Extreme, RangeBand::Close), 3);
        assert_eq!(RangeBand::parse("m"), Some(RangeBand::Medium));
    }

    #[test]
    fn hit_locations() {
        assert_eq!(HitTable::Human.location(1), "Head");
        assert_eq!(HitTable::Human.location(8), "Torso");
        assert_eq!(HitTable::Human.location(14), "Right Arm");
        assert_eq!(HitTable::Human.location(20), "Right Leg");
        assert_eq!(HitTable::Quadruped.location(10), "Left Front Leg");
        assert_eq!(HitTable::FlyingInsect.location(19), "Legs");
        assert_eq!(HitTable::FlyingInsect.locations().len(), 5);
        assert_eq!(InjuryKind::of("Left Wing"), InjuryKind::Leg);
        assert_eq!(InjuryKind::of("Optics"), InjuryKind::Head);
        assert_eq!(InjuryKind::of("Body"), InjuryKind::Torso);
    }

    #[test]
    fn hits_and_injuries() {
        assert_eq!(resolve_hit(8, 2, false, 0), HitResult { damage: 6, critical: true });
        assert_eq!(resolve_hit(6, 2, false, 1), HitResult { damage: 5, critical: true });
        assert_eq!(resolve_hit(6, 2, true, 3).damage, 0);
        assert_eq!(resolve_hit(3, 5, false, 0).damage, 0);
        assert_eq!(injuries_from_hit(true, true, false, 6), 2);
        assert_eq!(injuries_from_hit(false, false, true, 1), 1);
        assert_eq!(dying_test(2), (2, 19));
    }
}
