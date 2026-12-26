//! The skill assignment page's state and rules: tag slots, base ranks, the
//! point pool and the per-skill maximums.

use crate::skills::{
    effective_rank, skill_max, skill_points_total, slot_accepts, tag_overflow, tag_slots,
    forbidden_tags, Skill, SkillSet, TagChoices, TagSlot, TagSource, TAG_BONUS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    NoSuchSlot,
    /// Trait tag slots must be filled before the others.
    SlotLocked,
    /// The slot is forced by a trait (the ghoul's survival tag).
    FixedSlot,
    /// Not allowed in this slot: already tagged, forbidden, or outside the
    /// slot's list.
    NotAllowed,
}

/// One use of the Skilled perk: +2 ranks in one skill, or +1 in each of two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum SkilledChoice {
    One(Skill),
    Two(Skill, Skill),
}

impl SkilledChoice {
    /// "+2 Sneak"
    pub fn label(self) -> String {
        self.parts().iter().map(|(s, n)| format!("+{n} {}", s.name())).collect::<Vec<_>>().join(", ")
    }

    /// (skill, ranks added) pairs.
    pub fn parts(self) -> Vec<(Skill, i32)> {
        match self {
            SkilledChoice::One(a) => vec![(a, 2)],
            SkilledChoice::Two(a, b) => vec![(a, 1), (b, 1)],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPlan {
    level: u32,
    trait_ids: Vec<i64>,
    slots: Vec<TagSlot>,
    tags: Vec<Option<Skill>>,
    /// Ranks bought with points (the tag bonus is not included).
    ranks: SkillSet,
    points_total: i32,
    /// Part of the total that isn't from Intelligence.
    extra: i32,
    forbidden: Vec<Skill>,
    /// Extra tag slots from the Tag! perk.
    perk_tags: u32,
    skilled: Vec<SkilledChoice>,
}

impl SkillPlan {
    /// `intelligence` is the final INT from the SPECIAL page.
    pub fn new(level: u32, trait_ids: &[i64], intelligence: i32) -> SkillPlan {
        let slots = tag_slots(trait_ids, 0);
        let tags = slots
            .iter()
            .map(|slot| match slot.choices {
                TagChoices::Fixed(skill) => Some(skill),
                _ => None,
            })
            .collect();
        SkillPlan {
            level,
            trait_ids: trait_ids.to_vec(),
            slots,
            tags,
            ranks: SkillSet::new(),
            points_total: skill_points_total(intelligence),
            extra: 0,
            forbidden: forbidden_tags(trait_ids),
            perk_tags: 0,
            skilled: Vec::new(),
        }
    }

    /// Was this plan built for this level and these traits? If not, it must
    /// be rebuilt. (Intelligence is not part of this: see [`set_intelligence`].)
    ///
    /// [`set_intelligence`]: SkillPlan::set_intelligence
    pub fn matches(&self, level: u32, trait_ids: &[i64]) -> bool {
        self.level == level && self.trait_ids.as_slice() == trait_ids
    }

    /// Intelligence changed (Intense Training, or going back to SPECIAL). The
    /// pool resizes; if fewer points are left than are spent, remaining goes
    /// negative and the player must take ranks back.
    pub fn set_intelligence(&mut self, intelligence: i32) {
        self.points_total = skill_points_total(intelligence) + self.extra;
    }

    /// Ranks on top of the pool: a character who is made again keeps the ones
    /// from going up in level (8.0.3).
    pub fn set_extra(&mut self, extra: i32) {
        self.points_total += extra - self.extra;
        self.extra = extra;
    }

    /// Is the pool the one for this Intelligence?
    pub fn pool_is_for(&self, intelligence: i32) -> bool {
        self.points_total == skill_points_total(intelligence) + self.extra
    }

    // ---- tags

    pub fn slots(&self) -> &[TagSlot] {
        &self.slots
    }

    pub fn tag(&self, slot: usize) -> Option<Skill> {
        self.tags.get(slot).copied().flatten()
    }

    pub fn is_tagged(&self, skill: Skill) -> bool {
        self.tags.contains(&Some(skill))
    }

    fn trait_slots_filled(&self) -> bool {
        self.slots
            .iter()
            .zip(&self.tags)
            .filter(|(slot, _)| matches!(slot.source, TagSource::Trait(_)))
            .all(|(_, tag)| tag.is_some())
    }

    /// Base slots (and perk slots) wait until every trait slot is filled.
    pub fn slot_locked(&self, slot: usize) -> bool {
        match self.slots.get(slot) {
            Some(s) => !matches!(s.source, TagSource::Trait(_)) && !self.trait_slots_filled(),
            None => true,
        }
    }

    pub fn slot_is_fixed(&self, slot: usize) -> bool {
        matches!(
            self.slots.get(slot).map(|s| s.choices),
            Some(TagChoices::Fixed(_))
        )
    }

    /// Skills this slot could take right now (its own current tag included).
    pub fn slot_options(&self, slot: usize) -> Vec<Skill> {
        let Some(s) = self.slots.get(slot) else {
            return Vec::new();
        };
        let others: Vec<Skill> = self
            .tags
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != slot)
            .filter_map(|(_, t)| *t)
            .collect();
        Skill::ALL
            .iter()
            .copied()
            .filter(|skill| slot_accepts(s, *skill, &others, &self.forbidden))
            .filter(|skill| self.skilled_bonus(*skill) + TAG_BONUS <= self.max_for(*skill))
            .collect()
    }

    /// Tags `skill` in `slot` (or clears it with `None`). Returns how many
    /// ranks were taken back (and refunded) because the +2 would have pushed
    /// the skill over its maximum.
    pub fn set_tag(&mut self, slot: usize, skill: Option<Skill>) -> Result<i32, PlanError> {
        if slot >= self.slots.len() {
            return Err(PlanError::NoSuchSlot);
        }
        if self.slot_is_fixed(slot) {
            return Err(PlanError::FixedSlot);
        }
        let Some(skill) = skill else {
            self.tags[slot] = None;
            return Ok(0);
        };
        if self.slot_locked(slot) {
            return Err(PlanError::SlotLocked);
        }
        if !self.slot_options(slot).contains(&skill) {
            return Err(PlanError::NotAllowed);
        }
        self.tags[slot] = Some(skill);
        let overflow = tag_overflow(self.ranks[skill] + self.skilled_bonus(skill), self.max_for(skill));
        let taken_back = overflow.min(self.ranks[skill]);
        self.ranks[skill] -= taken_back;
        Ok(taken_back)
    }

    /// Each tagged skill with the kind of slot that tagged it.
    pub fn tagged(&self) -> Vec<(Skill, TagSource)> {
        self.slots
            .iter()
            .zip(&self.tags)
            .filter_map(|(slot, tag)| tag.map(|skill| (skill, slot.source)))
            .collect()
    }

    // ---- ranks

    pub fn ranks(&self) -> &SkillSet {
        &self.ranks
    }

    pub fn base(&self, skill: Skill) -> i32 {
        self.ranks[skill]
    }

    /// Highest final value (ranks + tag bonus) the skill may reach.
    pub fn max_for(&self, skill: Skill) -> i32 {
        skill_max(self.level, &self.trait_ids, skill)
    }

    /// Highest number of bought ranks: the maximum minus the tag bonus and
    /// any Skilled ranks.
    pub fn max_base(&self, skill: Skill) -> i32 {
        let tag = if self.is_tagged(skill) { TAG_BONUS } else { 0 };
        (self.max_for(skill) - tag - self.skilled_bonus(skill)).max(0)
    }

    pub fn effective(&self, skill: Skill) -> i32 {
        effective_rank(self.ranks[skill], self.is_tagged(skill), self.skilled_bonus(skill))
    }

    pub fn points_total(&self) -> i32 {
        self.points_total
    }

    pub fn points_remaining(&self) -> i32 {
        self.points_total - self.ranks.total()
    }

    pub fn can_increase(&self, skill: Skill) -> bool {
        self.points_remaining() > 0 && self.ranks[skill] < self.max_base(skill)
    }

    pub fn can_decrease(&self, skill: Skill) -> bool {
        self.ranks[skill] > 0
    }

    pub fn increase(&mut self, skill: Skill) -> bool {
        if self.can_increase(skill) {
            self.ranks[skill] += 1;
            true
        } else {
            false
        }
    }

    pub fn decrease(&mut self, skill: Skill) -> bool {
        if self.can_decrease(skill) {
            self.ranks[skill] -= 1;
            true
        } else {
            false
        }
    }

    /// Tags and ranks as near as this plan allows to someone else's final
    /// ranks (an npc's). Tags first, then points, always where most is
    /// missing; what's left over stays to spend.
    pub fn suggest(&mut self, ranks: &SkillSet, tagged: &[Skill]) {
        let mut tags: Vec<Skill> = tagged.to_vec();
        tags.sort_by_key(|s| std::cmp::Reverse(ranks[*s]));
        // twice: the trait slots open the others
        for _ in 0..2 {
            for slot in 0..self.slots.len() {
                if self.tag(slot).is_some() || self.slot_locked(slot) {
                    continue;
                }
                let options = self.slot_options(slot);
                if let Some(s) = tags.iter().copied().find(|s| options.contains(s)) {
                    let _ = self.set_tag(slot, Some(s));
                }
            }
        }
        while let Some(s) = Skill::ALL
            .into_iter()
            .filter(|s| self.can_increase(*s) && self.effective(*s) < ranks[*s])
            .max_by_key(|s| (ranks[*s] - self.effective(*s), ranks[*s]))
        {
            self.increase(s);
        }
    }

    // ---- Tag! perk

    pub fn perk_tag_count(&self) -> u32 {
        self.perk_tags
    }

    /// Same slots, with `perk_tags` perk slots at the end. Tags already
    /// chosen keep their positions.
    fn rebuild_slots(&mut self, perk_tags: u32) {
        let slots = tag_slots(&self.trait_ids, perk_tags);
        let tags = slots
            .iter()
            .enumerate()
            .map(|(i, slot)| match slot.choices {
                TagChoices::Fixed(skill) => Some(skill),
                _ => self.tags.get(i).copied().flatten(),
            })
            .collect();
        self.slots = slots;
        self.tags = tags;
        self.perk_tags = perk_tags;
    }

    /// Skills a new Tag! slot could take now.
    pub fn perk_tag_options(&self) -> Vec<Skill> {
        let slot = TagSlot {
            source: TagSource::Perk(crate::ids::perk::TAG),
            choices: TagChoices::Any,
        };
        let tagged: Vec<Skill> = self.tags.iter().filter_map(|t| *t).collect();
        Skill::ALL
            .iter()
            .copied()
            .filter(|skill| slot_accepts(&slot, *skill, &tagged, &self.forbidden))
            .filter(|skill| self.skilled_bonus(*skill) + TAG_BONUS <= self.max_for(*skill))
            .collect()
    }

    /// Taking a rank of Tag!: adds a slot and tags `skill` in it. Returns the
    /// ranks taken back to stay under the maximum.
    pub fn add_perk_tag(&mut self, skill: Skill) -> Result<i32, PlanError> {
        let before = self.perk_tags;
        self.rebuild_slots(before + 1);
        let slot = self.slots.len() - 1;
        match self.set_tag(slot, Some(skill)) {
            Ok(taken_back) => Ok(taken_back),
            Err(e) => {
                self.rebuild_slots(before);
                Err(e)
            }
        }
    }

    /// Dropping Tag!: removes the last perk slot and its tag.
    pub fn remove_last_perk_tag(&mut self) -> Option<Skill> {
        if self.perk_tags == 0 {
            return None;
        }
        let removed = self.tags.last().copied().flatten();
        let count = self.perk_tags - 1;
        self.rebuild_slots(count);
        removed
    }

    // ---- Skilled perk

    pub fn skilled_choices(&self) -> &[SkilledChoice] {
        &self.skilled
    }

    /// Ranks the Skilled perk has added to a skill.
    pub fn skilled_bonus(&self, skill: Skill) -> i32 {
        self.skilled
            .iter()
            .flat_map(|c| c.parts())
            .filter(|(s, _)| *s == skill)
            .map(|(_, amount)| amount)
            .sum()
    }

    /// Skills that can take `amount` more ranks without passing their maximum.
    pub fn skilled_options(&self, amount: i32) -> Vec<Skill> {
        Skill::ALL
            .iter()
            .copied()
            .filter(|skill| {
                let tag = if self.is_tagged(*skill) { TAG_BONUS } else { 0 };
                self.ranks[*skill] + tag + self.skilled_bonus(*skill) + amount <= self.max_for(*skill)
            })
            .collect()
    }

    pub fn add_skilled(&mut self, choice: SkilledChoice) -> Result<(), PlanError> {
        let ok = match choice {
            SkilledChoice::One(a) => self.skilled_options(2).contains(&a),
            SkilledChoice::Two(a, b) => {
                let options = self.skilled_options(1);
                a != b && options.contains(&a) && options.contains(&b)
            }
        };
        if !ok {
            return Err(PlanError::NotAllowed);
        }
        self.skilled.push(choice);
        Ok(())
    }

    /// Dropping a rank of Skilled: undo one earlier selection.
    pub fn remove_skilled(&mut self, index: usize) -> Option<SkilledChoice> {
        if index < self.skilled.len() {
            Some(self.skilled.remove(index))
        } else {
            None
        }
    }

    /// Rebuilds a saved plan: the ranks, the tags (matched to slots by kind:
    /// trait tags to trait slots, base to base, perk to perk) and the Skilled
    /// selections. A tag already in place (the ghoul's survival) is skipped.
    pub fn restore(&mut self, ranks: &SkillSet, tags: &[(Skill, TagSource)], skilled: &[SkilledChoice]) {
        let perk_count = tags
            .iter()
            .filter(|(_, source)| matches!(source, TagSource::Perk(_)))
            .count() as u32;
        self.rebuild_slots(perk_count);
        self.ranks = *ranks;
        self.skilled = skilled.to_vec();
        for (skill, source) in tags {
            if self.is_tagged(*skill) {
                continue;
            }
            let same_kind = |slot: &TagSlot| {
                matches!(
                    (slot.source, source),
                    (TagSource::Trait(_), TagSource::Trait(_))
                        | (TagSource::Base, TagSource::Base)
                        | (TagSource::Perk(_), TagSource::Perk(_))
                )
            };
            // empty slots of the right kind that accept the skill; a slot
            // with a restricted list gets first pick over an "any" slot
            let mut fits: Vec<usize> = (0..self.slots.len())
                .filter(|i| self.tags[*i].is_none() && same_kind(&self.slots[*i]))
                .filter(|i| slot_accepts(&self.slots[*i], *skill, &[], &[]))
                .collect();
            fits.sort_by_key(|i| matches!(self.slots[*i].choices, TagChoices::Any));
            if let Some(i) = fits.first() {
                self.tags[*i] = Some(*skill);
            }
        }
    }

    /// Condition for moving on: every tag slot filled and every point spent.
    pub fn is_complete(&self) -> bool {
        self.tags.iter().all(|t| t.is_some()) && self.points_remaining() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::traits::*;

    fn plain() -> SkillPlan {
        SkillPlan::new(1, &[], 6)
    }

    #[test]
    fn a_plain_character_has_three_slots_and_nine_plus_int_points() {
        let p = plain();
        assert_eq!(p.slots().len(), 3);
        assert_eq!(p.points_total(), 15);
        assert_eq!(p.points_remaining(), 15);
        assert!(!p.is_complete());
    }

    #[test]
    fn an_npcs_skills_carry_over_as_far_as_they_can() {
        let mut ranks = SkillSet::new();
        for (s, n) in [(Skill::Barter, 5), (Skill::Speech, 5), (Skill::Sneak, 3), (Skill::Repair, 2), (Skill::Lockpick, 1), (Skill::Survival, 3)] {
            ranks[s] = n;
        }
        let tags = [Skill::Barter, Skill::Repair, Skill::Sneak, Skill::Speech];
        // four tags, three slots: the best three
        let mut p = plain();
        p.suggest(&ranks, &tags);
        assert!(p.is_tagged(Skill::Barter) && p.is_tagged(Skill::Speech) && p.is_tagged(Skill::Sneak) && !p.is_tagged(Skill::Repair));
        assert!(p.points_remaining() >= 0);
        for s in Skill::ALL {
            assert!(p.effective(s) <= ranks[s].min(p.max_for(s)) || p.is_tagged(s), "{}", s.name());
        }
        // the trait's slot opens the rest
        let mut p = SkillPlan::new(1, &[EDUCATED], 5);
        p.suggest(&ranks, &tags);
        assert!(p.slots().len() == 4 && p.tagged().len() >= 3);
        // more than there are points for
        let mut all = SkillSet::new();
        Skill::ALL.into_iter().for_each(|s| all[s] = 3);
        let mut p = plain();
        p.suggest(&all, &[]);
        assert_eq!(p.points_remaining(), 0);
    }

    #[test]
    fn trait_slots_must_be_filled_before_the_base_slots() {
        let mut p = SkillPlan::new(1, &[EDUCATED], 5);
        // slot 0 is the trait slot, 1..=3 the base slots
        assert!(p.slot_locked(1));
        assert_eq!(p.set_tag(1, Some(Skill::Sneak)), Err(PlanError::SlotLocked));
        assert_eq!(p.set_tag(0, Some(Skill::Speech)), Ok(0));
        assert!(!p.slot_locked(1));
        assert_eq!(p.set_tag(1, Some(Skill::Sneak)), Ok(0));
    }

    #[test]
    fn a_skill_can_only_be_tagged_once() {
        let mut p = plain();
        p.set_tag(0, Some(Skill::Sneak)).unwrap();
        assert_eq!(p.set_tag(1, Some(Skill::Sneak)), Err(PlanError::NotAllowed));
        assert!(!p.slot_options(1).contains(&Skill::Sneak));
        // re-picking the same skill in its own slot is fine
        assert_eq!(p.set_tag(0, Some(Skill::Sneak)), Ok(0));
    }

    #[test]
    fn slots_restrict_their_choices() {
        let mut p = SkillPlan::new(1, &[CHAIN_THAT_BINDS], 5);
        assert_eq!(p.set_tag(0, Some(Skill::Sneak)), Err(PlanError::NotAllowed));
        assert_eq!(p.slot_options(0).len(), 3);
        assert_eq!(p.set_tag(0, Some(Skill::Science)), Ok(0));
    }

    #[test]
    fn nomad_cannot_tag_science() {
        let p = SkillPlan::new(1, &[NOMAD], 5);
        assert!(!p.slot_options(0).contains(&Skill::Science));
        assert_eq!(p.slot_options(0).len(), 16);
    }

    #[test]
    fn the_ghouls_survival_tag_is_given_and_fixed() {
        let mut p = SkillPlan::new(1, &[GHOUL], 5);
        assert_eq!(p.tag(0), Some(Skill::Survival));
        assert!(p.is_tagged(Skill::Survival));
        assert_eq!(p.set_tag(0, None), Err(PlanError::FixedSlot));
        assert_eq!(p.set_tag(1, Some(Skill::Survival)), Err(PlanError::NotAllowed));
    }

    #[test]
    fn ranks_stop_at_the_maximum_minus_the_tag_bonus() {
        let mut p = plain(); // level 1: maximum 3
        assert_eq!(p.max_for(Skill::Sneak), 3);
        assert_eq!(p.max_base(Skill::Sneak), 3);
        for _ in 0..3 {
            assert!(p.increase(Skill::Sneak));
        }
        assert!(!p.increase(Skill::Sneak));
        // tagging pushes it to 5, so two ranks come back
        assert_eq!(p.set_tag(0, Some(Skill::Sneak)), Ok(2));
        assert_eq!(p.base(Skill::Sneak), 1);
        assert_eq!(p.effective(Skill::Sneak), 3);
        assert_eq!(p.points_remaining(), 15 - 1);
        assert_eq!(p.max_base(Skill::Sneak), 1);
        assert!(!p.increase(Skill::Sneak));
    }

    #[test]
    fn partial_overflow_only_takes_back_what_is_needed() {
        let mut p = plain();
        p.increase(Skill::Speech);
        p.increase(Skill::Speech); // 2 ranks, max 3
        assert_eq!(p.set_tag(0, Some(Skill::Speech)), Ok(1));
        assert_eq!(p.base(Skill::Speech), 1);
    }

    #[test]
    fn higher_levels_raise_the_maximum() {
        let p = SkillPlan::new(5, &[], 5);
        assert_eq!(p.max_for(Skill::Sneak), 5);
        let capped = SkillPlan::new(5, &[FORCED_EVOLUTION], 5);
        assert_eq!(capped.max_for(Skill::Sneak), 4);
        let gn = SkillPlan::new(5, &[GOOD_NATURED], 5);
        assert_eq!(gn.max_for(Skill::Sneak), 4);
        assert_eq!(gn.max_for(Skill::Barter), 5);
    }

    #[test]
    fn the_point_pool_limits_spending() {
        let mut p = SkillPlan::new(6, &[], 0); // 9 points, big maximum
        let mut spent = 0;
        for skill in Skill::ALL {
            while p.increase(skill) {
                spent += 1;
            }
            if p.points_remaining() == 0 {
                break;
            }
        }
        assert_eq!(spent, 9);
        assert_eq!(p.points_remaining(), 0);
        assert!(p.decrease(Skill::Athletics));
        assert_eq!(p.points_remaining(), 1);
    }

    #[test]
    fn complete_needs_every_tag_and_every_point() {
        let mut p = SkillPlan::new(6, &[], 0);
        for (i, skill) in [Skill::Sneak, Skill::Speech, Skill::Barter].into_iter().enumerate() {
            p.set_tag(i, Some(skill)).unwrap();
        }
        assert!(!p.is_complete()); // points unspent
        for skill in Skill::ALL {
            while p.increase(skill) {}
        }
        assert!(p.is_complete());
        p.set_tag(2, None).unwrap();
        assert!(!p.is_complete());
    }

    #[test]
    fn tagged_lists_the_slot_kinds() {
        let mut p = SkillPlan::new(1, &[VAULT_KID], 5);
        p.set_tag(0, Some(Skill::Science)).unwrap();
        p.set_tag(1, Some(Skill::Sneak)).unwrap();
        assert_eq!(
            p.tagged(),
            vec![
                (Skill::Science, TagSource::Trait(VAULT_KID)),
                (Skill::Sneak, TagSource::Base)
            ]
        );
    }

    #[test]
    fn a_saved_plan_can_be_restored() {
        let mut original = SkillPlan::new(3, &[GHOUL, EDUCATED], 6);
        original.set_tag(1, Some(Skill::Science)).unwrap();
        for (i, s) in [Skill::Sneak, Skill::Speech, Skill::Barter].into_iter().enumerate() {
            original.set_tag(2 + i, Some(s)).unwrap();
        }
        original.add_perk_tag(Skill::Lockpick).unwrap();
        original.add_skilled(SkilledChoice::Two(Skill::Repair, Skill::Medicine)).unwrap();
        for _ in 0..3 {
            original.increase(Skill::Athletics);
        }
        let ranks = *original.ranks();
        let tags = original.tagged();
        let skilled = original.skilled_choices().to_vec();

        let mut copy = SkillPlan::new(3, &[GHOUL, EDUCATED], 6);
        copy.restore(&ranks, &tags, &skilled);
        assert_eq!(copy.tagged(), original.tagged());
        assert_eq!(copy.perk_tag_count(), 1);
        assert_eq!(copy.skilled_choices(), original.skilled_choices());
        assert_eq!(copy.points_remaining(), original.points_remaining());
        assert_eq!(copy, original);
    }

    #[test]
    fn plans_know_when_their_inputs_changed() {
        let p = SkillPlan::new(1, &[EDUCATED], 6);
        assert!(p.matches(1, &[EDUCATED]));
        assert!(!p.matches(2, &[EDUCATED]));
        assert!(!p.matches(1, &[]));
    }

    #[test]
    fn intelligence_resizes_the_pool_and_can_overdraw_it() {
        let mut p = SkillPlan::new(6, &[], 6);
        for _ in 0..15 {
            assert!(p.increase(Skill::Athletics) || p.increase(Skill::Barter) || p.increase(Skill::BigGuns));
        }
        assert_eq!(p.points_remaining(), 0);
        p.set_intelligence(7);
        assert_eq!(p.points_remaining(), 1);
        p.set_intelligence(5);
        assert_eq!(p.points_remaining(), -1);
        assert!(!p.is_complete());
        assert!(!p.can_increase(Skill::Sneak));
        assert!(p.decrease(Skill::Athletics));
        assert_eq!(p.points_remaining(), 0);
    }

    #[test]
    fn tag_perk_adds_a_slot_and_can_be_dropped() {
        let mut p = plain();
        for (i, s) in [Skill::Sneak, Skill::Speech, Skill::Barter].into_iter().enumerate() {
            p.set_tag(i, Some(s)).unwrap();
        }
        assert_eq!(p.slots().len(), 3);
        assert!(!p.perk_tag_options().contains(&Skill::Sneak));
        assert_eq!(p.add_perk_tag(Skill::Lockpick), Ok(0));
        assert_eq!(p.slots().len(), 4);
        assert_eq!(p.perk_tag_count(), 1);
        assert!(p.is_tagged(Skill::Lockpick));
        assert_eq!(p.tagged()[3], (Skill::Lockpick, TagSource::Perk(crate::ids::perk::TAG)));
        // the base tags kept their places
        assert_eq!(p.tag(0), Some(Skill::Sneak));
        assert_eq!(p.remove_last_perk_tag(), Some(Skill::Lockpick));
        assert_eq!(p.slots().len(), 3);
        assert!(!p.is_tagged(Skill::Lockpick));
        assert_eq!(p.remove_last_perk_tag(), None);
    }

    #[test]
    fn tag_perk_refunds_ranks_over_the_maximum() {
        let mut p = plain();
        for (i, s) in [Skill::Sneak, Skill::Speech, Skill::Barter].into_iter().enumerate() {
            p.set_tag(i, Some(s)).unwrap();
        }
        p.increase(Skill::Lockpick);
        p.increase(Skill::Lockpick);
        p.increase(Skill::Lockpick); // 3 ranks, max 3
        assert_eq!(p.add_perk_tag(Skill::Lockpick), Ok(2));
        assert_eq!(p.base(Skill::Lockpick), 1);
        assert_eq!(p.points_remaining(), 15 - 1);
    }

    #[test]
    fn tag_perk_refuses_forbidden_and_tagged_skills() {
        let mut p = SkillPlan::new(1, &[NOMAD], 5);
        for (i, s) in [Skill::Sneak, Skill::Speech, Skill::Barter].into_iter().enumerate() {
            p.set_tag(i, Some(s)).unwrap();
        }
        assert_eq!(p.add_perk_tag(Skill::Science), Err(PlanError::NotAllowed));
        assert_eq!(p.add_perk_tag(Skill::Sneak), Err(PlanError::NotAllowed));
        assert_eq!(p.slots().len(), 3); // nothing was left behind
    }

    #[test]
    fn skilled_adds_ranks_without_passing_the_maximum() {
        let mut p = plain(); // max 3
        assert_eq!(p.skilled_options(2).len(), 17);
        p.increase(Skill::Sneak);
        p.increase(Skill::Sneak); // 2 ranks
        assert!(!p.skilled_options(2).contains(&Skill::Sneak)); // 2 + 2 > 3
        assert!(p.skilled_options(1).contains(&Skill::Sneak)); // 2 + 1 = 3
        assert_eq!(p.add_skilled(SkilledChoice::One(Skill::Sneak)), Err(PlanError::NotAllowed));
        assert_eq!(p.add_skilled(SkilledChoice::Two(Skill::Sneak, Skill::Sneak)), Err(PlanError::NotAllowed));
        assert_eq!(p.add_skilled(SkilledChoice::Two(Skill::Sneak, Skill::Speech)), Ok(()));
        assert_eq!(p.skilled_bonus(Skill::Sneak), 1);
        assert_eq!(p.effective(Skill::Sneak), 3);
        assert_eq!(p.max_base(Skill::Sneak), 2);
        assert!(!p.can_increase(Skill::Sneak));
        assert_eq!(p.add_skilled(SkilledChoice::One(Skill::Athletics)), Ok(()));
        assert_eq!(p.effective(Skill::Athletics), 2);
    }

    #[test]
    fn skilled_choices_can_be_undone_one_at_a_time() {
        let mut p = plain();
        p.add_skilled(SkilledChoice::One(Skill::Speech)).unwrap();
        p.add_skilled(SkilledChoice::Two(Skill::Barter, Skill::Sneak)).unwrap();
        assert_eq!(p.skilled_choices().len(), 2);
        assert_eq!(p.remove_skilled(0), Some(SkilledChoice::One(Skill::Speech)));
        assert_eq!(p.skilled_bonus(Skill::Speech), 0);
        assert_eq!(p.skilled_bonus(Skill::Barter), 1);
        assert_eq!(p.remove_skilled(5), None);
    }

    #[test]
    fn tagging_a_skill_with_too_many_skilled_ranks_is_refused() {
        let mut p = plain(); // max 3
        p.add_skilled(SkilledChoice::One(Skill::Speech)).unwrap(); // +2
        assert!(!p.slot_options(0).contains(&Skill::Speech)); // 2 + 2 > 3
        assert_eq!(p.set_tag(0, Some(Skill::Speech)), Err(PlanError::NotAllowed));
        assert!(!p.perk_tag_options().contains(&Skill::Speech));
    }
}
