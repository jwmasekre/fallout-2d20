//! What a GM runs in the app in a browser (8.14.0): fights, settlements,
//! factions, places to scavenge, the encounter deck, action points, and since
//! 8.15.0 party NPCs and stores, since 8.18.0 vehicles, journeys, camps and
//! extended tests, and since 8.23.0 the campaigns being written. As in `player_sync`, the browser's database is in memory; this fills
//! it from the server and sends what was changed in it. The server is where
//! everything meets: the desktop app has its own way there (`web_sync`).
//!
//! What was last the same on both sides is in the same tables as the desktop
//! app's, under the host `gm`.

use std::collections::{HashMap, HashSet};
use std::future::Future;

use fallout_core::campaign::Outline;
use fallout_db::{Car, CodexNpc, OwnModel, OwnTable, Trial, Trip, fingerprint_text, store_rev, with_ap, Ap, Db, DbError, Deck, FactionRecord, Fight, Fellow, Location, Store, Town, NIL_ID};
use serde::de::DeserializeOwned;

use crate::mark_changed;
use crate::player_sync::Refused;
use crate::run::Run;
use crate::web::{SharedAp, SharedDoc, SyncList, DELETED};

const HOST: &str = "gm";
const API: &str = "/api/gm/app";

/// How requests get to the server.
pub trait Wire {
    fn ask(&self, method: &'static str, path: String, body: Option<String>) -> impl Future<Output = Result<Vec<u8>, Refused>>;
}

/// `Lost`: try again later. `Wrong`: something about this one.
enum Trouble {
    Lost(Refused),
    Wrong(String),
}

impl From<DbError> for Trouble {
    fn from(e: DbError) -> Trouble {
        Trouble::Wrong(e.to_string())
    }
}

fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Refused> {
    serde_json::from_slice(bytes).map_err(|e| Refused { status: 0, error: format!("the server's answer makes no sense: {e}") })
}

fn json(value: &impl serde::Serialize) -> Option<String> {
    serde_json::to_string(value).ok()
}

/// The pages that show it read it again.
fn marked<T: Run>(x: &T) {
    mark_changed(x.party());
    x.shown_with().into_iter().for_each(mark_changed);
}

/// Something that's different here: (id, its text; `None` when deleted).
type Different = (String, Option<String>);

pub struct GmSync {
    db: Db,
    /// What the last list was; empty: look at everything again.
    rev: String,
    /// Deleted on the server, which the desktop app hasn't heard yet.
    gone: HashSet<String>,
    /// Not taken as they are: (fingerprint, why). Not sent again until changed.
    refused: HashMap<String, (String, String)>,
    ap: HashMap<String, Ap>,
    /// The version of the codex that's here (8.20.0).
    codex: Option<String>,
    /// And of the tables (8.21.0).
    tables: Option<String>,
    /// And of the vehicle models and mods (8.22.0).
    models: Option<String>,
}

/// Does the same with each kind; places after the ones they're inside.
macro_rules! each {
    ($kind:ident => $do:expr) => {{
        { type $kind = Fellow; $do }
        { type $kind = Store; $do }
        // (before the fights they're in)
        { type $kind = Car; $do }
        { type $kind = Trip; $do }
        { type $kind = Trial; $do }
        { type $kind = Fight; $do }
        { type $kind = Town; $do }
        { type $kind = FactionRecord; $do }
        { type $kind = Location; $do }
        { type $kind = Deck; $do }
        { type $kind = Outline; $do }
    }};
}

impl GmSync {
    pub fn new(db: Db) -> GmSync {
        GmSync { db, rev: String::new(), gone: HashSet::new(), refused: HashMap::new(), ap: HashMap::new(), codex: None, tables: None, models: None }
    }

    /// What the server doesn't take as it is, and why.
    pub fn refused(&self) -> impl Iterator<Item = &str> {
        self.refused.values().map(|(_, why)| why.as_str())
    }

    async fn here<T: Run>(&self, id: &str) -> Result<Option<T>, DbError> {
        match T::load(&self.db, id).await {
            Ok(x) => Ok(Some(x)),
            Err(e) if e.is_missing() => Ok(None),
            Err(e) => Err(e),
        }
    }

    // -------------------------------------------------------------- from there

    /// Takes over what's new on the server; what there is to say about it. The
    /// characters and parties have to be here already.
    pub async fn news(&mut self, wire: &impl Wire) -> Result<Vec<String>, Refused> {
        let bytes = wire.ask("GET", format!("{API}?rev={}", self.rev), None).await?;
        let Some(list) = read::<Option<SyncList>>(&bytes)? else { return Ok(Vec::new()) };
        let mut notes = Vec::new();
        let mut trouble = false;
        each!(T => {
            let there = match T::PATH {
                "companions" => &list.companions,
                "stores" => &list.stores,
                "vehicles" => &list.vehicles,
                "travels" => &list.travels,
                "tests" => &list.tests,
                "fights" => &list.fights,
                "settlements" => &list.settlements,
                "factions" => &list.factions,
                "locations" => &list.locations,
                "campaigns" => &list.campaigns,
                _ => &list.decks,
            };
            trouble |= self.take_kind::<T>(wire, there, &mut notes).await?;
        });
        for (party, there) in &list.ap {
            if let Err(e) = self.take_ap(party, *there).await {
                notes.push(format!("action points: {e}"));
                trouble = true;
            }
        }
        if list.codex.is_some() && list.codex != self.codex {
            // the GM's own; the books' came with the game data
            let npcs: Vec<CodexNpc> = read(&wire.ask("GET", "/api/gm/npcs".into(), None).await?)?;
            match self.db.take_npcs(&npcs).await {
                Ok(new) => {
                    if new {
                        mark_changed(crate::NPCS);
                    }
                    self.codex = list.codex.clone();
                }
                Err(e) => {
                    notes.push(format!("the codex: {e}"));
                    trouble = true;
                }
            }
        }
        if list.tables.is_some() && list.tables != self.tables {
            let tables: Vec<OwnTable> = read(&wire.ask("GET", "/api/gm/own-tables".into(), None).await?)?;
            match self.db.take_tables(&tables).await {
                Ok(new) => {
                    if new {
                        mark_changed(crate::TABLES);
                    }
                    self.tables = list.tables.clone();
                }
                Err(e) => {
                    notes.push(format!("the tables: {e}"));
                    trouble = true;
                }
            }
        }
        if list.models.is_some() && list.models != self.models {
            let models: Vec<OwnModel> = read(&wire.ask("GET", "/api/gm/own-models".into(), None).await?)?;
            match self.db.take_models(&models).await {
                Ok(new) => {
                    if new {
                        mark_changed(crate::MODELS);
                    }
                    self.models = list.models.clone();
                }
                Err(e) => {
                    notes.push(format!("the vehicle models: {e}"));
                    trouble = true;
                }
            }
        }
        // (with trouble all of it is looked at again)
        self.rev = if trouble { String::new() } else { list.rev };
        Ok(notes)
    }

    /// Whether anything went wrong.
    async fn take_kind<T: Run>(&mut self, wire: &impl Wire, there: &[(String, String, String)], notes: &mut Vec<String>) -> Result<bool, Refused> {
        let mut trouble = false;
        let agreed = match T::agreed(&self.db, HOST).await {
            Ok(a) => a,
            Err(e) => {
                notes.push(e.to_string());
                return Ok(true);
            }
        };
        let mut live = HashSet::new();
        for (id, _, rev) in there {
            if rev == DELETED {
                self.gone.insert(id.clone());
                continue;
            }
            self.gone.remove(id);
            live.insert(id.as_str());
            let was = agreed.get(id).map(String::as_str);
            if was.map(store_rev).as_ref() == Some(rev) {
                continue;
            }
            match self.take_one::<T>(wire, id, was).await {
                Ok(note) => notes.extend(note),
                Err(Trouble::Lost(r)) => return Err(r),
                Err(Trouble::Wrong(e)) => {
                    notes.push(e);
                    trouble = true;
                }
            }
        }
        for (id, was) in agreed.iter().filter(|(id, _)| !live.contains(id.as_str())) {
            match self.drop_one::<T>(id, was).await {
                Ok(note) => notes.extend(note),
                Err(e) => {
                    notes.push(e.to_string());
                    trouble = true;
                }
            }
        }
        Ok(trouble)
    }

    async fn take_one<T: Run>(&mut self, wire: &impl Wire, id: &str, was: Option<&str>) -> Result<Option<String>, Trouble> {
        let doc: SharedDoc = match wire.ask("GET", format!("{API}/{}/{id}", T::PATH), None).await {
            Ok(bytes) => read(&bytes).map_err(Trouble::Lost)?,
            // deleted just now
            Err(r) if r.status == 404 => return Ok(None),
            Err(r) if r.for_now() => return Err(Trouble::Lost(r)),
            Err(r) => return Err(Trouble::Wrong(r.error)),
        };
        let there = T::read(&doc.text)?;
        // (read after the answer came: the page goes on in the meantime)
        let here: Option<T> = self.here(id).await?;
        let mut note = None;
        let now = match (&here, was) {
            // it was deleted here, but changed there
            (None, Some(_)) => {
                note = Some(format!("{} was changed elsewhere after you deleted it: it's back", there.name()));
                there
            }
            (None, None) => there,
            (Some(f), Some(was)) if f.text() != was => f.with(&T::read(was)?, &there),
            (Some(f), _) => f.adopt(there),
        };
        T::agree(&self.db, id, HOST, &doc.text, Some((here.as_ref(), &now))).await?;
        marked(&now);
        Ok(note)
    }

    /// The server hasn't got it any more.
    async fn drop_one<T: Run>(&mut self, id: &str, was: &str) -> Result<Option<String>, DbError> {
        let here: Option<T> = self.here(id).await?;
        let same = here.as_ref().filter(|f| f.text() == was);
        T::forget(&self.db, id, HOST).await?;
        // (changed here since: then it's sent again, as a new one)
        let Some(f) = same else { return Ok(None) };
        T::delete(&self.db, id).await?;
        marked(f);
        Ok(f.worth().then(|| format!("{} was deleted elsewhere", f.name())))
    }

    async fn take_ap(&mut self, party: &str, there: Ap) -> Result<(), DbError> {
        let here = self.db.load_party_ap(party).await?;
        let now = match self.ap.get(party) {
            Some(was) if *was == there => return Ok(()),
            Some(was) => with_ap(here, *was, there, self.db.party_ap_max(party).await?),
            None => there,
        };
        self.db.set_party_ap(party, now.0, now.1).await?;
        self.ap.insert(party.into(), there);
        if now != here {
            mark_changed(party);
        }
        Ok(())
    }

    // ---------------------------------------------------------------- to there

    async fn parties(&self) -> Result<Vec<String>, DbError> {
        Ok(self.db.load_parties().await?.into_iter().map(|p| p.id).filter(|id| id != NIL_ID).collect())
    }

    async fn different<T: Run>(&self) -> Result<Vec<Different>, DbError> {
        let agreed = T::agreed(&self.db, HOST).await?;
        let (mut out, mut here) = (Vec::new(), HashSet::new());
        for party in self.parties().await? {
            for id in T::of_party(&self.db, &party).await? {
                let f = T::load(&self.db, &id).await?;
                let text = f.text();
                let was = agreed.get(&id);
                if was != Some(&text) && (was.is_some() || f.worth()) {
                    out.push((id.clone(), Some(text)));
                }
                here.insert(id);
            }
        }
        // (their party isn't here any more; that doesn't delete them)
        here.extend(T::without_party(&self.db).await?);
        out.extend(agreed.into_keys().filter(|id| !here.contains(id)).map(|id| (id, None)));
        Ok(out)
    }

    /// How many things the server doesn't have as they are here.
    pub async fn waiting(&self) -> Result<usize, DbError> {
        let mut n = 0;
        each!(T => n += self.different::<T>().await?.len());
        for party in self.parties().await? {
            n += usize::from(self.ap_changed(&party).await?.is_some());
        }
        Ok(n)
    }

    /// (as both sides had them, as they are now)
    async fn ap_changed(&self, party: &str) -> Result<Option<(Ap, Ap)>, DbError> {
        let now = self.db.load_party_ap(party).await?;
        Ok(self.ap.get(party).filter(|was| **was != now).map(|was| (*was, now)))
    }

    /// Sends everything that's different here. Nothing is overwritten that was
    /// changed there in the meantime: that comes with the next `news`.
    pub async fn send(&mut self, wire: &impl Wire) -> Result<Vec<String>, Refused> {
        let mut notes = Vec::new();
        each!(T => match self.different::<T>().await {
            Ok(all) => {
                for (id, text) in all {
                    match self.send_one::<T>(wire, &id, text).await {
                        Err(Trouble::Lost(r)) => return Err(r),
                        Err(Trouble::Wrong(e)) => notes.push(e),
                        Ok(()) => {}
                    }
                }
            }
            Err(e) => notes.push(e.to_string()),
        });
        for party in self.parties().await.unwrap_or_default() {
            let Ok(Some((was, now))) = self.ap_changed(&party).await else { continue };
            match wire.ask("PUT", format!("{API}/ap/{party}"), json(&SharedAp { was, now })).await {
                Ok(_) => {
                    self.ap.insert(party, now);
                }
                Err(r) if r.for_now() => return Err(r),
                Err(_) => self.rev.clear(),
            }
        }
        Ok(notes)
    }

    async fn send_one<T: Run>(&mut self, wire: &impl Wire, id: &str, text: Option<String>) -> Result<(), Trouble> {
        let was = T::agreed(&self.db, HOST).await?.remove(id);
        let print = text.as_deref().map(fingerprint_text).unwrap_or_default();
        if self.refused.get(id).is_some_and(|(p, _)| *p == print) {
            return Ok(());
        }
        let reply = match (&text, &was) {
            (Some(text), _) => {
                let base_rev = was.as_deref().map(store_rev).or_else(|| self.gone.contains(id).then(|| DELETED.to_string()));
                wire.ask("PUT", format!("{API}/{}/{id}", T::PATH), json(&SharedDoc { text: text.clone(), base_rev })).await
            }
            (None, Some(was)) => wire.ask("DELETE", format!("{API}/{}/{id}/{}", T::PATH, store_rev(was)), None).await,
            (None, None) => return Ok(()),
        };
        match (reply, text) {
            (Ok(_), Some(text)) => {
                // what was sent; the page may have gone on since
                if self.here::<T>(id).await?.is_some() {
                    T::agree(&self.db, id, HOST, &text, None).await?;
                }
                self.gone.remove(id);
            }
            (Ok(_), None) => T::forget(&self.db, id, HOST).await?,
            (Err(r), None) if r.status == 404 => T::forget(&self.db, id, HOST).await?,
            (Err(r), _) if r.for_now() => return Err(Trouble::Lost(r)),
            // changed there as well: take that first
            (Err(r), _) if r.status == 409 => self.rev.clear(),
            (Err(r), _) => {
                self.refused.insert(id.into(), (print, r.error));
                return Ok(());
            }
        }
        self.refused.remove(id);
        Ok(())
    }
}
