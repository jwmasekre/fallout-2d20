//! A whole character as stored in the database, in one place. Loading,
//! duplicating, importing and exporting all go through this.
//!
//! Not covered yet (the tables exist, nothing fills them): apparel and
//! weapon mods, legendary effects, recipes, addictions, diseases, power
//! armor.

use std::collections::HashSet;

use crate::attribute::{Attribute, Special};
use crate::consumables::NewEffect;
use crate::inventory::WeaponItem;
use crate::mod_slots::CarriedMod;
use crate::perks::Perk;
use crate::skill_plan::SkilledChoice;
use crate::skills::{Skill, SkillSet, TagSource};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnedApparel {
    pub apparel_id: i64,
    pub equipped: bool,
    pub legendary: bool,
    /// Attached mods (`apparel_mods.id`).
    pub mod_ids: Vec<i64>,
    /// A power armor piece on a frame: the frame's index in the record's
    /// apparel.
    pub on_frame: Option<usize>,
    /// `armor_legendary.id`
    pub legendary_id: Option<i64>,
    /// Health points of damage taken (power armor pieces); 0 is undamaged.
    pub health_lost: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnedModule {
    pub module_id: i64,
    pub equipped: bool,
}

/// Injury columns, in the order of the `characters` table:
/// head, left arm, right arm, torso, left leg, right leg, optics, body,
/// arm 1, arm 2, arm 3, thruster, left track, right track, wheel.
pub const INJURY_SLOTS: usize = 15;

/// What came of reading a publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "snake_case"))]
pub enum ReadingState {
    /// They have its perk.
    Learned,
    /// Its perk can be taken when they level up.
    Open,
    /// A magazine they levelled up after without learning: they need another
    /// copy.
    Forgotten,
}

impl ReadingState {
    pub fn text(self, perk: &Perk) -> String {
        match self {
            ReadingState::Learned => "learned".into(),
            ReadingState::Forgotten => "forgotten: they need to read it again".into(),
            ReadingState::Open if perk.from_magazine() => "can be learned at the next level up, or it's forgotten".into(),
            ReadingState::Open => format!("can be learned from level {}", perk.level_req),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterRecord {
    pub id: String,
    pub player_id: String,
    pub party_id: String,
    pub name: String,
    pub xp: u64,
    pub level: u32,
    pub origin_id: i64,
    pub background_id: Option<i64>,
    /// Went through the review page.
    pub accepted: bool,

    pub trait_ids: Vec<i64>,
    /// Final SPECIAL (origin bonus, gifted and training included).
    pub special: Option<Special>,
    pub gifted: Vec<Attribute>,
    /// One entry per rank of Intense Training.
    pub trained: Vec<Attribute>,

    /// `None` until the skill page has been saved.
    pub skill_ranks: Option<SkillSet>,
    pub tags: Vec<(Skill, TagSource)>,
    pub skilled: Vec<SkilledChoice>,

    /// (perk id, ranks taken)
    pub perks: Vec<(i64, u32)>,
    pub flagged: Vec<i64>,
    pub perk_choices: Vec<(i64, String)>,

    pub weapons: Vec<WeaponItem>,
    pub apparel: Vec<OwnedApparel>,
    pub modules: Vec<OwnedModule>,
    pub consumables: Vec<(i64, u32)>,
    pub gear: Vec<(i64, u32)>,
    pub ammo: Vec<(i64, u32)>,
    /// Mods carried, not attached to anything.
    pub weapon_mods: Vec<CarriedMod>,
    pub apparel_mods: Vec<CarriedMod>,
    /// Addictions, by the consumable that caused them.
    pub addictions: Vec<i64>,
    /// Diseases (`diseases.id`), one entry each time one was caught.
    pub diseases: Vec<i64>,
    /// Rare recipes found or taught (`recipes.id`).
    pub recipes: Vec<i64>,
    /// Publications read, by the perk each teaches, and the level they were
    /// at then (8.4.0).
    pub reading: Vec<(i64, u32)>,

    pub caps: i64,
    pub misc: Vec<String>,
    /// common, uncommon, rare
    pub junk: [i64; 3],
    /// What part of the junk is known to be something (5.3.0).
    pub materials: crate::junk::Known,
    /// Their party plays with specific junk. Not the character's own: it's read
    /// from the party.
    pub specific_junk: bool,
    /// What their diseases and active effects say, read with the character.
    pub condition_texts: Vec<String>,
    /// What they took that hasn't worn off. `None` in a file from before 8.0.0,
    /// which says nothing about them: saving that leaves theirs alone.
    pub effects: Option<Vec<NewEffect>>,
    pub notes: String,

    pub luck_points: i64,
    pub current_health: i64,
    pub rad_points: i64,
    pub injuries: [i64; INJURY_SLOTS],
    /// Hunger, thirst and sleep states, their Fatigue, and exposure.
    pub needs: crate::needs::Needs,

    pub version: (i64, i64, i64),
    pub prerelease: Option<(String, i64)>,
}

impl CharacterRecord {
    /// An empty record for a character that has only picked an origin.
    pub fn new(id: String, player_id: String, party_id: String, origin_id: i64) -> CharacterRecord {
        CharacterRecord {
            id,
            player_id,
            party_id,
            name: String::new(),
            xp: 0,
            level: 1,
            origin_id,
            background_id: None,
            accepted: false,
            trait_ids: Vec::new(),
            special: None,
            gifted: Vec::new(),
            trained: Vec::new(),
            skill_ranks: None,
            tags: Vec::new(),
            skilled: Vec::new(),
            perks: Vec::new(),
            flagged: Vec::new(),
            perk_choices: Vec::new(),
            weapons: Vec::new(),
            apparel: Vec::new(),
            modules: Vec::new(),
            consumables: Vec::new(),
            gear: Vec::new(),
            ammo: Vec::new(),
            weapon_mods: Vec::new(),
            apparel_mods: Vec::new(),
            addictions: Vec::new(),
            diseases: Vec::new(),
            recipes: Vec::new(),
            reading: Vec::new(),
            caps: 0,
            misc: Vec::new(),
            junk: [0; 3],
            materials: Default::default(),
            specific_junk: false,
            condition_texts: Vec::new(),
            effects: None,
            notes: String::new(),
            luck_points: 0,
            current_health: 0,
            rad_points: 0,
            injuries: [0; INJURY_SLOTS],
            needs: crate::needs::Needs::default(),
            version: (0, 0, 0),
            prerelease: None,
        }
    }

    pub fn perk_ranks_taken(&self) -> u32 {
        self.perks.iter().map(|(_, n)| *n).sum()
    }
}

/// A current value moved by `delta`, kept between `min` and `max`.
pub fn adjust(current: i64, delta: i64, min: i64, max: i64) -> i64 {
    (current + delta).clamp(min, max.max(min))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_record_is_empty_and_unaccepted() {
        let r = CharacterRecord::new("id".into(), "p".into(), "g".into(), 5);
        assert!(!r.accepted);
        assert_eq!(r.level, 1);
        assert!(r.special.is_none() && r.skill_ranks.is_none());
        assert_eq!(r.perk_ranks_taken(), 0);
        assert_eq!(r.injuries.len(), INJURY_SLOTS);
    }

    #[test]
    fn ranks_taken_add_up() {
        let mut r = CharacterRecord::new("id".into(), "p".into(), "g".into(), 5);
        r.perks = vec![(45, 2), (83, 1), (12, 1)];
        assert_eq!(r.perk_ranks_taken(), 4);
    }

    #[test]
    fn adjusting_stays_in_range() {
        assert_eq!(adjust(3, 1, 0, 5), 4);
        assert_eq!(adjust(5, 1, 0, 5), 5);
        assert_eq!(adjust(0, -1, 0, 5), 0);
        assert_eq!(adjust(2, 100, 0, i64::MAX), 102);
    }
}

impl CharacterRecord {
    /// Junk of a rarity nobody has said the kind of.
    pub fn generic_junk(&self, rarity: usize) -> u32 {
        crate::junk::generic(&self.junk, &self.materials, rarity)
    }

    /// What the junk weighs where each material has its own weight.
    pub fn junk_pounds(&self) -> Option<i32> {
        let generic: u32 = (0..3).map(|r| self.generic_junk(r)).sum();
        self.specific_junk.then(|| crate::junk::pounds(&self.materials) as i32 + generic as i32 * crate::JUNK_WEIGHT)
    }

    /// The perks books have opened to them. Whatever they have, they read the
    /// book for.
    pub fn book_perks(&self) -> HashSet<i64> {
        self.perks.iter().chain(&self.reading).map(|(id, _)| *id).collect()
    }

    /// The same for magazines: what they read at a level before this one is
    /// forgotten.
    pub fn magazine_perks(&self) -> HashSet<i64> {
        let fresh = self.reading.iter().filter(|(_, level)| *level == self.level);
        self.perks.iter().chain(fresh).map(|(id, _)| *id).collect()
    }

    /// Where they stand with something they read.
    pub fn reading_state(&self, perk: &Perk, read_at: u32) -> ReadingState {
        if self.perks.iter().any(|(id, _)| *id == perk.id) {
            ReadingState::Learned
        } else if perk.from_magazine() && read_at != self.level {
            ReadingState::Forgotten
        } else {
            ReadingState::Open
        }
    }

    /// The facts the rules need, as the sheet sees them (current health and
    /// junk included). `None` while the character has no SPECIAL saved.
    /// `perk_name` looks up a perk's name, for "no X perk" limits.
    pub fn facts(&self, perk_name: impl Fn(i64) -> Option<String>) -> Option<crate::facts::CharacterFacts> {
        let special = self.special?;
        Some(crate::facts::CharacterFacts {
            level: self.level,
            origin_id: self.origin_id,
            is_ghoul: self.trait_ids.contains(&crate::ids::traits::GHOUL),
            trait_ids: self.trait_ids.clone(),
            special,
            perk_ranks: self.perks.iter().map(|(k, v)| (*k, *v)).collect(),
            taken_perk_names: self.perks.iter().filter_map(|(id, _)| perk_name(*id)).collect(),
            has_companion: false,
            current_health: Some(self.current_health.clamp(0, i32::MAX as i64) as i32),
            junk: self.junk.iter().map(|j| (*j).max(0) as u32).sum(),
            junk_pounds: self.junk_pounds(),
            book_perks_unlocked: self.book_perks(),
            magazine_perks_unlocked: self.magazine_perks(),
            conditions: crate::needs::condition_mods(&self.needs, &self.condition_texts.iter().map(String::as_str).collect::<Vec<_>>()),
            rads: self.rad_points.clamp(0, i32::MAX as i64) as i32,
            // (what they wear and carry says the rest: `ItemDetails::geared`)
            power_armor: false,
            encumbered: false,
            full_set: false,
        })
    }

    /// The skill plan restored from what is saved.
    pub fn plan(&self) -> Option<crate::skill_plan::SkillPlan> {
        let special = self.special?;
        let mut plan = crate::skill_plan::SkillPlan::new(
            self.level,
            &self.trait_ids,
            special[crate::attribute::Attribute::Intelligence],
        );
        if let Some(ranks) = &self.skill_ranks {
            plan.restore(ranks, &self.tags, &self.skilled);
        }
        Some(plan)
    }
}
