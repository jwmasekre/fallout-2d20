//! Making a character on the web (8.5.0). The page holds a [`Draft`]: what
//! was chosen, nothing worked out. Every answer is made from it from the
//! start: [`Rulebook::settle`] drops what no longer goes together, says which
//! steps are done, and [`Settled::step`] what there is to choose in one.
//!
//! The rules are the app's: `OriginDraft`, `SpecialDraft`, `SkillPlan`,
//! `background::Kit`, and for the perks `LevelChange`, as for someone who goes
//! up to their starting level with every perk still to take.
//!
//! A finished character made again (8.6.0) starts from its own choices; what
//! goes along to another origin is `fallout_core::again`.

use std::collections::{BTreeMap, HashSet};

use fallout_core::again;
use fallout_core::special::{SpecialDraft, ASSIGN_MIN, GIFTED_PICKS};
use fallout_core::{
    best_loadout, derive, ids, origin_enabled, origin_kind, perk_kind, roll_quantity, trait_options_for, ApparelPiece, Attribute, CharacterRecord, Detail,
    Inventory, LevelChange, LevelCtx, OriginDraft, OriginKind, OwnedApparel, OwnedModule, Pick, PerkKind, Rng, Rolled, Skill, SkillPlan, SkillSet, SkilledChoice, SpecialMode, TagSource,
    TraitOptions, Working,
};
use serde::{Deserialize, Serialize};

use crate::background::{name_of, offered, only_pack, rolled_label, Kit, Picks, PART_NAMES};
use crate::level::{Named, PerkCard};
use crate::play::{Rulebook, Sheet, Told};
use crate::{rows, BackgroundRow, Db, DbError, OriginRow};

pub const MAX_LEVEL: u32 = 100;
/// Letters in a name.
const LONGEST: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Origin,
    Special,
    Skills,
    Perks,
    Background,
    Review,
}

impl Step {
    /// The ones with something to decide.
    pub const DECIDED: [Step; 5] = [Step::Origin, Step::Special, Step::Skills, Step::Perks, Step::Background];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub name: String,
    pub level: u32,
    pub origin: Option<i64>,
    pub ghoul: bool,
    /// The traits picked, without those the origin gives.
    pub traits: Vec<i64>,
    pub mode: SpecialMode,
    pub values: [Option<i32>; 7],
    pub gifted: Vec<Attribute>,
    /// By slot, without the ones from the Tag! perk.
    pub tags: Vec<Option<Skill>>,
    /// Bought with points.
    pub ranks: BTreeMap<Skill, i32>,
    pub picks: Vec<Pick>,
    pub flagged: Vec<i64>,
    pub background: Option<Chosen>,
    /// A new version of a finished character.
    pub again: Option<Again>,
}

/// What a new version remembers of how it was filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Again {
    /// It has what they carry, not the background's equipment.
    pub carry: bool,
    /// The origin, and whether they're a ghoul or gifted, that the SPECIAL
    /// was filled in for: with another kind it starts from theirs again.
    special_for: Option<(i64, bool, bool)>,
    /// The same for skills and perks: level and traits.
    skills_for: Option<(u32, Vec<i64>)>,
}

/// What there is already of the character that's being made.
#[derive(Debug, Clone, Copy)]
pub enum Basis<'a> {
    New,
    /// Saved on the way.
    Unfinished(&'a CharacterRecord),
    /// A finished one, which stays: this is a second one.
    Again(&'a CharacterRecord),
}

/// The background and what was decided in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    pub id: i64,
    /// Saved earlier: they have its things, and its choices aren't known.
    pub kept: bool,
    pub picks: Picks,
    /// What each roll comes from, so that it stays the same; `None` before
    /// it's rolled.
    pub rolls: Vec<Option<u32>>,
    /// The same for their weapons' ammunition.
    pub ammo: u32,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft {
            name: String::new(),
            level: 1,
            origin: None,
            ghoul: false,
            traits: Vec::new(),
            mode: SpecialMode::Balanced,
            values: [None; 7],
            gifted: Vec::new(),
            tags: Vec::new(),
            ranks: BTreeMap::new(),
            picks: Vec::new(),
            flagged: Vec::new(),
            background: None,
            again: None,
        }
    }
}

/// Neighbouring seeds don't look alike.
fn dice(seed: u32, also: (i64, usize)) -> Rng {
    let n = (seed as u64) ^ ((also.0 as u64) << 32) ^ ((also.1 as u64) << 56);
    Rng::new(n.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (n >> 29))
}

fn new_seed(rng: &mut Rng) -> u32 {
    rng.below(u32::MAX) + 1
}

fn sorted(ids: &[i64]) -> Vec<i64> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids
}

/// Perks someone has, as picks: the ones others may need come first.
fn picks_of(perks: &[(i64, u32)], choices: &[(i64, String)], trained: &[Attribute], tags: &[(Skill, TagSource)], skilled: &[SkilledChoice]) -> Vec<Pick> {
    let pick = |id: i64, detail: Detail| Pick { id, detail };
    let mut picks: Vec<Pick> = trained.iter().map(|a| pick(ids::perk::INTENSE_TRAINING, Detail::Attribute(*a))).collect();
    picks.extend(tags.iter().filter(|(_, from)| matches!(from, TagSource::Perk(_))).map(|(s, _)| pick(ids::perk::TAG, Detail::Tag(*s))));
    picks.extend(skilled.iter().map(|c| pick(ids::perk::SKILLED, Detail::Skilled(*c))));
    for (id, ranks) in perks {
        let detail = match perk_kind(*id) {
            PerkKind::Plain => Detail::None,
            PerkKind::Either(a, _) => match choices.iter().find(|(p, _)| p == id) {
                Some((_, choice)) => Detail::Option(if choice == a { 0 } else { 1 }),
                None => continue,
            },
            _ => continue,
        };
        picks.extend((0..*ranks).map(|_| pick(*id, detail)));
    }
    picks
}

/// A draft with everything that follows from it.
pub struct Settled<'a> {
    book: &'a Rulebook,
    books: &'a HashSet<i64>,
    basis: Basis<'a>,
    pub draft: Draft,
    /// What was taken back, for them to know.
    pub notes: Vec<String>,
    origin: Option<&'a OriginRow>,
    options: TraitOptions,
    traits: Vec<i64>,
    special: SpecialDraft,
    /// Tags and ranks, without what perks do to them.
    plan: Option<SkillPlan>,
    /// Before any perks, a level below theirs.
    start: Option<CharacterRecord>,
    working: Option<Working>,
    /// Why the perks can't stay like this.
    unfit: Option<String>,
    kit: Option<Kit>,
    /// The packs of the traits they can pick.
    packs: Vec<Kit>,
    done: [bool; 5],
}

impl Rulebook {
    /// The draft of an unfinished character.
    pub fn draft_of(&self, r: &CharacterRecord) -> Draft {
        let ghoul = r.trait_ids.contains(&ids::traits::GHOUL);
        let options = self.trait_options(r.origin_id, ghoul);
        let mut d = Draft {
            name: r.name.clone(),
            level: r.level.max(1),
            origin: Some(r.origin_id),
            ghoul: ghoul && r.origin_id != ids::origin::GHOUL,
            traits: r.trait_ids.iter().copied().filter(|t| !options.forced.contains(t)).collect(),
            flagged: r.flagged.clone(),
            background: r.background_id.map(|id| Chosen { id, kept: true, ..Chosen::default() }),
            ..Draft::default()
        };
        let Some(special) = r.special else { return d };
        let gifted = r.trait_ids.contains(&ids::traits::GIFTED);
        if let Some(s) = SpecialDraft::restored(origin_kind(r), gifted, &special, &r.gifted, &r.trained) {
            d.mode = s.assignment.mode();
            d.values = Attribute::ALL.map(|a| s.assignment.value(a));
            d.gifted = r.gifted.clone();
        }
        if let Some(plan) = r.plan() {
            let slots = plan.slots().iter().enumerate();
            d.tags = slots.filter(|(_, s)| !matches!(s.source, TagSource::Perk(_))).map(|(i, _)| plan.tag(i)).collect();
            d.ranks = plan.ranks().iter().collect();
        }
        d.picks = picks_of(&r.perks, &r.perk_choices, &r.trained, &r.tags, &r.skilled);
        d
    }

    /// The draft of a new version of a finished character.
    pub fn draft_again(&self, r: &CharacterRecord) -> Draft {
        let gifted = r.trait_ids.contains(&ids::traits::GIFTED);
        let ghoul = r.trait_ids.contains(&ids::traits::GHOUL);
        let again = Again { carry: true, special_for: Some((r.origin_id, ghoul, gifted)), skills_for: Some((r.level, sorted(&r.trait_ids))) };
        Draft { again: Some(again), ..self.draft_of(r) }
    }

    /// Fills in the skills and perks of `old` again, for another level or
    /// other traits.
    fn carried(&self, old: &CharacterRecord, draft: &mut Draft, traits: &[i64], special: &SpecialDraft) {
        let own = draft.level == old.level && sorted(traits) == sorted(&old.trait_ids);
        if own {
            let d = self.draft_of(old);
            (draft.tags, draft.ranks, draft.picks) = (d.tags, d.ranks, d.picks);
            return;
        }
        let Some(values) = special.final_special() else { return };
        let (mut special, mut plan) = (special.clone(), SkillPlan::new(draft.level, traits, values[Attribute::Intelligence]));
        plan.set_extra(again::extra_ranks(old, draft.level));
        let perks = again::carry_over(old, &mut special, &mut plan);
        let base = plan.slots().iter().enumerate().filter(|(_, s)| !matches!(s.source, TagSource::Perk(_)));
        draft.tags = base.map(|(i, _)| plan.tag(i)).collect();
        draft.ranks = plan.ranks().iter().collect();
        draft.picks = picks_of(&perks, &old.perk_choices, special.trained(), &plan.tagged(), plan.skilled_choices());
    }

    fn trait_options(&self, origin: i64, ghoul: bool) -> TraitOptions {
        let ghoul = ghoul || origin == ids::origin::GHOUL;
        trait_options_for(origin, self.origin_traits.get(&origin).map_or(&[][..], Vec::as_slice), ghoul)
    }

    fn trait_told(&self, id: i64) -> Told {
        self.traits.iter().find(|t| t.id == id).map_or_else(|| Told { name: format!("trait {id}"), text: String::new(), of: None }, |t| Told { name: t.name.clone(), text: t.description.clone(), of: Some(("traits", t.id)) })
    }

    fn perk_name(&self, id: i64) -> String {
        self.perks.iter().find(|p| p.id == id).map_or_else(|| format!("perk {id}"), |p| p.name.clone())
    }

    /// Works a draft out. `roll` is the background's rolls to make (again).
    pub async fn settle<'a>(
        &'a self,
        db: &Db,
        mut draft: Draft,
        books: &'a HashSet<i64>,
        basis: Basis<'a>,
        roll: &[usize],
        rng: &mut Rng,
    ) -> Result<Settled<'a>, DbError> {
        let mut notes = Vec::new();
        let source = match basis {
            Basis::Again(r) => Some(r),
            _ => None,
        };
        let mut again = source.map(|_| draft.again.take().unwrap_or_default());

        // ---- origin
        let name: String = draft.name.trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect();
        let origin = draft.origin.and_then(|id| self.origins.iter().find(|o| o.id == id));
        let mut page = OriginDraft::default();
        page.name = name;
        page.set_level(draft.level.min(MAX_LEVEL));
        let mut options = TraitOptions::default();
        if let Some(o) = origin {
            page.select_origin(o.id);
            page.set_ghoul(draft.ghoul, o.can_ghoul);
            options = self.trait_options(o.id, page.is_ghoul());
            for id in &draft.traits {
                if !page.is_picked(*id) {
                    page.toggle_pick(*id, &options);
                }
            }
        }
        let allowed: Vec<i64> = books.iter().copied().collect();
        let mut done = [false; 5];
        done[0] = page.is_complete(&options) && origin.is_some_and(|o| origin_enabled(o.sourcebook_id, &allowed));
        let traits = page.final_traits(&options).unwrap_or_default();
        draft.level = page.level;
        draft.origin = page.origin_id();
        draft.ghoul = page.ghoul_checked();
        draft.traits = page.picks().to_vec();
        let mut packs = Vec::new();
        for row in self.backgrounds.iter().filter(|b| b.trait_id.is_some_and(|t| options.options.contains(&t))) {
            packs.push(db.load_kit(row).await?);
        }

        // everything after that is for a character of this origin
        let mut start = CharacterRecord::new(String::new(), String::new(), String::new(), draft.origin.unwrap_or(0));
        (start.name, start.level, start.xp, start.trait_ids) = (page.name.clone(), draft.level, page.starting_xp(), traits.clone());
        draft.name = page.name;

        // ---- SPECIAL
        let gifted = traits.contains(&ids::traits::GIFTED);
        let mut special = SpecialDraft::new(origin_kind(&start), gifted);
        if let (Some(old), Some(a), true) = (source, &mut again, done[0]) {
            let now = (start.origin_id, traits.contains(&ids::traits::GHOUL), gifted);
            let same = a.special_for.is_some_and(|(o, ghoul, g)| OriginKind::from_origin(o, ghoul) == origin_kind(&start) && g == gifted);
            if !same {
                let carried = again::special_of(old).map(|from| SpecialDraft::carried(origin_kind(&start), gifted, &from));
                let from = carried.unwrap_or_else(|| special.clone());
                (draft.mode, draft.gifted) = (from.assignment.mode(), from.gifted.clone());
                draft.values = Attribute::ALL.map(|x| from.assignment.value(x));
                a.skills_for = None;
            }
            a.special_for = Some(now);
        }
        special.assignment.set_mode(draft.mode);
        if draft.mode == SpecialMode::Custom {
            let max = |a| special.assignment.limits().assign_max(a);
            let _ = special.assignment.set_custom_values(Attribute::ALL.map(|a| draft.values[a.index()].unwrap_or(ASSIGN_MIN).clamp(ASSIGN_MIN, max(a))));
        } else {
            for a in Attribute::ALL {
                if let Some(v) = draft.values[a.index()] {
                    let _ = special.assignment.assign(a, v);
                }
            }
        }
        if gifted {
            for a in &draft.gifted {
                if special.gifted.len() < GIFTED_PICKS && !special.gifted.contains(a) {
                    special.gifted.push(*a);
                }
            }
        }
        draft.values = Attribute::ALL.map(|a| special.assignment.value(a));
        draft.gifted = special.gifted.clone();
        done[1] = special.is_complete();

        // ---- skills, then the perks, which can change both
        if let (Some(old), Some(a), true) = (source, &mut again, done[0] && done[1]) {
            let now = (draft.level, sorted(&traits));
            if a.skills_for.as_ref() != Some(&now) {
                self.carried(old, &mut draft, &traits, &special);
                notes.push(format!("the skills and perks start from {}'s again, as far as this origin and level allow", old.name.trim()));
                a.skills_for = Some(now);
            }
        }
        let extra = source.map_or(0, |old| again::extra_ranks(old, draft.level));
        let (mut plan, mut before, mut working, mut unfit) = (None, None, None, None);
        if let Some(values) = special.final_special().filter(|_| origin.is_some()) {
            let mut p = SkillPlan::new(draft.level, &traits, values[Attribute::Intelligence]);
            for slot in 0..p.slots().len() {
                if let Some(Some(skill)) = draft.tags.get(slot).filter(|_| !p.slot_is_fixed(slot)) {
                    let _ = p.set_tag(slot, Some(*skill));
                }
            }
            let mut ranks = SkillSet::new();
            Skill::ALL.into_iter().for_each(|s| ranks[s] = draft.ranks.get(&s).copied().unwrap_or(0).clamp(0, p.max_base(s)));
            let over: i32 = Skill::ALL.into_iter().map(|s| (draft.ranks.get(&s).copied().unwrap_or(0) - ranks[s]).max(0)).sum();
            if over > 0 {
                notes.push(format!("{over} skill rank{} over the maximum at this level went back to your skill points", if over == 1 { "" } else { "s" }));
            }
            draft.tags = (0..p.slots().len()).map(|i| p.tag(i)).collect();
            draft.ranks = ranks.iter().collect();
            start.special = Some(values);
            start.gifted = special.gifted.clone();
            start.skill_ranks = Some(ranks);
            start.tags = p.tagged();
            start.flagged = draft.flagged.iter().copied().filter(|id| self.perks.iter().any(|p| p.id == *id)).collect();
            draft.flagged = start.flagged.clone();
            start.level = draft.level - 1;
            if let Some(old) = source {
                // a magazine they still remember, they remember at this level
                let fresh = old.magazine_perks();
                start.reading = old.book_perks().into_iter().map(|id| (id, if fresh.contains(&id) { start.level } else { u32::MAX })).collect();
            }

            let count = LevelChange::new(true).perk_count(&start);
            let mut change = LevelChange::new(true);
            draft.picks.truncate(MAX_LEVEL as usize + 1);
            for pick in draft.picks.drain(..) {
                change.picks.push(pick);
                let taken = change.picks.iter().filter(|p| p.id == pick.id).count();
                let why = match self.perks.iter().find(|p| p.id == pick.id) {
                    None => Err("there's no such perk".into()),
                    Some(p) if taken > p.ranks as usize => Err("it has no more ranks".into()),
                    _ if change.picks.len() > count => Err("that's one too many at this level".into()),
                    _ => change.apply(&start),
                };
                if let Err(why) = why {
                    change.picks.pop();
                    notes.push(format!("{} was taken back: {why}", self.perk_name(pick.id)));
                }
            }
            let ctx = LevelCtx { record: &start, perks: &self.perks, books };
            unfit = change.problem(&ctx);
            working = change.working(&ctx);
            working.iter_mut().for_each(|w| w.plan.set_extra(extra));
            // a tag from a perk can put a skill over its maximum
            for (skill, n) in working.iter().flat_map(|w| w.plan.ranks().iter()) {
                let back = draft.ranks.insert(skill, n).unwrap_or(n) - n;
                if back > 0 {
                    notes.push(format!("tagging {} put it over its maximum: {back} rank{} went back to your skill points", skill.name(), if back == 1 { "" } else { "s" }));
                }
            }
            done[2] = working.as_ref().is_some_and(|w| w.plan.is_complete());
            done[3] = done[2] && change.picks.len() == count && unfit.is_none();
            draft.picks = change.picks;
            (plan, before) = (Some(p), Some(start));
        }

        // ---- background
        let mut kit = None;
        if let Some(o) = origin {
            let fits = |b: &&BackgroundRow| offered(b, o.id, &traits) && books.contains(&b.sourcebook_id);
            let mut chosen = draft.background.take();
            let mut row = chosen.as_ref().and_then(|c| self.backgrounds.iter().find(|b| b.id == c.id)).filter(fits);
            if row.is_none() {
                row = only_pack(&self.backgrounds, |b| books.contains(&b), o.id, &traits);
                chosen = row.map(|b| Chosen { id: b.id, ..Chosen::default() });
            }
            if let (Some(row), Some(mut c)) = (row, chosen) {
                c.kept = match basis {
                    Basis::New => false,
                    Basis::Unfinished(r) => c.kept && r.background_id == Some(row.id),
                    Basis::Again(_) => again.as_ref().is_some_and(|a| a.carry),
                };
                let k = db.load_kit(row).await?;
                if c.kept {
                    (c.picks, c.rolls) = Default::default();
                } else {
                    for (picks, part) in c.picks.iter_mut().zip(&k.parts) {
                        picks.resize(part.groups.len(), None);
                        for (pick, group) in picks.iter_mut().zip(&part.groups) {
                            *pick = pick.filter(|i| *i < group.options.len());
                        }
                    }
                    c.rolls.resize(k.rolls().len(), None);
                    for i in roll {
                        if let Some(seed) = c.rolls.get_mut(*i) {
                            *seed = Some(new_seed(rng));
                        }
                    }
                    if c.ammo == 0 {
                        c.ammo = new_seed(rng);
                    }
                }
                done[4] = c.kept || (c.picks.iter().flatten().all(Option::is_some) && c.rolls.iter().all(Option::is_some));
                draft.background = Some(c);
                kit = Some(k);
            }
        } else {
            draft.background = None;
        }
        // each step needs the ones before it
        for i in 1..done.len() {
            done[i] &= done[i - 1];
        }
        draft.again = again;
        Ok(Settled { book: self, books, basis, draft, notes, origin, options, traits, special, plan, start: before, working, unfit, kit, packs, done })
    }
}

impl Settled<'_> {
    fn rolled(&self) -> Vec<Option<Rolled>> {
        let (Some(c), Some(kit)) = (&self.draft.background, &self.kit) else { return Vec::new() };
        let tables = kit.rolls().into_iter().zip(&c.rolls);
        tables.map(|(table, seed)| seed.map(|s| self.book.tables.roll(table, &mut dice(s, (0, 0))))).collect()
    }

    fn ammo(&self, key: (i64, usize), quantity: &str) -> u32 {
        roll_quantity(&mut dice(self.draft.background.as_ref().map_or(0, |c| c.ammo), key), quantity)
    }

    fn inventory(&self) -> Option<Inventory> {
        let (c, kit) = (self.draft.background.as_ref()?, self.kit.as_ref()?);
        if c.kept {
            return match self.basis {
                Basis::New => None,
                Basis::Unfinished(r) | Basis::Again(r) => Some(rows::record_inventory(r)),
            };
        }
        let ammo = kit.ammo(&c.picks);
        let quantity = |key| ammo.iter().find(|a| a.key == key).map_or(0, |a| self.ammo(key, &a.quantity));
        kit.inventory(&c.picks, self.rolled().iter().flatten(), quantity)
    }

    /// As it's stored. An unfinished one has the steps that are done;
    /// `finished` needs all of them.
    pub fn record(&self, id: &str, player: &str, party: &str, finished: bool) -> Result<CharacterRecord, DbError> {
        if !self.done[0] {
            return Err(DbError::Invalid("choose an origin first".into()));
        }
        if finished && !self.done.iter().all(|d| *d) {
            return Err(DbError::Invalid("not every step is done yet".into()));
        }
        let new = || CharacterRecord::new(String::new(), String::new(), String::new(), 0);
        let mut r = match self.basis {
            Basis::Unfinished(r) => r.clone(),
            _ => new(),
        };
        (r.id, r.player_id, r.party_id) = (id.into(), player.into(), party.into());
        r.name = self.draft.name.clone();
        r.level = self.draft.level;
        r.xp = fallout_core::derived::xp_for_level(r.level);
        r.origin_id = self.draft.origin.unwrap_or_default();
        r.trait_ids = self.traits.clone();
        r.flagged = self.draft.flagged.clone();
        let from = self.working.as_ref().filter(|_| self.done[1]).map(|w| w.record.clone()).unwrap_or_else(new);
        (r.special, r.gifted, r.trained) = (from.special, from.gifted, from.trained);
        (r.skill_ranks, r.tags, r.skilled) = (from.skill_ranks, from.tags, from.skilled);
        (r.perks, r.perk_choices) = (from.perks, from.perk_choices);
        let mut version = env!("CARGO_PKG_VERSION").split('.').map(|n| n.parse().unwrap_or(0));
        r.version = (version.next().unwrap_or(0), version.next().unwrap_or(0), version.next().unwrap_or(0));

        // (of an earlier step's change: the background waits to be right again)
        let settled = self.draft.background.as_ref().filter(|c| c.kept || (c.picks.iter().flatten().all(Option::is_some) && c.rolls.iter().all(Option::is_some)));
        let inventory = settled.and_then(|_| self.inventory());
        r.background_id = settled.map(|c| c.id).filter(|_| inventory.is_some());
        let inv = inventory.unwrap_or_default();
        (r.caps, r.misc, r.junk[0]) = (inv.caps as i64, inv.misc, inv.junk as i64);
        r.weapons = inv.weapons;
        r.apparel = inv.apparel.iter().map(|id| OwnedApparel { apparel_id: *id, ..OwnedApparel::default() }).collect();
        r.modules = inv.robot_modules.iter().map(|id| OwnedModule { module_id: *id, equipped: false }).collect();
        (r.consumables, r.gear, r.ammo) = (inv.consumables.into_iter().collect(), inv.gear.into_iter().collect(), inv.ammo.into_iter().collect());

        if finished {
            let facts = self.book.rules().facts(&r)?;
            let stats = derive(&facts);
            (r.luck_points, r.current_health) = (stats.max_luck_points as i64, stats.max_health as i64);
            let known: Vec<(usize, &ApparelPiece)> = r.apparel.iter().enumerate().filter_map(|(i, a)| Some((i, self.book.details.apparel.get(&a.apparel_id)?))).collect();
            let pieces: Vec<ApparelPiece> = known.iter().map(|(_, p)| (*p).clone()).collect();
            let worn: Vec<usize> = best_loadout(&pieces, facts.kind()).equipped.iter().map(|i| known[*i].0).collect();
            worn.into_iter().for_each(|i| r.apparel[i].equipped = true);
            r.accepted = true;
            if let Basis::Again(old) = self.basis {
                again::hand_over(old, &mut r, self.draft.again.as_ref().is_some_and(|a| a.carry));
            }
        }
        Ok(r)
    }

    pub fn may_be_saved(&self) -> bool {
        self.done[0]
    }
}

// ------------------------------------------------------------ what a page gets

/// The answer to a draft.
#[derive(Debug, Serialize)]
pub struct Making {
    pub draft: Draft,
    /// Of `Step::DECIDED`: done, and so are the ones before it.
    pub done: [bool; 5],
    pub notes: Vec<String>,
    pub step: StepView,
}

#[derive(Debug, Serialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum StepView {
    Origin(OriginView),
    Special(SpecialView),
    Skills(SkillsView),
    Perks(PerksView),
    Background(BackgroundView),
    Review(Box<ReviewView>),
    /// An earlier step isn't done.
    Early,
}

/// Something from a sourcebook to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    pub id: i64,
    pub name: String,
    pub book: String,
    /// Their party uses that book.
    pub allowed: bool,
}

#[derive(Debug, Serialize)]
pub struct OriginView {
    pub origins: Vec<Offer>,
    /// About the one chosen.
    pub text: String,
    pub can_ghoul: bool,
    /// Traits it gives.
    pub given: Vec<Told>,
    /// How many to pick of `options`.
    pub picks: usize,
    pub options: Vec<TraitOption>,
    pub problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TraitOption {
    pub id: i64,
    #[serde(flatten)]
    pub told: Told,
    /// The equipment that goes with it.
    pub pack: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SpecialView {
    pub modes: Vec<Mode>,
    /// The array's values not handed out yet.
    pub left: Vec<i32>,
    /// Points to hand out in all, when it's custom.
    pub points: Option<i32>,
    pub lines: Vec<AttributeView>,
    /// How many attributes the Gifted trait raises.
    pub gifted: usize,
}

#[derive(Debug, Serialize)]
pub struct Mode {
    pub key: SpecialMode,
    pub name: &'static str,
    pub values: Vec<i32>,
}

#[derive(Debug, Serialize)]
pub struct AttributeView {
    pub key: Attribute,
    pub name: &'static str,
    pub text: String,
    /// What it can be, from an array.
    pub options: Vec<i32>,
    pub min: i32,
    pub max: i32,
    /// What the origin adds.
    pub bonus: i32,
    /// With everything that adds to it so far.
    pub result: Option<i32>,
    pub best: i32,
}

#[derive(Debug, Serialize)]
pub struct SkillsView {
    pub slots: Vec<SlotView>,
    pub points: i32,
    pub lines: Vec<SkillView>,
}

#[derive(Debug, Serialize)]
pub struct SlotView {
    pub name: String,
    /// The trait says which.
    pub fixed: bool,
    /// The traits' come first.
    pub locked: bool,
    pub options: Vec<Named>,
}

#[derive(Debug, Serialize)]
pub struct SkillView {
    pub key: Skill,
    pub name: &'static str,
    pub attribute: &'static str,
    /// The attribute's value: with the skill, the target number.
    pub value: i32,
    pub text: String,
    /// The most that points can buy.
    pub max: i32,
    pub tagged: bool,
    /// From being tagged and from perks.
    pub bonus: i32,
}

#[derive(Debug, Serialize)]
pub struct PerksView {
    pub count: usize,
    /// In words, as in the draft.
    pub picked: Vec<String>,
    pub cards: Vec<PerkCard>,
    pub problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BackgroundView {
    pub list: Vec<Offer>,
    pub text: String,
    pub given: Vec<String>,
    pub choices: Vec<ChoiceView>,
    pub ammo: Vec<String>,
    pub rolls: Vec<RollView>,
}

#[derive(Debug, Serialize)]
pub struct ChoiceView {
    /// Where it is in `Chosen::picks`.
    pub part: usize,
    pub at: usize,
    pub name: &'static str,
    pub options: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RollView {
    pub name: &'static str,
    pub result: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReviewView {
    pub sheet: Sheet,
}

impl Settled<'_> {
    pub fn view(self, step: Step) -> Result<Making, DbError> {
        let at = Step::DECIDED.iter().position(|s| *s == step).unwrap_or(5);
        let step = if self.done[..at].iter().any(|d| !d) { StepView::Early } else { self.step(step)? };
        Ok(Making { step, draft: self.draft, done: self.done, notes: self.notes })
    }

    fn offer(&self, id: i64, name: &str, book: i64) -> Offer {
        let of = self.book.sourcebooks.iter().find(|b| b.id == book);
        Offer { id, name: name.into(), book: of.map_or_else(String::new, |b| b.name.clone()), allowed: self.books.contains(&book) }
    }

    fn step(&self, step: Step) -> Result<StepView, DbError> {
        let b = self.book;
        Ok(match step {
            Step::Origin => {
                let mut origins: Vec<&OriginRow> = b.origins.iter().collect();
                origins.sort_by_key(|o| o.sourcebook_id);
                StepView::Origin(OriginView {
                    origins: origins.iter().map(|o| self.offer(o.id, &o.name, o.sourcebook_id)).collect(),
                    text: self.origin.map(|o| o.description.clone()).unwrap_or_default(),
                    can_ghoul: self.origin.is_some_and(|o| o.can_ghoul),
                    given: self.options.forced.iter().map(|t| b.trait_told(*t)).collect(),
                    picks: self.options.picks,
                    options: self.options.options.iter().map(|t| {
                        let pack = self.packs.iter().find(|k| k.row.trait_id == Some(*t));
                        TraitOption { id: *t, told: b.trait_told(*t), pack: pack.map(|k| k.summary(&b.names)).unwrap_or_default() }
                    }).collect(),
                    problem: self.origin.filter(|o| !self.books.contains(&o.sourcebook_id)).map(|_| "your party doesn't use this origin's sourcebook".into()),
                })
            }
            Step::Special => {
                let a = &self.special.assignment;
                let (limits, mods) = (self.special.limits(), self.special.mods());
                StepView::Special(SpecialView {
                    modes: SpecialMode::ALL.into_iter().map(|m| Mode { key: m, name: m.label(), values: m.preset().map(Vec::from).unwrap_or_default() }).collect(),
                    left: a.remaining_values(),
                    points: (a.mode() == SpecialMode::Custom).then_some(fallout_core::special::CUSTOM_POINTS),
                    lines: Attribute::ALL.into_iter().map(|x| AttributeView {
                        key: x,
                        name: x.name(),
                        text: b.special_info.iter().find(|i| i.id == x.id()).map(|i| i.description.clone()).unwrap_or_default(),
                        options: a.assignable_options(x),
                        min: ASSIGN_MIN,
                        max: limits.assign_max(x),
                        bonus: limits.bonus(x),
                        result: a.value(x).map(|v| fallout_core::final_value(v, x, &limits, &mods)),
                        best: limits.final_max(x),
                    }).collect(),
                    gifted: if self.special.has_gifted { GIFTED_PICKS } else { 0 },
                })
            }
            Step::Skills => {
                let (Some(plan), Some(w)) = (&self.plan, &self.working) else { return Ok(StepView::Early) };
                // (what a perk tags can't be tagged again)
                let by_perk: Vec<Skill> = w.plan.tagged().into_iter().filter(|(_, from)| matches!(from, TagSource::Perk(_))).map(|(s, _)| s).collect();
                StepView::Skills(SkillsView {
                    slots: plan.slots().iter().enumerate().map(|(i, slot)| SlotView {
                        name: match slot.source {
                            TagSource::Trait(id) => format!("trait: {}", b.trait_told(id).name),
                            _ => "tag skill".into(),
                        },
                        fixed: plan.slot_is_fixed(i),
                        locked: plan.slot_locked(i),
                        options: plan.slot_options(i).into_iter().filter(|s| !by_perk.contains(s)).map(|s| Named { key: s, name: s.name() }).collect(),
                    }).collect(),
                    points: w.plan.points_total(),
                    lines: Skill::ALL.into_iter().map(|s| SkillView {
                        key: s,
                        name: s.name(),
                        attribute: s.attribute().abbreviation(),
                        value: w.facts.special[s.attribute()],
                        text: b.skill_info.iter().find(|i| i.id == s.id()).map(|i| format!("Examples: {}\n\n{}", i.examples, i.description)).unwrap_or_default(),
                        max: w.plan.max_base(s),
                        tagged: w.plan.is_tagged(s),
                        bonus: w.plan.effective(s) - w.plan.base(s),
                    }).collect(),
                })
            }
            Step::Perks => {
                let (Some(start), Some(w)) = (&self.start, &self.working) else { return Ok(StepView::Early) };
                let count = LevelChange::new(true).perk_count(start);
                let picking = self.draft.picks.len() < count;
                let left = w.plan.points_remaining();
                let points = match left {
                    0 => None,
                    1.. => Some(format!("your perks gave you {left} more skill point{}: spend {} on the skills step", if left == 1 { "" } else { "s" }, if left == 1 { "it" } else { "them" })),
                    _ => Some(format!("{} more skill points are spent than you have now: take some back on the skills step", -left)),
                };
                StepView::Perks(PerksView {
                    count,
                    picked: self.draft.picks.iter().map(|p| format!("{}{}", b.perk_name(p.id), p.describe())).collect(),
                    cards: if picking { b.cards(true, w, &self.draft.flagged, self.books) } else { Vec::new() },
                    problem: self.unfit.clone().or(points),
                })
            }
            Step::Background => {
                let Some(origin) = self.origin else { return Ok(StepView::Early) };
                let list = b.backgrounds.iter().filter(|x| offered(x, origin.id, &self.traits)).map(|x| self.offer(x.id, &x.name, x.sourcebook_id)).collect();
                let mut view = BackgroundView { list, text: String::new(), given: Vec::new(), choices: Vec::new(), ammo: Vec::new(), rolls: Vec::new() };
                let (Some(c), Some(kit)) = (&self.draft.background, &self.kit) else { return Ok(StepView::Background(view)) };
                view.text = kit.row.description.clone();
                if c.kept {
                    return Ok(StepView::Background(view));
                }
                view.given.push(format!("{} caps", kit.row.caps));
                view.given.extend(kit.row.misc.iter().cloned());
                view.given.extend((kit.row.junk > 0).then(|| format!("{} junk", kit.row.junk)));
                view.given.extend(kit.extras.gear.iter().map(|g| name_of(&b.names.gear, *g, "gear")));
                for (part, all) in kit.parts.iter().enumerate() {
                    let label = |i| kit.label(&b.names, part, i);
                    view.given.extend(all.fixed.iter().map(label));
                    view.choices.extend(all.groups.iter().enumerate().map(|(at, g)| ChoiceView {
                        part,
                        at,
                        name: PART_NAMES[part],
                        options: g.options.iter().map(|o| o.items.iter().map(label).collect::<Vec<_>>().join(" + ")).collect(),
                    }));
                }
                view.ammo = kit.ammo(&c.picks).iter().map(|a| format!("{} {} (rolled from {})", self.ammo(a.key, &a.quantity), name_of(&b.names.ammo, a.ammo_id, "ammo"), a.quantity)).collect();
                view.rolls = kit.rolls().iter().zip(self.rolled()).map(|(t, r)| RollView { name: t.label(), result: r.map(|r| rolled_label(&b.names, &r)) }).collect();
                StepView::Background(view)
            }
            Step::Review => StepView::Review(Box::new(ReviewView { sheet: b.sheet(&self.record("", "", "", true)?, &[], "", "")? })),
        })
    }
}
