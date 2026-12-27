//! A finished character made again as a second one (8.0.3 in the app, 8.6.0 on
//! the web): what of the first one goes along.

use crate::level_change::origin_kind;
use crate::skills::{skill_points_total, TagSource};
use crate::special::SpecialDraft;
use crate::{ids, perk_kind, Attribute, CharacterRecord, PerkKind, Skill, SkillPlan, SkillSet};

/// The first one's SPECIAL, as it was handed out.
pub fn special_of(old: &CharacterRecord) -> Option<SpecialDraft> {
    let gifted = old.trait_ids.contains(&ids::traits::GIFTED);
    SpecialDraft::restored(origin_kind(old), gifted, old.special.as_ref()?, &old.gifted, &old.trained)
}

/// Skill ranks from going up in level, on top of a new character's; fewer when
/// the new one is of a lower level.
pub fn extra_ranks(old: &CharacterRecord, level: u32) -> i32 {
    let extra = match (&old.special, &old.skill_ranks) {
        (Some(s), Some(ranks)) => (ranks.total() - skill_points_total(s[Attribute::Intelligence])).max(0),
        _ => 0,
    };
    (extra - old.level.saturating_sub(level) as i32).max(0)
}

/// Puts the first one's skills and perks in an empty `plan`, and training in
/// `special`, as far as those allow. The perks, with their ranks.
pub fn carry_over(old: &CharacterRecord, special: &mut SpecialDraft, plan: &mut SkillPlan) -> Vec<(i64, u32)> {
    let Some(ranks) = &old.skill_ranks else { return Vec::new() };
    let mut before = SkillPlan::new(old.level, &old.trait_ids, 0);
    before.restore(ranks, &old.tags, &old.skilled);
    let mut wanted = SkillSet::new();
    Skill::ALL.into_iter().for_each(|s| wanted[s] = before.effective(s));
    type Tags<'a> = Vec<&'a (Skill, TagSource)>;
    let (perk_tags, tags): (Tags, Tags) = old.tags.iter().partition(|(_, from)| matches!(from, TagSource::Perk(_)));
    plan.suggest(&SkillSet::new(), &tags.iter().map(|t| t.0).collect::<Vec<_>>());
    let mut taken = Vec::new();
    for (id, rank) in &old.perks {
        let n = match perk_kind(*id) {
            PerkKind::Plain => *rank,
            PerkKind::IntenseTraining => old.trained.iter().filter(|a| special.add_training(**a)).count() as u32,
            PerkKind::Tag => perk_tags.iter().filter(|t| plan.add_perk_tag(t.0).is_ok()).count() as u32,
            PerkKind::Skilled => old.skilled.iter().filter(|c| plan.add_skilled(**c).is_ok()).count() as u32,
            PerkKind::Either(..) => if old.perk_choices.iter().any(|(p, _)| p == id) { *rank } else { 0 },
        };
        if n > 0 {
            taken.push((*id, n));
        }
    }
    if let Some(s) = special.final_special() {
        plan.set_intelligence(s[Attribute::Intelligence]);
    }
    plan.suggest(&wanted, &[]);
    taken
}

/// Hands over what creation doesn't ask about, and with `carry` also what they
/// carry, instead of the background's equipment.
pub fn hand_over(old: &CharacterRecord, new: &mut CharacterRecord, carry: bool) {
    new.notes = old.notes.clone();
    new.recipes = old.recipes.clone();
    new.reading = old.reading.clone();
    if new.level == old.level {
        new.xp = old.xp;
    }
    if !carry {
        return;
    }
    new.weapons = old.weapons.clone();
    new.weapon_mods = old.weapon_mods.clone();
    new.apparel_mods = old.apparel_mods.clone();
    new.consumables = old.consumables.clone();
    new.gear = old.gear.clone();
    new.ammo = old.ammo.clone();
    new.caps = old.caps;
    new.misc = old.misc.clone();
    new.junk = old.junk;
    new.materials = old.materials.clone();
    let suggested = std::mem::replace(&mut new.apparel, old.apparel.clone());
    new.modules = old.modules.clone();
    // another kind of body wears other things: what was chosen for it
    if origin_kind(old) != origin_kind(new) {
        new.apparel.iter_mut().for_each(|a| a.equipped = false);
        new.modules.iter_mut().for_each(|m| m.equipped = false);
        for worn in suggested.iter().filter(|a| a.equipped) {
            if let Some(a) = new.apparel.iter_mut().find(|a| a.apparel_id == worn.apparel_id && !a.equipped && a.on_frame.is_none()) {
                a.equipped = true;
            }
        }
    }
}
