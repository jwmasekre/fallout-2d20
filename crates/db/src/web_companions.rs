//! A companion or ally on two sides (8.8.0): the GM's database, and the web
//! server's, where its player keeps it. HP, Luck and injuries are taken over
//! as differences, so neither side's changes are lost. What was learned there
//! (levels, attributes, skills, perks) is taken over unless the GM changed the
//! companion's stat block here; everything else is the GM's.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::party_npcs::row_to_npc;
use crate::{Db, DbError, DogArmor, NpcDraft, NpcRole, PartyNpc};

/// What the web server gets of one. The GM's notes and where it was copied
/// from stay out.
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
}

pub fn companion_text(n: &PartyNpc) -> String {
    let shared = SharedCompanion {
        id: n.id.clone(),
        party_id: n.party_id.clone(),
        role: n.role.as_str().into(),
        // (whom a recurring NPC belongs to is the GM's business)
        owner_id: n.owner_id.clone().filter(|_| n.role != NpcRole::Npc),
        draft: n.draft.clone(),
        current_health: n.current_health,
        luck_points: n.luck_points,
        injuries: n.injuries.clone(),
        companion_perks: n.companion_perks.clone(),
        pending_attributes: n.pending_attributes,
        pending_skills: n.pending_skills,
        sort: n.sort,
        armor: n.armor.clone(),
    };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn companion_from_text(text: &str) -> Result<PartyNpc, DbError> {
    let s: SharedCompanion = serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a companion: {e}")))?;
    Ok(PartyNpc {
        id: s.id,
        party_id: s.party_id,
        role: NpcRole::from_str(&s.role),
        owner_id: s.owner_id,
        draft: s.draft,
        source: None,
        current_health: s.current_health,
        luck_points: s.luck_points,
        injuries: s.injuries,
        notes: String::new(),
        companion_perks: s.companion_perks,
        pending_attributes: s.pending_attributes,
        pending_skills: s.pending_skills,
        sort: s.sort,
        armor: s.armor,
    })
}

/// `here`, with what its player did on the web between `agreed` and `there`.
pub fn with_play(here: &PartyNpc, agreed: &PartyNpc, there: &PartyNpc) -> PartyNpc {
    let mut out = here.clone();
    let grown = |n: &PartyNpc| (n.draft.clone(), n.companion_perks.clone(), n.pending_attributes, n.pending_skills);
    if grown(there) != grown(agreed) && grown(here) == grown(agreed) {
        (out.draft, out.companion_perks, out.pending_attributes, out.pending_skills) = grown(there);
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

    /// What each was when it was last the same at `host`.
    pub async fn agreed_companions(&self, host: &str) -> Result<HashMap<String, String>, DbError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT npc_id, agreed FROM web_companions WHERE host = ?1").bind(host).fetch_all(self.pool()).await?;
        Ok(rows.into_iter().collect())
    }

    /// Notes what one is at `host`, and saves it as it became here, if it's
    /// still as it was: both or neither.
    pub async fn agree_companion(&self, id: &str, host: &str, agreed: &str, now: Option<(&PartyNpc, &PartyNpc)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        // (first, so nobody else writes until this is done)
        sqlx::query("INSERT INTO web_companions (npc_id, host, agreed) VALUES (?1, ?2, ?3) ON CONFLICT (npc_id, host) DO UPDATE SET agreed = ?3")
            .bind(id)
            .bind(host)
            .bind(agreed)
            .execute(&mut *tx)
            .await?;
        if let Some((was, now)) = now {
            let row = sqlx::query("SELECT * FROM party_npcs WHERE id = ?1").bind(id).fetch_one(&mut *tx).await?;
            if row_to_npc(&row)? != *was {
                return Err(DbError::Conflict);
            }
            Self::save_npc_in(&mut tx, now).await?;
        }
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

    #[test]
    fn text_and_back() {
        let n = dog();
        let text = companion_text(&n);
        assert!(!text.contains("Institute"));
        let back = companion_from_text(&text).unwrap();
        assert_eq!(companion_text(&back), text);
        // what's agreed on reads as it was
        assert_eq!(with_play(&n, &back, &back), n);
        assert!(companion_from_text("{}").is_err());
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
        let now = with_play(&here, &agreed, &there);
        assert_eq!((now.draft.level, now.draft.mind, now.pending_attributes), (3, 5, 0));
        assert_eq!((now.max_health(), now.current_health, now.luck_points), (max + 2, max - 1, 1));
        assert_eq!((now.injuries.join(", ").as_str(), now.notes.as_str()), ("Torso, Left Leg", "limps"));

        // the GM changed what it is: that stays, and the level's HP don't heal
        let mut here = here;
        here.draft.body = 9;
        let now = with_play(&here, &agreed, &there);
        assert_eq!((now.draft.level, now.draft.body, now.current_health), (1, 9, max - 3));
        // no less than nothing
        let there = PartyNpc { current_health: 0, ..agreed.clone() };
        assert_eq!(with_play(&PartyNpc { current_health: 1, ..agreed.clone() }, &agreed, &there).current_health, 0);
    }
}
