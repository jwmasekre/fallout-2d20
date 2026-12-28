//! Who and what goes with a character (8.8.0), as plain values for the web
//! version's sheet: their companion and allies, and the party's vehicles.

use fallout_core::combat::RangeBand;
use fallout_core::rules::{about_vehicle_quality, base_name, RULES};
use fallout_core::vehicle::{Owned, Part};
use fallout_core::CharacterRecord;
use serde::Serialize;

use crate::play::{Change, Played, Told};
use crate::{damage_type_name, dr_cell, dr_text, Db, DbError, NamedText, NpcBlock, NpcRole, NpcStats, PartyNpc, SKILL_COLUMNS, SPECIAL_NAMES};

/// More Luck points, or injuries in one place, than anyone has.
const MOST: i64 = 99;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Point {
    pub at: usize,
    pub name: String,
    pub value: i64,
    pub tagged: bool,
    /// A point can go into it now.
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompanionSheet {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    /// "Level 3, Mutated Mammal, Normal Creature (17 XP)"
    pub line: String,
    pub about: String,
    pub health: i64,
    pub max_health: i64,
    pub luck: i64,
    pub injuries: Vec<String>,
    /// Where it can be injured.
    pub places: Vec<&'static str>,
    pub attributes: Vec<Point>,
    pub skills: Vec<Point>,
    pub facts: Vec<Told>,
    /// About its resistances and HP.
    pub remarks: Vec<String>,
    pub attacks: Vec<Told>,
    pub abilities: Vec<Told>,
    pub items: String,
    /// The level it can go up to: its owner's.
    pub level_to: Option<u32>,
    pub attribute_points: i64,
    pub skill_points: i64,
    pub perk_points: i64,
    /// Perks it could take now.
    pub perks: Vec<Told>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub d20: String,
    pub name: String,
    pub physical: i64,
    pub energy: i64,
    /// What the injury does, when it has one.
    pub injured: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VehicleSheet {
    pub id: String,
    pub name: String,
    /// Whose it is; the party's without.
    pub owner: Option<String>,
    pub kind: String,
    pub about: Vec<String>,
    pub wrecked: bool,
    pub health: i64,
    pub max_health: i64,
    pub fuel: i64,
    pub max_fuel: i64,
    pub facts: Vec<Told>,
    pub places: Vec<Location>,
    pub qualities: Vec<Told>,
    pub weapons: Vec<Told>,
    pub mods: Vec<Told>,
    /// Miles it can still go.
    pub reach: i64,
    pub trunk: Vec<String>,
}

fn told(name: impl Into<String>, text: impl Into<String>) -> Told {
    Told { name: name.into(), text: text.into(), of: None }
}

fn named(list: &[NamedText]) -> Vec<Told> {
    list.iter().map(|t| told(t.name.clone().unwrap_or_default(), t.text.clone())).collect()
}

/// Defense, resistances and such of a stat block, and remarks about them.
pub fn facts_of(block: &NpcBlock) -> (Vec<Told>, Vec<String>) {
    let number = |v: Option<i64>| v.map_or("-".to_string(), |v| v.to_string());
    let defense = block.defense_note.as_ref().map_or(number(block.defense), |note| format!("{} ({note})", number(block.defense)));
    let mut facts = vec![told("defense", defense), told("initiative", number(block.initiative))];
    match &block.stats {
        NpcStats::Creature { melee, guns, other, .. } => {
            facts.extend([("melee", melee), ("guns", guns), ("other", other)].into_iter().filter_map(|(k, v)| v.map(|v| told(k, v.to_string()))));
        }
        NpcStats::Character { carry_weight, melee_bonus, .. } => {
            facts.extend(melee_bonus.map(|b| told("melee", format!("+{b} CD"))));
            facts.extend(carry_weight.map(|c| told("carries", format!("{c} lbs."))));
        }
    }
    facts.extend([
        told("phys. DR", dr_cell(block.phys_dr, &block.phys_by_location)),
        told("energy DR", dr_cell(block.enrg_dr, &block.enrg_by_location)),
        told("rad. DR", dr_cell(block.rads_dr, &block.rads_by_location)),
        told("poison DR", block.pois_dr.map_or("-".into(), dr_text)),
    ]);
    let mut remarks: Vec<String> = block.dr_note.iter().cloned().collect();
    remarks.extend(block.hits.special_injuries());
    remarks.extend(block.health_note.iter().map(|t| format!("HP {t}")));
    remarks.extend(match &block.stats {
        NpcStats::Character { special_note, .. } => special_note.clone(),
        _ => None,
    });
    (facts, remarks)
}

/// Its attacks and abilities.
pub fn attacks_of(block: &NpcBlock) -> (Vec<Told>, Vec<Told>) {
    (block.attacks.iter().map(|a| told(format!("{}: {}", a.name, a.test()), a.damage_line())).collect(), named(&block.abilities))
}

fn sheet(n: &PartyNpc, owner: &CharacterRecord, perks: &[NamedText]) -> CompanionSheet {
    let block = n.dressed().to_block("");
    let creature = n.draft.is_creature();
    let companion = n.role == NpcRole::Companion;
    let point = |at: usize, name: &str, value: i64, tagged: bool, open: bool| Point { at, name: name.into(), value, tagged, open };
    let open = companion && n.pending_attributes > 0;
    let attributes = match &block.stats {
        NpcStats::Creature { body, mind, .. } => vec![point(0, "Body", *body, false, open), point(1, "Mind", *mind, false, open)],
        NpcStats::Character { special, .. } => SPECIAL_NAMES.iter().zip(special).enumerate().map(|(i, (name, v))| point(i, name, *v, false, open)).collect(),
    };
    let skills = if creature {
        Vec::new()
    } else {
        let open = |i| companion && n.clone().spend_skill(i).is_ok();
        SKILL_COLUMNS
            .iter()
            .enumerate()
            .map(|(i, (_, name))| point(i, name, n.draft.skills[i], n.draft.tags[i], open(i)))
            .filter(|p| p.open || p.value > 0 || p.tagged)
            .collect()
    };
    let (facts, remarks) = facts_of(&block);
    let (attacks, abilities) = attacks_of(&block);
    let perk_points = if companion { n.perks_left().max(0) } else { 0 };
    CompanionSheet {
        id: n.id.clone(),
        name: n.name().into(),
        role: n.role.label(),
        line: block.level_line(),
        about: block.description.clone().unwrap_or_default(),
        health: n.current_health,
        max_health: n.max_health(),
        luck: n.luck_points,
        injuries: n.injuries.clone(),
        places: n.draft.hits().locations(),
        attributes,
        skills,
        facts,
        remarks,
        attacks,
        abilities,
        items: block.items.join(", "),
        level_to: (companion && i64::from(owner.level) > n.draft.level).then_some(owner.level),
        attribute_points: if companion { n.pending_attributes } else { 0 },
        skill_points: if companion && !creature { n.pending_skills } else { 0 },
        perk_points,
        perks: if perk_points > 0 { named(perks).into_iter().filter(|p| !n.companion_perks.contains(&p.name) && !n.draft.has_ability(&p.name)).collect() } else { Vec::new() },
    }
}

/// A vehicle; `trunk` is "Stimpak x2".
pub fn vehicle_sheet(id: &str, name: &str, owner: Option<&str>, state: &Owned, trunk: &[String]) -> VehicleSheet {
    let driven = state.driven();
    let v = &driven.vehicle;
    let mut facts = vec![
        told("speed", format!("{} of {}", driven.speed(state.health, &state.injuries), v.speed)),
        told("overland", format!("{} mph", v.mph)),
        told("scale", v.scale.to_string()),
        told("cover", v.cover_text()),
        told("impact", format!("{} CD", v.impact)),
        told("passengers", v.passengers.to_string()),
        told("injured by", format!("{} or more from a hit", v.critical_at())),
        told("1 fuel", format!("{} miles", state.miles_each(false))),
    ];
    if !v.passengers_note.trim().is_empty() {
        facts.push(told("passengers", v.passengers_note.trim()));
    }
    let quality = |q: &String| {
        // one a mod gave it can be a weapon's (Unreliable)
        let base = base_name(q);
        let rule = about_vehicle_quality(q).or_else(|| RULES.iter().find(|r| r.key.starts_with("q_") && r.title.to_lowercase() == base));
        told(q.clone(), rule.map_or(String::new(), |r| r.short.replace("attack with it", "use it")))
    };
    let weapon = |(i, w): (usize, &fallout_core::vehicle::Mounted)| {
        let range = RangeBand::parse(&w.range).map_or("-", |b| b.name());
        let mut text = format!("{} CD {} damage, fire rate {}, range {range}, {}", w.damage, damage_type_name(&w.dtype), w.rate, w.skill);
        for list in [&w.effects, &w.qualities].into_iter().filter(|l| !l.is_empty()) {
            text.push_str(&format!("; {}", list.join(", ")));
        }
        told(if driven.weapon_out(i, &state.injuries) { format!("{} (out: injured)", w.name) } else { w.name.clone() }, text)
    };
    let mut about: Vec<String> = [&state.about, &v.about].into_iter().filter(|t| !t.trim().is_empty()).cloned().collect();
    about.dedup();
    VehicleSheet {
        id: id.into(),
        name: name.into(),
        owner: owner.map(String::from),
        kind: v.name.clone(),
        about,
        wrecked: state.wrecked,
        health: state.health,
        max_health: v.health,
        fuel: state.fuel,
        max_fuel: v.max_fuel,
        facts,
        places: v
            .rows()
            .into_iter()
            .map(|(low, high, p)| Location {
                d20: if low == high { low.to_string() } else { format!("{low}-{high}") },
                name: p.name.clone(),
                physical: p.physical,
                energy: p.energy,
                injured: state.injuries.contains(&p.name).then(|| Part::of(&p.name).effect()),
            })
            .collect(),
        qualities: v.qualities.iter().map(quality).collect(),
        weapons: v.weapons.iter().enumerate().map(weapon).collect(),
        mods: state.mods.iter().map(|m| told(m.name.clone(), m.text())).collect(),
        reach: state.reach(false),
        trunk: trunk.to_vec(),
    }
}

/// Follows this character, in their party.
fn follows(n: &PartyNpc, r: &CharacterRecord) -> bool {
    n.role != NpcRole::Npc && n.owner_id.as_deref() == Some(r.id.as_str()) && n.party_id == r.party_id
}

impl Db {
    /// A character's companion and allies.
    pub async fn companions(&self, r: &CharacterRecord) -> Result<Vec<CompanionSheet>, DbError> {
        let mut all = self.npcs_owned_by(&r.id).await?;
        all.sort_by_key(|n| n.role != NpcRole::Companion);
        let perks = if all.is_empty() { Vec::new() } else { self.companion_perk_list().await? };
        Ok(all.iter().filter(|n| follows(n, r)).map(|n| sheet(n, r, &perks)).collect())
    }

    /// The changes a player makes to a companion or ally of theirs.
    pub(crate) async fn play_companion(&self, r: &CharacterRecord, change: &Change, out: &mut Played) -> Result<(), DbError> {
        let gone = || DbError::Invalid("that companion isn't with them any more: look again".into());
        let id = match change {
            Change::CompanionHealth { id, .. }
            | Change::CompanionLuck { id, .. }
            | Change::CompanionInjury { id, .. }
            | Change::CompanionLevel { id }
            | Change::CompanionAttribute { id, .. }
            | Change::CompanionSkill { id, .. }
            | Change::CompanionPerk { id, .. } => id,
            _ => return Err(gone()),
        };
        let mut n = match self.companion(id).await {
            Ok(n) if follows(&n, r) => n,
            Ok(_) | Err(DbError::NotFound(_)) => return Err(gone()),
            Err(e) => return Err(e),
        };
        let grows = matches!(change, Change::CompanionLevel { .. } | Change::CompanionAttribute { .. } | Change::CompanionSkill { .. } | Change::CompanionPerk { .. });
        if grows && n.role != NpcRole::Companion {
            out.refused = Some("only companions level up with their owner".into());
            return Ok(());
        }
        let done = match change {
            Change::CompanionHealth { by, .. } => {
                n.current_health = crate::play::count(n.current_health, *by, n.max_health());
                Ok(())
            }
            Change::CompanionLuck { by, .. } => {
                n.luck_points = crate::play::count(n.luck_points, *by, MOST);
                Ok(())
            }
            Change::CompanionInjury { place, by, .. } => {
                let here = |n: &PartyNpc| n.injuries.iter().filter(|i| *i == place).count() as i64;
                // (a place of the GM's own can be treated, not added to)
                let most = if n.draft.hits().locations().contains(&place.as_str()) { MOST } else { here(&n) };
                let want = crate::play::count(here(&n), *by, most);
                while here(&n) < want {
                    n.injuries.push(place.clone());
                }
                while here(&n) > want {
                    let i = n.injuries.iter().rposition(|i| i == place).ok_or_else(gone)?;
                    n.injuries.remove(i);
                }
                Ok(())
            }
            Change::CompanionLevel { .. } => {
                let notes = n.level_companion_to(i64::from(r.level));
                if !notes.is_empty() {
                    out.notes.push(format!("{}: {}", n.name(), notes.join(", ")));
                }
                Ok(())
            }
            Change::CompanionAttribute { at, .. } => n.spend_attribute(*at),
            Change::CompanionSkill { at, .. } => n.spend_skill(*at),
            Change::CompanionPerk { name, .. } => {
                let list = self.companion_perk_list().await?;
                let perk = list.iter().find(|p| p.name.as_deref() == Some(name)).ok_or_else(gone)?;
                n.add_companion_perk(perk)
            }
            _ => Ok(()),
        };
        match done {
            Ok(()) => self.put_party_npc(&n).await?,
            Err(why) => out.refused = Some(why),
        }
        Ok(())
    }
}
