//! Playing a character (8.1.0): the changes the sheet's buttons make, with
//! the rules behind them, and the sheet itself as plain values. The app and
//! the web version's pages do the same things through [`Db::play`].

use std::collections::HashMap;

use fallout_core::store::Goods;
use fallout_core::junk::{self, Known, Material};
use fallout_core::derived::{full_health, health_with_rads, xp_for_level, xp_to_next_level, IMMUNE};
use fallout_core::{
    adjust, can_equip, defenses, derive, effective_facts, ids, ApparelKind, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, ConsumableInfo, Limb,
    LevelChange, LevelCtx, LootTables, OriginKind, OriginTraitRow, OwnedApparel, Perk, ReadingState, Rng, Skill,
};
use serde::{Deserialize, Serialize};

use crate::rows::{self, INJURY_SLOT_NAMES};
use crate::items::{self, Carried, Item, MaterialLine, Misc, Slot};
use crate::catalog::PerkStep;
use crate::{ActiveEffect, BackgroundRow, Conditions, Db, DbError, ItemDetails, ItemNames, ModChange, ModKind, OriginRow, SkillRow, SourcebookRow, SpecialRow, StackKind, TraitRow, NIL_ID, PageRefs};

/// The part of the game data that changes are decided by.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
    pub perks: &'a [Perk],
    pub consumables: &'a HashMap<i64, ConsumableInfo>,
    pub conditions: &'a Conditions,
}

/// One thing done on the sheet. What's changed is said by how much, not what
/// it becomes, so two people's changes add up. `at` is a place in the
/// character's list, and `id` the item that should be there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Change {
    Luck { by: i64 },
    Health { by: i64 },
    Rads { by: i64 },
    Caps { by: i64 },
    Xp { by: i64 },
    /// 0 common, 1 uncommon, 2 rare
    Junk { slot: usize, by: i64 },
    /// `INJURY_SLOT_NAMES`
    Injury { slot: usize, by: i64 },
    Ammo { id: i64, by: i64 },
    /// Load a weapon with a kind of ammunition.
    Load { at: usize, id: i64, ammo: i64 },
    /// Put on or take off; for a frame, get in or out.
    Wear { at: usize, id: i64, on: bool },
    Module { at: usize, id: i64, on: bool },
    /// A power armor piece's health.
    Piece { at: usize, id: i64, by: i64 },
    /// Use up one consumable.
    Use { id: i64 },
    EndEffect { at: usize, name: String },
    /// Roll whether a consumable is addictive to them. Only rolls.
    RollAddiction { id: i64, doses: u32 },
    Addicted { id: i64 },
    /// `was`: what they looked like when the writing began.
    Notes { was: String, text: String },
    // ---- what they carry (8.2.0)
    Stack { kind: StackKind, id: i64, by: i64 },
    Add { kind: OwnedKind, id: i64 },
    Remove { kind: OwnedKind, at: usize, id: i64 },
    /// Another one just like it: mods, legendary effect and all (8.26.0).
    Copy { kind: OwnedKind, at: usize, id: i64 },
    AddMisc { text: String },
    RemoveMisc { at: usize, text: String },
    /// Mods in the inventory, picked for an item.
    CarriedMod { kind: ModKind, id: i64, for_id: Option<i64>, by: i64 },
    /// `id` is the item's.
    Attach { kind: ModKind, at: usize, id: i64, mod_id: i64, for_id: Option<i64> },
    Detach { kind: ModKind, at: usize, id: i64, mod_id: i64 },
    /// `None` takes it off.
    Legendary { kind: ModKind, at: usize, id: i64, legendary: Option<i64> },
    /// A power armor piece onto a frame; what's in its place comes off.
    OnFrame { at: usize, id: i64, frame: usize },
    OffFrame { at: usize, id: i64 },
    /// Every piece on a frame back to full health.
    RepairFrame { at: usize, id: i64 },
    /// Specific junk.
    Material { name: String, by: i64 },
    /// Says what some of the generic junk is.
    Identify { name: String, n: u32 },
    /// Says it of all that's left of a rarity, at random.
    Guess { slot: usize },
    /// Breaks a junk item among their own things down, in one of its ways.
    BreakDown { at: usize, text: String, way: usize },
    // ---- levels (8.3.0)
    /// `from`: the level they had when the choosing began.
    Level { from: u32, change: LevelChange },
    /// Marks a perk to find it again.
    Flag { id: i64, on: bool },
    /// They've read what teaches this perk (8.4.0), just now; or not.
    Read { id: i64, on: bool },
    // ---- their companion and allies (8.8.0), by the NPC's id: `company.rs`
    CompanionHealth { id: String, by: i64 },
    CompanionLuck { id: String, by: i64 },
    CompanionInjury { id: String, place: String, by: i64 },
    /// Up to its owner's level.
    CompanionLevel { id: String },
    /// `CompanionSheet::attributes`
    CompanionAttribute { id: String, at: usize },
    CompanionSkill { id: String, at: usize },
    CompanionPerk { id: String, name: String },
}

/// Things kept one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnedKind {
    Weapon,
    Apparel,
    Module,
}

/// What came of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Played {
    /// Things to tell them.
    pub notes: Vec<String>,
    /// Why it wasn't done.
    pub refused: Option<String>,
    /// An addictive one was used: the roll is still to come.
    pub addictive: Option<Addictive>,
    pub rolled: Option<Rolled>,
    /// They may be cured of one addiction, of their choice.
    pub cure_one: bool,
    /// Where the weapon is now, when a mod took another weapon with it.
    pub at: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Addictive {
    pub id: i64,
    pub name: String,
    pub rating: i64,
    pub alcohol: bool,
    #[serde(flatten)]
    pub rules: fallout_core::AddictionRules,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rolled {
    pub id: i64,
    pub faces: Vec<String>,
    pub effects: u32,
    pub addicted: bool,
}

/// More than anyone adds at once.
const MOST: i64 = 1_000_000;

/// Of one thing, and of things kept one by one.
const MOST_OF_ONE: i64 = 99_999;
const MOST_THINGS: usize = 500;

/// How long the text of an own thing can be.
const MISC_LENGTH: usize = 300;

pub(crate) fn count(have: i64, by: i64, max: i64) -> i64 {
    adjust(have, by.clamp(-MOST, MOST), 0, max)
}

/// Health after `by`. Adding never takes away, when they have more than their
/// maximum for a while.
fn health(have: i64, by: i64, max: i64) -> i64 {
    let to = count(have, by, max);
    if by > 0 { to.max(have) } else { to }
}

fn kind(r: &CharacterRecord) -> OriginKind {
    OriginKind::from_origin(r.origin_id, r.trait_ids.contains(&ids::traits::GHOUL))
}

fn gone() -> DbError {
    DbError::Invalid("that isn't there any more: look again".into())
}

/// In power armor with a mod that re-rolls addiction rolls (Blood Cleanser).
fn blood_cleanser(details: &ItemDetails, apparel: &[OwnedApparel]) -> bool {
    let Some(frame) = details.frame_worn(apparel) else {
        return false;
    };
    apparel
        .iter()
        .filter(|a| a.on_frame == Some(frame))
        .flat_map(|a| a.mod_ids.iter())
        .filter_map(|m| details.apparel_mods.get(m))
        .any(|m| m.effects.iter().any(|e| e.to_lowercase().contains("addiction roll")))
}

impl Rules<'_> {
    pub fn facts(&self, r: &CharacterRecord) -> Result<CharacterFacts, DbError> {
        r.facts(|id| self.perks.iter().find(|p| p.id == id).map(|p| p.name.clone()))
            .map(|f| self.details.geared(f, r))
            .ok_or_else(|| DbError::Invalid("this character isn't finished yet".into()))
    }

    fn addictive(&self, r: &CharacterRecord, info: &ConsumableInfo) -> Addictive {
        let rank = |perk| r.perks.iter().find(|(p, _)| *p == perk).map_or(0, |(_, n)| *n);
        let alcohol = fallout_core::is_alcoholic(&info.effects);
        let rules = fallout_core::addiction_rules(
            alcohol,
            rank(ids::perk::CHEM_RESISTANT),
            rank(ids::perk::PARTY_BOY_GIRL) > 0,
            blood_cleanser(self.details, &r.apparel),
        );
        Addictive { id: info.id, name: info.name.clone(), rating: info.addiction, alcohol, rules }
    }
}

impl Db {
    /// Makes one change to a character, by the rules. Refusals (this can't be
    /// worn over that) are an answer; errors are what shouldn't happen.
    pub async fn play(&self, id: &str, rules: &Rules<'_>, rng: &mut Rng, change: &Change) -> Result<Played, DbError> {
        let r = self.load_character(id).await?;
        let facts = rules.facts(&r)?;
        let stats = derive(&facts);
        let max_hp = i64::from(stats.max_health);
        let full_hp = i64::from(full_health(&facts));
        let mut out = Played::default();
        match change {
            Change::Luck { by } => self.set_luck_points(id, count(r.luck_points, *by, stats.max_luck_points.into())).await?,
            Change::Health { by } => self.set_current_health(id, health(r.current_health, *by, max_hp)).await?,
            Change::Rads { by } => {
                let rads = count(r.rad_points, *by, MOST);
                self.set_rads(id, rads, health_with_rads(full_hp, rads, r.current_health)).await?;
            }
            Change::Caps { by } => self.set_caps(id, count(r.caps, *by, i64::from(i32::MAX))).await?,
            Change::Xp { by } => self.set_xp(id, count(r.xp as i64, *by, i64::from(i32::MAX))).await?,
            Change::Junk { slot, by } => {
                let have = r.junk.get(*slot).ok_or_else(gone)?;
                self.set_junk(id, *slot, count(*have, *by, i64::from(i32::MAX))).await?;
            }
            Change::Injury { slot, by } => {
                let mut injuries = r.injuries;
                let n = injuries.get_mut(*slot).ok_or_else(gone)?;
                *n = count(*n, *by, 99);
                self.set_injuries(id, &injuries).await?;
            }
            Change::Ammo { id: ammo, by } => self.stack(&r, rules, StackKind::Ammo, *ammo, *by).await?,
            Change::Stack { kind, id: item, by } => self.stack(&r, rules, *kind, *item, *by).await?,
            Change::Load { at, id: weapon, ammo } => {
                let w = r.weapons.get(*at).filter(|w| w.weapon_id == *weapon).ok_or_else(gone)?;
                let takes = rules.details.weapon_ammo(w).filter(|a| a.fits.contains(ammo)).ok_or_else(gone)?;
                self.set_weapon_ammo(id, *at, Some(*ammo).filter(|a| *a != takes.usual)).await?;
            }
            Change::Wear { at, id: item, on } => {
                let a = r.apparel.get(*at).filter(|a| a.apparel_id == *item).ok_or_else(gone)?;
                out.refused = self.wear(&r, rules, *at, a, *on).await?;
            }
            Change::Module { at, id: module, on } => {
                r.modules.get(*at).filter(|m| m.module_id == *module).ok_or_else(gone)?;
                self.set_module_equipped(id, *at, *on).await?;
            }
            Change::Piece { at, id: item, by } => {
                let a = r.apparel.get(*at).filter(|a| a.apparel_id == *item).ok_or_else(gone)?;
                let max = rules.details.piece_health(a);
                self.set_apparel_damage(id, *at, max - count(rules.details.piece_current_health(a), *by, max)).await?;
            }
            Change::Use { id: item } => {
                let info = rules.consumables.get(item).ok_or_else(|| DbError::NotFound(format!("consumable {item}")))?;
                self.take(&r, rules, rng, info, full_hp, stats.damage_resistance.radiation >= IMMUNE, &mut out).await?;
            }
            Change::EndEffect { at, name } => {
                let effects = self.load_effects(id).await?;
                let e = effects.get(*at).filter(|e| e.name == *name).ok_or_else(gone)?;
                self.end_effect(id, e.id).await?;
            }
            Change::RollAddiction { id: item, doses } => {
                let info = rules.consumables.get(item).ok_or_else(gone)?;
                let a = rules.addictive(&r, info);
                let roll = fallout_core::roll_addiction(rng, a.rules.dice((*doses).min(50)), a.rating);
                let faces = roll.faces.iter().map(|f| fallout_core::combat_face_label(*f).to_string()).collect();
                out.rolled = Some(Rolled { id: *item, faces, effects: roll.effects, addicted: roll.addicted && a.rules.immune.is_none() });
            }
            Change::Addicted { id: item } => {
                rules.consumables.get(item).filter(|c| c.addiction > 0).ok_or_else(gone)?;
                self.add_addiction(id, *item).await?;
            }
            Change::Notes { was, text } => {
                if r.notes != *was && r.notes != *text {
                    out.refused = Some("the notes were changed somewhere else in the meantime".into());
                } else {
                    self.set_notes(id, text).await?;
                }
            }
            Change::Level { from, change } => {
                if *from != r.level {
                    out.refused = Some(format!("they're level {} now: look again", r.level));
                    return Ok(out);
                }
                let books = self.perk_books(&r.party_id).await?;
                match change.check(&LevelCtx { record: &r, perks: rules.perks, books: &books }) {
                    Ok(done) => self.save_level_change(&PerkStep::of(&done)?, done.level).await?,
                    Err(why) => out.refused = Some(why),
                }
            }
            Change::Flag { id: perk, on } => {
                if !rules.perks.iter().any(|p| p.id == *perk) {
                    return Err(gone());
                }
                self.set_flagged(id, *perk, *on).await?;
            }
            Change::Read { id: perk, on } => {
                rules.perks.iter().find(|p| p.id == *perk && p.is_read()).ok_or_else(gone)?;
                self.set_read(id, *perk, on.then_some(r.level)).await?;
            }
            Change::CompanionHealth { .. }
            | Change::CompanionLuck { .. }
            | Change::CompanionInjury { .. }
            | Change::CompanionLevel { .. }
            | Change::CompanionAttribute { .. }
            | Change::CompanionSkill { .. }
            | Change::CompanionPerk { .. } => self.play_companion(&r, change, &mut out).await?,
            other => self.pack(&r, rules, rng, other, &mut out).await?,
        }
        Ok(out)
    }

    async fn stack(&self, r: &CharacterRecord, rules: &Rules<'_>, kind: StackKind, item: i64, by: i64) -> Result<(), DbError> {
        let (list, names) = match kind {
            StackKind::Ammo => (&r.ammo, &rules.names.ammo),
            StackKind::Consumable => (&r.consumables, &rules.names.consumables),
            StackKind::Gear => (&r.gear, &rules.names.gear),
        };
        if !names.contains_key(&item) {
            return Err(gone());
        }
        let have: u32 = list.iter().filter(|(x, _)| *x == item).map(|(_, q)| *q).sum();
        self.set_stack(&r.id, kind, item, count(have.into(), by, MOST_OF_ONE) as u32).await
    }

    /// Changes to what they carry.
    async fn pack(&self, r: &CharacterRecord, rules: &Rules<'_>, rng: &mut Rng, change: &Change, out: &mut Played) -> Result<(), DbError> {
        let id = r.id.as_str();
        let (details, names) = (rules.details, rules.names);
        let weapon = |at: usize, item: i64| r.weapons.get(at).filter(|w| w.weapon_id == item).ok_or_else(gone);
        let apparel = |at: usize, item: i64| r.apparel.get(at).filter(|a| a.apparel_id == item).ok_or_else(gone);
        match change {
            Change::Add { kind, id: item } => {
                let (known, have) = match kind {
                    OwnedKind::Weapon => (names.weapons.contains_key(item), r.weapons.len()),
                    OwnedKind::Apparel => (names.apparel.contains_key(item), r.apparel.len()),
                    OwnedKind::Module => (names.robot_modules.contains_key(item), r.modules.len()),
                };
                if !known {
                    return Err(gone());
                }
                if have >= MOST_THINGS {
                    out.refused = Some("that's more than anyone can carry".into());
                    return Ok(());
                }
                match kind {
                    OwnedKind::Weapon => self.add_weapon(id, *item).await,
                    OwnedKind::Apparel => self.add_apparel(id, *item).await,
                    OwnedKind::Module => self.add_module(id, *item).await,
                }
            }
            Change::Remove { kind, at, id: item } => match kind {
                OwnedKind::Weapon => {
                    weapon(*at, *item)?;
                    self.remove_weapon(id, *at).await
                }
                OwnedKind::Apparel => {
                    apparel(*at, *item)?;
                    self.remove_apparel(id, *at).await
                }
                OwnedKind::Module => {
                    r.modules.get(*at).filter(|m| m.module_id == *item).ok_or_else(gone)?;
                    self.remove_module(id, *at).await
                }
            },
            Change::Copy { kind, at, id: item } => {
                let mut new = r.clone();
                let have = match kind {
                    OwnedKind::Weapon => {
                        new.weapons.push(weapon(*at, *item)?.clone());
                        r.weapons.len()
                    }
                    OwnedKind::Apparel => {
                        // (in the pack, not on them or a frame)
                        new.apparel.push(OwnedApparel { equipped: false, on_frame: None, ..apparel(*at, *item)?.clone() });
                        r.apparel.len()
                    }
                    OwnedKind::Module => {
                        r.modules.get(*at).filter(|m| m.module_id == *item).ok_or_else(gone)?;
                        new.modules.push(fallout_core::OwnedModule { module_id: *item, equipped: false });
                        r.modules.len()
                    }
                };
                if have >= MOST_THINGS {
                    out.refused = Some("that's more than anyone can carry".into());
                    return Ok(());
                }
                self.replace_character(&new).await
            }
            Change::AddMisc { text } => {
                let text = text.trim();
                if text.is_empty() || text.chars().count() > MISC_LENGTH || r.misc.len() >= MOST_THINGS {
                    out.refused = Some(format!("say what it is in 1 to {MISC_LENGTH} letters"));
                    return Ok(());
                }
                let mut list = r.misc.clone();
                list.push(text.to_string());
                self.set_misc(id, &list).await
            }
            Change::RemoveMisc { at, text } => {
                r.misc.get(*at).filter(|m| *m == text).ok_or_else(gone)?;
                let mut list = r.misc.clone();
                list.remove(*at);
                self.set_misc(id, &list).await
            }
            Change::CarriedMod { kind, id: item, for_id, by } => {
                let (list, slots) = match kind {
                    ModKind::Weapon => (&r.weapon_mods, &details.weapon_mod_slots),
                    ModKind::Apparel => (&r.apparel_mods, &details.apparel_mod_slots),
                };
                let have = list.iter().filter(|m| m.mod_id == *item && m.for_id == *for_id).map(|m| m.quantity).sum::<u32>();
                // (one they have already may be from before the item changed)
                let fits = for_id.and_then(|f| slots.get(&f)).is_some_and(|s| s.iter().any(|s| s.mods.contains(item)));
                if have == 0 && !fits {
                    return Err(gone());
                }
                self.set_carried_mod(id, *kind, *item, *for_id, count(have.into(), *by, MOST_OF_ONE) as u32).await
            }
            Change::Attach { kind, at, id: item, mod_id, for_id } => {
                let on = match kind {
                    ModKind::Weapon => &weapon(*at, *item)?.mod_ids,
                    ModKind::Apparel => &apparel(*at, *item)?.mod_ids,
                };
                out.refused = items::blocked(details, *kind, *item, on, *mod_id);
                if out.refused.is_none() {
                    self.modify(r, details, *kind, *at, ModChange::Attach { mod_id: *mod_id, for_id: *for_id }, out).await?;
                }
                Ok(())
            }
            Change::Detach { kind, at, id: item, mod_id } => {
                match kind {
                    ModKind::Weapon => drop(weapon(*at, *item)?),
                    ModKind::Apparel => drop(apparel(*at, *item)?),
                }
                self.modify(r, details, *kind, *at, ModChange::Detach(*mod_id), out).await
            }
            Change::Legendary { kind, at, id: item, legendary } => {
                match kind {
                    ModKind::Weapon => drop(weapon(*at, *item)?),
                    ModKind::Apparel => drop(apparel(*at, *item)?),
                }
                if let Some(l) = legendary {
                    if !details.legendary_options(*kind == ModKind::Weapon, *item).iter().any(|o| o.id == *l) {
                        return Err(gone());
                    }
                }
                self.set_legendary(*kind, id, *at, *legendary).await
            }
            Change::OnFrame { at, id: item, frame } => {
                let a = apparel(*at, *item)?;
                let piece = details.apparel.get(&a.apparel_id).ok_or_else(gone)?;
                let is_frame = r.apparel.get(*frame).is_some_and(|f| details.frames.contains(&f.apparel_id));
                if !is_frame || piece.kind != ApparelKind::PowerArmor || details.frames.contains(item) || a.on_frame.is_some() {
                    return Err(gone());
                }
                let there = |x: &OwnedApparel| {
                    x.on_frame == Some(*frame) && details.apparel.get(&x.apparel_id).is_some_and(|p| p.covers.iter().any(|l| piece.covers.contains(l)))
                };
                self.attach_to_frame(id, *at, *frame, r.apparel.iter().position(there)).await
            }
            Change::OffFrame { at, id: item } => {
                apparel(*at, *item)?;
                self.detach_from_frame(id, *at).await
            }
            Change::RepairFrame { at, id: item } => {
                apparel(*at, *item)?;
                for (i, _) in r.apparel.iter().enumerate().filter(|(_, a)| a.on_frame == Some(*at) && a.health_lost > 0) {
                    self.set_apparel_damage(id, i, 0).await?;
                }
                Ok(())
            }
            Change::Material { name, by } => {
                let m = Material::named(name).ok_or_else(gone)?;
                let have = i64::from(r.materials.get(&m).copied().unwrap_or(0));
                self.add_material(id, m, count(have, *by, MOST_OF_ONE) - have).await
            }
            Change::Identify { name, n } => {
                let m = Material::named(name).ok_or_else(gone)?;
                self.identify_junk(id, &Known::from([(m, *n)])).await
            }
            Change::Guess { slot } => {
                if *slot > 2 {
                    return Err(gone());
                }
                let what = junk::guess(rng, *slot, r.generic_junk(*slot).min(MOST_OF_ONE as u32));
                self.identify_junk(id, &what).await?;
                if !what.is_empty() {
                    out.notes.push(format!("it's {}", junk::text(&what)));
                }
                Ok(())
            }
            Change::BreakDown { at, text, way } => {
                r.misc.get(*at).filter(|m| *m == text).ok_or_else(gone)?;
                let item = junk::item_name(&fallout_core::crafting::split_misc(text).0).ok_or_else(gone)?;
                let ways = junk::parts(item);
                let got = ways.get(*way).ok_or_else(gone)?.roll(rng);
                self.salvage_junk_item(id, item, &got).await?;
                out.notes.push(format!("{item}: {}", if got.is_empty() { "nothing usable".into() } else { junk::text(&got) }));
                Ok(())
            }
            // the rest is done in `play`
            _ => Ok(()),
        }
    }

    async fn modify(&self, r: &CharacterRecord, details: &ItemDetails, kind: ModKind, at: usize, change: ModChange, out: &mut Played) -> Result<(), DbError> {
        out.at = Some(match kind {
            ModKind::Weapon => self.change_weapon_mod(&r.id, at, change, details).await?,
            ModKind::Apparel => self.change_apparel_mod(&r.id, at, change).await?,
        });
        Ok(())
    }

    /// Why not, when it can't be worn.
    async fn wear(&self, r: &CharacterRecord, rules: &Rules<'_>, at: usize, a: &OwnedApparel, on: bool) -> Result<Option<String>, DbError> {
        let details = rules.details;
        // a frame: get in or out
        if details.frames.contains(&a.apparel_id) {
            if on {
                if let Err(block) = fallout_core::can_wear_power_armor(kind(r)) {
                    return Ok(Some(block.message()));
                }
            }
            self.set_in_frame(&r.id, at, on).await?;
            return Ok(None);
        }
        if a.on_frame.is_some() {
            return Ok(Some("that piece is on a frame; take it off the frame first".into()));
        }
        if on {
            let worn: Vec<ApparelPiece> = r
                .apparel
                .iter()
                .enumerate()
                .filter(|(j, x)| *j != at && x.equipped && x.on_frame.is_none() && !details.frames.contains(&x.apparel_id))
                .filter_map(|(_, x)| details.apparel.get(&x.apparel_id).cloned())
                .collect();
            if let Some(piece) = details.apparel.get(&a.apparel_id) {
                if let Err(block) = can_equip(&worn, piece, kind(r)) {
                    return Ok(Some(block.message()));
                }
            }
        }
        self.set_apparel_equipped(&r.id, at, on).await?;
        Ok(None)
    }

    /// Eating, drinking, injecting.
    #[allow(clippy::too_many_arguments)]
    async fn take(&self, r: &CharacterRecord, rules: &Rules<'_>, rng: &mut Rng, info: &ConsumableInfo, full_hp: i64, no_rads: bool, out: &mut Played) -> Result<(), DbError> {
        let rank = |id: i64| r.perks.iter().find(|(p, _)| *p == id).map_or(0, |(_, n)| *n);
        let (info, mut by) = fallout_core::for_perks(info, rank);
        let info = &info;
        let (gained, rolled) = fallout_core::irradiated(rng, info, rank(ids::perk::LEAD_BELLY), no_rads);
        let mut now = fallout_core::use_consumable(info, r.current_health, full_hp, r.rad_points, gained);
        if !rolled.is_empty() {
            now.notes.insert(0, rolled);
        }
        by.extend(fallout_core::after_healing(&mut now, r.current_health, full_hp, gained, rank));
        if !by.is_empty() {
            now.notes.push(format!("counted: {}", by.join(", ")));
        }
        if fallout_core::is_alcoholic(&info.effects) {
            // (the app doesn't know when a scene starts)
            if rank(ids::perk::HAPPY_GO_LUCKY) > 0 {
                now.notes.push("Happy Go Lucky: 1 Luck point back for the first drink in a scene".into());
            }
            if rank(ids::perk::TALK_YOURSELF_SOBER) > 0 {
                now.notes.push("Talk Yourself Sober: 1 Luck point until the end of the scene".into());
            }
        }
        // a publication: its perk can be learned from now on
        let taught = info.teaches.and_then(|t| rules.perks.iter().find(|p| p.id == t));
        if taught.is_some_and(|p| !p.from_magazine()) {
            // (a rare book does nothing by itself)
            (now.lasting, now.notes) = (None, Vec::new());
        }
        self.use_consumable(&r.id, info.id, now.health, now.rads, now.lasting.as_ref()).await?;
        if let Some(p) = taught {
            self.set_read(&r.id, p.id, Some(r.level)).await?;
            let state = r.reading_state(p, r.level);
            let what = if p.from_magazine() { "its perk".to_string() } else { format!("an hour's read; {}", p.name) };
            let how = if state == ReadingState::Learned { "is learned already".into() } else { state.text(p) };
            out.notes.push(format!("{}: {what} {how}", info.name));
        }
        if !now.notes.is_empty() {
            out.notes.push(format!("{}: {}", info.name, now.notes.join(", ")));
        }
        let conditions = rules.conditions;
        match fallout_core::addiction_cure(&info.effects) {
            // Addictol, Radscorpion Egg Omelette...: every addiction that can be cured
            fallout_core::AddictionCure::All => {
                let curable: Vec<i64> =
                    r.addictions.iter().copied().filter(|c| !conditions.addiction_type_of(*c).is_some_and(|t| t.permanent)).collect();
                self.remove_addictions(&r.id, &curable).await?;
            }
            // Chem Suppressant: the player picks one to cure
            fallout_core::AddictionCure::One if !r.addictions.is_empty() => {
                out.cure_one = true;
                out.notes.push(format!("{}: cure one addiction", info.name));
            }
            _ => {}
        }
        // an addictive one asks for the addiction roll, unless the character
        // already has that addiction
        let of = conditions.addiction_of.get(&info.id).copied();
        let already = r.addictions.iter().any(|c| *c == info.id || (of.is_some() && conditions.addiction_of.get(c).copied() == of));
        if info.addiction > 0 && already {
            let name = conditions.addiction_type_of(info.id).map(|t| t.name.clone()).unwrap_or_else(|| format!("{} addiction", info.name));
            out.notes.push(format!("already has {name}: no addiction roll"));
        } else if info.addiction > 0 {
            out.addictive = Some(rules.addictive(r, info));
        }
        Ok(())
    }

    pub async fn load_rulebook(&self) -> Result<Rulebook, DbError> {
        Ok(Rulebook {
            origins: self.load_origins().await?,
            backgrounds: self.load_backgrounds().await?,
            traits: self.load_traits().await?,
            perks: self.load_perks().await?,
            names: self.load_item_names().await?,
            details: self.load_item_details().await?,
            consumables: self.load_consumables().await?,
            conditions: self.load_conditions().await?,
            sourcebooks: self.load_sourcebooks().await?,
            origin_traits: self.load_all_origin_traits().await?,
            special_info: self.load_special_info().await?,
            skill_info: self.load_skill_info().await?,
            tables: self.load_loot_tables().await?,
            goods: self.load_goods().await?,
            pages: self.load_page_refs().await?,
        })
    }
}

/// The game data a sheet is made with. It's big: keep it.
pub struct Rulebook {
    pub origins: Vec<OriginRow>,
    pub backgrounds: Vec<BackgroundRow>,
    pub traits: Vec<TraitRow>,
    pub perks: Vec<Perk>,
    pub names: ItemNames,
    pub details: ItemDetails,
    pub consumables: HashMap<i64, ConsumableInfo>,
    pub conditions: Conditions,
    // (for making characters)
    pub sourcebooks: Vec<SourcebookRow>,
    pub origin_traits: HashMap<i64, Vec<OriginTraitRow>>,
    pub special_info: Vec<SpecialRow>,
    pub skill_info: Vec<SkillRow>,
    pub tables: LootTables,
    // (for trading)
    pub goods: Goods,
    /// Where things are in the books.
    pub pages: PageRefs,
}

// ------------------------------------------------------------------ the sheet

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Told {
    pub name: String,
    pub text: String,
    /// What it is in `Rulebook::pages`: ("perks", 12).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<(&'static str, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sheet {
    pub id: String,
    pub name: String,
    pub player: String,
    pub party: String,
    pub origin: Told,
    pub background: Told,
    pub level: u32,
    pub xp: u64,
    /// To the next level; 0 or less when they can go up.
    pub xp_left: i64,
    /// What the level they have took.
    pub xp_level: u64,
    pub notes: String,
    pub special: Vec<Special>,
    pub luck: i64,
    pub max_luck: i64,
    pub health: i64,
    pub max_health: i64,
    /// Without radiation.
    pub full_health: i64,
    pub rads: i64,
    pub defense: i32,
    pub initiative: i32,
    pub melee: i32,
    /// "immune" or a number, like the limbs'.
    pub poison: String,
    pub fatigue: i64,
    pub addictions: Vec<Told>,
    pub diseases: Vec<Told>,
    /// Perks at work right now.
    pub states: Vec<String>,
    pub effects: Vec<Told>,
    pub skills: Vec<SkillLine>,
    pub limbs: Vec<LimbLine>,
    pub weapons: Vec<WeaponLine>,
    pub apparel: Vec<Worn>,
    pub modules: Vec<Worn>,
    pub consumables: Vec<Stack>,
    pub ammo: Vec<Stack>,
    pub gear: Vec<Stack>,
    pub mods: Vec<Carried>,
    pub misc: Vec<Misc>,
    pub caps: i64,
    pub junk: [i64; 3],
    pub specific_junk: bool,
    pub materials: Vec<MaterialLine>,
    /// With specific junk: how much of each rarity isn't known yet.
    pub generic: [u32; 3],
    pub weight: i64,
    pub max_weight: i32,
    pub traits: Vec<Told>,
    pub perks: Vec<Told>,
    /// The publications they've read.
    pub reading: Vec<Read>,
}

/// Something they've read, or could have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Read {
    /// The perk it teaches.
    pub id: i64,
    pub name: String,
    /// What the perk does; begins with its name when that isn't the same.
    pub text: String,
    /// How it stands.
    pub state: ReadingState,
    pub says: String,
}

/// Everything there is to read, by name: the perk each teaches, and what that
/// does. A perk nothing teaches goes by its own name.
pub fn publications(perks: &[Perk], consumables: &HashMap<i64, ConsumableInfo>) -> Vec<Item> {
    let mut titles: HashMap<i64, &ConsumableInfo> = HashMap::new();
    for c in consumables.values() {
        if let Some(perk) = c.teaches {
            titles.entry(perk).and_modify(|t| if c.id.unsigned_abs() < t.id.unsigned_abs() { *t = c }).or_insert(c);
        }
    }
    let mut out: Vec<Item> = perks
        .iter()
        .filter(|p| p.is_read())
        .map(|p| {
            let text = fallout_core::render_description(&p.description, 1);
            Item {
                id: p.id,
                name: titles.get(&p.id).map_or_else(|| format!("{} (in no book: the GM's say)", p.name), |c| c.name.clone()),
                text: if p.from_magazine() { text } else { format!("{}: {text}", p.name) },
                mods: false,
            }
        })
        .collect();
    items::by_name(&mut out);
    out
}

/// What they've read, by name.
pub fn reading(perks: &[Perk], consumables: &HashMap<i64, ConsumableInfo>, r: &CharacterRecord) -> Vec<Read> {
    if r.reading.is_empty() {
        return Vec::new();
    }
    let read = |x: Item| {
        let (_, level) = r.reading.iter().find(|(id, _)| *id == x.id)?;
        let perk = perks.iter().find(|p| p.id == x.id)?;
        let state = r.reading_state(perk, *level);
        Some(Read { id: x.id, name: x.name, text: x.text, state, says: state.text(perk) })
    };
    publications(perks, consumables).into_iter().filter_map(read).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Special {
    pub name: &'static str,
    pub value: i32,
    /// Something changes it for now.
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillLine {
    pub name: &'static str,
    pub attribute: &'static str,
    pub rank: i32,
    pub tagged: bool,
    /// The usual target number.
    pub target: i32,
    /// Critical on this or less.
    pub critical: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LimbLine {
    pub name: &'static str,
    pub physical: String,
    pub energy: String,
    pub radiation: String,
    /// Where its injuries are counted.
    pub slot: Option<usize>,
    pub injuries: i64,
    pub injury: &'static str,
    pub worn: Vec<String>,
    pub piece: Option<Piece>,
}

/// A piece of the power armor they're in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Piece {
    pub at: usize,
    pub id: i64,
    pub name: String,
    pub health: i64,
    pub max: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeaponLine {
    pub at: usize,
    pub id: i64,
    pub name: String,
    pub skill: String,
    pub target: String,
    pub tagged: bool,
    pub damage: String,
    pub kind: String,
    /// "10 CD Ph against robots"
    /// What changes its numbers, and by how much (8.26.0).
    pub why: Vec<String>,
    pub against: Option<String>,
    pub effects: String,
    pub rate: String,
    pub range: String,
    pub qualities: String,
    /// What it's loaded with, by name; "-" for none.
    pub ammo: String,
    pub loaded: Option<i64>,
    /// How much of that they carry.
    pub have: u32,
    /// What else it takes, when there's a choice.
    pub fits: Vec<Stack>,
    pub mods: String,
    pub slots: Vec<Slot>,
    /// Mods on it that aren't in any of its slots.
    pub stray: Vec<Stack>,
    pub legendary: Option<Told>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Stack {
    pub id: i64,
    pub name: String,
    pub have: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Worn {
    pub at: usize,
    pub id: i64,
    pub name: String,
    pub kind: &'static str,
    pub on: bool,
    /// A power armor frame: they get in and out.
    pub frame: bool,
    /// On a frame, so it can't be worn by itself.
    pub fixed: bool,
    pub text: String,
    /// The frame it's on.
    pub on_frame: Option<usize>,
    /// A power armor piece, which goes on a frame.
    pub power: bool,
    pub covers: Vec<&'static str>,
    /// "phys 2, energy 1", mods counted.
    pub resists: String,
    /// Of a power armor piece; 0 for what has none.
    pub health: i64,
    pub max: i64,
    pub slots: Vec<Slot>,
    pub stray: Vec<Stack>,
    pub legendary: Option<Told>,
}

/// What a consumable does.
pub(crate) fn consumable_text(info: &ConsumableInfo) -> String {
    let mut what: Vec<String> = Vec::new();
    if info.heals > 0 {
        what.push(format!("heals {}", info.heals));
    }
    if info.rads > 0 {
        what.push(format!("{} rads", info.rads));
    }
    what.extend(info.effects.iter().cloned());
    if what.is_empty() { String::new() } else { format!("{} ({})", what.join(", "), fallout_core::duration_label(&info.duration)) }
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE { "immune".into() } else { value.to_string() }
}

fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

impl Rulebook {
    pub fn rules(&self) -> Rules<'_> {
        Rules { details: &self.details, names: &self.names, perks: &self.perks, consumables: &self.consumables, conditions: &self.conditions }
    }

    /// The sheet of a finished character. `player` and `party` are names.
    pub fn sheet(&self, r: &CharacterRecord, effects: &[ActiveEffect], player: &str, party: &str) -> Result<Sheet, DbError> {
        let facts = self.rules().facts(r)?;
        let plan = r.plan().ok_or_else(|| DbError::Invalid("this character isn't finished yet".into()))?;
        let eff = effective_facts(&facts);
        let stats = derive(&eff);
        let d = &self.details;
        let worn = d.worn_set(&r.apparel);
        let resists = defenses(&facts, &worn);
        let frame = d.frame_worn(&r.apparel);
        let name_of = |map: &HashMap<i64, String>, id: i64, what: &str| map.get(&id).cloned().unwrap_or_else(|| format!("{what} {id}"));
        let have = |ammo: i64| r.ammo.iter().filter(|(x, _)| *x == ammo).map(|(_, q)| *q).sum::<u32>();
        let stacks = |list: &[(i64, u32)], names: &HashMap<i64, String>, what: &str| -> Vec<Stack> {
            list.iter().map(|(id, n)| Stack { id: *id, name: name_of(names, *id, what), have: *n, text: String::new() }).collect()
        };

        let mut states = Vec::new();
        if fallout_core::adrenaline_active(&facts) {
            states.push("adrenaline rush: strength counts as 10 while hurt".to_string());
        }
        if fallout_core::nerd_rage_active(&facts) {
            states.push("nerd rage: bonus DR and damage dice while under a quarter health".to_string());
        }
        if facts.perk_rank(ids::perk::INSPIRATIONAL) > 0 {
            states.push("inspirational: the party's maximum AP is +1".to_string());
        }
        if facts.perk_rank(ids::perk::BEWARE_THE_MAN_HANDLER) > 0 {
            states.push("beware the man handler: the party's maximum AP is +1".to_string());
        }
        states.extend(fallout_core::situational(&facts).into_iter().map(|(perk, what)| format!("{}: {what}", perk.to_lowercase())));

        let limbs = Limb::active_for(facts.kind()).into_iter().map(|limb| {
            let slot = INJURY_SLOT_NAMES.iter().position(|n| *n == limb.name());
            let r_ = resists.limbs.get(&limb).copied().unwrap_or_default();
            let piece = frame.and_then(|f| {
                r.apparel.iter().enumerate().find(|(_, a)| a.on_frame == Some(f) && d.apparel.get(&a.apparel_id).is_some_and(|p| p.covers.contains(&limb)))
            });
            LimbLine {
                name: limb.name(),
                physical: resistance(r_.physical),
                energy: resistance(r_.energy),
                radiation: resistance(r_.radiation),
                slot,
                injuries: slot.map_or(0, |s| r.injuries[s]),
                injury: fallout_core::combat::InjuryKind::of(limb.name()).effect(),
                worn: if frame.is_some() { Vec::new() } else { worn.iter().filter(|p| p.covers.contains(&limb)).map(|p| p.name.clone()).collect() },
                piece: piece.map(|(at, a)| Piece {
                    at,
                    id: a.apparel_id,
                    name: name_of(&self.names.apparel, a.apparel_id, "piece"),
                    health: d.piece_current_health(a),
                    max: d.piece_health(a),
                }),
            }
        });

        let weapons = rows::weapon_rows(&r.weapons, &facts, &plan, d, &self.names).into_iter().zip(&r.weapons).enumerate().map(|(at, (row, w))| {
            let takes = d.weapon_ammo(w);
            let fits = takes.iter().filter(|a| a.fits.len() > 1).flat_map(|a| {
                a.fits.iter().map(|id| Stack { id: *id, name: name_of(&self.names.ammo, *id, "ammo"), have: have(*id), text: d.ammo_effects(a.usual, *id).join(", ") })
            });
            let (slots, stray) = items::slots(d, ModKind::Weapon, w.weapon_id, &w.mod_ids, &r.weapon_mods);
            WeaponLine {
                at,
                id: w.weapon_id,
                against: row.against_text(),
                skill: row.skill_kind.map(|s| s.name().to_string()).unwrap_or(row.skill),
                name: row.name,
                why: row.why.lines(),
                target: row.tn,
                tagged: row.tagged,
                damage: row.damage,
                kind: row.damage_type,
                effects: one_line(&row.effects),
                rate: row.rate,
                range: rows::range_name(&row.range).to_string(),
                qualities: one_line(&row.qualities),
                ammo: row.ammo,
                loaded: takes.as_ref().map(|a| a.loaded),
                have: takes.as_ref().map_or(0, |a| have(a.loaded)),
                fits: fits.collect(),
                mods: row.mods,
                slots,
                stray,
                legendary: items::legendary(d, ModKind::Weapon, w.legendary_id),
            }
        });

        let apparel = r.apparel.iter().enumerate().map(|(at, a)| {
            let legendary = a.legendary_id.and_then(|l| d.armor_legendary.iter().find(|x| x.id == l));
            let name = name_of(&self.names.apparel, a.apparel_id, "apparel");
            let mut text = rows::apparel_mods_tooltip(d, &a.mod_ids);
            if let Some(l) = legendary {
                text = [text, format!("legendary: {}: {}", l.name, l.effect)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
            }
            let (slots, stray) = items::slots(d, ModKind::Apparel, a.apparel_id, &a.mod_ids, &r.apparel_mods);
            let piece = d.worn_piece(a);
            let frame = d.frames.contains(&a.apparel_id);
            Worn {
                at,
                id: a.apparel_id,
                name: legendary.map(|l| format!("{} {name}", l.name)).unwrap_or(name),
                kind: d.apparel.get(&a.apparel_id).map_or("other", |p| ApparelKind::label(p.kind)),
                on: a.on_frame.map_or(a.equipped, |f| r.apparel.get(f).is_some_and(|x| x.equipped)),
                frame,
                fixed: a.on_frame.is_some(),
                text,
                on_frame: a.on_frame,
                power: !frame && piece.as_ref().is_some_and(|p| p.kind == ApparelKind::PowerArmor),
                covers: piece.iter().flat_map(|p| p.covers.iter().map(|l| l.name())).collect(),
                resists: piece.map(|p| items::resistances(p.physical, p.energy, p.radiation)).unwrap_or_default(),
                health: d.piece_current_health(a),
                max: d.piece_health(a),
                slots,
                stray,
                legendary: items::legendary(d, ModKind::Apparel, a.legendary_id),
            }
        });
        let modules = r.modules.iter().enumerate().map(|(at, m)| Worn {
            at,
            id: m.module_id,
            name: name_of(&self.names.robot_modules, m.module_id, "module"),
            kind: "module",
            on: m.equipped,
            frame: false,
            fixed: false,
            text: String::new(),
            on_frame: None,
            power: false,
            covers: Vec::new(),
            resists: String::new(),
            health: 0,
            max: 0,
            slots: Vec::new(),
            stray: Vec::new(),
            legendary: None,
        });
        let mut consumables = stacks(&r.consumables, &self.names.consumables, "consumable");
        for c in &mut consumables {
            c.text = self.consumables.get(&c.id).map(consumable_text).unwrap_or_default();
        }
        let carried = |kind: ModKind, m: &fallout_core::CarriedMod| Carried {
            kind,
            id: m.mod_id,
            for_id: m.for_id,
            have: m.quantity,
            name: match kind {
                ModKind::Weapon => rows::carried_weapon_label(d, &self.names, m),
                ModKind::Apparel => rows::carried_apparel_label(d, &self.names, m),
            },
            text: match kind {
                ModKind::Weapon => rows::weapon_mod_summary(d, m.mod_id),
                ModKind::Apparel => d.apparel_mods.get(&m.mod_id).map(rows::apparel_mod_summary).unwrap_or_default(),
            },
        };
        let mods = r.weapon_mods.iter().map(|m| carried(ModKind::Weapon, m)).chain(r.apparel_mods.iter().map(|m| carried(ModKind::Apparel, m)));
        let addictions = crate::addictions_by_type(&self.conditions, &r.addictions).into_iter().map(|(kind, from)| match self.conditions.addiction_types.get(&kind) {
            Some(t) => Told { name: t.name.clone(), text: t.effect.clone(), of: None },
            None => Told { name: from.iter().map(|c| name_of(&self.names.consumables, *c, "consumable")).collect::<Vec<_>>().join(", "), text: String::new(), of: None },
        });
        let diseases = r.diseases.iter().filter_map(|id| self.conditions.diseases.iter().find(|x| x.id == *id));
        let origin = self.origins.iter().find(|o| o.id == r.origin_id);
        let background = self.backgrounds.iter().find(|b| Some(b.id) == r.background_id);

        Ok(Sheet {
            id: r.id.clone(),
            name: r.name.clone(),
            player: if r.player_id == NIL_ID { String::new() } else { player.to_string() },
            party: if r.party_id == NIL_ID { String::new() } else { party.to_string() },
            origin: origin.map(|o| Told { name: o.name.clone(), text: o.description.clone(), of: Some(("origins", o.id)) }).unwrap_or_default(),
            background: background.map(|b| Told { name: b.name.clone(), text: b.description.clone(), of: Some(("backgrounds", b.id)) }).unwrap_or_default(),
            level: r.level,
            xp: r.xp,
            xp_left: xp_to_next_level(r.level, r.xp),
            xp_level: xp_for_level(r.level),
            notes: r.notes.clone(),
            special: Attribute::ALL
                .into_iter()
                .map(|a| Special { name: a.abbreviation(), value: eff.special[a], changed: eff.special[a] != facts.special[a] })
                .collect(),
            luck: r.luck_points,
            max_luck: stats.max_luck_points.into(),
            health: r.current_health,
            max_health: stats.max_health.into(),
            full_health: full_health(&eff).into(),
            rads: r.rad_points,
            defense: stats.defense,
            initiative: stats.initiative,
            melee: stats.melee_damage.base,
            poison: resistance(resists.poison),
            fatigue: r.needs.total_fatigue() + facts.conditions.fatigue,
            addictions: addictions.collect(),
            diseases: diseases.map(|x| Told { name: x.name.clone(), text: x.effect.clone(), of: Some(("diseases", x.id)) }).collect(),
            states,
            effects: effects
                .iter()
                .map(|e| Told { name: e.name.clone(), text: format!("{} ({})", e.effects.join(", "), fallout_core::duration_label(&e.duration)), of: None })
                .collect(),
            skills: Skill::ALL
                .into_iter()
                .map(|s| {
                    let (rank, tagged) = (plan.effective(s), plan.is_tagged(s));
                    SkillLine {
                        name: s.name(),
                        attribute: s.attribute().abbreviation(),
                        rank,
                        tagged,
                        target: eff.special[s.attribute()] + rank,
                        critical: if tagged { rank.max(1) } else { 1 },
                    }
                })
                .collect(),
            limbs: limbs.collect(),
            weapons: weapons.collect(),
            apparel: apparel.collect(),
            modules: modules.collect(),
            consumables,
            ammo: stacks(&r.ammo, &self.names.ammo, "ammo"),
            gear: stacks(&r.gear, &self.names.gear, "gear"),
            mods: mods.collect(),
            misc: r.misc.iter().map(|m| items::misc(m, r.specific_junk)).collect(),
            caps: r.caps,
            junk: r.junk,
            specific_junk: r.specific_junk,
            materials: r.materials.iter().filter(|_| r.specific_junk).map(|(m, n)| MaterialLine { name: m.name(), rarity: m.rarity(), have: *n }).collect(),
            generic: if r.specific_junk { [0, 1, 2].map(|i| r.generic_junk(i)) } else { [0; 3] },
            weight: rows::total_weight(r, &facts, d),
            max_weight: stats.max_carry_weight,
            traits: r
                .trait_ids
                .iter()
                .filter_map(|id| self.traits.iter().find(|t| t.id == *id))
                .map(|t| Told { name: t.name.clone(), text: t.description.clone(), of: Some(("traits", t.id)) })
                .collect(),
            perks: r
                .perks
                .iter()
                .filter_map(|(id, rank)| self.perks.iter().find(|p| p.id == *id).map(|p| (p, *rank)))
                .map(|(p, rank)| Told {
                    name: if p.ranks > 1 { format!("{} (rank {rank})", p.name) } else { p.name.clone() },
                    text: fallout_core::render_description(&p.description, rank),
                    of: Some(("perks", p.id)),
                })
                .collect(),
            reading: reading(&self.perks, &self.consumables, r),
        })
    }
}
