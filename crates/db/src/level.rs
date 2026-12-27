//! Going up or down a level on the web (8.3.0): what there is to choose, given
//! what's chosen so far. The rules are `fallout_core::level_change`;
//! `Change::Level` makes the change.

use std::collections::HashSet;

use fallout_core::{
    attribute_options, check_take, derive, may_change_level, perk_kind, Attribute, CharacterRecord, Detail, LevelChange, LevelCtx, PerkKind, Skill, SkilledChoice, Working,
};
use serde::Serialize;

use crate::play::Rulebook;
use crate::{Db, DbError, NIL_ID};

/// More than anyone gives back at once.
const MOST_PICKS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Levelling {
    pub from: u32,
    pub to: u32,
    pub skills: Vec<SkillChange>,
    /// How many perk ranks are to be chosen in all.
    pub count: usize,
    /// Those chosen, in words.
    pub picked: Vec<String>,
    /// What to choose from next: all of them on the way up, with why not;
    /// those that can go on the way down. None when all are chosen.
    pub perks: Vec<PerkCard>,
    /// What it comes to, when it can be accepted.
    pub changes: Vec<Line>,
    /// Why it can't be, when all is chosen, or why what's chosen can't.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillChange {
    pub key: Skill,
    pub name: &'static str,
    pub now: i32,
    pub after: i32,
    pub max: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PerkCard {
    pub id: i64,
    pub name: String,
    pub text: String,
    pub rank: u32,
    pub ranks: u32,
    pub flagged: bool,
    /// From a book or magazine.
    pub read: bool,
    /// The attributes it asks for.
    pub needs: Vec<&'static str>,
    /// What's in the way; nothing when it can be chosen.
    pub why: Vec<String>,
    pub ask: Option<Ask>,
}

/// The decision a perk needs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Ask {
    pub text: String,
    pub choices: Vec<Choice>,
    /// Skilled: or a rank in two of these.
    pub two: Vec<Named>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub name: String,
    pub detail: Detail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub key: Skill,
    pub name: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub name: &'static str,
    pub from: i32,
    pub to: i32,
}

fn ask(up: bool, id: i64, w: &Working) -> Option<Ask> {
    let choice = |name: String, detail: Detail| Choice { name, detail };
    let only = |text: String| Some(Ask { text, choices: vec![choice(String::new(), Detail::None)], ..Ask::default() });
    match perk_kind(id) {
        PerkKind::Plain => None,
        PerkKind::IntenseTraining => {
            let by = if up { 1 } else { -1 };
            let value = |a: Attribute| w.record.special.map_or(0, |s| s[a]);
            Some(Ask {
                text: if up { "attribute to raise" } else { "attribute to lower" }.into(),
                choices: attribute_options(up, &w.record).into_iter().map(|a| choice(format!("{} {} -> {}", a.name(), value(a), value(a) + by), Detail::Attribute(a))).collect(),
                two: Vec::new(),
            })
        }
        PerkKind::Skilled if up => {
            let one = |s: Skill| SkilledChoice::One(s);
            Some(Ask {
                text: "two ranks in one skill, or one in each of two".into(),
                choices: w.plan.skilled_options(2).into_iter().map(|s| choice(one(s).label(), Detail::Skilled(one(s)))).collect(),
                two: Some(w.plan.skilled_options(1)).filter(|o| o.len() > 1).into_iter().flatten().map(|s| Named { key: s, name: s.name() }).collect(),
            })
        }
        PerkKind::Skilled => Some(Ask {
            text: "which to undo".into(),
            choices: w.plan.skilled_choices().iter().enumerate().map(|(i, c)| choice(c.label(), Detail::Undo(i))).collect(),
            two: Vec::new(),
        }),
        PerkKind::Tag if up => Some(Ask {
            text: "skill to tag".into(),
            choices: w.plan.perk_tag_options().into_iter().map(|s| choice(s.name().into(), Detail::Tag(s))).collect(),
            two: Vec::new(),
        }),
        PerkKind::Tag => only("this removes the last tag it gave".into()),
        PerkKind::Either(a, b) if up => Some(Ask {
            text: "one of the two".into(),
            choices: [a, b].into_iter().enumerate().map(|(i, name)| choice(name.into(), Detail::Option(i))).collect(),
            two: Vec::new(),
        }),
        PerkKind::Either(..) => {
            let was = w.record.perk_choices.iter().find(|(p, _)| *p == id).map_or("none", |(_, t)| t.as_str());
            only(format!("this removes your choice: {was}"))
        }
    }
}

impl Rulebook {
    /// The perks to choose from next: all of them on the way up, with why not;
    /// those that can go on the way down.
    pub(crate) fn cards(&self, up: bool, working: &Working, flagged: &[i64], books: &HashSet<i64>) -> Vec<PerkCard> {
        let mut perks = Vec::new();
        for p in &self.perks {
            let open = working.options.contains(&p.id);
            if !open && !up {
                continue;
            }
            // (there are many)
            let unread = p.from_magazine() && working.facts.perk_rank(p.id) == 0 && !flagged.contains(&p.id);
            if !open && unread {
                continue;
            }
            let mut why: Vec<String> = Vec::new();
            if !open {
                why = check_take(p, &working.facts, books).iter().map(|b| b.to_string()).collect();
                if why.is_empty() {
                    why.push("there's nothing it could raise or tag".into());
                }
            }
            let rank = working.facts.perk_rank(p.id);
            perks.push(PerkCard {
                id: p.id,
                name: p.name.clone(),
                // what the rank taken now would give is there too
                text: p.description.clone(),
                rank,
                ranks: p.ranks,
                flagged: flagged.contains(&p.id),
                read: p.is_read(),
                needs: p.required_attributes().into_iter().map(|a| a.abbreviation()).collect(),
                why,
                ask: Some(p.id).filter(|_| open).and_then(|id| ask(up, id, working)),
            });
        }
        perks
    }

    /// What there is to choose after `change`. `Err` is why they can't change
    /// level at all.
    pub fn levelling(&self, r: &CharacterRecord, books: &HashSet<i64>, change: &LevelChange) -> Result<Levelling, String> {
        may_change_level(r, change.up)?;
        if change.picks.len() > MOST_PICKS {
            return Err("that's too many perks".into());
        }
        let ctx = LevelCtx { record: r, perks: &self.perks, books };
        let (plan, skills) = change.skills(r).ok_or("no skills or SPECIAL saved")?;
        let (up, by) = (change.up, if change.up { 1 } else { -1 });
        let broken = change.apply(r).err();
        let working = change.working(&ctx).ok_or("no skills or SPECIAL saved")?;
        let picking = !change.done_picking(r);
        let named = |id: i64| self.perks.iter().find(|p| p.id == id).map_or_else(|| format!("perk {id}"), |p| p.name.clone());

        let perks = if picking { self.cards(up, &working, &r.flagged, books) } else { Vec::new() };

        let (mut changes, mut problem) = (Vec::new(), broken);
        if problem.is_none() && !picking && change.skill.is_some() {
            match change.check(&ctx) {
                Ok(done) => changes = self.compare(r, &done),
                Err(why) => problem = Some(why),
            }
        }
        Ok(Levelling {
            from: r.level,
            to: change.new_level(r),
            skills: skills.into_iter().map(|s| SkillChange { key: s, name: s.name(), now: plan.effective(s), after: plan.effective(s) + by, max: plan.max_for(s) }).collect(),
            count: change.perk_count(r),
            picked: change.picks.iter().map(|p| format!("{}{}", named(p.id), p.describe())).collect(),
            perks,
            changes,
            problem,
        })
    }

    /// The numbers that differ.
    fn compare(&self, before: &CharacterRecord, after: &CharacterRecord) -> Vec<Line> {
        let numbers = |r: &CharacterRecord| -> Option<Vec<(&'static str, i32)>> {
            let (facts, plan) = (self.rules().facts(r).ok()?, r.plan()?);
            let stats = derive(&facts);
            let mut all = vec![("level", r.level as i32)];
            all.extend(Attribute::ALL.into_iter().map(|a| (a.name(), facts.special[a])));
            all.extend(Skill::ALL.into_iter().map(|s| (s.name(), plan.effective(s))));
            all.extend([
                ("maximum health", stats.max_health as i32),
                ("maximum luck points", stats.max_luck_points as i32),
                ("defense", stats.defense as i32),
                ("initiative", stats.initiative as i32),
                ("melee damage", stats.melee_damage.base as i32),
                ("carry weight", stats.max_carry_weight as i32),
            ]);
            Some(all)
        };
        let (Some(a), Some(b)) = (numbers(before), numbers(after)) else { return Vec::new() };
        a.into_iter().zip(b).filter(|(a, b)| a != b).map(|((name, from), (_, to))| Line { name, from, to }).collect()
    }
}

impl Db {
    /// The sourcebooks a character of this party can take perks from. Without
    /// a party there's nobody to say, so when none are set it's all of them.
    pub async fn perk_books(&self, party_id: &str) -> Result<HashSet<i64>, DbError> {
        let books = self.party_sourcebooks(party_id).await?;
        if books.is_empty() && (party_id.is_empty() || party_id == NIL_ID) {
            return Ok(self.load_sourcebooks().await?.into_iter().map(|b| b.id).collect());
        }
        Ok(books.into_iter().collect())
    }
}
