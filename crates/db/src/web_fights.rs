//! A fight on two sides (8.11.0): the GM's desktop app and the GM's pages on
//! the web, both used at once. Unlike a store or a companion it can be made,
//! and deleted, on either. What was changed on one side only is taken over
//! piece by piece; HP and Luck changed on both add up, and for anything else
//! changed on both this side's counts.
//!
//! The web server keeps fights as this text, not in tables. It also gets the
//! NPCs of the codex, to add them to fights there: by themselves, for the GM's
//! pages only, never with the game data that goes to players.

use std::collections::{BTreeMap, HashMap};

use fallout_core::combat::RangeBand;
use fallout_core::vehicle::{Driven, Vehicle};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::encounters::{pair, Combatant, Encounter, RangeMode, Ranges, Source, Zone};
use crate::pieces::{merged, Kinds};
use crate::{Db, DbError, NpcDraft, NpcKind, NpcSummary};

#[derive(Debug, Clone, PartialEq)]
pub struct Fight {
    pub enc: Encounter,
    pub combatants: Vec<Combatant>,
    pub zones: Vec<Zone>,
    pub ranges: Ranges,
}

/// An NPC of the codex.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodexNpc {
    pub kind: NpcKind,
    pub id: String,
    pub book: String,
    /// The book's id (8.13.0).
    #[serde(default)]
    pub book_id: i64,
    pub draft: NpcDraft,
}

impl CodexNpc {
    /// By name.
    pub fn order(&self) -> (String, String) {
        (self.draft.name.to_lowercase(), self.id.clone())
    }

    /// As the codex lists it.
    pub fn summary(&self) -> NpcSummary {
        let d = &self.draft;
        NpcSummary {
            kind: self.kind,
            id: self.id.clone(),
            name: d.name.clone(),
            level: d.level,
            rank: d.rank_label(),
            keywords: d.keywords.clone(),
            family: d.family.clone(),
            sourcebook_id: self.book_id,
            sourcebook: self.book.clone(),
            xp: d.xp.unwrap_or(0),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Turn {
    round: i64,
    current: Option<String>,
    initiator: Option<String>,
    ended: bool,
}

#[derive(Serialize, Deserialize)]
struct SharedZone {
    name: String,
    sort: i64,
}

#[derive(Serialize, Deserialize)]
struct One {
    /// character / party_npc / npc / vehicle
    kind: String,
    /// The character or party NPC.
    of: Option<String>,
    draft: Option<NpcDraft>,
    driven: Option<Driven>,
    name: String,
    initiative: i64,
    tiebreak: i64,
    roll: Option<i64>,
    follows: Option<String>,
    grouped: bool,
    zone: Option<String>,
    hit_table: Option<String>,
    health: i64,
    max_health: i64,
    luck: i64,
    injuries: Vec<String>,
    dying: bool,
    dead: bool,
    notes: String,
    sort: i64,
    searched: bool,
    rewarded: bool,
}

/// Lists are by id, so that each thing in them is told apart.
#[derive(Serialize, Deserialize)]
struct Shared {
    id: String,
    party_id: String,
    name: String,
    notes: String,
    created: String,
    turn: Turn,
    pairs: bool,
    variable: bool,
    advantage: Option<String>,
    haul: Value,
    who: BTreeMap<String, One>,
    zones: BTreeMap<String, SharedZone>,
    /// "zone zone" -> zones apart
    apart: BTreeMap<String, i64>,
    /// "combatant combatant" -> `RangeBand::index`
    ranges: BTreeMap<String, i64>,
}

/// A party's own vehicle as a fight goes by: its condition is the vehicle's
/// (8.18.0, `web_road.rs`).
fn without_condition(c: &Combatant) -> Combatant {
    let mut c = c.clone();
    if let Some(d) = c.driven.as_mut().filter(|d| d.owned.is_some()) {
        d.vehicle = Vehicle { name: std::mem::take(&mut d.vehicle.name), ..Default::default() };
        d.fuel = 0;
        (c.current_health, c.max_health, c.dead) = (0, 0, false);
        c.injuries.clear();
    }
    c
}

/// What `without_condition` left out, as `c` had it.
fn with_condition(new: &mut Combatant, c: &Combatant) {
    let (Some(d), Some(had)) = (&mut new.driven, &c.driven) else { return };
    (d.vehicle, d.fuel) = (had.vehicle.clone(), had.fuel);
    (new.current_health, new.max_health, new.dead) = (c.current_health, c.max_health, c.dead);
    new.injuries = c.injuries.clone();
}

pub fn fight_text(f: &Fight) -> String {
    let e = &f.enc;
    let one = |c: &Combatant| {
        let c = &without_condition(c);
        let (kind, of) = match &c.source {
            Source::Character(id) => ("character", Some(id.clone())),
            Source::PartyNpc(id) => ("party_npc", Some(id.clone())),
            Source::Npc => ("npc", None),
            Source::Vehicle => ("vehicle", None),
        };
        One {
            kind: kind.into(),
            of,
            draft: c.draft.clone(),
            driven: c.driven.clone(),
            name: c.name.clone(),
            initiative: c.initiative,
            tiebreak: c.tiebreak,
            roll: c.roll,
            follows: c.follows.clone(),
            grouped: c.grouped,
            zone: c.zone.clone(),
            hit_table: c.hit_table.clone(),
            health: c.current_health,
            max_health: c.max_health,
            luck: c.luck_points,
            injuries: c.injuries.clone(),
            dying: c.dying,
            dead: c.dead,
            notes: c.notes.clone(),
            sort: c.sort,
            searched: c.searched,
            rewarded: c.rewarded,
        }
    };
    let key = |(a, b): &(String, String)| format!("{a} {b}");
    let shared = Shared {
        id: e.id.clone(),
        party_id: e.party_id.clone(),
        name: e.name.clone(),
        notes: e.notes.clone(),
        created: e.created.clone(),
        turn: Turn { round: e.round, current: e.current.clone(), initiator: e.initiator.clone(), ended: e.ended },
        pairs: e.range_mode == RangeMode::Pairs,
        variable: e.variable_initiative,
        advantage: e.advantage.clone(),
        haul: e.haul.clone(),
        who: f.combatants.iter().map(|c| (c.id.clone(), one(c))).collect(),
        zones: f.zones.iter().map(|z| (z.id.clone(), SharedZone { name: z.name.clone(), sort: z.sort })).collect(),
        apart: f.ranges.zone_distances.iter().map(|(k, n)| (key(k), *n)).collect(),
        ranges: f.ranges.pairs.iter().map(|(k, b)| (key(k), b.index())).collect(),
    };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn fight_from_text(text: &str) -> Result<Fight, DbError> {
    let s: Shared = serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a fight: {e}")))?;
    let enc = Encounter {
        id: s.id.clone(),
        party_id: s.party_id,
        name: s.name,
        round: s.turn.round,
        current: s.turn.current,
        initiator: s.turn.initiator,
        range_mode: if s.pairs { RangeMode::Pairs } else { RangeMode::Zones },
        ended: s.turn.ended,
        notes: s.notes,
        created: s.created,
        variable_initiative: s.variable,
        advantage: s.advantage,
        haul: s.haul,
    };
    // whatever belongs to something the other side took away goes too
    let two = |key: &str, there: &dyn Fn(&str) -> bool| key.split_once(' ').filter(|(a, b)| there(a) && there(b)).map(|(a, b)| pair(a, b));
    let ranges = Ranges {
        zone_distances: s.apart.iter().filter_map(|(k, n)| Some((two(k, &|z| s.zones.contains_key(z))?, *n))).collect(),
        pairs: s.ranges.iter().filter_map(|(k, n)| Some((two(k, &|c| s.who.contains_key(c))?, RangeBand::ALL[(*n).clamp(0, 3) as usize]))).collect(),
    };
    let mut zones: Vec<Zone> = s.zones.into_iter().map(|(id, z)| Zone { id, name: z.name, sort: z.sort }).collect();
    let mut combatants = Vec::new();
    for (id, c) in s.who {
        let source = match (c.kind.as_str(), c.of) {
            ("character", Some(of)) => Source::Character(of),
            ("party_npc", Some(of)) => Source::PartyNpc(of),
            ("npc", _) if c.draft.is_some() => Source::Npc,
            ("vehicle", _) if c.driven.is_some() => Source::Vehicle,
            _ => return Err(DbError::Invalid("that isn't a fight: somebody in it is nobody".into())),
        };
        combatants.push(Combatant {
            id,
            encounter_id: s.id.clone(),
            source,
            draft: c.draft,
            driven: c.driven,
            name: c.name,
            initiative: c.initiative,
            tiebreak: c.tiebreak,
            follows: c.follows,
            zone: c.zone.filter(|z| zones.iter().any(|x| x.id == *z)),
            hit_table: c.hit_table,
            current_health: c.health.clamp(0, c.max_health.max(0)),
            max_health: c.max_health,
            luck_points: c.luck,
            injuries: c.injuries,
            dying: c.dying,
            dead: c.dead,
            notes: c.notes,
            sort: c.sort,
            roll: c.roll,
            grouped: c.grouped,
            searched: c.searched,
            rewarded: c.rewarded,
        });
    }
    // (in the order they came in, also when that was on two sides at once)
    combatants.sort_by_key(|c| c.sort);
    zones.sort_by_key(|z| z.sort);
    Ok(Fight { enc, combatants, zones, ranges })
}

const KINDS: Kinds = Kinds { whole: &["turn", "draft", "driven", "haul"], sums: &["health", "luck"], lists: &["injuries"] };

/// `here`, with what was done on the web between `was` and `there`.
pub fn with_moves(here: &Fight, was: &Fight, there: &Fight) -> Fight {
    let value = |f: &Fight| serde_json::from_str::<Value>(&fight_text(f)).ok();
    let (h, w, t) = (value(here), value(was), value(there));
    merged(&KINDS, "", h.as_ref(), w.as_ref(), t.as_ref()).and_then(|v| fight_from_text(&v.to_string()).ok()).unwrap_or_else(|| here.clone())
}

impl Db {
    pub async fn fight(&self, id: &str) -> Result<Fight, DbError> {
        Ok(Fight { enc: self.encounter(id).await?, combatants: self.combatants(id).await?, zones: self.zones(id).await?, ranges: self.ranges(id).await? })
    }

    /// What each was when it was last the same at `host`; also those deleted
    /// here since.
    pub async fn agreed_fights(&self, host: &str) -> Result<HashMap<String, String>, DbError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT encounter_id, agreed FROM web_fights WHERE host = ?1").bind(host).fetch_all(self.pool()).await?;
        Ok(rows.into_iter().collect())
    }

    /// Notes what one is at `host`, and saves it as it became here, if it's
    /// still as it was (`None`: not here): both or neither.
    pub async fn agree_fight(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Fight>, &Fight)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        // (first, so nobody else writes until this is done)
        sqlx::query("INSERT INTO web_fights (encounter_id, host, agreed) VALUES (?1, ?2, ?3) ON CONFLICT (encounter_id, host) DO UPDATE SET agreed = ?3")
            .bind(id)
            .bind(host)
            .bind(agreed)
            .execute(&mut *tx)
            .await?;
        let Some((was, now)) = now else {
            tx.commit().await?;
            return Ok(());
        };
        let here: Option<String> = sqlx::query_scalar("SELECT id FROM combat_encounters WHERE id = ?1").bind(id).fetch_optional(&mut *tx).await?;
        let same = match (was, here) {
            // (another connection still reads what was there before)
            (Some(was), Some(_)) => self.fight(id).await? == *was,
            (None, None) => true,
            _ => false,
        };
        if !same {
            return Err(DbError::Conflict);
        }
        let people: Vec<String> = sqlx::query_scalar("SELECT id FROM characters UNION SELECT id FROM party_npcs").fetch_all(&mut *tx).await?;
        for table in ["combat_ranges", "combat_zone_distances", "combat_combatants", "combat_zones"] {
            sqlx::query(&format!("DELETE FROM {table} WHERE encounter_id = ?1")).bind(id).execute(&mut *tx).await?;
        }
        sqlx::query("INSERT INTO combat_encounters (id, party_id, name, created) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (id) DO NOTHING")
            .bind(id)
            .bind(&now.enc.party_id)
            .bind(&now.enc.name)
            .bind(&now.enc.created)
            .execute(&mut *tx)
            .await?;
        Self::save_encounter_in(&mut tx, &now.enc).await?;
        for z in &now.zones {
            sqlx::query("INSERT INTO combat_zones (id, encounter_id, name, sort) VALUES (?1, ?2, ?3, ?4)")
                .bind(&z.id)
                .bind(id)
                .bind(&z.name)
                .bind(z.sort)
                .execute(&mut *tx)
                .await?;
        }
        // (somebody who isn't here any more can't be in it)
        let known = |c: &&Combatant| match &c.source {
            Source::Character(of) | Source::PartyNpc(of) => people.contains(of),
            Source::Npc | Source::Vehicle => true,
        };
        let there: Vec<&Combatant> = now.combatants.iter().filter(known).collect();
        for c in &there {
            let mut c = (*c).clone();
            if c.driven.as_ref().is_some_and(|d| d.owned.is_some()) {
                // (one that's gone stays in the fight as it was)
                if let Some(old) = was.and_then(|w| w.combatants.iter().find(|o| o.id == c.id)) {
                    with_condition(&mut c, old);
                }
                self.refresh_owned(&mut c).await?;
            }
            Self::save_combatant_in(&mut tx, &c, c.sort).await?;
        }
        for ((a, b), n) in &now.ranges.zone_distances {
            sqlx::query("INSERT INTO combat_zone_distances (encounter_id, zone_a, zone_b, distance) VALUES (?1, ?2, ?3, ?4)")
                .bind(id)
                .bind(a)
                .bind(b)
                .bind(*n)
                .execute(&mut *tx)
                .await?;
        }
        for ((a, b), band) in now.ranges.pairs.iter().filter(|((a, b), _)| [a, b].iter().all(|x| there.iter().any(|c| c.id == **x))) {
            sqlx::query("INSERT INTO combat_ranges (encounter_id, a, b, band) VALUES (?1, ?2, ?3, ?4)")
                .bind(id)
                .bind(a)
                .bind(b)
                .bind(band.index())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn forget_agreed_fight(&self, id: &str, host: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM web_fights WHERE encounter_id = ?1 AND host = ?2").bind(id).bind(host).execute(self.pool()).await?;
        Ok(())
    }

    /// Every NPC of the codex, by name.
    pub async fn codex(&self) -> Result<Vec<CodexNpc>, DbError> {
        let mut out = Vec::new();
        for s in self.list_npcs().await? {
            let draft = match self.npc_draft(s.kind, &s.id).await {
                // (deleted since the list was read)
                Err(DbError::Sqlx(sqlx::Error::RowNotFound)) => continue,
                d => d?,
            };
            out.push(CodexNpc { draft, kind: s.kind, id: s.id, book: s.sourcebook, book_id: s.sourcebook_id });
        }
        out.sort_by_cached_key(CodexNpc::order);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(name: &str) -> Combatant {
        let mut d = NpcDraft::new(NpcKind::Creature);
        (d.name, d.health) = (name.into(), Some(10));
        Combatant { id: name.into(), sort: name.len() as i64, ..Combatant::for_npc("e", d, name) }
    }

    fn fight() -> Fight {
        let enc = Encounter {
            id: "e".into(),
            party_id: "p".into(),
            name: "Ambush".into(),
            round: 1,
            current: Some("rat".into()),
            initiator: None,
            range_mode: RangeMode::Zones,
            ended: false,
            notes: "by the river".into(),
            created: "2026-12-27 12:00:00".into(),
            variable_initiative: false,
            advantage: None,
            haul: Value::Null,
        };
        let zone = |id: &str, sort| Zone { id: id.into(), name: id.into(), sort };
        let mut ranges = Ranges::default();
        ranges.zone_distances.insert(pair("bank", "ford"), 2);
        ranges.pairs.insert(pair("rat", "roach"), RangeBand::Long);
        let mut list = vec![npc("rat"), npc("roach"), Combatant { id: "ann".into(), sort: 9, ..Combatant::for_character("e", "c1", "Ann", 12) }];
        list[0].zone = Some("bank".into());
        list[1].injuries = vec!["Head".into(), "Torso".into()];
        Fight { enc, combatants: list, zones: vec![zone("bank", 0), zone("ford", 1)], ranges }
    }

    #[test]
    fn text_and_back() {
        let f = fight();
        assert_eq!(fight_from_text(&fight_text(&f)).unwrap(), f);
        assert!(fight_from_text("{}").is_err());
        assert_eq!(with_moves(&f, &f, &f), f);
    }

    #[test]
    fn both_sides_moves_count() {
        let was = fight();
        let (mut here, mut there) = (was.clone(), was.clone());
        // there: the rat's hit for 3, one injury treated and one new, a mole comes in, the next turn
        there.combatants[0].current_health = 7;
        there.combatants[1].injuries = vec!["Torso".into(), "Left Leg".into()];
        there.combatants.push(npc("mole"));
        there.enc.current = Some("roach".into());
        there.enc.notes = "at the ford".into();
        // here: the rat's hit for 4 and moves, another injury, and a name
        here.combatants[0].current_health = 6;
        here.combatants[0].zone = Some("ford".into());
        here.combatants[1].injuries.push("Head".into());
        here.enc.name = "The ambush".into();
        here.enc.notes = "at the bridge".into();
        let now = with_moves(&here, &was, &there);
        let of = |id: &str| now.combatants.iter().find(|c| c.id == id).unwrap();
        assert_eq!((of("rat").current_health, of("rat").zone.as_deref()), (3, Some("ford")));
        assert_eq!(of("roach").injuries, ["Torso", "Head", "Left Leg"]);
        assert_eq!((of("mole").max_health, now.combatants.len()), (10, 4));
        assert_eq!((now.enc.current.as_deref(), now.enc.name.as_str(), now.enc.notes.as_str()), (Some("roach"), "The ambush", "at the bridge"));
    }

    #[test]
    fn what_one_side_takes_away_is_gone() {
        let was = fight();
        let (mut here, mut there) = (was.clone(), was.clone());
        there.combatants.remove(1);
        there.ranges.pairs.clear();
        here.combatants[1].current_health = 1;
        here.zones.remove(0);
        here.combatants[0].zone = None;
        there.combatants[0].zone = Some("bank".into());
        let now = with_moves(&here, &was, &there);
        assert_eq!(now.combatants.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["rat", "ann"]);
        assert!(now.ranges.pairs.is_empty() && now.ranges.zone_distances.is_empty());
        assert_eq!((now.zones.len(), now.combatants[0].zone.as_deref()), (1, None));
    }
}
