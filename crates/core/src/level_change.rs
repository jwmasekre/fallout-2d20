//! One level up or down as the player puts it together: a skill, the perks
//! and what each of those needs to know. The app's windows and the web page
//! (8.3.0) both build a [`LevelChange`]; what it may hold and what comes of it
//! is decided here.

use std::collections::{BTreeMap, HashSet};

use crate::attribute::Attribute;
use crate::derived::{perk_slots, xp_for_level, xp_to_next_level};
use crate::facts::{CharacterFacts, OriginKind};
use crate::ids;
use crate::levelup::{droppable_perks, lowerable_skills, perks_owed, raisable_skills, takeable_perks};
use crate::perks::{invalid_taken, perk_kind, Perk, PerkKind};
use crate::record::CharacterRecord;
use crate::skill_plan::{SkillPlan, SkilledChoice};
use crate::skills::Skill;
use crate::special::AttributeLimits;

/// The decision a perk needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum Detail {
    None,
    /// Intense Training: the attribute raised (up) or lowered (down).
    Attribute(Attribute),
    /// Skilled, taking: the skills raised.
    Skilled(SkilledChoice),
    /// Skilled, giving back: which selection to undo.
    Undo(usize),
    /// Tag!, taking: the skill tagged.
    Tag(Skill),
    /// Either/or perks, taking: which option.
    Option(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pick {
    pub id: i64,
    pub detail: Detail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LevelChange {
    /// Down otherwise.
    pub up: bool,
    pub skill: Option<Skill>,
    /// Perks taken (up) or given back (down), in order. Repeats are ranks.
    pub picks: Vec<Pick>,
}

/// Whose level it is, and what there is to choose from.
#[derive(Clone, Copy)]
pub struct LevelCtx<'a> {
    pub record: &'a CharacterRecord,
    pub perks: &'a [Perk],
    /// The sourcebooks their party uses.
    pub books: &'a HashSet<i64>,
}

/// The character with the choices so far, at the new level.
pub struct Working {
    pub record: CharacterRecord,
    pub plan: SkillPlan,
    pub facts: CharacterFacts,
    /// The perks that can be taken (or given back) next.
    pub options: Vec<i64>,
}

fn taken_ranks(record: &CharacterRecord) -> u32 {
    record.perks.iter().map(|(_, n)| *n).sum()
}

pub fn origin_kind(record: &CharacterRecord) -> OriginKind {
    OriginKind::from_origin(record.origin_id, record.trait_ids.contains(&ids::traits::GHOUL))
}

/// The skill plan for the character at `level` from its saved ranks.
fn plan_at(record: &CharacterRecord, level: u32) -> Option<SkillPlan> {
    let mut plan = SkillPlan::new(level, &record.trait_ids, record.special?[Attribute::Intelligence]);
    plan.restore(&record.skill_ranks?, &record.tags, &record.skilled);
    Some(plan)
}

/// Can this perk's own decision be made at all?
fn feasible(up: bool, id: i64, record: &CharacterRecord, plan: &SkillPlan) -> bool {
    match perk_kind(id) {
        PerkKind::Plain | PerkKind::Either(..) => true,
        PerkKind::IntenseTraining => !attribute_options(up, record).is_empty(),
        PerkKind::Skilled if up => !plan.skilled_options(2).is_empty() || plan.skilled_options(1).len() > 1,
        PerkKind::Skilled => !plan.skilled_choices().is_empty(),
        PerkKind::Tag if up => !plan.perk_tag_options().is_empty(),
        PerkKind::Tag => plan.perk_tag_count() > 0,
    }
}

/// The attributes Intense Training can raise, or give back.
pub fn attribute_options(up: bool, record: &CharacterRecord) -> Vec<Attribute> {
    let limits = AttributeLimits::for_origin(origin_kind(record));
    let Some(special) = record.special else { return Vec::new() };
    Attribute::ALL.into_iter().filter(|a| if up { special[*a] < limits.final_max(*a) } else { record.trained.contains(a) }).collect()
}

/// Whether their xp lets them: up with enough for the next level, down with
/// too little for the one they have.
pub fn may_change_level(record: &CharacterRecord, up: bool) -> Result<(), String> {
    if up && xp_to_next_level(record.level, record.xp) > 0 {
        Err(format!("level {} takes {} xp", record.level + 1, xp_for_level(record.level + 1)))
    } else if !up && record.level <= 1 {
        Err("there's nothing below level 1".into())
    } else if !up && record.xp >= xp_for_level(record.level) {
        Err(format!("they have the xp for level {}", record.level))
    } else {
        Ok(())
    }
}

impl Pick {
    /// What was decided, in brackets, to put after the perk's name.
    pub fn describe(&self) -> String {
        match self.detail {
            Detail::None => String::new(),
            Detail::Attribute(a) => format!(" ({})", a.name()),
            Detail::Skilled(choice) => format!(" ({})", choice.label()),
            Detail::Undo(i) => format!(" (selection {})", i + 1),
            Detail::Tag(s) => format!(" ({})", s.name()),
            Detail::Option(i) => match perk_kind(self.id) {
                PerkKind::Either(a, b) => format!(" ({})", if i == 0 { a } else { b }),
                _ => String::new(),
            },
        }
    }
}

impl LevelChange {
    pub fn new(up: bool) -> LevelChange {
        LevelChange { up, skill: None, picks: Vec::new() }
    }

    pub fn new_level(&self, record: &CharacterRecord) -> u32 {
        if self.up { record.level + 1 } else { record.level.saturating_sub(1).max(1) }
    }

    /// How many perk ranks are to be taken or given back.
    pub fn perk_count(&self, record: &CharacterRecord) -> usize {
        let (level, taken) = (self.new_level(record), taken_ranks(record));
        if self.up {
            perks_owed(level, &record.trait_ids, taken) as usize
        } else {
            taken.saturating_sub(perk_slots(level, &record.trait_ids)) as usize
        }
    }

    pub fn done_picking(&self, record: &CharacterRecord) -> bool {
        self.picks.len() >= self.perk_count(record)
    }

    /// The skills that can go a rank up or down, with their plan at the new
    /// level. `None` without skills or SPECIAL saved.
    pub fn skills(&self, record: &CharacterRecord) -> Option<(SkillPlan, Vec<Skill>)> {
        let plan = plan_at(record, self.new_level(record))?;
        let options = if self.up { raisable_skills(&plan) } else { lowerable_skills(&plan) };
        Some((plan, options))
    }

    /// The character after the choices so far. `Err` says why a pick can't be
    /// done.
    pub fn apply(&self, record: &CharacterRecord) -> Result<CharacterRecord, String> {
        let mut out = record.clone();
        out.level = self.new_level(record);
        if let (Some(skill), Some(ranks)) = (self.skill, &mut out.skill_ranks) {
            ranks[skill] = (ranks[skill] + if self.up { 1 } else { -1 }).max(0);
        }
        let mut special = out.special.ok_or("no SPECIAL saved")?;
        let limits = AttributeLimits::for_origin(origin_kind(record));
        let mut plan = plan_at(&out, out.level).ok_or("no skills saved")?;
        let mut ranks: BTreeMap<i64, u32> = record.perks.iter().copied().collect();

        for pick in &self.picks {
            match (perk_kind(pick.id), pick.detail, self.up) {
                (PerkKind::Plain, Detail::None, _) => {}
                (PerkKind::IntenseTraining, Detail::Attribute(a), true) => {
                    if special[a] >= limits.final_max(a) {
                        return Err(format!("{} is already at its maximum", a.name()));
                    }
                    special[a] += 1;
                    out.trained.push(a);
                }
                (PerkKind::IntenseTraining, Detail::Attribute(a), false) => {
                    let Some(pos) = out.trained.iter().position(|x| *x == a) else {
                        return Err(format!("Intense Training did not raise {}", a.name()));
                    };
                    out.trained.remove(pos);
                    special[a] -= 1;
                }
                (PerkKind::Skilled, Detail::Skilled(choice), true) => {
                    plan.add_skilled(choice).map_err(|_| format!("{} is more than the maximum at this level", choice.label()))?;
                }
                (PerkKind::Skilled, Detail::Undo(i), false) => {
                    plan.remove_skilled(i).ok_or("no such Skilled selection")?;
                }
                (PerkKind::Tag, Detail::Tag(skill), true) => {
                    plan.add_perk_tag(skill).map_err(|_| format!("{} can't be tagged", skill.name()))?;
                }
                (PerkKind::Tag, Detail::None, false) => {
                    plan.remove_last_perk_tag().ok_or("no perk tag to remove")?;
                }
                (PerkKind::Either(a, b), Detail::Option(i @ 0..=1), true) => {
                    out.perk_choices.retain(|(id, _)| *id != pick.id);
                    out.perk_choices.push((pick.id, [a, b][i].to_string()));
                }
                (PerkKind::Either(..), Detail::None, false) => out.perk_choices.retain(|(id, _)| *id != pick.id),
                _ => return Err("that perk needs a different choice".to_string()),
            }
            let rank = ranks.entry(pick.id).or_insert(0);
            *rank = if self.up { *rank + 1 } else { rank.checked_sub(1).ok_or("that perk has no rank to give back")? };
        }

        out.special = Some(special);
        out.skill_ranks = Some(*plan.ranks());
        out.tags = plan.tagged();
        out.skilled = plan.skilled_choices().to_vec();
        ranks.retain(|_, n| *n > 0);
        out.perks = ranks.into_iter().collect();
        out.perk_choices.retain(|(id, _)| out.perks.iter().any(|(p, _)| p == id));
        Ok(out)
    }

    fn facts(&self, ctx: &LevelCtx, now: &CharacterRecord) -> Option<CharacterFacts> {
        let mut facts = now.facts(|id| ctx.perks.iter().find(|p| p.id == id).map(|p| p.name.clone()))?;
        facts.level = self.new_level(ctx.record);
        // what they've read counts as it did before the change
        facts.book_perks_unlocked = ctx.record.book_perks();
        facts.magazine_perks_unlocked = ctx.record.magazine_perks();
        Some(facts)
    }

    /// Where the choices so far leave them. When those can't be made, it's as
    /// if there were none.
    pub fn working(&self, ctx: &LevelCtx) -> Option<Working> {
        let record = self.apply(ctx.record).unwrap_or_else(|_| ctx.record.clone());
        let plan = plan_at(&record, self.new_level(ctx.record))?;
        let facts = self.facts(ctx, &record)?;
        let mut options = if self.up { takeable_perks(ctx.perks, &facts, ctx.books) } else { droppable_perks(ctx.perks, &facts, ctx.books) };
        options.retain(|id| feasible(self.up, *id, &record, &plan));
        Some(Working { record, plan, facts, options })
    }

    /// Why the finished choices can't be accepted: every perk they keep must
    /// still be one they could have.
    pub fn problem(&self, ctx: &LevelCtx) -> Option<String> {
        let done = match self.apply(ctx.record) {
            Ok(done) => done,
            Err(why) => return Some(why),
        };
        let bad = invalid_taken(ctx.perks, &self.facts(ctx, &done)?, ctx.books);
        let name = |id: i64| ctx.perks.iter().find(|p| p.id == id).map_or_else(|| format!("perk {id}"), |p| p.name.clone());
        let names: Vec<String> = bad.iter().map(|(id, _)| name(*id)).collect();
        (!names.is_empty()).then(|| format!("these perks would no longer qualify: {}", names.join(", ")))
    }

    /// The character afterwards, when all of it is by the rules. Whoever
    /// takes a change from somewhere else goes through here.
    pub fn check(&self, ctx: &LevelCtx) -> Result<CharacterRecord, String> {
        may_change_level(ctx.record, self.up)?;
        let (_, skills) = self.skills(ctx.record).ok_or("no skills or SPECIAL saved")?;
        if !self.skill.is_some_and(|s| skills.contains(&s)) {
            return Err("choose a skill first".into());
        }
        if self.picks.len() != self.perk_count(ctx.record) {
            let n = self.perk_count(ctx.record);
            return Err(format!("choose {n} perk{} first", if n == 1 { "" } else { "s" }));
        }
        // one after the other: each needs what the ones before it gave
        for (i, pick) in self.picks.iter().enumerate() {
            let before = LevelChange { picks: self.picks[..i].to_vec(), ..self.clone() };
            if !before.working(ctx).is_some_and(|w| w.options.contains(&pick.id)) {
                return Err("one of the perks can't be chosen now".into());
            }
        }
        match self.problem(ctx) {
            Some(why) => Err(why),
            None => self.apply(ctx.record),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::Special;
    use crate::perks::Requirement;
    use crate::record::ReadingState;
    use crate::skills::SkillSet;

    fn perk(id: i64, ranks: u32, level_req: u32, requirements: Vec<Requirement>) -> Perk {
        Perk { id, name: format!("perk {id}"), description: String::new(), ranks, rank_range: 0, level_req, requirements, limits: Vec::new(), sourcebook_id: 1 }
    }

    /// Plain ones, one with a book to read, one that needs 6 strength, and the
    /// ones with a decision.
    fn perks() -> Vec<Perk> {
        vec![
            perk(900, 2, 1, vec![]),
            perk(901, 1, 1, vec![Requirement::Book]),
            perk(902, 1, 1, vec![Requirement::Attribute(Attribute::Strength, 6)]),
            perk(ids::perk::INTENSE_TRAINING, 10, 1, vec![]),
            perk(ids::perk::SKILLED, 10, 1, vec![]),
            perk(ids::perk::TAG, 1, 1, vec![]),
            perk(ids::perk::BLACK_WIDOW_LADY_KILLER, 1, 1, vec![]),
        ]
    }

    fn someone(level: u32) -> CharacterRecord {
        let mut r = CharacterRecord::new("a".into(), "p".into(), "q".into(), 0);
        r.level = level;
        r.xp = xp_for_level(level + 1);
        let mut special = Special::default();
        Attribute::ALL.into_iter().for_each(|a| special[a] = 5);
        r.special = Some(special);
        r.skill_ranks = Some(SkillSet::new());
        r.perks = vec![(900, 1)];
        r
    }

    fn up(skill: Skill, picks: &[(i64, Detail)]) -> LevelChange {
        LevelChange { up: true, skill: Some(skill), picks: picks.iter().map(|(id, detail)| Pick { id: *id, detail: *detail }).collect() }
    }

    #[test]
    fn up_and_down_again() {
        let (perks, books) = (perks(), HashSet::from([1]));
        let r = someone(1);
        let ctx = LevelCtx { record: &r, perks: &perks, books: &books };
        let change = up(Skill::Sneak, &[(ids::perk::INTENSE_TRAINING, Detail::Attribute(Attribute::Strength))]);
        let mut done = change.check(&ctx).unwrap();
        assert_eq!((done.level, done.special.unwrap()[Attribute::Strength], done.skill_ranks.unwrap()[Skill::Sneak]), (2, 6, 1));
        assert_eq!(done.trained, [Attribute::Strength]);

        done.xp = 0;
        let ctx = LevelCtx { record: &done, ..ctx };
        let back = LevelChange { up: false, ..change.clone() };
        assert_eq!(back.perk_count(&done), 1);
        let again = back.check(&ctx).unwrap();
        assert_eq!((again.level, again.special, again.skill_ranks, &again.perks), (1, r.special, r.skill_ranks, &r.perks));
        // what Intense Training didn't raise it can't lower
        let wrong = LevelChange { picks: vec![Pick { id: ids::perk::INTENSE_TRAINING, detail: Detail::Attribute(Attribute::Luck) }], ..back };
        assert!(wrong.check(&ctx).is_err());
    }

    #[test]
    fn only_with_the_xp_for_it() {
        let (perks, books) = (perks(), HashSet::from([1]));
        let mut r = someone(2);
        r.perks = vec![(900, 2)];
        let change = up(Skill::Sneak, &[(ids::perk::TAG, Detail::Tag(Skill::Barter))]);
        assert!(change.check(&LevelCtx { record: &r, perks: &perks, books: &books }).is_ok());
        assert!(may_change_level(&r, false).is_err());
        r.xp -= 1;
        assert!(change.check(&LevelCtx { record: &r, perks: &perks, books: &books }).unwrap_err().contains("xp"));
        assert!(may_change_level(&r, false).is_err());
        r.xp = xp_for_level(2) - 1;
        assert!(may_change_level(&r, false).is_ok());
        r.level = 1;
        assert!(may_change_level(&r, false).is_err());
    }

    #[test]
    fn what_isnt_by_the_rules_is_refused() {
        let (perks, books) = (perks(), HashSet::from([1]));
        let r = someone(1);
        let ctx = LevelCtx { record: &r, perks: &perks, books: &books };
        let one = |id: i64, detail: Detail| up(Skill::Sneak, &[(id, detail)]).check(&ctx);
        assert!(one(900, Detail::None).is_ok());
        assert!(one(901, Detail::None).is_err(), "the book wasn't read");
        assert!(one(902, Detail::None).is_err(), "too weak");
        assert!(one(12345, Detail::None).is_err());
        assert!(one(ids::perk::INTENSE_TRAINING, Detail::None).is_err());
        assert!(one(ids::perk::BLACK_WIDOW_LADY_KILLER, Detail::Option(1)).is_ok());
        assert!(one(ids::perk::BLACK_WIDOW_LADY_KILLER, Detail::Option(2)).is_err());
        assert!(one(ids::perk::SKILLED, Detail::Skilled(SkilledChoice::One(Skill::Barter))).is_ok());
        // a rank more would be past the maximum of 3
        assert!(one(ids::perk::SKILLED, Detail::Skilled(SkilledChoice::Two(Skill::Barter, Skill::Barter))).is_err());
        // none, or too many
        assert!(up(Skill::Sneak, &[]).check(&ctx).is_err());
        assert!(up(Skill::Sneak, &[(900, Detail::None), (900, Detail::None)]).check(&ctx).is_err());
        assert!(LevelChange { skill: None, ..up(Skill::Sneak, &[(900, Detail::None)]) }.check(&ctx).is_err());
        // a book the party doesn't use
        assert!(up(Skill::Sneak, &[(900, Detail::None)]).check(&LevelCtx { books: &HashSet::new(), ..ctx }).is_err());
    }

    #[test]
    fn a_pick_counts_for_the_next_one() {
        let (perks, books) = (perks(), HashSet::from([1]));
        let mut r = someone(2);
        r.perks.clear();
        let ctx = LevelCtx { record: &r, perks: &perks, books: &books };
        let train = (ids::perk::INTENSE_TRAINING, Detail::Attribute(Attribute::Strength));
        let strong = (902, Detail::None);
        assert_eq!(up(Skill::Sneak, &[]).perk_count(&r), 3);
        assert!(up(Skill::Sneak, &[train, strong, (900, Detail::None)]).check(&ctx).is_ok());
        assert!(up(Skill::Sneak, &[strong, train, (900, Detail::None)]).check(&ctx).is_err());
    }

    #[test]
    fn what_they_read_can_be_learned() {
        let (mut perks, books) = (perks(), HashSet::from([1]));
        perks.push(perk(903, 1, 1, vec![Requirement::Magazine]));
        let options = |r: &CharacterRecord| up(Skill::Sneak, &[]).working(&LevelCtx { record: r, perks: &perks, books: &books }).unwrap().options;
        let mut r = someone(3);
        r.perks = vec![(900, 2)];
        assert!(!options(&r).contains(&901) && !options(&r).contains(&903));
        // the book at another level, the magazine at this one
        r.reading = vec![(901, 1), (903, 3)];
        assert!(options(&r).contains(&901) && options(&r).contains(&903));
        assert_eq!(r.reading_state(&perks[7], 3), ReadingState::Open);

        // two at once: they owe one from before
        let ctx = LevelCtx { record: &r, perks: &perks, books: &books };
        let done = up(Skill::Sneak, &[(903, Detail::None), (901, Detail::None)]).check(&ctx).unwrap();
        assert!(done.perks.contains(&(903, 1)) && done.perks.contains(&(901, 1)));
        assert_eq!(done.reading_state(&perks[7], 3), ReadingState::Learned);

        // not learned: it's forgotten, the book isn't
        r.level = 4;
        assert!(options(&r).contains(&901) && !options(&r).contains(&903));
        assert_eq!(r.reading_state(&perks[7], 3), ReadingState::Forgotten);
        assert_eq!(r.reading_state(&perks[1], 1), ReadingState::Open);
    }

    #[test]
    fn flags_and_book_perks_stay() {
        let (perks, books) = (perks(), HashSet::from([1]));
        let mut r = someone(1);
        r.perks = vec![(901, 1)];
        r.flagged = vec![902];
        let done = up(Skill::Sneak, &[(900, Detail::None)]).check(&LevelCtx { record: &r, perks: &perks, books: &books }).unwrap();
        assert_eq!((done.perks, done.flagged), (vec![(900, 1), (901, 1)], vec![902]));
    }
}
