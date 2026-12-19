//! Going up (and back down) a level: what the player may choose.
//!
//! A level adds one skill rank and one perk (more with the "Perk" trait).
//! These checks only look at requirements and limits; perks that need a
//! decision of their own (Intense Training, Skilled, Tag!, the either/or
//! perks) are given their options by the caller.

use std::collections::HashSet;

use crate::derived::perk_slots;
use crate::facts::CharacterFacts;
use crate::perks::{check_take, invalid_taken, Perk};
use crate::skill_plan::SkillPlan;
use crate::skills::Skill;

/// Perk ranks still to be chosen at `level`.
pub fn perks_owed(level: u32, trait_ids: &[i64], taken: u32) -> u32 {
    perk_slots(level, trait_ids).saturating_sub(taken)
}

/// Skills that can take one more rank. `plan` is built for the new level.
pub fn raisable_skills(plan: &SkillPlan) -> Vec<Skill> {
    Skill::ALL
        .into_iter()
        .filter(|s| plan.base(*s) < plan.max_base(*s))
        .collect()
}

/// Perks that can be taken now: nothing in the way. `facts` is the character at the new level with the perks picked so
/// far already counted.
pub fn takeable_perks(perks: &[Perk], facts: &CharacterFacts, books: &HashSet<i64>) -> Vec<i64> {
    perks
        .iter()
        .filter(|p| check_take(p, facts, books).is_empty())
        .map(|p| p.id)
        .collect()
}

/// Skills that can lose a rank when dropping a level. `plan` is built for the
/// lower level, so every skill must still fit under that level's maximum.
pub fn lowerable_skills(plan: &SkillPlan) -> Vec<Skill> {
    Skill::ALL
        .into_iter()
        .filter(|candidate| plan.base(*candidate) > 0)
        .filter(|candidate| {
            Skill::ALL.into_iter().all(|s| {
                let value = plan.effective(s) - if s == *candidate { 1 } else { 0 };
                value <= plan.max_for(s)
            })
        })
        .collect()
}

/// Perks that can lose a rank when dropping a level. `facts` is the
/// character at the lower level; what is left must still qualify.
pub fn droppable_perks(perks: &[Perk], facts: &CharacterFacts, books: &HashSet<i64>) -> Vec<i64> {
    perks
        .iter()
        .filter(|p| facts.perk_rank(p.id) > 0)
        .filter(|p| {
            let mut probe = facts.clone();
            let rank = probe.perk_rank(p.id);
            probe.perk_ranks.insert(p.id, rank - 1);
            invalid_taken(perks, &probe, books).is_empty()
        })
        .map(|p| p.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::SkillSet;

    fn perk(id: i64, ranks: u32, level_req: u32) -> Perk {
        Perk {
            id,
            name: format!("perk {id}"),
            description: String::new(),
            ranks,
            rank_range: 2,
            level_req,
            requirements: Vec::new(),
            limits: Vec::new(),
            sourcebook_id: 1,
        }
    }

    fn facts(level: u32) -> CharacterFacts {
        CharacterFacts { level, ..CharacterFacts::default() }
    }

    #[test]
    fn owed_perks_follow_the_level() {
        assert_eq!(perks_owed(3, &[], 2), 1);
        assert_eq!(perks_owed(3, &[], 3), 0);
        assert_eq!(perks_owed(3, &[crate::ids::traits::EXTRA_PERK], 3), 1);
        assert_eq!(perks_owed(2, &[], 5), 0);
    }

    #[test]
    fn a_skill_at_its_maximum_cannot_be_raised() {
        let mut plan = SkillPlan::new(1, &[], 6);
        for _ in 0..3 {
            assert!(plan.increase(Skill::Barter));
        }
        assert!(!raisable_skills(&plan).contains(&Skill::Barter));
        assert!(raisable_skills(&plan).contains(&Skill::Sneak));
        // the same ranks at level 4 leave room again
        let mut ranks = SkillSet::new();
        ranks[Skill::Barter] = 3;
        let mut higher = SkillPlan::new(4, &[], 6);
        higher.restore(&ranks, &[], &[]);
        assert!(raisable_skills(&higher).contains(&Skill::Barter));
    }

    #[test]
    fn perks_are_offered_only_when_nothing_is_in_the_way() {
        let perks = vec![perk(900, 1, 1), perk(901, 1, 5), perk(902, 2, 1)];
        let books: HashSet<i64> = [1].into_iter().collect();
        let mut f = facts(3);
        assert_eq!(takeable_perks(&perks, &f, &books), vec![900, 902]);
        f.perk_ranks.insert(900, 1);
        assert_eq!(takeable_perks(&perks, &f, &books), vec![902]);
        // book switched off
        assert!(takeable_perks(&perks, &f, &HashSet::new()).is_empty());
    }

    #[test]
    fn going_down_needs_every_skill_to_fit_the_lower_maximum() {
        let mut ranks = SkillSet::new();
        ranks[Skill::Barter] = 4;
        let mut plan = SkillPlan::new(3, &[], 6); // maximum 3
        plan.restore(&ranks, &[], &[]);
        assert_eq!(lowerable_skills(&plan), vec![Skill::Barter]);
        ranks[Skill::Sneak] = 4;
        plan.restore(&ranks, &[], &[]);
        assert!(lowerable_skills(&plan).is_empty(), "two skills too high, one rank cannot fix both");
    }

    #[test]
    fn a_perk_that_others_depend_on_level_for_cannot_be_dropped_below_its_rank_level() {
        // rank 2 of perk 902 needs level 3 (1 + rank_range 2)
        let perks = vec![perk(902, 2, 1)];
        let books: HashSet<i64> = [1].into_iter().collect();
        let mut f = facts(2);
        f.perk_ranks.insert(902, 2);
        // at level 2 rank 2 is already invalid; dropping one rank fixes it
        assert_eq!(droppable_perks(&perks, &f, &books), vec![902]);
        let mut ok = facts(3);
        ok.perk_ranks.insert(902, 2);
        assert_eq!(droppable_perks(&perks, &ok, &books), vec![902]);
    }
}
