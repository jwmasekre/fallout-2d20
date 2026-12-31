//! What the rules need to know about a character: a plain snapshot the db
//! layer (or the in-progress creation draft) fills in.

use std::collections::{HashMap, HashSet};

use crate::attribute::Special;
use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RobotType {
    Handy,
    Robobrain,
    Securitron,
    Protectron,
    Assaultron,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginKind {
    Human,
    Ghoul,
    SuperMutant,
    Nightkin,
    /// Generation 3 Synth: limbs like a human, not a robot for perk purposes.
    Synth,
    Robot(RobotType),
}

impl OriginKind {
    /// `is_ghoul` is the "play as a ghoul" checkbox for origins with `can_ghoul`.
    pub fn from_origin(origin_id: i64, is_ghoul: bool) -> OriginKind {
        if is_ghoul {
            return OriginKind::Ghoul;
        }
        match origin_id {
            ids::origin::GHOUL => OriginKind::Ghoul,
            ids::origin::SUPER_MUTANT => OriginKind::SuperMutant,
            ids::origin::NIGHTKIN => OriginKind::Nightkin,
            ids::origin::GEN3_SYNTH => OriginKind::Synth,
            ids::origin::MISTER_HANDY => OriginKind::Robot(RobotType::Handy),
            ids::origin::PROTECTRON => OriginKind::Robot(RobotType::Protectron),
            ids::origin::ROBOBRAIN => OriginKind::Robot(RobotType::Robobrain),
            ids::origin::SECURITRON => OriginKind::Robot(RobotType::Securitron),
            ids::origin::ASSAULTRON => OriginKind::Robot(RobotType::Assaultron),
            _ => OriginKind::Human,
        }
    }

    /// "Human", "Ghoul", "Super Mutant", ... for the review page.
    pub fn label(self) -> &'static str {
        match self {
            OriginKind::Human => "Human",
            OriginKind::Ghoul => "Ghoul",
            OriginKind::SuperMutant => "Super Mutant",
            OriginKind::Nightkin => "Nightkin",
            OriginKind::Synth => "Synth",
            OriginKind::Robot(_) => "Robot",
        }
    }

    pub fn is_robot(self) -> bool {
        matches!(self, OriginKind::Robot(_))
    }

    pub fn is_ghoul(self) -> bool {
        matches!(self, OriginKind::Ghoul)
    }

    /// Super mutants and nightkin.
    pub fn is_mutant(self) -> bool {
        matches!(self, OriginKind::SuperMutant | OriginKind::Nightkin)
    }

    /// Robots, ghouls and mutants are immune to radiation (this is what the
    /// perk limit "Not Immune to Rads" refers to).
    pub fn is_rad_immune(self) -> bool {
        self.is_robot() || self.is_ghoul() || self.is_mutant()
    }

    /// Robots and mutants are immune to poison. Ghouls are not.
    pub fn is_poison_immune(self) -> bool {
        self.is_robot() || self.is_mutant()
    }
}

/// Body locations, numbered like the `body_locations` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Limb {
    Head = 1,
    LeftArm = 2,
    RightArm = 3,
    Torso = 4,
    LeftLeg = 5,
    RightLeg = 6,
    Optics = 7,
    Arm1 = 8,
    Arm2 = 9,
    Arm3 = 10,
    Body = 11,
    Thruster = 12,
    Wheel = 13,
}

impl Limb {
    pub fn id(self) -> i64 {
        self as i64
    }

    pub fn name(self) -> &'static str {
        match self {
            Limb::Head => "Head",
            Limb::LeftArm => "Left Arm",
            Limb::RightArm => "Right Arm",
            Limb::Torso => "Torso",
            Limb::LeftLeg => "Left Leg",
            Limb::RightLeg => "Right Leg",
            Limb::Optics => "Optics",
            Limb::Arm1 => "Arm 1",
            Limb::Arm2 => "Arm 2",
            Limb::Arm3 => "Arm 3",
            Limb::Body => "Body",
            Limb::Thruster => "Thruster",
            Limb::Wheel => "Wheel",
        }
    }

    /// Which limbs a character has. Mirrors the old `update_active` function.
    /// Robobrain "tracks" map onto the leg slots (the db lists "Left Track"
    /// and "Right Track" as alternate names of Left/Right Leg).
    pub fn active_for(kind: OriginKind) -> Vec<Limb> {
        match kind {
            OriginKind::Robot(RobotType::Handy) => vec![
                Limb::Body,
                Limb::Optics,
                Limb::Arm1,
                Limb::Arm2,
                Limb::Arm3,
                Limb::Thruster,
            ],
            OriginKind::Robot(RobotType::Robobrain) => vec![
                Limb::Head,
                Limb::Body,
                Limb::LeftArm,
                Limb::RightArm,
                Limb::LeftLeg,
                Limb::RightLeg,
            ],
            OriginKind::Robot(RobotType::Securitron) => vec![
                Limb::Head,
                Limb::Body,
                Limb::LeftArm,
                Limb::RightArm,
                Limb::Wheel,
            ],
            OriginKind::Robot(_) => vec![
                Limb::Head,
                Limb::Body,
                Limb::LeftArm,
                Limb::RightArm,
                Limb::LeftLeg,
                Limb::RightLeg,
            ],
            _ => vec![
                Limb::Head,
                Limb::Torso,
                Limb::LeftArm,
                Limb::RightArm,
                Limb::LeftLeg,
                Limb::RightLeg,
            ],
        }
    }
}

/// Everything the rules look at. Build one from the db or from the draft.
#[derive(Debug, Clone, Default)]
pub struct CharacterFacts {
    pub level: u32,
    pub origin_id: i64,
    /// The "play as a ghoul" checkbox.
    pub is_ghoul: bool,
    pub trait_ids: Vec<i64>,
    /// Final SPECIAL (after origin, gifted and intense training modifiers).
    pub special: Special,
    /// perk id -> ranks taken
    pub perk_ranks: HashMap<i64, u32>,
    /// Names of perks taken, for "no X perk" limits.
    pub taken_perk_names: HashSet<String>,
    pub has_companion: bool,
    /// Current health, when known (the sheet). `None` counts as full health.
    pub current_health: Option<i32>,
    /// Junk carried (all rarities).
    pub junk: u32,
    /// What it weighs, with specific junk; `None`: 2 lbs. each.
    pub junk_pounds: Option<i32>,
    /// Perk ids whose book has been read, or that they have already.
    pub book_perks_unlocked: HashSet<i64>,
    /// The same for magazines, which are forgotten after the next level up.
    pub magazine_perks_unlocked: HashSet<i64>,
    /// What needs and diseases change (maximum HP, carry weight, Fatigue).
    pub conditions: crate::needs::ConditionMods,
    /// Radiation damage: each point takes 1 off their maximum HP.
    pub rads: i32,
    /// In a power armor frame.
    pub power_armor: bool,
    /// Carrying more than they can.
    pub encumbered: bool,
    /// Wearing one type of armor on every location it's made for.
    pub full_set: bool,
}

impl CharacterFacts {
    pub fn kind(&self) -> OriginKind {
        OriginKind::from_origin(self.origin_id, self.is_ghoul)
    }

    pub fn has_trait(&self, trait_id: i64) -> bool {
        self.trait_ids.contains(&trait_id)
    }

    pub fn perk_rank(&self, perk_id: i64) -> u32 {
        self.perk_ranks.get(&perk_id).copied().unwrap_or(0)
    }

    pub fn has_perk_named(&self, name: &str) -> bool {
        self.taken_perk_names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_kinds() {
        assert_eq!(OriginKind::from_origin(3, false), OriginKind::SuperMutant);
        assert_eq!(OriginKind::from_origin(16, false), OriginKind::Nightkin);
        assert_eq!(OriginKind::from_origin(6, true), OriginKind::Ghoul);
        assert_eq!(OriginKind::from_origin(6, false), OriginKind::Human);
        assert!(OriginKind::from_origin(4, false).is_robot());
        assert!(!OriginKind::from_origin(12, false).is_robot());
    }

    #[test]
    fn immunities() {
        assert!(OriginKind::Ghoul.is_rad_immune());
        assert!(!OriginKind::Ghoul.is_poison_immune());
        assert!(OriginKind::SuperMutant.is_poison_immune());
        assert!(!OriginKind::Human.is_rad_immune());
    }

    #[test]
    fn limb_sets() {
        assert_eq!(Limb::active_for(OriginKind::Human).len(), 6);
        assert!(Limb::active_for(OriginKind::Human).contains(&Limb::Torso));
        let handy = Limb::active_for(OriginKind::Robot(RobotType::Handy));
        assert!(handy.contains(&Limb::Arm3) && !handy.contains(&Limb::Head));
        let sec = Limb::active_for(OriginKind::Robot(RobotType::Securitron));
        assert!(sec.contains(&Limb::Wheel));
    }
}
