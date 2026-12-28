//! A companion or ally on two sides (8.8.0): the GM's database, and the web
//! server's, where its player keeps it. HP, Luck and injuries are taken over
//! as differences, so neither side's changes are lost. What was learned there
//! (levels, attributes, skills, perks) is taken over unless the GM changed the
//! companion's stat block here. Since 8.15.0 the GM also makes, changes and
//! deletes party NPCs in a browser: whatever was changed on one side only is
//! taken over, and for anything changed on both this side's counts.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::party_npcs::row_to_npc;
use crate::{Db, DbError, DogArmor, NpcDraft, NpcRole, PartyNpc, Reputation};

/// A party NPC, and what it thinks of the party's characters.
#[derive(Debug, Clone, PartialEq)]
pub struct Fellow {
    pub npc: PartyNpc,
    pub reputation: Vec<Reputation>,
}

/// What the web server gets of one. Its player gets a `CompanionSheet` of it,
/// without the GM's part. What came with 8.15.0 has defaults: the last version
/// both sides agreed on may be an older one's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SharedCompanion {
    id: String,
    party_id: String,
    role: String,
    owner_id: Option<String>,
    draft: NpcDraft,
    current_health: i64,
    luck_points: i64,
    injuries: Vec<String>,
    companion_perks: Vec<String>,
    pending_attributes: i64,
    pending_skills: i64,
    sort: i64,
    armor: Vec<DogArmor>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    notes: String,
    /// (character, rank, negative influences, notes)
    #[serde(default)]
    reputation: Vec<(String, i64, i64, String)>,
}

/// Whom it follows. (Whom a recurring NPC belongs to is only noted here.)
fn owner(n: &PartyNpc) -> Option<String> {
    n.owner_id.clone().filter(|_| n.role != NpcRole::Npc)
}

pub fn companion_text(f: &Fellow) -> String {
    let n = &f.npc;
    let shared = SharedCompanion {
        id: n.id.clone(),
        party_id: n.party_id.clone(),
        role: n.role.as_str().into(),
        owner_id: owner(n),
        draft: n.draft.clone(),
        current_health: n.current_health,
        luck_points: n.luck_points,
        injuries: n.injuries.clone(),
        companion_perks: n.companion_perks.clone(),
        pending_attributes: n.pending_attributes,
        pending_skills: n.pending_skills,
        sort: n.sort,
        armor: n.armor.clone(),
        source: n.source.clone(),
        notes: n.notes.clone(),
        reputation: f.reputation.iter().map(|r| (r.character_id.clone(), r.rank, r.negative, r.notes.clone())).collect(),
    };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn companion_from_text(text: &str) -> Result<Fellow, DbError> {
    let s: SharedCompanion = serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a companion: {e}")))?;
    let reputation = s.reputation.into_iter().map(|(character_id, rank, negative, notes)| Reputation { character_id, rank, negative, notes }).collect();
    let npc = PartyNpc {
        id: s.id,
        party_id: s.party_id,
        role: NpcRole::from_str(&s.role),
        owner_id: s.owner_id,
        draft: s.draft,
        source: s.source,
        current_health: s.current_health,
        luck_points: s.luck_points,
        injuries: s.injuries,
        notes: s.notes,
        companion_perks: s.companion_perks,
        pending_attributes: s.pending_attributes,
        pending_skills: s.pending_skills,
        sort: s.sort,
        armor: s.armor,
    };
    Ok(Fellow { npc, reputation })
}

/// `here`, with what was done on the web between `agreed` and `there`, by its
/// player or the GM.
pub fn with_play(here: &Fellow, agreed: &Fellow, there: &Fellow) -> Fellow {
    let mut out = Fellow { npc: npc_with_play(&here.npc, &agreed.npc, &there.npc), reputation: here.reputation.clone() };
    let of = |f: &Fellow, id: &str| f.reputation.iter().find(|r| r.character_id == id).cloned();
    // (nothing takes one away but deleting its character)
    for r in &there.reputation {
        let was = of(agreed, &r.character_id);
        if was.as_ref() == Some(r) || of(here, &r.character_id) != was {
            continue;
        }
        match out.reputation.iter_mut().find(|x| x.character_id == r.character_id) {
            Some(x) => *x = r.clone(),
            None => out.reputation.push(r.clone()),
        }
    }
    out.reputation.sort_by(|a, b| a.character_id.cmp(&b.character_id));
    out
}

fn npc_with_play(here: &PartyNpc, agreed: &PartyNpc, there: &PartyNpc) -> PartyNpc {
    let mut out = here.clone();
    let grown = |n: &PartyNpc| (n.draft.clone(), n.companion_perks.clone(), n.pending_attributes, n.pending_skills);
    if grown(there) != grown(agreed) && grown(here) == grown(agreed) {
        (out.draft, out.companion_perks, out.pending_attributes, out.pending_skills) = grown(there);
    }
    macro_rules! theirs {
        ($($field:ident),*) => {
            $(if there.$field != agreed.$field && here.$field == agreed.$field {
                out.$field = there.$field.clone();
            })*
        };
    }
    theirs!(source, notes, sort, armor);
    let follows = |n: &PartyNpc| (n.role, owner(n));
    if follows(there) != follows(agreed) && follows(here) == follows(agreed) {
        (out.role, out.owner_id) = follows(there);
    }
    // (what it's missing: a level brings HP, which isn't healing)
    let missing = |n: &PartyNpc| n.max_health() - n.current_health;
    out.current_health = out.max_health() - missing(here);
    let hurt = missing(there) - missing(agreed);
    if hurt != 0 {
        out.current_health = (out.current_health - hurt).clamp(0, out.max_health());
    }
    out.luck_points = (here.luck_points + there.luck_points - agreed.luck_points).max(0);
    let count = |n: &PartyNpc, place: &String| n.injuries.iter().filter(|i| *i == place).count();
    let mut seen: Vec<&String> = Vec::new();
    for place in agreed.injuries.iter().chain(&there.injuries) {
        if seen.contains(&place) {
            continue;
        }
        seen.push(place);
        let (was, is) = (count(agreed, place), count(there, place));
        for _ in was..is {
            out.injuries.push(place.clone());
        }
        for _ in is..was {
            if let Some(i) = out.injuries.iter().position(|x| x == place) {
                out.injuries.remove(i);
            }
        }
    }
    out
}

impl Db {
    /// One that follows a character, if it's still there.
    pub async fn companion(&self, id: &str) -> Result<PartyNpc, DbError> {
        let row = sqlx::query("SELECT * FROM party_npcs WHERE id = ?1").bind(id).fetch_optional(self.pool()).await?;
        row.as_ref().map(row_to_npc).transpose()?.ok_or_else(|| DbError::NotFound("that companion".into()))
    }

    /// The same with its reputation, with who's in its party now.
    pub async fn fellow(&self, id: &str) -> Result<Fellow, DbError> {
        let npc = self.companion(id).await?;
        let mut tx = self.pool().begin().await?;
        let reputation = Self::reputation_in(&mut tx, &npc).await?;
        tx.commit().await?;
        Ok(Fellow { npc, reputation })
    }

    async fn reputation_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, npc: &PartyNpc) -> Result<Vec<Reputation>, DbError> {
        let rows: Vec<(String, i64, i64, Option<String>)> = sqlx::query_as(
            "SELECT r.character_id, r.rank, r.negative, r.notes FROM npc_reputation r JOIN characters c ON c.id = r.character_id \
             WHERE r.party_npc_id = ?1 AND c.party_id = ?2 ORDER BY r.character_id",
        )
        .bind(&npc.id)
        .bind(&npc.party_id)
        .fetch_all(&mut **tx)
        .await?;
        Ok(rows.into_iter().map(|(character_id, rank, negative, notes)| Reputation { character_id, rank, negative, notes: notes.unwrap_or_default() }).collect())
    }

    async fn save_fellow_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, f: &Fellow) -> Result<(), DbError> {
        Self::save_npc_in(tx, &f.npc).await?;
        for r in &f.reputation {
            // (a character that isn't here yet: it comes again)
            sqlx::query(
                "INSERT INTO npc_reputation (party_npc_id, character_id, rank, negative, notes) SELECT ?1, id, ?3, ?4, ?5 FROM characters WHERE id = ?2 \
                 ON CONFLICT (party_npc_id, character_id) DO UPDATE SET rank = ?3, negative = ?4, notes = ?5",
            )
            .bind(&f.npc.id)
            .bind(&r.character_id)
            .bind(r.rank.clamp(0, 5))
            .bind(r.negative.max(0))
            .bind(Some(r.notes.as_str()).filter(|n| !n.trim().is_empty()))
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    /// Saves one from the other side: whom it follows was checked there.
    pub async fn put_fellow(&self, f: &Fellow) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_fellow_in(&mut tx, f).await?;
        tx.commit().await?;
        Ok(())
    }

    /// One that was deleted on the other side, where what a dog wore went back
    /// to its owner: that comes with the character, so not again here.
    pub async fn drop_party_npc(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM npc_reputation WHERE party_npc_id = ?1").bind(id).execute(self.pool()).await?;
        sqlx::query("DELETE FROM party_npcs WHERE id = ?1").bind(id).execute(self.pool()).await?;
        Ok(())
    }

    /// What each was when it was last the same at `host`.
    pub async fn agreed_companions(&self, host: &str) -> Result<HashMap<String, String>, DbError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT npc_id, agreed FROM web_companions WHERE host = ?1").bind(host).fetch_all(self.pool()).await?;
        Ok(rows.into_iter().collect())
    }

    /// Notes what one is at `host` and, with (as it was here, as it is now),
    /// saves it, if it's still as it was: both or neither.
    pub async fn agree_companion(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Fellow>, &Fellow)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        // (a write first, so nobody else writes until this is done)
        sqlx::query("DELETE FROM web_companions WHERE npc_id = ?1 AND host = ?2").bind(id).bind(host).execute(&mut *tx).await?;
        if let Some((was, now)) = now {
            let row = sqlx::query("SELECT * FROM party_npcs WHERE id = ?1").bind(id).fetch_optional(&mut *tx).await?;
            let there = match row.as_ref().map(row_to_npc).transpose()? {
                Some(npc) => Some(Fellow { reputation: Self::reputation_in(&mut tx, &npc).await?, npc }),
                None => None,
            };
            if there.as_ref() != was {
                return Err(DbError::Conflict);
            }
            Self::save_fellow_in(&mut tx, now).await?;
        }
        sqlx::query("INSERT INTO web_companions (npc_id, host, agreed) VALUES (?1, ?2, ?3)").bind(id).bind(host).bind(agreed).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn forget_agreed_companion(&self, id: &str, host: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM web_companions WHERE npc_id = ?1 AND host = ?2").bind(id).bind(host).execute(self.pool()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NpcKind;

    fn dog() -> PartyNpc {
        let mut d = NpcDraft::new(NpcKind::Creature);
        (d.name, d.level, d.body, d.mind) = ("Dogmeat".into(), 1, 5, 4);
        d.apply_derived();
        PartyNpc { notes: "stolen from the Institute".into(), source: Some("Dogmeat".into()), ..PartyNpc::new("p", d, None, NpcRole::Companion, Some("c".into())) }
    }

    fn thinks(character: &str, rank: i64) -> Reputation {
        Reputation { character_id: character.into(), rank, negative: 0, notes: String::new() }
    }

    #[test]
    fn text_and_back() {
        let f = Fellow { npc: dog(), reputation: vec![thinks("c", 4)] };
        let text = companion_text(&f);
        assert_eq!(companion_from_text(&text).unwrap(), f);
        assert!(companion_from_text("{}").is_err());
        // one from before 8.15.0 has nothing of the GM's: that stays as it is
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        for new in ["source", "notes", "reputation"] {
            old.as_object_mut().unwrap().remove(new);
        }
        let old = companion_from_text(&old.to_string()).unwrap();
        assert!(old.npc.notes.is_empty());
        assert_eq!(with_play(&f, &old, &old), f);
    }

    #[test]
    fn the_gm_changes_it_there() {
        let agreed = Fellow { npc: dog(), reputation: vec![thinks("a", 2), thinks("b", 2)] };
        let mut there = agreed.clone();
        (there.npc.role, there.npc.owner_id, there.npc.notes) = (NpcRole::Npc, None, "ran off".into());
        there.reputation = vec![thinks("a", 0), thinks("b", 1), thinks("c", 5)];
        assert_eq!(with_play(&agreed, &agreed, &there), there);
        // here meanwhile: other notes, and b's too
        let mut here = agreed.clone();
        here.npc.notes = "hungry".into();
        here.reputation[1].rank = 3;
        let now = with_play(&here, &agreed, &there);
        assert_eq!((now.npc.role, now.npc.owner_id, now.npc.notes.as_str()), (NpcRole::Npc, None, "hungry"));
        assert_eq!(now.reputation, [thinks("a", 0), thinks("b", 3), thinks("c", 5)]);
    }

    #[test]
    fn both_sides_changes_count() {
        let agreed = PartyNpc { injuries: vec!["Head".into(), "Torso".into()], luck_points: 2, ..dog() };
        let max = agreed.max_health();
        // on the web: hit for 2, a level, a point spent, one injury treated and one new
        let mut there = PartyNpc { current_health: max - 2, luck_points: 1, injuries: vec!["Torso".into(), "Left Leg".into()], ..agreed.clone() };
        there.level_companion_to(3);
        there.spend_attribute(1).unwrap();
        // here: hit for 1, and a note
        let here = PartyNpc { current_health: max - 1, notes: "limps".into(), ..agreed.clone() };
        let now = npc_with_play(&here, &agreed, &there);
        assert_eq!((now.draft.level, now.draft.mind, now.pending_attributes), (3, 5, 0));
        assert_eq!((now.max_health(), now.current_health, now.luck_points), (max + 2, max - 1, 1));
        assert_eq!((now.injuries.join(", ").as_str(), now.notes.as_str()), ("Torso, Left Leg", "limps"));

        // the GM changed what it is: that stays, and the level's HP don't heal
        let mut here = here;
        here.draft.body = 9;
        let now = npc_with_play(&here, &agreed, &there);
        assert_eq!((now.draft.level, now.draft.body, now.current_health), (1, 9, max - 3));
        // no less than nothing
        let there = PartyNpc { current_health: 0, ..agreed.clone() };
        assert_eq!(npc_with_play(&PartyNpc { current_health: 1, ..agreed.clone() }, &agreed, &there).current_health, 0);
    }
}
