//! Items players make, for the GM to approve in a campaign (8.17.0), and how
//! the GM's own items get to the players' copies of the database.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::own_items::{own_id, write};
use crate::{Db, DbError, ItemDraft, ItemKind, Shots, What};

/// As written down, and what a player can have waiting at once.
const DRAFT_LIMIT: usize = 32 * 1024;
const WAITING_EACH: i64 = 20;
const WORDS_LIMIT: usize = 500;
/// Answers are kept this long.
const KEPT_DAYS: i64 = 60;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskState {
    #[default]
    Waiting,
    Approved,
    Declined,
}

impl AskState {
    pub fn word(self) -> &'static str {
        match self {
            AskState::Waiting => "waiting",
            AskState::Approved => "approved",
            AskState::Declined => "declined",
        }
    }
}

/// What a player sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAsk {
    /// Chosen by whoever asks, so that sending it twice is asking once. With
    /// the id of one that wasn't approved yet, it takes its place.
    pub id: String,
    pub draft: ItemDraft,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemRequest {
    pub id: String,
    pub party_id: String,
    pub party: String,
    pub player_id: String,
    pub player: String,
    /// Has the id it gets when it's approved.
    pub draft: ItemDraft,
    pub note: String,
    pub state: AskState,
    /// The GM's words.
    pub answer: String,
}

fn short(text: &str) -> String {
    text.trim().chars().take(WORDS_LIMIT).collect()
}

/// Where a player's characters have items, by kind.
const HELD: [(ItemKind, &str); 14] = [
    (ItemKind::Weapon, "SELECT weapon_id FROM character_weapons WHERE character_id IN"),
    (ItemKind::Weapon, "SELECT weapon_id FROM character_carried_weapon_mods WHERE character_id IN"),
    (ItemKind::Apparel, "SELECT apparel_id FROM character_apparel WHERE character_id IN"),
    (ItemKind::Apparel, "SELECT apparel_id FROM character_carried_apparel_mods WHERE character_id IN"),
    (ItemKind::Consumable, "SELECT consumable_id FROM character_consumables WHERE character_id IN"),
    (ItemKind::Consumable, "SELECT consumable_id FROM character_addictions WHERE character_id IN"),
    (ItemKind::Ammo, "SELECT ammo_id FROM character_ammo WHERE character_id IN"),
    (ItemKind::Ammo, "SELECT ammo_id FROM character_weapons WHERE character_id IN"),
    (ItemKind::Gear, "SELECT gear_id FROM character_gear WHERE character_id IN"),
    (ItemKind::Module, "SELECT module_id FROM character_robot_modules WHERE character_id IN"),
    (ItemKind::WeaponMod, "SELECT mod_id FROM character_carried_weapon_mods WHERE character_id IN"),
    (ItemKind::WeaponMod, "SELECT m.mod_id FROM character_weapon_mods m JOIN character_weapons w ON w.id = m.character_weapon_id WHERE w.character_id IN"),
    (ItemKind::ApparelMod, "SELECT mod_id FROM character_carried_apparel_mods WHERE character_id IN"),
    (ItemKind::ApparelMod, "SELECT m.mod_id FROM character_apparel_mods m JOIN character_apparel a ON a.id = m.character_apparel_id WHERE a.character_id IN"),
];

/// What others refer to comes first.
const ORDER: [ItemKind; 8] =
    [ItemKind::Ammo, ItemKind::Weapon, ItemKind::Apparel, ItemKind::Consumable, ItemKind::Gear, ItemKind::Module, ItemKind::WeaponMod, ItemKind::ApparelMod];

impl Db {
    // ---------------------------------------------------------- what's asked

    /// A player asks for an item in a campaign. Whether they're in it is for
    /// the caller to know.
    pub async fn ask_item(&self, party: &str, player: &str, ask: &ItemAsk) -> Result<(), DbError> {
        let bad = |why: &str| Err(DbError::Invalid(why.into()));
        if ask.id.is_empty() || ask.id.len() > 64 {
            return bad("that isn't an id for a request");
        }
        let mut draft = ask.draft.clone();
        if let Some(why) = draft.problem() {
            return Err(DbError::Invalid(why));
        }
        (draft.secret, draft.party) = (false, None);
        self.trim_item(&mut draft).await?;
        // its own id stays, if nothing here has it: what they carry already is
        // the same thing then
        draft.id = match draft.id {
            Some(id) if id < 0 && !self.has_item(draft.kind(), id).await? => Some(id),
            _ => Some(own_id()),
        };
        let text = serde_json::to_string(&draft).map_err(|e| DbError::Invalid(e.to_string()))?;
        if text.len() > DRAFT_LIMIT {
            return bad("there's too much written on it");
        }
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM item_requests WHERE decided < unixepoch() - ?1").bind(KEPT_DAYS * 86400).execute(&mut *tx).await?;
        let had: Option<(String, String)> = sqlx::query_as("SELECT player_id, state FROM item_requests WHERE id = ?1").bind(&ask.id).fetch_optional(&mut *tx).await?;
        match had {
            Some((whose, _)) if whose != player => return bad("that isn't your request"),
            Some((_, state)) if state == AskState::Approved.word() => return bad("the GM has approved that already"),
            Some(_) => {
                sqlx::query("DELETE FROM item_requests WHERE id = ?1").bind(&ask.id).execute(&mut *tx).await?;
            }
            None => {
                let waiting: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM item_requests WHERE player_id = ?1 AND state = 'waiting'").bind(player).fetch_one(&mut *tx).await?;
                if waiting >= WAITING_EACH {
                    return bad("the GM has enough of yours to look at: wait for an answer first");
                }
            }
        }
        sqlx::query("INSERT INTO item_requests (id, party_id, player_id, draft, note, created) VALUES (?1, ?2, ?3, ?4, ?5, unixepoch())")
            .bind(&ask.id)
            .bind(party)
            .bind(player)
            .bind(text)
            .bind(short(&ask.note))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn requests(&self, which: &str, player: &str) -> Result<Vec<ItemRequest>, DbError> {
        let sql = format!(
            "SELECT q.*, p.name AS party, u.username AS player FROM item_requests q JOIN parties p ON p.id = q.party_id JOIN players u ON u.id = q.player_id WHERE {which}"
        );
        let mut out = Vec::new();
        for r in &sqlx::query(&sql).bind(player).fetch_all(self.pool()).await? {
            // (one from a version that wrote them differently)
            let Ok(draft) = serde_json::from_str(&r.try_get::<String, _>("draft")?) else { continue };
            let state: String = r.try_get("state")?;
            out.push(ItemRequest {
                id: r.try_get("id")?,
                party_id: r.try_get("party_id")?,
                party: r.try_get::<Option<String>, _>("party")?.unwrap_or_default(),
                player_id: r.try_get("player_id")?,
                player: r.try_get::<Option<String>, _>("player")?.unwrap_or_default(),
                draft,
                note: r.try_get("note")?,
                state: [AskState::Approved, AskState::Declined].into_iter().find(|s| s.word() == state).unwrap_or_default(),
                answer: r.try_get("answer")?,
            });
        }
        Ok(out)
    }

    /// What a player asked for, the newest first.
    pub async fn item_requests_of(&self, player: &str) -> Result<Vec<ItemRequest>, DbError> {
        self.requests("q.player_id = ?1 ORDER BY q.created DESC, q.rowid DESC", player).await
    }

    /// What waits for the GM, the oldest first.
    pub async fn waiting_item_requests(&self) -> Result<Vec<ItemRequest>, DbError> {
        self.requests("q.state = 'waiting' AND ?1 = '' ORDER BY q.created, q.rowid", "").await
    }

    /// The GM's answer: the item as it's approved, or None to decline. The
    /// item itself is saved with `save_item`.
    pub async fn answer_item_request(&self, id: &str, approved: Option<&ItemDraft>, words: &str) -> Result<(), DbError> {
        let state = if approved.is_some() { AskState::Approved } else { AskState::Declined };
        let draft = approved.map(serde_json::to_string).transpose().map_err(|e| DbError::Invalid(e.to_string()))?;
        let done = sqlx::query("UPDATE item_requests SET state = ?1, answer = ?2, draft = COALESCE(?3, draft), decided = unixepoch() WHERE id = ?4 AND state = 'waiting'")
            .bind(state.word())
            .bind(short(words))
            .bind(draft)
            .bind(id)
            .execute(self.pool())
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("that's been answered already, or the player took it back".into()));
        }
        Ok(())
    }

    /// The player doesn't want it any more, or has read the answer.
    pub async fn drop_item_request(&self, id: &str, player: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM item_requests WHERE id = ?1 AND player_id = ?2").bind(id).bind(player).execute(self.pool()).await?;
        Ok(())
    }

    // ------------------------------------------ from one database to another

    async fn ids_in(&self, table: &str) -> Result<HashSet<i64>, DbError> {
        Ok(sqlx::query_scalar::<_, i64>(&format!("SELECT id FROM {table}")).fetch_all(self.pool()).await?.into_iter().collect())
    }

    /// Takes off what it refers to and this database doesn't have. True when
    /// there was something.
    pub async fn trim_item(&self, d: &mut ItemDraft) -> Result<bool, DbError> {
        let before = d.what.clone();
        let no_type = || DbError::Invalid("it's of a type that isn't here".into());
        match &mut d.what {
            What::Weapon(w) => {
                let (effects, qualities) = (self.ids_in("dam_effects").await?, self.ids_in("qualities").await?);
                let (slots, mods) = (self.ids_in("weapon_slots").await?, self.ids_in("weapon_mods").await?);
                w.effects.retain(|(i, _)| effects.contains(i));
                w.qualities.retain(|(i, _)| qualities.contains(i));
                w.slots.retain(|i| slots.contains(i));
                w.mods.retain(|i| mods.contains(i));
                if let Shots::Ammo(a) = w.shots {
                    if !self.has_item(ItemKind::Ammo, a).await? {
                        w.shots = Shots::Nothing;
                    }
                }
            }
            What::Apparel(a) => {
                if !self.ids_in("apparel_types").await?.contains(&a.class) {
                    return Err(no_type());
                }
                let (covers, slots, mods) = (self.ids_in("body_locations").await?, self.ids_in("apparel_slots").await?, self.ids_in("apparel_mods").await?);
                a.covers.retain(|i| covers.contains(i));
                a.slots.retain(|i| slots.contains(i));
                a.mods.retain(|i| mods.contains(i));
            }
            What::Consumable(c) => {
                if !self.ids_in("consumable_types").await?.contains(&c.class) {
                    return Err(no_type());
                }
                let (addictions, perks) = (self.ids_in("addiction_types").await?, self.ids_in("perks").await?);
                c.addiction_type = c.addiction_type.filter(|i| addictions.contains(i));
                c.teaches = c.teaches.filter(|i| perks.contains(i));
            }
            What::Ammo(a) => {
                let ammo = self.ids_in("ammo").await?;
                a.instead_of.retain(|i| ammo.contains(i));
            }
            What::Gear => {}
            What::Module(perks) => {
                let known = self.ids_in("perks").await?;
                perks.retain(|(p, _)| known.contains(p));
            }
            What::WeaponMod(m) | What::ApparelMod(m) => {
                let weapon = matches!(before, What::WeaponMod(_));
                if !self.ids_in(if weapon { "weapon_slots" } else { "apparel_slots" }).await?.contains(&m.slot) {
                    return Err(DbError::Invalid("choose the slot it goes in".into()));
                }
                let (perks, skills, items) = (self.ids_in("perks").await?, self.ids_in("skills").await?, self.ids_in(if weapon { "weapons" } else { "apparel" }).await?);
                m.perks.retain(|(p, _)| perks.contains(p));
                m.skill = m.skill.filter(|s| skills.contains(s));
                m.fits.retain(|i| items.contains(i));
            }
        }
        Ok(d.what != before)
    }

    /// As it's sent: a thrown weapon's ammunition goes along by itself, with
    /// the id it has.
    pub(crate) async fn sent_item(&self, kind: ItemKind, id: i64) -> Result<ItemDraft, DbError> {
        let mut d = self.item_draft(kind, id).await?;
        if let What::Weapon(w) = &mut d.what {
            if w.shots == Shots::Itself {
                let ammo: Option<i64> = sqlx::query_scalar("SELECT ammo FROM weapons WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
                w.shots = ammo.map_or(Shots::Nothing, Shots::Ammo);
            }
        }
        Ok(d)
    }

    /// None: it was deleted since the list was read.
    async fn sent_if_there(&self, kind: ItemKind, id: i64) -> Result<Option<ItemDraft>, DbError> {
        match self.sent_item(kind, id).await {
            Err(_) if !self.has_item(kind, id).await? => Ok(None),
            d => d.map(Some),
        }
    }

    async fn sent_items(&self, goes: impl Fn(ItemKind, i64, bool, Option<&str>) -> bool) -> Result<Vec<ItemDraft>, DbError> {
        let own: Vec<(String, i64, i64, Option<String>)> = sqlx::query_as("SELECT kind, item_id, secret, party_id FROM own_items ORDER BY kind, item_id").fetch_all(self.pool()).await?;
        let mut ids: HashSet<(ItemKind, i64)> = HashSet::new();
        for (table, id, secret, party) in &own {
            let Some(kind) = ItemKind::ALL.into_iter().find(|k| k.table() == table) else { continue };
            if goes(kind, *id, *secret != 0, party.as_deref()) && self.has_item(kind, *id).await? {
                ids.insert((kind, *id));
            }
        }
        let mut out = Vec::new();
        for kind in ORDER {
            let mut these: Vec<i64> = ids.iter().filter(|(k, _)| *k == kind).map(|(_, id)| *id).collect();
            these.sort_unstable();
            for id in these {
                out.extend(self.sent_if_there(kind, id).await?);
            }
        }
        // (what a weapon shoots, when that isn't for everyone)
        let shot: Vec<i64> = out.iter().filter_map(|d| if let What::Weapon(w) = &d.what { if let Shots::Ammo(a) = w.shots { Some(a) } else { None } } else { None }).collect();
        for a in shot {
            if own.iter().any(|(t, id, ..)| *id == a && t == ItemKind::Ammo.table()) && ids.insert((ItemKind::Ammo, a)) {
                if let Some(d) = self.sent_if_there(ItemKind::Ammo, a).await? {
                    out.insert(0, d);
                }
            }
        }
        Ok(out)
    }

    /// The GM's own items that a player needs in a party: what they can choose
    /// there, and whatever their characters have.
    pub async fn items_for(&self, party: &str, player: &str) -> Result<Vec<ItemDraft>, DbError> {
        let mut held: HashSet<(ItemKind, i64)> = HashSet::new();
        for (kind, sql) in HELD {
            let ids: Vec<Option<i64>> =
                sqlx::query_scalar(&format!("{sql} (SELECT id FROM characters WHERE player_id = ?1 AND party_id = ?2)")).bind(player).bind(party).fetch_all(self.pool()).await?;
            held.extend(ids.into_iter().flatten().map(|id| (kind, id)));
        }
        self.sent_items(|kind, id, secret, only| held.contains(&(kind, id)) || (!secret && only.is_none_or(|p| p == party))).await
    }

    /// All of the GM's own items.
    pub async fn every_own_item(&self) -> Result<Vec<ItemDraft>, DbError> {
        self.sent_items(|_, _, _, _| true).await
    }

    /// Takes over a GM's items, with their ids. `into`: the party here that
    /// stands for the campaign; without one, parties have the same ids on both
    /// sides. A book's items stay as they are. True when something changed.
    pub async fn take_items(&self, items: &[ItemDraft], into: Option<&str>) -> Result<bool, DbError> {
        let mut changed = false;
        // what refers to each other can't all come first
        let mut again = true;
        for round in 0..2 {
            if !std::mem::take(&mut again) {
                break;
            }
            for item in items {
                let (kind, Some(id)) = (item.kind(), item.id) else { continue };
                let here = self.has_item(kind, id).await?;
                if here && !self.is_own(kind, id).await? {
                    continue;
                }
                let mut d = item.clone();
                again |= self.trim_item(&mut d).await?;
                let was = if here { Some(self.sent_item(kind, id).await?) } else { None };
                if let Some(party) = into {
                    d.party = match &was {
                        // (in two games, or for every party here)
                        Some(w) if w.party.as_deref() != Some(party) => None,
                        _ => Some(party.to_string()),
                    };
                }
                if was.as_ref() == Some(&d) {
                    continue;
                }
                let mut tx = self.pool().begin().await?;
                write(&mut tx, &d, id, !here, None).await?;
                tx.commit().await?;
                changed |= round == 0 || here;
            }
        }
        let Some(party) = into else { return Ok(changed) };
        // what the GM took away; not what someone still has
        let gone: Vec<(String, i64)> = sqlx::query_as("SELECT kind, item_id FROM own_items WHERE party_id = ?1").bind(party).fetch_all(self.pool()).await?;
        for (table, id) in gone {
            let Some(kind) = ItemKind::ALL.into_iter().find(|k| k.table() == table) else { continue };
            if !items.iter().any(|d| d.kind() == kind && d.id == Some(id)) {
                changed |= self.delete_item(kind, id).await.is_ok();
            }
        }
        Ok(changed)
    }

    /// The names of the own items a character has, which another database may
    /// not know: (kind, id, name).
    pub async fn own_items_of(&self, character: &str) -> Result<Vec<(ItemKind, i64, String)>, DbError> {
        let mut out: Vec<(ItemKind, i64, String)> = Vec::new();
        for (kind, sql) in HELD {
            let sql = format!("SELECT id, name FROM {} WHERE id < 0 AND id IN ({sql} (?1))", kind.table());
            for (id, name) in sqlx::query_as::<_, (i64, Option<String>)>(&sql).bind(character).fetch_all(self.pool()).await? {
                if !out.iter().any(|(k, i, _)| (*k, *i) == (kind, id)) {
                    out.push((kind, id, name.unwrap_or_default().trim().to_string()));
                }
            }
        }
        Ok(out)
    }
}
