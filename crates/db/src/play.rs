//! Playing a character (8.1.0): the changes the sheet's buttons make, with
//! the rules behind them, and the sheet itself as plain values. The app and
//! the web version's pages do the same things through [`Db::play`].

use std::collections::HashMap;

use fallout_core::derived::{full_health, health_with_rads, xp_for_level, xp_to_next_level, IMMUNE};
use fallout_core::{
    adjust, can_equip, defenses, derive, effective_facts, ids, ApparelKind, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, ConsumableInfo, Limb,
    OriginKind, OwnedApparel, Perk, Rng, Skill,
};
use serde::{Deserialize, Serialize};

use crate::rows::{self, INJURY_SLOT_NAMES};
use crate::{ActiveEffect, BackgroundRow, Conditions, Db, DbError, ItemDetails, ItemNames, OriginRow, StackKind, TraitRow, NIL_ID};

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

fn count(have: i64, by: i64, max: i64) -> i64 {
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
            Change::Ammo { id: ammo, by } => {
                if !rules.details.ammo.contains_key(ammo) {
                    return Err(gone());
                }
                let have: u32 = r.ammo.iter().filter(|(x, _)| x == ammo).map(|(_, q)| *q).sum();
                self.set_stack(id, StackKind::Ammo, *ammo, count(have.into(), *by, 99_999) as u32).await?;
            }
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
        }
        Ok(out)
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
        let lead_belly = r.perks.iter().find(|(p, _)| *p == ids::perk::LEAD_BELLY).map_or(0, |(_, r)| *r);
        let (gained, rolled) = fallout_core::irradiated(rng, info, lead_belly, no_rads);
        let mut now = fallout_core::use_consumable(info, r.current_health, full_hp, r.rad_points, gained);
        if !rolled.is_empty() {
            now.notes.insert(0, rolled);
        }
        let party = r.perks.iter().any(|(p, n)| *p == ids::perk::PARTY_BOY_GIRL && *n > 0);
        // Party Boy/Girl heals 2 HP drinking alcohol
        if party && fallout_core::is_alcoholic(&info.effects) {
            let most = (full_hp - now.rads).max(0);
            now.health = (now.health + 2).min(most.max(now.health));
        }
        self.use_consumable(&r.id, info.id, now.health, now.rads, now.lasting.as_ref()).await?;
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
}

// ------------------------------------------------------------------ the sheet

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Told {
    pub name: String,
    pub text: String,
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
    pub mods: Vec<Stack>,
    pub misc: Vec<String>,
    pub caps: i64,
    pub junk: [i64; 3],
    /// Specific junk is sorted in the full sheet.
    pub specific_junk: bool,
    pub materials: String,
    pub weight: i64,
    pub max_weight: i32,
    pub traits: Vec<Told>,
    pub perks: Vec<Told>,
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
            WeaponLine {
                at,
                id: w.weapon_id,
                against: row.against_text(),
                skill: row.skill_kind.map(|s| s.name().to_string()).unwrap_or(row.skill),
                name: row.name,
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
            }
        });

        let apparel = r.apparel.iter().enumerate().map(|(at, a)| {
            let legendary = a.legendary_id.and_then(|l| d.armor_legendary.iter().find(|x| x.id == l));
            let name = name_of(&self.names.apparel, a.apparel_id, "apparel");
            let mut text = rows::apparel_mods_tooltip(d, &a.mod_ids);
            if let Some(l) = legendary {
                text = [text, format!("legendary: {}: {}", l.name, l.effect)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
            }
            Worn {
                at,
                id: a.apparel_id,
                name: legendary.map(|l| format!("{} {name}", l.name)).unwrap_or(name),
                kind: d.apparel.get(&a.apparel_id).map_or("other", |p| ApparelKind::label(p.kind)),
                on: a.on_frame.map_or(a.equipped, |f| r.apparel.get(f).is_some_and(|x| x.equipped)),
                frame: d.frames.contains(&a.apparel_id),
                fixed: a.on_frame.is_some(),
                text,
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
        });
        let mut consumables = stacks(&r.consumables, &self.names.consumables, "consumable");
        for c in &mut consumables {
            if let Some(info) = self.consumables.get(&c.id) {
                let mut what: Vec<String> = Vec::new();
                if info.heals > 0 {
                    what.push(format!("heals {}", info.heals));
                }
                if info.rads > 0 {
                    what.push(format!("{} rads", info.rads));
                }
                what.extend(info.effects.iter().cloned());
                if !what.is_empty() {
                    c.text = format!("{} ({})", what.join(", "), fallout_core::duration_label(&info.duration));
                }
            }
        }
        let mods = rows::carried_rows(r, d, &self.names).into_iter().map(|(name, _, n)| Stack { id: 0, name, have: n.parse().unwrap_or(1), text: String::new() });
        let addictions = crate::addictions_by_type(&self.conditions, &r.addictions).into_iter().map(|(kind, from)| match self.conditions.addiction_types.get(&kind) {
            Some(t) => Told { name: t.name.clone(), text: t.effect.clone() },
            None => Told { name: from.iter().map(|c| name_of(&self.names.consumables, *c, "consumable")).collect::<Vec<_>>().join(", "), text: String::new() },
        });
        let diseases = r.diseases.iter().filter_map(|id| self.conditions.diseases.iter().find(|x| x.id == *id));
        let origin = self.origins.iter().find(|o| o.id == r.origin_id);
        let background = self.backgrounds.iter().find(|b| Some(b.id) == r.background_id);

        Ok(Sheet {
            id: r.id.clone(),
            name: r.name.clone(),
            player: if r.player_id == NIL_ID { String::new() } else { player.to_string() },
            party: if r.party_id == NIL_ID { String::new() } else { party.to_string() },
            origin: origin.map(|o| Told { name: o.name.clone(), text: o.description.clone() }).unwrap_or_default(),
            background: background.map(|b| Told { name: b.name.clone(), text: b.description.clone() }).unwrap_or_default(),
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
            diseases: diseases.map(|x| Told { name: x.name.clone(), text: x.effect.clone() }).collect(),
            states,
            effects: effects
                .iter()
                .map(|e| Told { name: e.name.clone(), text: format!("{} ({})", e.effects.join(", "), fallout_core::duration_label(&e.duration)) })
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
            misc: r.misc.clone(),
            caps: r.caps,
            junk: r.junk,
            specific_junk: r.specific_junk,
            materials: if r.specific_junk { fallout_core::junk::text(&r.materials) } else { String::new() },
            weight: rows::total_weight(r, &facts, d),
            max_weight: stats.max_carry_weight,
            traits: r
                .trait_ids
                .iter()
                .filter_map(|id| self.traits.iter().find(|t| t.id == *id))
                .map(|t| Told { name: t.name.clone(), text: t.description.clone() })
                .collect(),
            perks: r
                .perks
                .iter()
                .filter_map(|(id, rank)| self.perks.iter().find(|p| p.id == *id).map(|p| (p, *rank)))
                .map(|(p, rank)| Told {
                    name: if p.ranks > 1 { format!("{} (rank {rank})", p.name) } else { p.name.clone() },
                    text: fallout_core::render_description(&p.description, rank),
                })
                .collect(),
        })
    }
}
