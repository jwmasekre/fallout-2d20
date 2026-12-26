//! Skills: governing attributes, tag slots, per-skill maximums, point pool.

use std::ops::{Index, IndexMut};

use crate::attribute::Attribute;
use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum Skill {
    Athletics,
    Barter,
    BigGuns,
    EnergyWeapons,
    Explosives,
    Lockpick,
    Medicine,
    MeleeWeapons,
    Pilot,
    Repair,
    Science,
    SmallGuns,
    Sneak,
    Speech,
    Survival,
    Throwing,
    Unarmed,
}

impl Skill {
    pub const ALL: [Skill; 17] = [
        Skill::Athletics,
        Skill::Barter,
        Skill::BigGuns,
        Skill::EnergyWeapons,
        Skill::Explosives,
        Skill::Lockpick,
        Skill::Medicine,
        Skill::MeleeWeapons,
        Skill::Pilot,
        Skill::Repair,
        Skill::Science,
        Skill::SmallGuns,
        Skill::Sneak,
        Skill::Speech,
        Skill::Survival,
        Skill::Throwing,
        Skill::Unarmed,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// The id used by the `skills` table (1-based, alphabetical).
    pub fn id(self) -> i64 {
        self as i64 + 1
    }

    /// The skill with this name, ignoring case ("Explosives", "small guns").
    pub fn from_name(name: &str) -> Option<Skill> {
        let name = name.trim();
        Skill::ALL.iter().copied().find(|s| s.name().eq_ignore_ascii_case(name))
    }

    pub fn from_id(id: i64) -> Option<Skill> {
        if (1..=17).contains(&id) {
            Some(Skill::ALL[(id - 1) as usize])
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Skill::Athletics => "Athletics",
            Skill::Barter => "Barter",
            Skill::BigGuns => "Big Guns",
            Skill::EnergyWeapons => "Energy Weapons",
            Skill::Explosives => "Explosives",
            Skill::Lockpick => "Lockpick",
            Skill::Medicine => "Medicine",
            Skill::MeleeWeapons => "Melee Weapons",
            Skill::Pilot => "Pilot",
            Skill::Repair => "Repair",
            Skill::Science => "Science",
            Skill::SmallGuns => "Small Guns",
            Skill::Sneak => "Sneak",
            Skill::Speech => "Speech",
            Skill::Survival => "Survival",
            Skill::Throwing => "Throwing",
            Skill::Unarmed => "Unarmed",
        }
    }

    /// The attribute whose value is added to the skill for target numbers
    /// (matches `skills.special` in the db).
    pub fn attribute(self) -> Attribute {
        match self {
            Skill::Athletics | Skill::MeleeWeapons | Skill::Unarmed => Attribute::Strength,
            Skill::EnergyWeapons | Skill::Explosives | Skill::Lockpick | Skill::Pilot => {
                Attribute::Perception
            }
            Skill::BigGuns | Skill::Survival => Attribute::Endurance,
            Skill::Barter | Skill::Speech => Attribute::Charisma,
            Skill::Medicine | Skill::Repair | Skill::Science => Attribute::Intelligence,
            Skill::SmallGuns | Skill::Sneak | Skill::Throwing => Attribute::Agility,
        }
    }
}

/// One number per skill (ranks, bonuses, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkillSet {
    values: [i32; 17],
}

impl SkillSet {
    pub fn new() -> Self {
        SkillSet::default()
    }

    pub fn total(&self) -> i32 {
        self.values.iter().sum()
    }

    pub fn iter(&self) -> impl Iterator<Item = (Skill, i32)> + '_ {
        Skill::ALL.iter().map(move |s| (*s, self.values[s.index()]))
    }
}

impl Index<Skill> for SkillSet {
    type Output = i32;
    fn index(&self, skill: Skill) -> &i32 {
        &self.values[skill.index()]
    }
}

impl IndexMut<Skill> for SkillSet {
    fn index_mut(&mut self, skill: Skill) -> &mut i32 {
        &mut self.values[skill.index()]
    }
}

// ---------------------------------------------------------------- tags

/// Tagged skills get +2 on their final value.
pub const TAG_BONUS: i32 = 2;
/// Every character starts with this many free tag skills.
pub const BASE_TAGS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSource {
    Base,
    Trait(i64),
    Perk(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagChoices {
    Any,
    OneOf(&'static [Skill]),
    Fixed(Skill),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagSlot {
    pub source: TagSource,
    pub choices: TagChoices,
}

const SOCIAL_AND_TECH: &[Skill] = &[
    Skill::Speech,
    Skill::Medicine,
    Skill::Repair,
    Skill::Science,
    Skill::Barter,
];
const CHAIN_SKILLS: &[Skill] = &[Skill::EnergyWeapons, Skill::Science, Skill::Repair];
const UNITED_SKILLS: &[Skill] = &[Skill::EnergyWeapons, Skill::SmallGuns];

/// Tag slots for a new character, trait slots first (the player must fill
/// those before the three base slots), then `perk_tag_ranks` slots from the
/// Tag! perk.
pub fn tag_slots(trait_ids: &[i64], perk_tag_ranks: u32) -> Vec<TagSlot> {
    let mut slots = Vec::new();
    for t in trait_ids {
        let trait_slot = |choices: TagChoices| TagSlot {
            source: TagSource::Trait(*t),
            choices,
        };
        match *t {
            ids::traits::EDUCATED | ids::traits::VAULT_KID | ids::traits::MORE_THAN_HUMAN => {
                slots.push(trait_slot(TagChoices::Any));
            }
            ids::traits::GOOD_NATURED => {
                slots.push(trait_slot(TagChoices::OneOf(SOCIAL_AND_TECH)));
                slots.push(trait_slot(TagChoices::OneOf(SOCIAL_AND_TECH)));
            }
            ids::traits::CHAIN_THAT_BINDS | ids::traits::CHAIN_THAT_BREAKS => {
                slots.push(trait_slot(TagChoices::OneOf(CHAIN_SKILLS)));
            }
            ids::traits::UNITED_WE_STAND => {
                slots.push(trait_slot(TagChoices::OneOf(UNITED_SKILLS)));
            }
            ids::traits::GHOUL => {
                slots.push(trait_slot(TagChoices::Fixed(Skill::Survival)));
            }
            _ => {}
        }
    }
    for _ in 0..BASE_TAGS {
        slots.push(TagSlot {
            source: TagSource::Base,
            choices: TagChoices::Any,
        });
    }
    for _ in 0..perk_tag_ranks {
        slots.push(TagSlot {
            source: TagSource::Perk(ids::perk::TAG),
            choices: TagChoices::Any,
        });
    }
    slots
}

/// Skills a character may never tag.
pub fn forbidden_tags(trait_ids: &[i64]) -> Vec<Skill> {
    let mut out = Vec::new();
    if trait_ids.contains(&ids::traits::NOMAD) {
        out.push(Skill::Science);
    }
    out
}

/// May `skill` go into `slot`, given what is already tagged?
pub fn slot_accepts(slot: &TagSlot, skill: Skill, already_tagged: &[Skill], forbidden: &[Skill]) -> bool {
    if already_tagged.contains(&skill) || forbidden.contains(&skill) {
        return false;
    }
    match slot.choices {
        TagChoices::Any => true,
        TagChoices::OneOf(list) => list.contains(&skill),
        TagChoices::Fixed(only) => only == skill,
    }
}

// ------------------------------------------------------------- maximums

/// Highest rank any skill can reach at this level: level clamped to 3..=6.
pub fn level_skill_cap(level: u32) -> i32 {
    (level as i32).clamp(3, 6)
}

/// Maximum for one skill, including trait restrictions. The maximum is
/// compared against the final value (ranks + tag bonus + bonuses).
pub fn skill_max(level: u32, trait_ids: &[i64], skill: Skill) -> i32 {
    let mut max = level_skill_cap(level);
    let capped_at_four = trait_ids.contains(&ids::traits::FORCED_EVOLUTION)
        || trait_ids.contains(&ids::traits::STEALTH_BOY_ADDICT)
        || (trait_ids.contains(&ids::traits::GOOD_NATURED) && !SOCIAL_AND_TECH.contains(&skill));
    if capped_at_four {
        max = max.min(4);
    }
    max
}

// --------------------------------------------------------------- points

/// Skill points to hand out at creation: 9 plus Intelligence.
pub fn skill_points_total(intelligence: i32) -> i32 {
    (9 + intelligence).max(0)
}

/// Final skill value shown on the sheet.
pub fn effective_rank(base_ranks: i32, tagged: bool, bonus_ranks: i32) -> i32 {
    base_ranks + bonus_ranks + if tagged { TAG_BONUS } else { 0 }
}

/// Target number for a skill test: governing attribute + skill value.
pub fn target_number(attribute_value: i32, effective_rank: i32) -> i32 {
    attribute_value + effective_rank
}

/// Tagging a skill whose ranks are already high can push it over its max.
/// This returns how many base ranks must be taken back (and refunded to the
/// pool) so that `base + 2 <= max`.
pub fn tag_overflow(base_ranks: i32, max: i32) -> i32 {
    (base_ranks + TAG_BONUS - max).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::traits::*;

    #[test]
    fn skill_ids_and_attributes_match_the_db() {
        assert_eq!(Skill::BigGuns.id(), 3);
        assert_eq!(Skill::from_id(17), Some(Skill::Unarmed));
        assert_eq!(Skill::SmallGuns.attribute(), Attribute::Agility);
        assert_eq!(Skill::Survival.attribute(), Attribute::Endurance);
        assert_eq!(Skill::Pilot.attribute(), Attribute::Perception);
        assert_eq!(Skill::Barter.attribute(), Attribute::Charisma);
    }

    #[test]
    fn caps_follow_level() {
        assert_eq!(level_skill_cap(1), 3);
        assert_eq!(level_skill_cap(4), 4);
        assert_eq!(level_skill_cap(20), 6);
    }

    #[test]
    fn trait_caps() {
        assert_eq!(skill_max(10, &[FORCED_EVOLUTION], Skill::Speech), 4);
        assert_eq!(skill_max(10, &[GOOD_NATURED], Skill::Speech), 6);
        assert_eq!(skill_max(10, &[GOOD_NATURED], Skill::SmallGuns), 4);
        assert_eq!(skill_max(2, &[GOOD_NATURED], Skill::SmallGuns), 3);
        assert_eq!(skill_max(5, &[], Skill::Sneak), 5);
    }

    #[test]
    fn plain_character_has_three_tags() {
        let slots = tag_slots(&[], 0);
        assert_eq!(slots.len(), 3);
        assert!(slots.iter().all(|s| s.source == TagSource::Base));
    }

    #[test]
    fn trait_tag_slots_come_first() {
        let slots = tag_slots(&[GOOD_NATURED, EDUCATED], 0);
        assert_eq!(slots.len(), 3 + 2 + 1);
        assert_eq!(slots[0].source, TagSource::Trait(GOOD_NATURED));
        assert_eq!(slots[2].source, TagSource::Trait(EDUCATED));
        assert_eq!(slots[3].source, TagSource::Base);
    }

    #[test]
    fn ghoul_gets_a_fixed_survival_tag() {
        let slots = tag_slots(&[GHOUL], 0);
        assert_eq!(slots[0].choices, TagChoices::Fixed(Skill::Survival));
    }

    #[test]
    fn slot_acceptance() {
        let slots = tag_slots(&[CHAIN_THAT_BINDS], 0);
        let slot = slots[0];
        assert!(slot_accepts(&slot, Skill::Science, &[], &[]));
        assert!(!slot_accepts(&slot, Skill::Sneak, &[], &[]));
        assert!(!slot_accepts(&slot, Skill::Science, &[Skill::Science], &[]));
        let any = TagSlot { source: TagSource::Base, choices: TagChoices::Any };
        let forbidden = forbidden_tags(&[NOMAD]);
        assert!(!slot_accepts(&any, Skill::Science, &[], &forbidden));
        assert!(slot_accepts(&any, Skill::Sneak, &[], &forbidden));
    }

    #[test]
    fn point_pool_and_overflow() {
        assert_eq!(skill_points_total(6), 15);
        assert_eq!(effective_rank(3, true, 1), 6);
        assert_eq!(target_number(7, 4), 11);
        // base 3 is the max; tagging pushes to 5, so 2 ranks come back
        assert_eq!(tag_overflow(3, 3), 2);
        assert_eq!(tag_overflow(1, 3), 0);
        assert_eq!(tag_overflow(2, 3), 1);
    }
}
