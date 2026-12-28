//! The browser app's half of syncing (8.0.0). Its database is in memory: this
//! fills it from the server, finds what was changed in it, and takes the
//! server's answers. Sending, and keeping what isn't sent yet, is up to the
//! caller (`fallout_app::web`), so this part runs anywhere, tests included.

use std::collections::{HashMap, HashSet};

use fallout_db::{fingerprint_text, new_id, record_from_sync, sync_text, AskState, Db, DbError, ItemDraft, ItemRequest, NIL_ID};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mark_changed;
use crate::merge::{content, merge};
use crate::web::*;

/// A change on its way to the server. It can also be sent after the page was
/// closed and opened again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unsent {
    pub id: String,
    pub party_id: String,
    /// The server's revision it was made from; None for a new character.
    pub base_rev: Option<String>,
    /// None: deleted.
    pub text: Option<String>,
}

pub struct Request {
    pub method: &'static str,
    pub path: String,
    pub body: Option<String>,
}

/// Why the server didn't take it; status 0 when it couldn't be reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub status: u16,
    pub error: String,
}

impl Refused {
    /// It will do later: nothing is wrong with what was sent.
    pub fn for_now(&self) -> bool {
        matches!(self.status, 0 | 401 | 408 | 429 | 500..)
    }
}

pub type Reply = Result<Saved, Refused>;

fn json(value: &impl Serialize) -> Option<String> {
    serde_json::to_string(value).ok()
}

fn named(text: &str) -> String {
    let name = content(text).and_then(|c| c.get("name")?.as_str().map(|n| n.trim().to_string())).unwrap_or_default();
    if name.is_empty() { "a character without a name".into() } else { name }
}

impl Unsent {
    pub fn request(&self) -> Request {
        let path = format!("/api/characters/{}", self.id);
        match (&self.text, &self.base_rev) {
            (None, _) => Request { method: "DELETE", path, body: None },
            (Some(text), Some(rev)) => Request { method: "PUT", path, body: json(&Save { text: text.clone(), base_rev: rev.clone() }) },
            (Some(text), None) => {
                let new = NewCharacter { id: self.id.clone(), party_id: self.party_id.clone(), text: text.clone() };
                Request { method: "POST", path: "/api/characters".into(), body: json(&new) }
            }
        }
    }

    /// The answer to a DELETE has nothing in it.
    pub fn read(&self, body: &str) -> Result<Saved, String> {
        if self.text.is_none() {
            return Ok(Saved { rev: String::new(), text: None, kept_theirs: Vec::new() });
        }
        serde_json::from_str(body).map_err(|e| format!("the server's answer makes no sense: {e}"))
    }

    /// The same as a character of its own, when it can't be put together with
    /// what the server has.
    fn copy(&self) -> Option<Unsent> {
        let mut doc: Value = serde_json::from_str(self.text.as_ref()?).ok()?;
        let name = doc["character"]["name"].as_str().unwrap_or_default().trim();
        doc["character"]["name"] = format!("{name} (copy)").trim().into();
        Some(Unsent { id: new_id(), party_id: NIL_ID.into(), base_rev: None, text: Some(doc.to_string()) })
    }
}

/// What becomes of a change that was left from an earlier visit.
#[derive(Debug, PartialEq, Eq)]
pub enum Leftover {
    /// Forget it; something to say about it, maybe.
    Done(Option<String>),
    /// Keep it for the next visit.
    Keep(Option<String>),
    /// Send this one in its place.
    Instead(Unsent, String),
}

pub fn leftover(sent: &Unsent, reply: &Reply) -> Leftover {
    let name = || sent.text.as_deref().map(named).unwrap_or_default();
    match reply {
        Ok(saved) => Leftover::Done(kept_note(&name(), saved)),
        Err(r) if r.for_now() => Leftover::Keep(None),
        Err(_) if sent.text.is_none() => Leftover::Done(None),
        Err(r) if r.status == 409 => match sent.copy() {
            Some(copy) => Leftover::Instead(copy, copied(&name())),
            None => Leftover::Done(None),
        },
        Err(r) if matches!(r.status, 404 | 410) => Leftover::Done(Some(gone(&name()))),
        Err(r) => Leftover::Keep(Some(format!("{} has changes the server doesn't take: {}", name(), r.error))),
    }
}

fn copied(name: &str) -> String {
    format!("{name} changed too much elsewhere in the meantime: your version is now a copy, in no party")
}

fn gone(name: &str) -> String {
    format!("{name} was deleted elsewhere, or isn't yours any more")
}

fn kept_note(name: &str, saved: &Saved) -> Option<String> {
    (!saved.kept_theirs.is_empty()).then(|| format!("{name}: your GM changed this at the same time, and theirs counts: {}", saved.kept_theirs.join(", ")))
}

struct Known {
    rev: String,
    /// How that revision reads here.
    text: String,
    player_id: String,
    party_id: String,
}

pub struct PlayerSync {
    db: Db,
    pub account: Account,
    /// What the last answer was; ask for news with it.
    pub rev: String,
    /// What they asked the GM to add (8.17.0).
    pub requests: Vec<ItemRequest>,
    /// For a GM: what players ask for (8.19.0).
    pub asked: Vec<ItemRequest>,
    /// The sourcebook PDFs they may open (8.25.0).
    pub books: Vec<BookOnline>,
    items: Vec<ItemDraft>,
    known: HashMap<String, Known>,
    /// Refused as they are: (fingerprint, why). Not sent again until changed.
    refused: HashMap<String, (String, String)>,
}

impl PlayerSync {
    /// Fills a database that has only the game data.
    pub async fn open(db: Db, state: AppState) -> Result<PlayerSync, DbError> {
        let mut s = PlayerSync { db, account: state.account.clone(), rev: String::new(), requests: Vec::new(), asked: Vec::new(), books: Vec::new(), items: Vec::new(), known: HashMap::new(), refused: HashMap::new() };
        s.take(state).await?;
        Ok(s)
    }

    /// Whose the characters made here are.
    pub fn player_id(&self) -> &str {
        self.account.player_id.as_deref().unwrap_or(NIL_ID)
    }

    async fn text(&self, id: &str) -> Result<String, DbError> {
        Ok(sync_text(&self.db.load_character(id).await?))
    }

    /// Everything that's different from what the server has.
    pub async fn unsent(&self) -> Result<Vec<Unsent>, DbError> {
        let mut out = Vec::new();
        let mut here = HashSet::new();
        for c in self.db.list_characters().await? {
            let text = self.text(&c.id).await?;
            let known = self.known.get(&c.id);
            if known.is_none_or(|k| k.text != text) {
                out.push(Unsent { id: c.id.clone(), party_id: c.party_id, base_rev: known.map(|k| k.rev.clone()), text: Some(text) });
            }
            here.insert(c.id);
        }
        for id in self.known.keys().filter(|id| !here.contains(*id)) {
            out.push(Unsent { id: id.clone(), party_id: String::new(), base_rev: None, text: None });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Of `unsent`, what is worth sending now.
    pub fn sendable(&self, unsent: &Unsent) -> bool {
        let print = unsent.text.as_deref().map(fingerprint_text).unwrap_or_default();
        self.refused.get(&unsent.id).is_none_or(|(was, _)| *was != print)
    }

    /// Characters the server doesn't take as they are, and why.
    pub fn refused(&self) -> impl Iterator<Item = &str> {
        self.refused.values().map(|(_, why)| why.as_str())
    }

    /// Writes the character here as the server has it.
    async fn write(&mut self, id: &str, doc: &str, rev: String, player_id: &str, party_id: &str) -> Result<(), DbError> {
        let r = record_from_sync(doc, id, player_id, party_id)?;
        if self.db.load_character(id).await.is_ok() {
            self.db.replace_character(&r).await?;
            self.db.set_character_owner(id, player_id, party_id).await?;
        } else {
            self.db.insert_character(&r).await?;
        }
        let text = self.text(id).await?;
        self.known.insert(id.into(), Known { rev, text, player_id: player_id.into(), party_id: party_id.into() });
        mark_changed(id);
        Ok(())
    }

    async fn forget(&mut self, id: &str) -> Result<(), DbError> {
        self.known.remove(id);
        self.refused.remove(id);
        self.db.delete_character(id).await?;
        mark_changed(id);
        Ok(())
    }

    /// The server's answer to `sent`. Something to tell the person, maybe.
    pub async fn answered(&mut self, sent: &Unsent, reply: Reply) -> Result<Option<String>, DbError> {
        let id = &sent.id;
        let Some(sent_text) = &sent.text else {
            return Ok(match reply {
                Err(r) if r.for_now() => None,
                Err(r) if r.status != 404 => {
                    self.refused.insert(id.clone(), (String::new(), r.error.clone()));
                    Some(format!("the server didn't delete it: {}", r.error))
                }
                _ => {
                    self.known.remove(id);
                    None
                }
            });
        };
        let name = named(sent_text);
        let saved = match reply {
            Ok(saved) => saved,
            Err(r) if r.for_now() => return Ok(None),
            Err(r) if r.status == 409 => {
                // the server's comes with the next look
                let text = self.text(id).await.unwrap_or_else(|_| sent_text.clone());
                if let Some(copy) = (Unsent { text: Some(text), ..sent.clone() }).copy() {
                    let r = record_from_sync(copy.text.as_deref().unwrap_or_default(), &copy.id, self.player_id(), NIL_ID)?;
                    self.db.insert_character(&r).await?;
                }
                self.forget(id).await?;
                self.rev.clear();
                return Ok(Some(copied(&name)));
            }
            Err(r) if matches!(r.status, 404 | 410) => {
                self.forget(id).await?;
                return Ok(Some(gone(&name)));
            }
            Err(r) => {
                self.refused.insert(id.clone(), (fingerprint_text(sent_text), format!("{name} isn't saved: {}", r.error)));
                return Ok(None);
            }
        };
        self.refused.remove(id);
        let note = kept_note(&name, &saved);
        let server = saved.text.as_ref().unwrap_or(sent_text);
        let (player, party) = match self.known.get(id) {
            Some(k) => (k.player_id.clone(), k.party_id.clone()),
            None => (self.player_id().to_string(), sent.party_id.clone()),
        };
        // (it may have been deleted here while this was on its way)
        let here = self.text(id).await.ok();
        match here {
            Some(here) if here != *sent_text && saved.text.is_some() => {
                // changed again meanwhile: both go together, as on the server
                let versions = content(sent_text).zip(content(server)).map(|(a, b)| [(a, false), (b, true)]);
                let both = versions.and_then(|v| merge(&v, &here, false));
                self.write(id, server, saved.rev, &player, &party).await?;
                if let Some(both) = both {
                    self.db.replace_character(&record_from_sync(&both.text, id, &player, &party)?).await?;
                }
            }
            Some(here) if here == *sent_text && saved.text.is_some() => self.write(id, server, saved.rev, &player, &party).await?,
            // nothing new for the open pages
            _ => {
                self.known.insert(id.clone(), Known { rev: saved.rev, text: sent_text.clone(), player_id: player, party_id: party });
            }
        }
        Ok(note)
    }

    /// The server's news. What's changed here and not sent yet stays: the
    /// server puts it together with the rest when it arrives there.
    pub async fn take(&mut self, state: AppState) -> Result<Vec<String>, DbError> {
        let owners = (self.db.load_players().await?, self.db.load_parties().await?);
        for p in state.players.iter().filter(|p| p.id != NIL_ID) {
            self.db.put_player(&p.id, &p.name).await?;
        }
        for p in state.parties.iter().filter(|p| p.id != NIL_ID) {
            let rules = (self.db.specific_junk(&p.id).await?, self.db.parched(&p.id).await?);
            self.db.put_party(&p.id, &p.name, &p.sourcebooks, p.specific_junk, p.parched).await?;
            if rules != (p.specific_junk, p.parched) {
                crate::mark_party(&self.db, &p.id).await?;
            }
        }
        // (before the characters that have them)
        if state.items != self.items || self.rev.is_empty() {
            if self.db.take_items(&state.items, None).await? {
                mark_changed(crate::ITEMS);
            }
            self.items = state.items;
        }
        let state_gm = state.account.gm;
        let parties: HashSet<String> = state.parties.iter().map(|p| p.id.clone()).collect();
        self.account = state.account;
        self.rev = state.rev;
        let unsent: HashMap<String, Unsent> = self.unsent().await?.into_iter().map(|u| (u.id.clone(), u)).collect();
        let mut notes: Vec<String> = Vec::new();
        for q in state.requests.iter().filter(|q| q.state != AskState::Waiting) {
            if self.requests.iter().any(|o| o.id == q.id && o.state == AskState::Waiting) {
                notes.push(crate::request_line(q));
            }
        }
        self.requests = state.requests;
        self.asked = state.asked;
        self.books = state.books;
        for c in &state.characters {
            let same = |k: &Known| (&k.rev, &k.player_id, &k.party_id) == (&c.rev, &c.player_id, &c.party_id);
            if self.known.get(&c.id).is_some_and(same) {
                continue;
            }
            if unsent.contains_key(&c.id) {
                // look again after it was sent
                self.rev.clear();
                if let Some(k) = self.known.get_mut(&c.id).filter(|k| k.party_id != c.party_id || k.player_id != c.player_id) {
                    (k.player_id, k.party_id) = (c.player_id.clone(), c.party_id.clone());
                    if self.db.load_character(&c.id).await.is_ok() {
                        self.db.set_character_owner(&c.id, &c.player_id, &c.party_id).await?;
                        mark_changed(&c.id);
                    }
                }
                continue;
            }
            self.write(&c.id, &c.text, c.rev.clone(), &c.player_id, &c.party_id).await?;
        }
        let there: HashSet<&str> = state.characters.iter().map(|c| c.id.as_str()).collect();
        let lost: Vec<String> = self.known.keys().filter(|id| !there.contains(id.as_str())).cloned().collect();
        for id in lost {
            if let Some(k) = self.known.get(&id) {
                notes.push(gone(&named(&k.text)));
            }
            self.forget(&id).await?;
        }
        if state_gm {
            for p in self.db.load_parties().await?.iter().filter(|p| p.id != NIL_ID && !parties.contains(&p.id)) {
                // (one with a character that isn't sent yet stays)
                if self.db.characters_in_party(&p.id).await? == 0 {
                    self.db.delete_party(&p.id).await?;
                }
            }
        }
        if owners != (self.db.load_players().await?, self.db.load_parties().await?) {
            mark_changed(crate::OWNERS);
        }
        // (deleted there, or since the game data was made; after the characters
        // who had them)
        if self.db.drop_other_items(&self.items).await? {
            mark_changed(crate::ITEMS);
        }
        Ok(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsent() -> Unsent {
        let text = serde_json::json!({"character": {"name": "Nora"}}).to_string();
        Unsent { id: "x".into(), party_id: "p".into(), base_rev: Some("r".into()), text: Some(text) }
    }

    fn no(status: u16) -> Reply {
        Err(Refused { status, error: "no".into() })
    }

    #[test]
    fn leftovers_are_only_forgotten_when_they_are_safe() {
        for status in [0, 401, 429, 500, 502, 503] {
            assert_eq!(leftover(&unsent(), &no(status)), Leftover::Keep(None));
        }
        assert!(matches!(leftover(&unsent(), &no(400)), Leftover::Keep(Some(_))));
        assert!(matches!(leftover(&unsent(), &no(404)), Leftover::Done(Some(_))));
        let Leftover::Instead(copy, _) = leftover(&unsent(), &no(409)) else { panic!() };
        assert_eq!((copy.base_rev, copy.party_id.as_str()), (None, NIL_ID));
        assert_eq!(named(&copy.text.unwrap()), "Nora (copy)");
        assert_ne!(copy.id, "x");
    }

    #[test]
    fn each_change_has_its_request() {
        let r = unsent().request();
        assert_eq!((r.method, r.path.as_str()), ("PUT", "/api/characters/x"));
        let r = Unsent { base_rev: None, ..unsent() }.request();
        assert_eq!((r.method, r.path.as_str()), ("POST", "/api/characters"));
        let r = Unsent { text: None, ..unsent() }.request();
        assert_eq!((r.method, r.path.as_str(), r.body), ("DELETE", "/api/characters/x", None));
    }
}
