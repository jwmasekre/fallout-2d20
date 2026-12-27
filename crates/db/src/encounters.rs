//! Encounters (2.4.0): a party's fights, their combatants, turn order and
//! range. Party characters' and party NPCs' HP, Luck and injuries live on
//! the character / party NPC; NPCs added for a fight keep theirs here.

use std::collections::HashMap;

use sqlx::Row;

use crate::npc_edit::NpcDraft;
use crate::{Db, DbError, INJURY_COLUMNS};
use fallout_core::combat::RangeBand;
use fallout_core::vehicle::{Driven, Vehicle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeMode {
    Zones,
    Pairs,
}

impl RangeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            RangeMode::Zones => "zones",
            RangeMode::Pairs => "pairs",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Encounter {
    pub id: String,
    pub party_id: String,
    pub name: String,
    /// 0 before the first round (and during the initiator's turn).
    pub round: i64,
    pub current: Option<String>,
    pub initiator: Option<String>,
    pub range_mode: RangeMode,
    pub ended: bool,
    pub notes: String,
    pub created: String,
    /// Variable initiative (GM's toolkit): combat dice rolled at the start.
    pub variable_initiative: bool,
    /// The side with a significant advantage ("party" / "enemies"): +1 per
    /// Effect on its initiative rolls.
    pub advantage: Option<String>,
    /// What was found on the fallen (6.2.0), as the loot page keeps it.
    pub haul: serde_json::Value,
}

impl Encounter {
    pub fn started(&self) -> bool {
        self.current.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Character(String),
    PartyNpc(String),
    Npc,
    Vehicle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub id: String,
    pub encounter_id: String,
    pub source: Source,
    /// NPCs added for the fight: their copy.
    pub draft: Option<NpcDraft>,
    /// Vehicles: the fight's copy, its fuel, crew and driving.
    pub driven: Option<Driven>,
    pub name: String,
    pub initiative: i64,
    pub tiebreak: i64,
    pub follows: Option<String>,
    pub zone: Option<String>,
    pub hit_table: Option<String>,
    // NPCs added for the fight
    pub current_health: i64,
    pub max_health: i64,
    pub luck_points: i64,
    pub injuries: Vec<String>,
    pub dying: bool,
    pub dead: bool,
    pub notes: String,
    pub sort: i64,
    /// Variable initiative: the total rolled (the turn order uses it).
    pub roll: Option<i64>,
    /// Acts as one with the NPC it follows (grouped NPCs, core rulebook
    /// p. 335), rather than on its own beside it.
    pub grouped: bool,
    /// The body has been searched.
    pub searched: bool,
    /// Its XP has been given out.
    pub rewarded: bool,
}

impl Combatant {
    fn new(encounter_id: &str, source: Source, name: &str, initiative: i64) -> Combatant {
        Combatant {
            id: uuid::Uuid::now_v7().to_string(),
            encounter_id: encounter_id.to_string(),
            source,
            draft: None,
            driven: None,
            name: name.to_string(),
            initiative,
            tiebreak: 0,
            follows: None,
            zone: None,
            hit_table: None,
            current_health: 0,
            max_health: 0,
            luck_points: 0,
            injuries: Vec::new(),
            dying: false,
            dead: false,
            notes: String::new(),
            sort: 0,
            roll: None,
            grouped: false,
            searched: false,
            rewarded: false,
        }
    }

    pub fn for_character(encounter_id: &str, character_id: &str, name: &str, initiative: i64) -> Combatant {
        Combatant::new(encounter_id, Source::Character(character_id.to_string()), name, initiative)
    }

    pub fn for_party_npc(encounter_id: &str, party_npc_id: &str, name: &str, initiative: i64) -> Combatant {
        Combatant::new(encounter_id, Source::PartyNpc(party_npc_id.to_string()), name, initiative)
    }

    /// An NPC for this fight (its own copy).
    pub fn for_npc(encounter_id: &str, mut draft: NpcDraft, name: &str) -> Combatant {
        draft.id = None;
        let mut c = Combatant::new(encounter_id, Source::Npc, name, draft.initiative.unwrap_or(0));
        c.max_health = draft.health.unwrap_or(1).max(1);
        c.current_health = c.max_health;
        c.luck_points = draft.luck_points.unwrap_or(0);
        c.draft = Some(draft);
        c
    }

    /// A vehicle, with a full tank and nobody aboard. It acts on its pilot's
    /// turn.
    pub fn for_vehicle(encounter_id: &str, vehicle: Vehicle, name: &str) -> Combatant {
        let mut c = Combatant::new(encounter_id, Source::Vehicle, name, 0);
        c.max_health = vehicle.health.max(1);
        c.current_health = c.max_health;
        c.driven = Some(Driven::new(vehicle));
        c
    }

    /// One of the party's own: its condition stays with it.
    pub fn for_party_vehicle(encounter_id: &str, v: &crate::PartyVehicle) -> Combatant {
        let mut c = Combatant::for_vehicle(encounter_id, v.state.built(), &v.name);
        c.current_health = v.state.health;
        c.injuries = v.state.injuries.clone();
        c.dead = v.state.wrecked;
        if let Some(d) = c.driven.as_mut() {
            d.fuel = v.state.fuel;
            d.owned = Some(v.id.clone());
        }
        c
    }

    pub fn is_vehicle(&self) -> bool {
        matches!(self.source, Source::Vehicle)
    }

    /// The character's id.
    pub fn character(&self) -> Option<&str> {
        if let Source::Character(id) = &self.source { Some(id) } else { None }
    }

    pub fn is_character(&self) -> bool {
        matches!(self.source, Source::Character(_))
    }

    /// The party's side: characters and party NPCs.
    pub fn is_party(&self) -> bool {
        matches!(self.source, Source::Character(_) | Source::PartyNpc(_))
    }

    /// What the turn order goes by: the variable initiative roll, or the
    /// Initiative value.
    pub fn order_value(&self) -> i64 {
        self.roll.unwrap_or(self.initiative)
    }

    /// With variable initiative a player character goes before an NPC on
    /// the same total; otherwise ties are the GM's call.
    fn side_rank(&self) -> i64 {
        if self.roll.is_some() && !self.is_party() {
            1
        } else {
            0
        }
    }
}

/// Order combatants take turns: highest initiative first, ties by
/// `tiebreak` (the GM's call), then the order they were added; followers
/// (companions, allies) right after the combatant they follow.
pub fn turn_order(combatants: &[Combatant]) -> Vec<String> {
    let ids: Vec<&str> = combatants.iter().map(|c| c.id.as_str()).collect();
    let leads = |c: &Combatant| c.follows.as_deref().map(|f| !ids.contains(&f) || f == c.id).unwrap_or(true);
    let mut leaders: Vec<&Combatant> = combatants.iter().filter(|c| leads(c)).collect();
    leaders.sort_by(|a, b| {
        b.order_value()
            .cmp(&a.order_value())
            .then(a.side_rank().cmp(&b.side_rank()))
            .then(a.tiebreak.cmp(&b.tiebreak))
            .then(a.sort.cmp(&b.sort))
    });
    let mut out = Vec::new();
    for l in leaders {
        out.push(l.id.clone());
        let mut followers: Vec<&Combatant> =
            combatants.iter().filter(|c| !leads(c) && c.follows.as_deref() == Some(l.id.as_str())).collect();
        followers.sort_by_key(|c| c.sort);
        out.extend(followers.into_iter().map(|c| c.id.clone()));
    }
    out
}

/// Groups of combatants (leaders only) sharing an initiative: the ties
/// the GM resolves.
pub fn ties(combatants: &[Combatant]) -> Vec<Vec<String>> {
    let order = turn_order(combatants);
    let by_id: HashMap<&str, &Combatant> = combatants.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut last: Option<(i64, i64)> = None;
    for id in order {
        let c = by_id[id.as_str()];
        if c.follows.as_deref().is_some_and(|f| by_id.contains_key(f)) {
            continue;
        }
        let key = (c.order_value(), c.side_rank());
        if last == Some(key) {
            groups.last_mut().expect("a group").push(id);
        } else {
            groups.push(vec![id]);
            last = Some(key);
        }
    }
    groups.retain(|g| g.len() > 1);
    groups
}

/// Everyone in this one's group, itself included, whoever leads it first;
/// just itself when it isn't in one.
pub fn group_of(combatants: &[Combatant], id: &str) -> Vec<String> {
    let Some(c) = combatants.iter().find(|c| c.id == id) else { return Vec::new() };
    let leader = c.follows.as_deref().filter(|f| c.grouped && combatants.iter().any(|x| x.id == *f)).unwrap_or(id);
    let mut rest: Vec<&Combatant> = combatants.iter().filter(|x| x.grouped && x.follows.as_deref() == Some(leader)).collect();
    rest.sort_by_key(|x| x.sort);
    std::iter::once(leader.to_string()).chain(rest.into_iter().map(|x| x.id.clone())).collect()
}

/// The pair key, lowest id first.
pub(crate) fn pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ranges {
    /// (zone, zone) -> zones apart.
    pub zone_distances: HashMap<(String, String), i64>,
    /// (combatant, combatant) -> band, in pairs mode.
    pub pairs: HashMap<(String, String), RangeBand>,
}

impl Ranges {
    pub fn zone_distance(&self, a: &str, b: &str) -> i64 {
        if a == b {
            return 0;
        }
        self.zone_distances.get(&pair(a, b)).copied().unwrap_or(1)
    }

    pub fn set_apart(&mut self, a: &str, b: &str, zones: i64) {
        self.zone_distances.insert(pair(a, b), zones.clamp(1, 3));
    }

    pub fn set_pair(&mut self, a: &str, b: &str, band: RangeBand) {
        self.pairs.insert(pair(a, b), band);
    }

    /// The range between two combatants (None when it isn't known: no
    /// zone, or no pair set).
    pub fn between(&self, mode: RangeMode, a: &Combatant, b: &Combatant) -> Option<RangeBand> {
        if a.id == b.id {
            return Some(RangeBand::Close);
        }
        match mode {
            RangeMode::Zones => {
                let (za, zb) = (a.zone.as_deref()?, b.zone.as_deref()?);
                Some(RangeBand::from_zones(self.zone_distance(za, zb)))
            }
            RangeMode::Pairs => self.pairs.get(&pair(&a.id, &b.id)).copied(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub id: String,
    pub name: String,
    pub sort: i64,
}

fn json_list(text: Option<String>) -> Vec<String> {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn band(i: i64) -> RangeBand {
    RangeBand::ALL[i.clamp(0, 3) as usize]
}

fn row_to_encounter(r: &sqlx::sqlite::SqliteRow) -> Result<Encounter, DbError> {
    Ok(Encounter {
        id: r.try_get("id")?,
        party_id: r.try_get("party_id")?,
        name: r.try_get("name")?,
        round: r.try_get("round")?,
        current: r.try_get("current")?,
        initiator: r.try_get("initiator")?,
        range_mode: if r.try_get::<String, _>("range_mode")? == "pairs" { RangeMode::Pairs } else { RangeMode::Zones },
        ended: r.try_get::<i64, _>("ended")? != 0,
        notes: r.try_get::<Option<String>, _>("notes")?.unwrap_or_default(),
        created: r.try_get::<Option<String>, _>("created")?.unwrap_or_default(),
        variable_initiative: r.try_get::<i64, _>("variable_initiative")? != 0,
        advantage: r.try_get("advantage")?,
        haul: r.try_get::<Option<String>, _>("haul")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
    })
}

fn row_to_combatant(r: &sqlx::sqlite::SqliteRow) -> Result<Combatant, DbError> {
    let kind: String = r.try_get("kind")?;
    let source = match kind.as_str() {
        "character" => Source::Character(r.try_get::<Option<String>, _>("character_id")?.unwrap_or_default()),
        "party_npc" => Source::PartyNpc(r.try_get::<Option<String>, _>("party_npc_id")?.unwrap_or_default()),
        "vehicle" => Source::Vehicle,
        _ => Source::Npc,
    };
    let driven = match r.try_get::<Option<String>, _>("vehicle")? {
        Some(t) => Some(serde_json::from_str::<Driven>(&t).map_err(|e| DbError::Invalid(format!("vehicle data can't be read: {e}")))?),
        None => None,
    };
    let draft = match r.try_get::<Option<String>, _>("draft")? {
        Some(t) => Some(
            serde_json::from_str::<NpcDraft>(&t).map_err(|e| DbError::Invalid(format!("combatant data can't be read: {e}")))?,
        ),
        None => None,
    };
    Ok(Combatant {
        id: r.try_get("id")?,
        encounter_id: r.try_get("encounter_id")?,
        source,
        draft,
        driven,
        name: r.try_get("name")?,
        initiative: r.try_get("initiative")?,
        tiebreak: r.try_get("tiebreak")?,
        follows: r.try_get("follows")?,
        zone: r.try_get("zone_id")?,
        hit_table: r.try_get("hit_table")?,
        current_health: r.try_get::<Option<i64>, _>("current_health")?.unwrap_or(0),
        max_health: r.try_get::<Option<i64>, _>("max_health")?.unwrap_or(0),
        luck_points: r.try_get::<Option<i64>, _>("luck_points")?.unwrap_or(0),
        injuries: json_list(r.try_get("injuries")?),
        dying: r.try_get::<i64, _>("dying")? != 0,
        dead: r.try_get::<i64, _>("dead")? != 0,
        notes: r.try_get::<Option<String>, _>("notes")?.unwrap_or_default(),
        sort: r.try_get("sort")?,
        roll: r.try_get("roll")?,
        grouped: r.try_get::<i64, _>("grouped")? != 0,
        searched: r.try_get::<i64, _>("searched")? != 0,
        rewarded: r.try_get::<i64, _>("rewarded")? != 0,
    })
}

impl Db {
    pub async fn encounters(&self, party_id: &str) -> Result<Vec<Encounter>, DbError> {
        let rows = sqlx::query("SELECT * FROM combat_encounters WHERE party_id = ?1 ORDER BY ended, created DESC")
            .bind(party_id)
            .fetch_all(self.pool())
            .await?;
        rows.iter().map(row_to_encounter).collect()
    }

    pub async fn encounter(&self, id: &str) -> Result<Encounter, DbError> {
        let r = sqlx::query("SELECT * FROM combat_encounters WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
        row_to_encounter(&r)
    }

    pub async fn create_encounter(&self, party_id: &str, name: &str) -> Result<Encounter, DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::Invalid("give the encounter a name".into()));
        }
        let id = uuid::Uuid::now_v7().to_string();
        sqlx::query("INSERT INTO combat_encounters (id, party_id, name) VALUES (?1, ?2, ?3)")
            .bind(&id)
            .bind(party_id)
            .bind(name)
            .execute(self.pool())
            .await?;
        self.encounter(&id).await
    }

    pub async fn save_encounter(&self, e: &Encounter) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_encounter_in(&mut tx, e).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_encounter_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, e: &Encounter) -> Result<(), DbError> {
        sqlx::query(
            "UPDATE combat_encounters SET name = ?2, round = ?3, current = ?4, initiator = ?5, range_mode = ?6, ended = ?7, \
             notes = ?8, variable_initiative = ?9, advantage = ?10, haul = ?11 WHERE id = ?1",
        )
        .bind(&e.id)
        .bind(e.name.trim())
        .bind(e.round)
        .bind(&e.current)
        .bind(&e.initiator)
        .bind(e.range_mode.as_str())
        .bind(e.ended as i64)
        .bind(if e.notes.trim().is_empty() { None } else { Some(e.notes.as_str()) })
        .bind(e.variable_initiative as i64)
        .bind(&e.advantage)
        .bind(e.haul.as_array().filter(|a| !a.is_empty()).map(|_| e.haul.to_string()))
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn delete_encounter(&self, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        for table in ["combat_ranges", "combat_zone_distances", "combat_combatants", "combat_zones"] {
            sqlx::query(&format!("DELETE FROM {table} WHERE encounter_id = ?1")).bind(id).execute(&mut *tx).await?;
        }
        sqlx::query("DELETE FROM combat_encounters WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn combatants(&self, encounter_id: &str) -> Result<Vec<Combatant>, DbError> {
        let rows = sqlx::query("SELECT * FROM combat_combatants WHERE encounter_id = ?1 ORDER BY sort, rowid")
            .bind(encounter_id)
            .fetch_all(self.pool())
            .await?;
        let mut list: Vec<Combatant> = rows.iter().map(row_to_combatant).collect::<Result<_, _>>()?;
        for c in list.iter_mut().filter(|c| c.is_vehicle()) {
            self.refresh_owned(c).await?;
        }
        Ok(list)
    }

    /// Insert or update a combatant (new ones go to the end).
    pub async fn save_combatant(&self, c: &Combatant) -> Result<(), DbError> {
        let exists: Option<i64> = sqlx::query_scalar("SELECT sort FROM combat_combatants WHERE id = ?1")
            .bind(&c.id)
            .fetch_optional(self.pool())
            .await?;
        let sort = match exists {
            Some(s) => s,
            None => {
                let last: Option<i64> =
                    sqlx::query_scalar("SELECT MAX(sort) FROM combat_combatants WHERE encounter_id = ?1")
                        .bind(&c.encounter_id)
                        .fetch_one(self.pool())
                        .await?;
                last.map(|s| s + 1).unwrap_or(0)
            }
        };
        let mut tx = self.pool().begin().await?;
        Self::save_combatant_in(&mut tx, c, sort).await?;
        tx.commit().await?;
        self.store_owned(c).await
    }

    pub(crate) async fn save_combatant_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, c: &Combatant, sort: i64) -> Result<(), DbError> {
        let (kind, character, party_npc) = match &c.source {
            Source::Character(id) => ("character", Some(id.as_str()), None),
            Source::PartyNpc(id) => ("party_npc", None, Some(id.as_str())),
            Source::Npc => ("npc", None, None),
            Source::Vehicle => ("vehicle", None, None),
        };
        let driven = c.driven.as_ref().map(|d| serde_json::to_string(d).unwrap_or_default());
        let draft = c.draft.as_ref().map(|d| serde_json::to_string(d).unwrap_or_default());
        sqlx::query(
            "INSERT INTO combat_combatants (id, encounter_id, kind, character_id, party_npc_id, draft, name, \
             initiative, tiebreak, follows, zone_id, hit_table, current_health, max_health, luck_points, injuries, \
             dying, dead, notes, sort, roll, vehicle, grouped, searched, rewarded) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25) \
             ON CONFLICT (id) DO UPDATE SET draft = ?6, name = ?7, initiative = ?8, tiebreak = ?9, follows = ?10, \
             zone_id = ?11, hit_table = ?12, current_health = ?13, max_health = ?14, luck_points = ?15, \
             injuries = ?16, dying = ?17, dead = ?18, notes = ?19, roll = ?21, vehicle = ?22, grouped = ?23, searched = ?24, \
             rewarded = ?25",
        )
        .bind(&c.id)
        .bind(&c.encounter_id)
        .bind(kind)
        .bind(character)
        .bind(party_npc)
        .bind(draft)
        .bind(c.name.trim())
        .bind(c.initiative)
        .bind(c.tiebreak)
        .bind(&c.follows)
        .bind(&c.zone)
        .bind(&c.hit_table)
        .bind(c.current_health)
        .bind(c.max_health)
        .bind(c.luck_points)
        .bind(serde_json::to_string(&c.injuries).unwrap_or_else(|_| "[]".into()))
        .bind(c.dying as i64)
        .bind(c.dead as i64)
        .bind(if c.notes.trim().is_empty() { None } else { Some(c.notes.as_str()) })
        .bind(sort)
        .bind(c.roll)
        .bind(driven)
        .bind(c.grouped as i64)
        .bind(c.searched as i64)
        .bind(c.rewarded as i64)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Adds `count` copies of an NPC, numbered when there's more than one
    /// (carrying on from any already in the fight).
    pub async fn add_npcs(&self, encounter_id: &str, draft: NpcDraft, name: &str, count: i64) -> Result<(), DbError> {
        for label in crate::fight::names_for(&self.combatants(encounter_id).await?, name, count) {
            let mut d = draft.clone();
            d.name = label.clone();
            self.save_combatant(&Combatant::for_npc(encounter_id, d, &label)).await?;
        }
        Ok(())
    }

    pub async fn remove_combatant(&self, encounter: &Encounter, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM combat_ranges WHERE a = ?1 OR b = ?1").bind(id).execute(&mut *tx).await?;
        // a group carries on under its next member
        let heir: Option<String> = sqlx::query_scalar("SELECT id FROM combat_combatants WHERE follows = ?1 AND grouped = 1 ORDER BY sort LIMIT 1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some(heir) = heir {
            sqlx::query("UPDATE combat_combatants SET follows = NULL, grouped = 0 WHERE id = ?1").bind(&heir).execute(&mut *tx).await?;
            sqlx::query("UPDATE combat_combatants SET follows = ?2 WHERE follows = ?1").bind(id).bind(&heir).execute(&mut *tx).await?;
            sqlx::query("UPDATE combat_encounters SET current = ?3 WHERE id = ?1 AND current = ?2").bind(&encounter.id).bind(id).bind(&heir).execute(&mut *tx).await?;
        }
        sqlx::query("UPDATE combat_combatants SET follows = NULL WHERE follows = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM combat_combatants WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("UPDATE combat_encounters SET initiator = NULL WHERE id = ?1 AND initiator = ?2")
            .bind(&encounter.id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn zones(&self, encounter_id: &str) -> Result<Vec<Zone>, DbError> {
        let rows = sqlx::query("SELECT id, name, sort FROM combat_zones WHERE encounter_id = ?1 ORDER BY sort, rowid")
            .bind(encounter_id)
            .fetch_all(self.pool())
            .await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(Zone { id: r.try_get("id")?, name: r.try_get("name")?, sort: r.try_get("sort")? });
        }
        Ok(out)
    }

    /// Add a zone; it starts adjacent (1 zone) to every other.
    pub async fn add_zone(&self, encounter_id: &str, name: &str) -> Result<Zone, DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::Invalid("give the zone a name".into()));
        }
        let id = uuid::Uuid::now_v7().to_string();
        let last: Option<i64> = sqlx::query_scalar("SELECT MAX(sort) FROM combat_zones WHERE encounter_id = ?1")
            .bind(encounter_id)
            .fetch_one(self.pool())
            .await?;
        let sort = last.map(|s| s + 1).unwrap_or(0);
        sqlx::query("INSERT INTO combat_zones (id, encounter_id, name, sort) VALUES (?1, ?2, ?3, ?4)")
            .bind(&id)
            .bind(encounter_id)
            .bind(name)
            .bind(sort)
            .execute(self.pool())
            .await?;
        Ok(Zone { id, name: name.to_string(), sort })
    }

    pub async fn rename_zone(&self, id: &str, name: &str) -> Result<(), DbError> {
        sqlx::query("UPDATE combat_zones SET name = ?2 WHERE id = ?1").bind(id).bind(name.trim()).execute(self.pool()).await?;
        Ok(())
    }

    pub async fn remove_zone(&self, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM combat_zone_distances WHERE zone_a = ?1 OR zone_b = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("UPDATE combat_combatants SET zone_id = NULL WHERE zone_id = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM combat_zones WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn ranges(&self, encounter_id: &str) -> Result<Ranges, DbError> {
        let mut out = Ranges::default();
        let rows = sqlx::query("SELECT zone_a, zone_b, distance FROM combat_zone_distances WHERE encounter_id = ?1")
            .bind(encounter_id)
            .fetch_all(self.pool())
            .await?;
        for r in rows {
            out.zone_distances.insert(pair(&r.try_get::<String, _>("zone_a")?, &r.try_get::<String, _>("zone_b")?), r.try_get("distance")?);
        }
        let rows = sqlx::query("SELECT a, b, band FROM combat_ranges WHERE encounter_id = ?1")
            .bind(encounter_id)
            .fetch_all(self.pool())
            .await?;
        for r in rows {
            out.pairs.insert(pair(&r.try_get::<String, _>("a")?, &r.try_get::<String, _>("b")?), band(r.try_get("band")?));
        }
        Ok(out)
    }

    pub async fn set_zone_distance(&self, encounter_id: &str, a: &str, b: &str, distance: i64) -> Result<(), DbError> {
        if a == b {
            return Ok(());
        }
        let (a, b) = pair(a, b);
        sqlx::query(
            "INSERT INTO combat_zone_distances (encounter_id, zone_a, zone_b, distance) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (encounter_id, zone_a, zone_b) DO UPDATE SET distance = ?4",
        )
        .bind(encounter_id)
        .bind(a)
        .bind(b)
        .bind(distance.clamp(1, 3))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn set_pair_range(&self, encounter_id: &str, a: &str, b: &str, band: RangeBand) -> Result<(), DbError> {
        if a == b {
            return Ok(());
        }
        let (a, b) = pair(a, b);
        sqlx::query(
            "INSERT INTO combat_ranges (encounter_id, a, b, band) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (encounter_id, a, b) DO UPDATE SET band = ?4",
        )
        .bind(encounter_id)
        .bind(a)
        .bind(b)
        .bind(band.index())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// A character's injuries, by slot (`INJURY_COLUMNS` order).
    pub async fn set_injuries(&self, character_id: &str, injuries: &[i64; fallout_core::INJURY_SLOTS]) -> Result<(), DbError> {
        let sets: Vec<String> = INJURY_COLUMNS.iter().enumerate().map(|(i, c)| format!("{c} = ?{}", i + 2)).collect();
        let sql = format!("UPDATE characters SET {} WHERE id = ?1", sets.join(", "));
        let mut q = sqlx::query(&sql).bind(character_id);
        for v in injuries {
            q = q.bind(*v);
        }
        q.execute(self.pool()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, init: i64) -> Combatant {
        let mut x = Combatant::for_character("e", id, id, init);
        x.id = id.into();
        x
    }

    #[test]
    fn order_ties_and_followers() {
        let mut list = vec![c("a", 10), c("b", 12), c("d", 10), c("dog", 3)];
        list[3].follows = Some("a".into());
        for (i, x) in list.iter_mut().enumerate() {
            x.sort = i as i64;
        }
        assert_eq!(turn_order(&list), vec!["b", "a", "dog", "d"]);
        assert_eq!(ties(&list), vec![vec!["a".to_string(), "d".to_string()]]);
        // the GM puts d first
        list[2].tiebreak = -1;
        assert_eq!(turn_order(&list), vec!["b", "d", "a", "dog"]);
        // a follower of someone not in the fight takes its own turn
        list[3].follows = Some("gone".into());
        assert_eq!(turn_order(&list), vec!["b", "d", "a", "dog"]);
    }

    #[test]
    fn variable_initiative_puts_characters_first_on_a_tie() {
        let mut list = vec![c("pc", 8), c("pc2", 8)];
        let mut npc = Combatant::for_npc("e", NpcDraft::new(crate::npcs::NpcKind::Creature), "Rat");
        npc.id = "rat".into();
        list.insert(0, npc);
        for (i, x) in list.iter_mut().enumerate() {
            x.sort = i as i64;
        }
        list[0].roll = Some(5);
        list[1].roll = Some(5);
        list[2].roll = Some(7);
        assert_eq!(turn_order(&list), vec!["pc2", "pc", "rat"]);
        // the NPC isn't tied with the character; nobody is
        assert!(ties(&list).is_empty());
        list[2].roll = Some(5);
        assert_eq!(ties(&list), vec![vec!["pc".to_string(), "pc2".to_string()]]);
    }

    #[test]
    fn ranges_from_zones_and_pairs() {
        let mut r = Ranges::default();
        let mut a = c("a", 1);
        let mut b = c("b", 1);
        assert_eq!(r.between(RangeMode::Zones, &a, &b), None);
        a.zone = Some("z1".into());
        b.zone = Some("z2".into());
        assert_eq!(r.between(RangeMode::Zones, &a, &b), Some(RangeBand::Medium));
        r.zone_distances.insert(pair("z2", "z1"), 3);
        assert_eq!(r.between(RangeMode::Zones, &a, &b), Some(RangeBand::Extreme));
        b.zone = Some("z1".into());
        assert_eq!(r.between(RangeMode::Zones, &a, &b), Some(RangeBand::Close));
        r.pairs.insert(pair("b", "a"), RangeBand::Long);
        assert_eq!(r.between(RangeMode::Pairs, &a, &b), Some(RangeBand::Long));
    }
}
