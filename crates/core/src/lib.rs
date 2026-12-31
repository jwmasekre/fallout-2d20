//! `fallout_core` - the rules engine for the 2d20 Fallout character creator.
//!
//! This crate has no UI and no database dependency. The db layer loads rows
//! and hands plain values to these functions; the GUI/TUI call them to decide
//! what is allowed, what the numbers are, and what a screen should show.

pub mod again;
pub mod attack;
pub mod attribute;
pub mod books;
pub mod camp;
pub mod campaign;
pub mod choices;
pub mod clinic;
pub mod combat;
pub mod companion;
pub mod consumables;
pub mod creation;
pub mod derived;
pub mod dice;
pub mod crafting;
pub mod dice_pool;
pub mod store;
pub mod trade;
pub mod custom_tables;
pub mod encounter_tables;
pub mod equipment;
pub mod exposure;
pub mod facts;
pub mod ids;
pub mod inventory;
pub mod gambling;
pub mod hazards;
pub mod journey;
pub mod junk;
pub mod leavings;
pub mod recipe_junk;
pub mod level_change;
pub mod levelup;
pub mod loot;
pub mod mining;
pub mod mod_slots;
pub mod needs;
pub mod npc_rules;
pub mod options;
pub mod origin_traits;
pub mod perk_effects;
pub mod perk_filter;
pub mod record;
pub mod rewards;
pub mod rules;
pub mod perks;
pub mod scavenging;
pub mod faction;
pub mod settlement;
pub mod skill_plan;
pub mod skills;
pub mod special;
pub mod text;
pub mod vehicle;
pub mod weapon_mods;
pub mod weather;

pub use attribute::{Attribute, Special};
pub use consumables::{
    addiction_cure, addiction_result, addiction_rules, combat_face_is_effect, is_alcoholic, AddictionCure, AddictionRules, combat_face_label, duration_label, roll_addiction, after_healing, for_perks, irradiated, use_consumable, AddictionRoll,
    ConsumableInfo, NewEffect, UseOutcome,
};
pub use choices::{resolve_choices, ChoiceGroup, ChoiceItem, ChoiceOption, ChoiceRow, ItemKind, ResolvedChoices};
pub use creation::{origin_enabled, OriginDraft};
pub use dice::{parse_quantity, roll_combat_dice, roll_d20s, roll_quantity, Quantity, Rng};
pub use inventory::{Inventory, WeaponItem};
pub use level_change::{attribute_options, may_change_level, origin_kind, Detail, LevelChange, LevelCtx, Pick, Working};
pub use levelup::{droppable_perks, lowerable_skills, perks_owed, raisable_skills, takeable_perks};
pub use mod_slots::{attached_in_slot, build_slots, carried_for_slot, closed_slots, weapon_added_by, CarriedMod, SlotOptions};
pub use needs::{Climate, condition_mods, fatigue_hp_loss, ConditionMods, Need, Needs};
pub use loot::{Found, LootRow, LootTable, LootTables, RollTable, Rolled};
pub use derived::{derive, DamageResistance, DerivedStats};
pub use equipment::{best_loadout, can_equip, loadout_of, ApparelKind, ApparelPiece, EquipBlock, Loadout, Resistance, can_wear_power_armor};
pub use facts::{CharacterFacts, Limb, OriginKind, RobotType};
pub use origin_traits::{trait_options, trait_options_for, OriginTraitRow, TraitOptions, TraitSelectionError};
pub use perk_effects::{
    adrenaline_active, apply_to_effects, apply_to_qualities, defenses, effective_facts, junk_weight, situational, worn_armor_weight,
    nerd_rage_active, weapon_bonus, weapon_perks, Defenses, WeaponBonus, WeaponInfo, WeaponPerk, JUNK_WEIGHT,
};
pub use perk_filter::PerkFilter;
pub use text::fix_newlines;
pub use weapon_mods::{against, apply_mod, parse_mod_effect, show_with_value, EffectNames, ModEffect, WeaponStats, legendary_mod_effects};
pub use record::{adjust, CharacterRecord, OwnedApparel, OwnedModule, ReadingState, INJURY_SLOTS};
pub use perks::{check_take, invalid_taken, perk_kind, render_description, Blocker, Limit, Perk, PerkKind, PerkRow, Requirement};
pub use skill_plan::{PlanError, SkillPlan, SkilledChoice};
pub use skills::{Skill, SkillSet, TagSource};
pub use special::{final_special, final_value, AttributeLimits, SpecialAssignment, SpecialMode, SpecialModifiers};
