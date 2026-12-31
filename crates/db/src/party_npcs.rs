//! A party's NPCs (2.3.0): companions (one per character, levelling with
//! them), allies (followers assigned to a character) and recurring NPCs.
//! Each is the party's own copy of an NPC (an `NpcDraft`), plus what changes
//! in play (HP, Luck points, injuries, notes) and each party character's
//! reputation with them (Settler's Guide).

use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::npc_edit::NpcDraft;
use crate::npcs::NamedText;
use crate::{Db, DbError};
use fallout_core::companion;
use fallout_core::npc_rules as rules;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcRole {
    /// One per character; levels with them and takes companion perks.
    Companion,
    /// A follower assigned to a character (core rulebook).
    Ally,
    /// A recurring NPC the party deals with.
    Npc,
}

impl NpcRole {
    pub const ALL: [NpcRole; 3] = [NpcRole::Companion, NpcRole::Ally, NpcRole::Npc];

    pub fn as_str(self) -> &'static str {
        match self {
            NpcRole::Companion => "companion",
            NpcRole::Ally => "ally",
            NpcRole::Npc => "npc",
        }
    }

    pub fn from_str(s: &str) -> NpcRole {
        match s {
            "companion" => NpcRole::Companion,
            "ally" => NpcRole::Ally,
            _ => NpcRole::Npc,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            NpcRole::Companion => "companion",
            NpcRole::Ally => "ally",
            NpcRole::Npc => "recurring NPC",
        }
    }
}

/// Reputation ranks (Settler's Guide, individual reputation).
pub const REPUTATION_RANKS: [(&str, &str); 6] = [
    ("Hostile", "Leaves and works against you; may attack the party. CHA + Speech or Barter tests with them are +2 difficulty."),
    ("Cautious", "Follows but questions; complications on CHA + Speech tests can mean refusing commands, looking for a way out, or forcing a reputation test."),
    ("Neutral", "The default when a companion is gained."),
    ("Friendly", "Shares supplies and helps proactively."),
    ("Trusting", "Won't disobey or act against you; can be talked around."),
    ("Allied", "Will follow you anywhere; you may change one of their views. CHA + Speech tests they assist are -1 difficulty (minimum 1)."),
];

pub const DEFAULT_REPUTATION: i64 = 2;

/// A piece of armor a party's dog wears, with the numbers it had when it was
/// put on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DogArmor {
    pub id: i64,
    pub name: String,
    pub physical: i64,
    pub energy: i64,
    /// The helmet; the rest covers the torso and legs.
    pub head: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartyNpc {
    pub id: String,
    pub party_id: String,
    pub role: NpcRole,
    pub owner_id: Option<String>,
    pub draft: NpcDraft,
    /// The codex NPC it was copied from.
    pub source: Option<String>,
    pub current_health: i64,
    pub luck_points: i64,
    pub injuries: Vec<String>,
    pub notes: String,
    /// Companion perks taken (also in the draft's abilities).
    pub companion_perks: Vec<String>,
    pub pending_attributes: i64,
    pub pending_skills: i64,
    pub sort: i64,
    pub armor: Vec<DogArmor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reputation {
    pub character_id: String,
    pub rank: i64,
    pub negative: i64,
    pub notes: String,
}

/// A party character, for owner and reputation lists.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyMember {
    pub id: String,
    pub name: String,
    pub level: i64,
    pub origin: i64,
    /// The perks they have that give a companion.
    pub companion_perks: Vec<i64>,
}

impl PartyNpc {
    /// A new party NPC from a draft (not yet saved).
    pub fn new(party_id: &str, mut draft: NpcDraft, source: Option<String>, role: NpcRole, owner: Option<String>) -> Self {
        draft.id = None;
        let health = draft.health.unwrap_or(1).max(1);
        let luck = draft.luck_points.unwrap_or(0);
        PartyNpc {
            id: uuid::Uuid::now_v7().to_string(),
            party_id: party_id.to_string(),
            role,
            owner_id: owner,
            draft,
            source,
            current_health: health,
            luck_points: luck,
            injuries: Vec::new(),
            notes: String::new(),
            companion_perks: Vec::new(),
            pending_attributes: 0,
            pending_skills: 0,
            sort: 0,
            armor: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        let n = self.draft.name.trim();
        if n.is_empty() {
            "(unnamed)"
        } else {
            n
        }
    }

    /// "Mario Luigi (Doctor)": the name, and the NPC it was copied from when
    /// the name doesn't say.
    pub fn title(&self) -> String {
        let name = self.name();
        match self.source.as_deref().map(str::trim) {
            Some(s) if !s.is_empty() && !name.to_lowercase().contains(&s.to_lowercase()) => format!("{name} ({s})"),
            _ => name.to_string(),
        }
    }

    pub fn max_health(&self) -> i64 {
        self.draft.health.unwrap_or(1).max(1)
    }

    /// At 0 HP a companion (or ally) is defeated, not dying.
    pub fn defeated(&self) -> bool {
        self.current_health <= 0
    }

    /// Companion perks allowed: one at level 5 and every 5 levels after.
    pub fn perks_allowed(&self) -> usize {
        (self.draft.level.max(0) / 5) as usize
    }

    pub fn perks_left(&self) -> i64 {
        self.perks_allowed() as i64 - self.companion_perks.len() as i64
    }

    /// Levels a companion up to its owner's level (Settler's Guide): +1 HP
    /// per level, +1 Body / Mind (creatures) or S.P.E.C.I.A.L. (characters)
    /// at 3rd and every odd level after, characters +1 skill per level, a
    /// perk at 5 and every 5. The points go to `pending_*` to be spent.
    /// Returns what happened.
    pub fn level_companion_to(&mut self, level: i64) -> Vec<String> {
        let from = self.draft.level;
        if level <= from {
            return Vec::new();
        }
        let mut attributes = 0;
        let mut skills = 0;
        let mut perks = 0;
        for l in (from + 1)..=level {
            if l >= 3 && l % 2 == 1 {
                attributes += 1;
            }
            if !self.draft.is_creature() {
                skills += 1;
            }
            if l % 5 == 0 {
                perks += 1;
            }
        }
        let hp = level - from;
        self.draft.level = level;
        self.draft.health = Some(self.max_health() + hp);
        self.current_health += hp;
        self.draft.xp = Some(rules::xp(level, self.draft.npc_type()));
        self.pending_attributes += attributes;
        self.pending_skills += skills;
        let trained = if self.trained() { self.train(companion::training(from, level)) } else { None };
        let mut notes = vec![format!("level {from} to {level}: +{hp} HP")];
        if attributes > 0 {
            let what = if self.draft.is_creature() { "Body or Mind" } else { "S.P.E.C.I.A.L." };
            notes.push(format!("+{attributes} {what} to spend"));
        }
        if skills > 0 {
            notes.push(format!("+{skills} skill rank{} to spend", if skills == 1 { "" } else { "s" }));
        }
        if perks > 0 {
            notes.push(format!("+{perks} companion perk{}", if perks == 1 { "" } else { "s" }));
        }
        notes.extend(trained);
        notes
    }

    /// Whether it wears dog armor: a dog or a hound.
    pub fn is_dog(&self) -> bool {
        let named = |t: &str| {
            let t = t.to_lowercase();
            t.split(|c: char| !c.is_alphabetic()).any(|w| matches!(w, "dog" | "dogs" | "dogmeat" | "hound"))
        };
        self.draft.is_creature()
            && self.draft.keywords.iter().any(|k| k.eq_ignore_ascii_case("Mammal"))
            && (named(&self.draft.name) || self.source.as_deref().is_some_and(named))
    }

    /// What its armor adds at a hit location: physical, energy.
    pub fn armor_at(&self, location: &str) -> (i64, i64) {
        let head = location == "Head";
        self.armor.iter().filter(|a| a.head == head).fold((0, 0), |(p, e), a| (p + a.physical, e + a.energy))
    }

    /// Its stat block, with what it wears.
    pub fn dressed(&self) -> NpcDraft {
        let mut d = self.draft.clone();
        if !self.armor.is_empty() {
            let list: Vec<String> = self
                .armor
                .iter()
                .map(|a| format!("{} (+{} physical, +{} energy, {})", a.name, a.physical, a.energy, if a.head { "head" } else { "torso and legs" }))
                .collect();
            let worn = format!("wearing {}", list.join("; "));
            d.dr_note = Some(match d.dr_note.filter(|n| !n.trim().is_empty()) {
                Some(n) => format!("{n}; {worn}"),
                None => worn,
            });
        }
        d
    }

    /// A creature whose bite grows at level 5 and every 5 levels after.
    fn trained(&self) -> bool {
        self.draft.is_creature() && ["Attack Dog", "Attack Hound", "Ready to Fight"].iter().any(|a| self.draft.has_ability(a))
    }

    /// Its first melee attack gets this many more combat dice.
    fn train(&mut self, dice: i64) -> Option<String> {
        let a = self.draft.attacks.iter_mut().find(|a| a.skill.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("Melee"))).filter(|_| dice > 0)?;
        a.damage += dice;
        Some(format!("{} +{dice}CD", a.name.to_lowercase()))
    }

    /// Re-derive what follows from attributes, keeping HP (companions'
    /// HP grows by level instead of the NPC formula).
    fn refresh(&mut self) {
        let d = self.draft.derived();
        self.draft.initiative = Some(d.initiative);
        self.draft.defense = Some(d.defense);
        if !self.draft.is_creature() {
            self.draft.carry_weight = d.carry_weight;
            self.draft.melee_bonus = d.melee_bonus;
            self.draft.luck_points = d.luck_points;
        }
        let tns: Vec<Option<i64>> = self.draft.attacks.iter().map(|a| self.draft.attack_tn(a)).collect();
        for (a, tn) in self.draft.attacks.iter_mut().zip(tns) {
            if a.tn.is_some() && tn.is_some() {
                a.tn = tn;
            }
        }
    }

    /// Spend a pending attribute point: creatures 0 = Body, 1 = Mind;
    /// characters a S.P.E.C.I.A.L. index. Body and END also add 1 HP.
    pub fn spend_attribute(&mut self, index: usize) -> Result<(), String> {
        if self.pending_attributes <= 0 {
            return Err("no attribute points to spend".into());
        }
        let hp = if self.draft.is_creature() {
            match index {
                0 => self.draft.body += 1,
                1 => self.draft.mind += 1,
                _ => return Err("Body or Mind".into()),
            }
            index == 0
        } else {
            if index >= 7 {
                return Err("no such attribute".into());
            }
            let before = self.draft.special[index];
            self.draft.special[index] += 1;
            if index == 0 && self.draft.has_ability("Barbarian") {
                let more = companion::barbarian(before + 1) - companion::barbarian(before);
                self.draft.phys_dr = Some(self.draft.phys_dr.unwrap_or(0) + more);
                self.draft.enrg_dr = Some(self.draft.enrg_dr.unwrap_or(0) + more);
            }
            index == 2
        };
        if hp {
            self.draft.health = Some(self.max_health() + 1);
            self.current_health += 1;
        }
        self.pending_attributes -= 1;
        self.refresh();
        Ok(())
    }

    /// Spend a pending skill rank (characters).
    pub fn spend_skill(&mut self, index: usize) -> Result<(), String> {
        if self.pending_skills <= 0 || index >= 17 || self.draft.is_creature() {
            return Err("no skill ranks to spend".into());
        }
        let most = if self.draft.has_ability("Barbarian") { 4 } else { 6 }; // super mutants
        if self.draft.skills[index] >= most {
            return Err(format!("that skill can't go above {most}"));
        }
        self.draft.skills[index] += 1;
        self.pending_skills -= 1;
        Ok(())
    }

    /// Take a companion perk: it's added to the abilities too.
    pub fn add_companion_perk(&mut self, perk: &NamedText) -> Result<(), String> {
        let name = perk.name.clone().unwrap_or_default();
        if self.companion_perks.iter().any(|p| p.eq_ignore_ascii_case(&name)) || self.draft.has_ability(&name) {
            return Err(format!("already has {name}"));
        }
        if self.perks_left() <= 0 {
            return Err("no companion perks left (one at level 5 and every 5 levels)".into());
        }
        self.companion_perks.push(name);
        let was = self.trained();
        self.draft.abilities.push(perk.clone());
        if !was && self.trained() {
            self.train(self.perks_allowed() as i64);
        }
        Ok(())
    }

    /// Back to 1 HP after the fight (companions are defeated, not dying).
    pub fn recover(&mut self) {
        if self.current_health < 1 {
            self.current_health = 1;
        }
    }
}

fn json_list<T: for<'de> Deserialize<'de>>(text: Option<String>) -> Vec<T> {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn to_json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

pub(crate) fn row_to_npc(r: &sqlx::sqlite::SqliteRow) -> Result<PartyNpc, DbError> {
    let draft_text: String = r.try_get("draft")?;
    let draft: NpcDraft = serde_json::from_str(&draft_text)
        .map_err(|e| DbError::Invalid(format!("party NPC data can't be read: {e}")))?;
    let health = draft.health.unwrap_or(1);
    Ok(PartyNpc {
        id: r.try_get("id")?,
        party_id: r.try_get("party_id")?,
        role: NpcRole::from_str(&r.try_get::<String, _>("role")?),
        owner_id: r.try_get("owner_id")?,
        source: r.try_get("source")?,
        current_health: r.try_get::<Option<i64>, _>("current_health")?.unwrap_or(health),
        luck_points: r.try_get::<Option<i64>, _>("luck_points")?.unwrap_or(0),
        injuries: json_list(r.try_get("injuries")?),
        notes: r.try_get::<Option<String>, _>("notes")?.unwrap_or_default(),
        companion_perks: json_list(r.try_get("companion_perks")?),
        pending_attributes: r.try_get("pending_attributes")?,
        pending_skills: r.try_get("pending_skills")?,
        sort: r.try_get("sort")?,
        armor: json_list(r.try_get("armor")?),
        draft,
    })
}

impl Db {
    /// A party's characters (for owners and reputation).
    pub async fn party_members(&self, party_id: &str) -> Result<Vec<PartyMember>, DbError> {
        let rows = sqlx::query(
            "SELECT id, character_name, level, origin FROM characters WHERE party_id = ?1 ORDER BY character_name COLLATE NOCASE",
        )
        .bind(party_id)
        .fetch_all(self.pool())
        .await?;
        let perks: Vec<(String, i64)> = sqlx::query_as(
            "SELECT p.character_id, p.perk_id FROM character_perks p JOIN characters c ON c.id = p.character_id \
             WHERE c.party_id = ?1 AND p.perk_id IN (?2, ?3, ?4) AND COALESCE(p.rank, 1) > 0 ORDER BY p.perk_id",
        )
        .bind(party_id)
        .bind(companion::PERKS[0])
        .bind(companion::PERKS[1])
        .bind(companion::PERKS[2])
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::new();
        for r in rows {
            let id: String = r.try_get("id")?;
            out.push(PartyMember {
                origin: r.try_get::<Option<i64>, _>("origin")?.unwrap_or(0),
                companion_perks: perks.iter().filter(|(c, _)| *c == id).map(|(_, p)| *p).collect(),
                id,
                name: r.try_get::<Option<String>, _>("character_name")?.unwrap_or_default(),
                level: r.try_get::<Option<i64>, _>("level")?.unwrap_or(1),
            });
        }
        Ok(out)
    }

    pub async fn party_npcs(&self, party_id: &str) -> Result<Vec<PartyNpc>, DbError> {
        let rows = sqlx::query("SELECT * FROM party_npcs WHERE party_id = ?1 ORDER BY sort, rowid")
            .bind(party_id)
            .fetch_all(self.pool())
            .await?;
        rows.iter().map(row_to_npc).collect()
    }

    /// The companion and allies a character owns.
    pub async fn npcs_owned_by(&self, character_id: &str) -> Result<Vec<PartyNpc>, DbError> {
        let rows = sqlx::query("SELECT * FROM party_npcs WHERE owner_id = ?1 ORDER BY role, sort, rowid")
            .bind(character_id)
            .fetch_all(self.pool())
            .await?;
        rows.iter().map(row_to_npc).collect()
    }

    pub async fn party_npc(&self, id: &str) -> Result<PartyNpc, DbError> {
        let r = sqlx::query("SELECT * FROM party_npcs WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
        row_to_npc(&r)
    }

    async fn check_party_npc(&self, npc: &PartyNpc) -> Result<(), DbError> {
        if npc.role != NpcRole::Npc && npc.owner_id.is_none() {
            return Err(DbError::Invalid(format!("a {} needs a character to follow", npc.role.label())));
        }
        if let Some(owner) = &npc.owner_id {
            let party: Option<String> = sqlx::query_scalar("SELECT party_id FROM characters WHERE id = ?1")
                .bind(owner)
                .fetch_optional(self.pool())
                .await?
                .flatten();
            if party.as_deref() != Some(npc.party_id.as_str()) {
                return Err(DbError::Invalid("that character isn't in this party".into()));
            }
            if npc.role == NpcRole::Companion {
                let other: Option<String> = sqlx::query_scalar(
                    "SELECT json_extract(draft, '$.name') FROM party_npcs \
                     WHERE owner_id = ?1 AND role = 'companion' AND id <> ?2",
                )
                .bind(owner)
                .bind(&npc.id)
                .fetch_optional(self.pool())
                .await?
                .flatten();
                if let Some(name) = other {
                    return Err(DbError::Invalid(format!("that character already has a companion ({name})")));
                }
            }
        }
        Ok(())
    }

    /// Insert or update a party NPC.
    pub async fn save_party_npc(&self, npc: &PartyNpc) -> Result<(), DbError> {
        self.check_party_npc(npc).await?;
        self.put_party_npc(npc).await
    }

    /// The same without a look at whom it follows: it was checked where it
    /// comes from, or that didn't change.
    pub async fn put_party_npc(&self, npc: &PartyNpc) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_npc_in(&mut tx, npc).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_npc_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, npc: &PartyNpc) -> Result<(), DbError> {
        let mut draft = npc.draft.clone();
        draft.id = None;
        sqlx::query(
            "INSERT INTO party_npcs (id, party_id, role, owner_id, draft, source, current_health, luck_points, injuries, \
             notes, companion_perks, pending_attributes, pending_skills, sort, armor) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) \
             ON CONFLICT (id) DO UPDATE SET party_id = ?2, role = ?3, owner_id = ?4, draft = ?5, source = ?6, \
             current_health = ?7, luck_points = ?8, injuries = ?9, notes = ?10, companion_perks = ?11, \
             pending_attributes = ?12, pending_skills = ?13, sort = ?14, armor = ?15",
        )
        .bind(&npc.id)
        .bind(&npc.party_id)
        .bind(npc.role.as_str())
        .bind(&npc.owner_id)
        .bind(to_json(&draft))
        .bind(&npc.source)
        .bind(npc.current_health)
        .bind(npc.luck_points)
        .bind(to_json(&npc.injuries))
        .bind(if npc.notes.trim().is_empty() { None } else { Some(npc.notes.as_str()) })
        .bind(to_json(&npc.companion_perks))
        .bind(npc.pending_attributes)
        .bind(npc.pending_skills)
        .bind(npc.sort)
        .bind(if npc.armor.is_empty() { None } else { Some(to_json(&npc.armor)) })
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// The dog armor a character carries: (apparel id, name).
    pub async fn dog_armor_of(&self, character: &str) -> Result<Vec<(i64, String)>, DbError> {
        Ok(sqlx::query_as(
            "SELECT DISTINCT a.id, a.name FROM character_apparel c JOIN apparel a ON a.id = c.apparel_id \
             WHERE c.character_id = ?1 AND a.dog = 1 ORDER BY a.id",
        )
        .bind(character)
        .fetch_all(self.pool())
        .await?)
    }

    /// Puts a piece from its owner's inventory on a dog. What it wore there
    /// goes back.
    pub async fn dress_dog(&self, npc: &str, apparel: i64) -> Result<PartyNpc, DbError> {
        let mut npc = self.party_npc(npc).await?;
        if !npc.is_dog() {
            return Err(DbError::Invalid(format!("{} isn't a dog", npc.name())));
        }
        let owner = npc.owner_id.clone().ok_or_else(|| DbError::Invalid("it has no owner to take armor from".into()))?;
        let r = sqlx::query(
            "SELECT id, name, phys_dr, enrg_dr, EXISTS (SELECT 1 FROM apparel_covers v WHERE v.apparel_id = apparel.id AND v.location_id = 1) AS head \
             FROM apparel WHERE id = ?1 AND dog = 1",
        )
        .bind(apparel)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| DbError::Invalid("that isn't dog armor".into()))?;
        let piece = DogArmor {
            id: apparel,
            name: r.try_get("name")?,
            physical: r.try_get::<Option<i64>, _>("phys_dr")?.unwrap_or(0),
            energy: r.try_get::<Option<i64>, _>("enrg_dr")?.unwrap_or(0),
            head: r.try_get::<i64, _>("head")? != 0,
        };
        let mut tx = self.pool().begin().await?;
        let took = sqlx::query("DELETE FROM character_apparel WHERE id = (SELECT MIN(id) FROM character_apparel WHERE character_id = ?1 AND apparel_id = ?2)")
            .bind(&owner)
            .bind(apparel)
            .execute(&mut *tx)
            .await?;
        if took.rows_affected() == 0 {
            return Err(DbError::Invalid(format!("their owner doesn't have a {}", piece.name)));
        }
        for old in npc.armor.iter().filter(|a| a.head == piece.head) {
            Self::give_back(&mut tx, &owner, old).await?;
        }
        npc.armor.retain(|a| a.head != piece.head);
        npc.armor.push(piece);
        npc.armor.sort_by_key(|a| !a.head);
        Self::save_armor(&mut tx, &npc).await?;
        tx.commit().await?;
        Ok(npc)
    }

    /// Takes a piece off a dog, back to its owner.
    pub async fn undress_dog(&self, npc: &str, apparel: i64) -> Result<PartyNpc, DbError> {
        let mut npc = self.party_npc(npc).await?;
        let owner = npc.owner_id.clone().ok_or_else(|| DbError::Invalid("it has no owner to give the armor to".into()))?;
        let mut tx = self.pool().begin().await?;
        if let Some(i) = npc.armor.iter().position(|a| a.id == apparel) {
            let old = npc.armor.remove(i);
            Self::give_back(&mut tx, &owner, &old).await?;
            Self::save_armor(&mut tx, &npc).await?;
        }
        tx.commit().await?;
        Ok(npc)
    }

    async fn give_back(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, owner: &str, piece: &DogArmor) -> Result<(), DbError> {
        sqlx::query("INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary) VALUES (?1, ?2, 0, 0)")
            .bind(piece.id)
            .bind(owner)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    async fn save_armor(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, npc: &PartyNpc) -> Result<(), DbError> {
        sqlx::query("UPDATE party_npcs SET armor = ?1 WHERE id = ?2")
            .bind(if npc.armor.is_empty() { None } else { Some(to_json(&npc.armor)) })
            .bind(&npc.id)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    /// Add an NPC to a party (at the end of its list). A companion is
    /// levelled up to its owner's level. Returns the new party NPC and notes.
    pub async fn add_party_npc(&self, mut npc: PartyNpc) -> Result<(PartyNpc, Vec<String>), DbError> {
        let last: Option<i64> = sqlx::query_scalar("SELECT MAX(sort) FROM party_npcs WHERE party_id = ?1")
            .bind(&npc.party_id)
            .fetch_one(self.pool())
            .await?;
        npc.sort = last.map(|s| s + 1).unwrap_or(0);
        let mut notes = Vec::new();
        if npc.role == NpcRole::Companion {
            notes = self.sync_companion_level(&mut npc).await?;
        }
        self.save_party_npc(&npc).await?;
        Ok((npc, notes))
    }

    /// Level a companion up to its owner's current level (not saved).
    pub async fn sync_companion_level(&self, npc: &mut PartyNpc) -> Result<Vec<String>, DbError> {
        let Some(owner) = &npc.owner_id else { return Ok(Vec::new()) };
        let level: Option<i64> = sqlx::query_scalar("SELECT level FROM characters WHERE id = ?1")
            .bind(owner)
            .fetch_optional(self.pool())
            .await?
            .flatten();
        Ok(npc.level_companion_to(level.unwrap_or(1)))
    }

    /// What a dog wore goes back to its owner.
    pub async fn remove_party_npc(&self, id: &str) -> Result<(), DbError> {
        if let Ok(npc) = self.party_npc(id).await {
            if npc.owner_id.is_some() {
                for piece in &npc.armor {
                    self.undress_dog(id, piece.id).await?;
                }
            }
        }
        sqlx::query("DELETE FROM npc_reputation WHERE party_npc_id = ?1").bind(id).execute(self.pool()).await?;
        sqlx::query("DELETE FROM party_npcs WHERE id = ?1").bind(id).execute(self.pool()).await?;
        Ok(())
    }

    /// Swap two party NPCs in the list.
    pub async fn swap_party_npcs(&self, a: &PartyNpc, b: &PartyNpc) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        for (id, sort) in [(&a.id, b.sort), (&b.id, a.sort)] {
            sqlx::query("UPDATE party_npcs SET sort = ?2 WHERE id = ?1").bind(id).bind(sort).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Reputation rows set for an NPC (characters without a row are at the
    /// default, Neutral).
    pub async fn npc_reputation(&self, party_npc_id: &str) -> Result<Vec<Reputation>, DbError> {
        let rows = sqlx::query("SELECT character_id, rank, negative, notes FROM npc_reputation WHERE party_npc_id = ?1")
            .bind(party_npc_id)
            .fetch_all(self.pool())
            .await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(Reputation {
                character_id: r.try_get("character_id")?,
                rank: r.try_get("rank")?,
                negative: r.try_get("negative")?,
                notes: r.try_get::<Option<String>, _>("notes")?.unwrap_or_default(),
            });
        }
        Ok(out)
    }

    /// Set a character's reputation with a party NPC; only characters in
    /// the NPC's party.
    pub async fn set_npc_reputation(&self, party_npc_id: &str, rep: &Reputation) -> Result<(), DbError> {
        let same: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM party_npcs n JOIN characters c ON c.party_id = n.party_id WHERE n.id = ?1 AND c.id = ?2",
        )
        .bind(party_npc_id)
        .bind(&rep.character_id)
        .fetch_optional(self.pool())
        .await?;
        if same.is_none() {
            return Err(DbError::Invalid("only characters in the NPC's party have a reputation with it".into()));
        }
        sqlx::query(
            "INSERT INTO npc_reputation (party_npc_id, character_id, rank, negative, notes) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (party_npc_id, character_id) DO UPDATE SET rank = ?3, negative = ?4, notes = ?5",
        )
        .bind(party_npc_id)
        .bind(&rep.character_id)
        .bind(rep.rank.clamp(0, 5))
        .bind(rep.negative.max(0))
        .bind(if rep.notes.trim().is_empty() { None } else { Some(rep.notes.as_str()) })
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// The Settler's Guide companion perks.
    pub async fn companion_perk_list(&self) -> Result<Vec<NamedText>, DbError> {
        let rows = sqlx::query("SELECT name, description FROM companion_perks ORDER BY name").fetch_all(self.pool()).await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(NamedText { name: Some(r.try_get("name")?), text: r.try_get("description")? });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npcs::NpcKind;

    fn dog() -> PartyNpc {
        let mut d = NpcDraft::new(NpcKind::Creature);
        d.name = "Dogmeat".into();
        d.level = 1;
        d.body = 5;
        d.mind = 4;
        d.apply_derived();
        PartyNpc::new("p", d, None, NpcRole::Companion, Some("c".into()))
    }

    #[test]
    fn companions_level_with_their_owner() {
        let mut n = dog();
        let hp = n.max_health();
        n.level_companion_to(5);
        assert_eq!(n.draft.level, 5);
        assert_eq!(n.max_health(), hp + 4);
        assert_eq!(n.pending_attributes, 2); // levels 3 and 5
        assert_eq!(n.pending_skills, 0);
        assert_eq!(n.perks_left(), 1);
        n.spend_attribute(0).unwrap();
        assert_eq!(n.max_health(), hp + 5);
        assert_eq!(n.draft.initiative, Some(10));
        n.spend_attribute(1).unwrap();
        assert!(n.spend_attribute(1).is_err());
        let perk = NamedText { name: Some("Aggressive".into()), text: "x".into() };
        n.add_companion_perk(&perk).unwrap();
        assert!(n.add_companion_perk(&perk).is_err());
        assert!(n.draft.has_ability("Aggressive"));
        n.current_health = 0;
        assert!(n.defeated());
        n.recover();
        assert_eq!(n.current_health, 1);
    }

    #[test]
    fn character_companions_gain_skills() {
        let mut d = NpcDraft::new(NpcKind::Character);
        d.level = 2;
        d.apply_derived();
        let mut n = PartyNpc::new("p", d, None, NpcRole::Companion, Some("c".into()));
        n.level_companion_to(4);
        assert_eq!((n.pending_attributes, n.pending_skills), (1, 2));
        n.spend_attribute(2).unwrap();
        n.spend_skill(0).unwrap();
        assert_eq!(n.draft.skills[0], 1);
    }
}
