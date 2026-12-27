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

/// Which hit location table a combatant uses: what kind of body it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTable {
    // core p. 28
    Human,
    Quadruped,
    FlyingInsect,
    /// Mister Handy style robots (optics, three arms, thruster).
    MisterHandy,
    /// Settler's Guide
    Securitron,
    // the books have none for these (8.8.1)
    Radscorpion,
    Mirelurk,
    HermitCrab,
    Ant,
    Centipede,
    /// Snakes and floaters: what isn't the head is the torso.
    Limbless,
    Fish,
    /// The Devil of the Depths: each injury costs it a limb.
    ManyLimbs,
    Scorchbeast,
    Swarm,
    Eyebot,
    SentryBot,
    Turret,
}

type Rows = &'static [(u32, &'static str)];

impl HitTable {
    pub const ALL: [HitTable; 18] = [
        HitTable::Human,
        HitTable::Quadruped,
        HitTable::FlyingInsect,
        HitTable::Ant,
        HitTable::Centipede,
        HitTable::Radscorpion,
        HitTable::Mirelurk,
        HitTable::HermitCrab,
        HitTable::Limbless,
        HitTable::Fish,
        HitTable::ManyLimbs,
        HitTable::Scorchbeast,
        HitTable::Swarm,
        HitTable::MisterHandy,
        HitTable::Securitron,
        HitTable::Eyebot,
        HitTable::SentryBot,
        HitTable::Turret,
    ];

    /// Also what's stored (`hit_table`): these stay as they are.
    pub fn name(self) -> &'static str {
        match self {
            HitTable::Human => "humanoid",
            HitTable::Quadruped => "quadruped",
            HitTable::FlyingInsect => "flying insect",
            HitTable::MisterHandy => "Mister Handy",
            HitTable::Securitron => "Securitron",
            HitTable::Radscorpion => "radscorpion",
            HitTable::Mirelurk => "mirelurk",
            HitTable::HermitCrab => "hermit crab",
            HitTable::Ant => "ant",
            HitTable::Centipede => "centipede",
            HitTable::Limbless => "snake or floater",
            HitTable::Fish => "fish",
            HitTable::ManyLimbs => "many limbs",
            HitTable::Scorchbeast => "scorchbeast",
            HitTable::Swarm => "swarm",
            HitTable::Eyebot => "eyebot",
            HitTable::SentryBot => "sentry bot",
            HitTable::Turret => "turret",
        }
    }

    pub fn named(name: &str) -> Option<HitTable> {
        HitTable::ALL.into_iter().find(|t| t.name() == name)
    }

    /// (lowest d20, location) rows, lowest first.
    pub fn rows(self) -> Rows {
        match self {
            HitTable::Human => &[(1, "Head"), (3, "Torso"), (9, "Left Arm"), (12, "Right Arm"), (15, "Left Leg"), (18, "Right Leg")],
            HitTable::Quadruped => {
                &[(1, "Head"), (3, "Torso"), (9, "Left Front Leg"), (12, "Right Front Leg"), (15, "Left Hind Leg"), (18, "Right Hind Leg")]
            }
            HitTable::FlyingInsect => &[(1, "Head"), (3, "Torso"), (9, "Left Wing"), (12, "Right Wing"), (15, "Legs")],
            HitTable::MisterHandy => &[(1, "Optics"), (3, "Body"), (9, "Arm 1"), (12, "Arm 2"), (15, "Arm 3"), (18, "Thruster")],
            HitTable::Securitron => &[(1, "Head"), (3, "Torso"), (12, "Left Arm"), (15, "Right Arm"), (18, "Wheel")],
            HitTable::Radscorpion => &[(1, "Head"), (3, "Torso"), (9, "Stinger"), (12, "Left Claw"), (15, "Right Claw"), (18, "Legs")],
            HitTable::Mirelurk => &[(1, "Face"), (3, "Torso"), (9, "Left Claw"), (12, "Right Claw"), (15, "Left Leg"), (18, "Right Leg")],
            HitTable::HermitCrab => &[(1, "Head"), (3, "Torso"), (9, "Left Claw"), (12, "Right Claw"), (15, "Legs")],
            HitTable::Ant => &[(1, "Head"), (3, "Torso"), (9, "Antennae"), (12, "Torso"), (15, "Left Legs"), (18, "Right Legs")],
            HitTable::Centipede => &[(1, "Head"), (3, "Body"), (9, "Legs")],
            HitTable::Limbless => &[(1, "Head"), (3, "Torso")],
            HitTable::Fish => &[(1, "Head"), (3, "Torso"), (9, "Left Fin"), (12, "Right Fin"), (15, "Tail")],
            HitTable::ManyLimbs => &[(1, "Limb")],
            HitTable::Scorchbeast => &[(1, "Head"), (3, "Torso"), (9, "Left Wing"), (12, "Right Wing"), (15, "Left Leg"), (18, "Right Leg")],
            HitTable::Swarm => &[(1, "Swarm")],
            HitTable::Eyebot => &[(1, "Eye"), (3, "Body")],
            HitTable::SentryBot => &[(1, "Head"), (3, "Body"), (9, "Fusion Core"), (12, "Left Arm"), (15, "Right Arm"), (18, "Legs")],
            HitTable::Turret => &[(1, "Sensor"), (3, "Body")],
        }
    }

    /// The location a d20 roll hits.
    pub fn location(self, d20: u32) -> &'static str {
        let rows = self.rows();
        rows.iter().rev().find(|(low, _)| d20 >= *low).map_or(rows[0].1, |(_, l)| *l)
    }

    /// Every location on the table once, in table order.
    pub fn locations(self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (_, l) in self.rows() {
            if !out.contains(l) {
                out.push(l);
            }
        }
        out
    }

    /// "Head 1-2, Torso 3-8, ..."
    pub fn text(self) -> String {
        let rows = self.rows();
        let high = |i: usize| rows.get(i + 1).map_or(20, |(low, _)| low - 1);
        let rolls = |place: &str| {
            let each = rows.iter().enumerate().filter(|(_, r)| r.1 == place).map(|(i, (low, _))| format!("{low}-{}", high(i)));
            each.collect::<Vec<_>>().join(" and ")
        };
        self.locations().into_iter().map(|l| format!("{l} {}", rolls(l))).collect::<Vec<_>>().join(", ")
    }

    /// What an injury does that's particular to this body: "injured Antennae: ...".
    pub fn special_injuries(self) -> Vec<String> {
        self.locations().into_iter().filter_map(|l| Some(format!("injured {l}: {}", special_injury(l)?))).collect()
    }

    /// A good guess, for an NPC that doesn't say (`hit_table`): from its name
    /// and group, keywords and abilities.
    pub fn guess(names: &[&str], keywords: &[String], abilities: &[String], creature: bool) -> HitTable {
        let names = names.join(" ").to_lowercase();
        let called = |w: &str| names.contains(w);
        let word = |w: &str| names.split(|c: char| !c.is_alphanumeric()).any(|n| n == w);
        let has = |w: &str| keywords.iter().chain(abilities.iter()).any(|k| k.to_lowercase().contains(w));
        let is = |w: &str| keywords.iter().any(|k| k.to_lowercase().contains(w));
        if called("mister handy") || called("mr. handy") || called("gutsy") || called("miss nanny") || has("mister handy") || has("mr. handy") || has("gutsy") || has("jet propulsion") {
            return HitTable::MisterHandy;
        }
        if is("robot") {
            return match () {
                _ if called("securitron") => HitTable::Securitron,
                _ if called("eyebot") => HitTable::Eyebot,
                _ if called("sentry bot") => HitTable::SentryBot,
                _ if called("turret") => HitTable::Turret,
                // (cyberdogs)
                _ if is("mammal") => HitTable::Quadruped,
                _ => HitTable::Human,
            };
        }
        if !creature || is("human") || is("mutant") || is("synth") {
            return HitTable::Human;
        }
        match () {
            _ if called("scorchbeast") => HitTable::Scorchbeast,
            _ if word("swarm") => HitTable::Swarm,
            _ if called("mirelurk") => HitTable::Mirelurk,
            _ if is("crustacean") || word("crab") => HitTable::HermitCrab,
            _ if is("arachnid") || called("radscorpion") => HitTable::Radscorpion,
            _ if is("centipede") || called("gigapede") => HitTable::Centipede,
            _ if word("ant") || word("ants") => HitTable::Ant,
            _ if ["snake", "rattler", "rattlesnake", "serpent", "floater"].into_iter().any(word) => HitTable::Limbless,
            _ if is("fish") || word("shark") => HitTable::Fish,
            _ if is("mollusc") => HitTable::ManyLimbs,
            _ if has("insect") || has("flying") => HitTable::FlyingInsect,
            _ if ["mammal", "dog", "canine", "feline", "animal"].into_iter().any(has) => HitTable::Quadruped,
            _ => HitTable::Human,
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
    pub const ALL: [InjuryKind; 4] = [InjuryKind::Head, InjuryKind::Torso, InjuryKind::Arm, InjuryKind::Leg];

    pub fn of(location: &str) -> InjuryKind {
        let l = location.to_lowercase();
        let any = |words: &[&str]| words.iter().any(|w| l.contains(w));
        if l == "swarm" {
            InjuryKind::Torso
        } else if l == "eye" || any(&["head", "optic", "face", "sensor", "antenna"]) {
            InjuryKind::Head
        } else if any(&["arm", "claw", "stinger", "limb"]) {
            InjuryKind::Arm
        } else if any(&["leg", "wing", "thrust", "wheel", "track", "fin", "tail"]) {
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

/// Injuries with a rule of their own (ours, 8.8.1), instead of `InjuryKind`'s.
pub fn special_injury(location: &str) -> Option<&'static str> {
    match location {
        "Antennae" => Some("in a frenzy: for the rest of the encounter it attacks the nearest creature or character, friend or foe"),
        "Fusion Core" => Some("self-destructs: on its next turn it moves to the nearest enemy and uses its major action to blow itself up"),
        _ => None,
    }
}

/// What an injury at a location does.
pub fn injury_effect(location: &str) -> &'static str {
    special_injury(location).unwrap_or_else(|| InjuryKind::of(location).effect())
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
        assert_eq!(InjuryKind::of("Swarm"), InjuryKind::Torso);
        assert_eq!(InjuryKind::of("Fusion Core"), InjuryKind::Torso);
        assert_eq!(InjuryKind::of("Face"), InjuryKind::Head);
        assert_eq!(InjuryKind::of("Stinger"), InjuryKind::Arm);
    }

    #[test]
    fn every_kind_of_body() {
        for t in HitTable::ALL {
            let rows = t.rows();
            assert_eq!(rows[0].0, 1, "{}", t.name());
            assert!(rows.windows(2).all(|w| w[0].0 < w[1].0) && rows.iter().all(|r| r.0 <= 20), "{}", t.name());
            assert!(rows.windows(2).all(|w| w[0].1 != w[1].1), "{}: rows to join", t.name());
            assert_eq!(HitTable::named(t.name()), Some(t));
        }
        assert_eq!(HitTable::Quadruped.locations(), ["Head", "Torso", "Left Front Leg", "Right Front Leg", "Left Hind Leg", "Right Hind Leg"]);
        assert_eq!(HitTable::Ant.text(), "Head 1-2, Torso 3-8 and 12-14, Antennae 9-11, Left Legs 15-17, Right Legs 18-20");
        assert!(HitTable::Ant.special_injuries()[0].starts_with("injured Antennae: in a frenzy"));
        assert!(injury_effect("Fusion Core").starts_with("self-destructs"));
        assert_eq!(injury_effect("Left Wing"), InjuryKind::Leg.effect());
        assert!(HitTable::Human.special_injuries().is_empty());
        assert_eq!(HitTable::Limbless.location(20), "Torso");
        assert_eq!(HitTable::Securitron.location(11), "Torso");
        assert_eq!(HitTable::Radscorpion.text(), "Head 1-2, Torso 3-8, Stinger 9-11, Left Claw 12-14, Right Claw 15-17, Legs 18-20");
    }

    #[test]
    fn bodies_are_guessed() {
        let guess = |name: &str, keywords: &[&str], creature| HitTable::guess(&[name], &keywords.iter().map(|k| k.to_string()).collect::<Vec<_>>(), &[], creature);
        assert_eq!(guess("Nick", &["Mammal", "Companion"], true), HitTable::Quadruped);
        assert_eq!(guess("Rex", &["Robotic", "Mammal"], true), HitTable::Quadruped);
        assert_eq!(guess("Fire Ant", &["Mutated", "Insect"], true), HitTable::Ant);
        assert_eq!(guess("Giant Mantis", &["Mutated", "Insect"], true), HitTable::FlyingInsect);
        assert_eq!(guess("Rusty Eyebot", &["Robot"], true), HitTable::Eyebot);
        assert_eq!(guess("Protectron", &["Robot"], true), HitTable::Human);
        assert_eq!(guess("Colonel Gutsy", &["Robot"], false), HitTable::MisterHandy);
        assert_eq!(guess("Ant Queen's Keeper", &["Human"], false), HitTable::Human);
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

/// Roll combat dice: (total, effects). An Effect face counts as 1.
pub fn roll_combat_dice_detail(rng: &mut crate::dice::Rng, count: i64) -> (i64, i64) {
    let mut total = 0;
    let mut effects = 0;
    for _ in 0..count.max(0) {
        let face = rng.below(6) as usize;
        total += crate::dice::COMBAT_DIE_FACES[face] as i64;
        if face >= 4 {
            effects += 1;
        }
    }
    (total, effects)
}

/// Variable initiative (GM's toolkit): roll combat dice equal to the
/// Initiative value; a side with a significant advantage (an ambush) adds
/// +1 for each Effect.
pub fn roll_variable_initiative(rng: &mut crate::dice::Rng, initiative: i64, advantage: bool) -> i64 {
    let (total, effects) = roll_combat_dice_detail(rng, initiative);
    total + if advantage { effects } else { 0 }
}

/// Extended tests (GM's toolkit): breakthroughs work like critical injuries.
pub mod extended {
    /// Damage needed in one roll for a breakthrough.
    pub const BREAKTHROUGH_DAMAGE: i64 = 5;
    /// Each successful test rolls this many combat dice plus the skill rank.
    pub const BASE_DICE: i64 = 2;

    /// Combat dice a successful test rolls: 2 + the skill rank, plus any
    /// extra (AP spent, Challenge Dice Increase).
    pub fn dice(skill_rank: i64, extra: i64) -> i64 {
        BASE_DICE + skill_rank.max(0) + extra.max(0)
    }

    /// Apply a roll's damage (after resistance) to the effort left:
    /// (effort left, breakthroughs). 5+ damage is a breakthrough, reaching 0
    /// is a breakthrough (so both is two), and any damage when the effort is
    /// already 0 is two.
    pub fn apply(effort_left: i64, damage: i64) -> (i64, i64) {
        let damage = damage.max(0);
        if effort_left <= 0 {
            return (0, if damage > 0 { 2 } else { 0 });
        }
        let left = (effort_left - damage).max(0);
        let breakthroughs = i64::from(damage >= BREAKTHROUGH_DAMAGE) + i64::from(left == 0);
        (left, breakthroughs)
    }

    /// The AP cost of the n-th bonus d20 (1, 2, 3).
    pub fn bonus_d20_cost(n: i64) -> i64 {
        n.clamp(0, 3)
    }

    /// A good time limit: enough for exactly the breakthroughs needed.
    pub fn suggested_time_limit(minutes_per_test: i64, breakthroughs: i64) -> i64 {
        minutes_per_test.max(0) * breakthroughs.max(0)
    }
}

#[cfg(test)]
mod extended_tests {
    use super::extended::*;
    use super::*;

    #[test]
    fn breakthroughs() {
        // Nora: effort 20, 6 damage -> 14 and a breakthrough
        assert_eq!(apply(20, 6), (14, 1));
        assert_eq!(apply(14, 3), (11, 0));
        // to 0 with 5+: two
        assert_eq!(apply(4, 6), (0, 2));
        assert_eq!(apply(4, 4), (0, 1));
        // already 0: any damage is two
        assert_eq!(apply(0, 1), (0, 2));
        assert_eq!(apply(0, 0), (0, 0));
        assert_eq!(dice(3, 1), 6);
        assert_eq!(suggested_time_limit(5, 3), 15);
    }

    #[test]
    fn dice_roll_ranges() {
        let mut rng = crate::dice::Rng::new(7);
        for _ in 0..200 {
            let (t, e) = roll_combat_dice_detail(&mut rng, 4);
            assert!((0..=8).contains(&t) && (0..=4).contains(&e));
            let i = roll_variable_initiative(&mut rng, 3, true);
            assert!((0..=9).contains(&i));
        }
    }
}
