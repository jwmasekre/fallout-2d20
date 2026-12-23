//! The campaign that's open: what the pages change, and how it's saved.

use eframe::egui;
use fallout_core::campaign::{check, pace, Advice, Outline, Pace, Real, Status};
use fallout_core::derived::xp_for_level;
use fallout_core::encounter_tables::party_level;
use fallout_db::{CharacterSummary, Db, DbError, FactionRecord, Location, NpcKind, NpcSummary, PartyRow, NIL_ID};
use tokio::runtime::Runtime;

/// How long after the last change it's saved.
const PAUSE: f64 = 0.6;
const MOST_UNDO: usize = 100;

pub struct Env<'a> {
    pub runtime: &'a Runtime,
    pub db: &'a Db,
}

/// What there is to choose from in the database.
#[derive(Default)]
pub struct Codex {
    pub npcs: Vec<NpcSummary>,
    /// The books' places.
    pub places: Vec<Location>,
    pub parties: Vec<PartyRow>,
    pub characters: Vec<CharacterSummary>,
    /// The linked party's.
    pub factions: Vec<FactionRecord>,
}

pub fn kind_text(kind: NpcKind) -> &'static str {
    match kind {
        NpcKind::Creature => "creature",
        NpcKind::Character => "character",
    }
}

pub fn kind_of(text: &str) -> NpcKind {
    if text == "creature" {
        NpcKind::Creature
    } else {
        NpcKind::Character
    }
}

impl Codex {
    pub async fn load(db: &Db, party: Option<&str>) -> Result<Codex, DbError> {
        let mut parties = db.load_parties().await?;
        // the row that stands for "no party"
        parties.retain(|p| p.id != NIL_ID);
        Ok(Codex {
            npcs: db.list_npcs().await?,
            places: db.book_locations().await?,
            parties,
            characters: db.list_characters().await?,
            factions: match party {
                Some(p) => db.factions(p).await?,
                None => Vec::new(),
            },
        })
    }

    /// The party's finished characters: (how many, where they are).
    pub fn party(&self, id: &str) -> Option<(i64, Real)> {
        let list: Vec<(i64, i64)> = self
            .characters
            .iter()
            .filter(|c| c.party_id == id && c.accepted)
            .map(|c| (i64::from(c.level), c.xp.max(xp_for_level(c.level)) as i64))
            .collect();
        if list.is_empty() {
            return None;
        }
        let n = list.len() as i64;
        let levels: Vec<i64> = list.iter().map(|c| c.0).collect();
        Some((n, Real { xp: list.iter().map(|c| c.1).sum::<i64>() / n, level: party_level(&levels) }))
    }

    pub fn party_name(&self, id: &str) -> &str {
        self.parties.iter().find(|p| p.id == id).map_or("a party that's gone", |p| p.name.as_str())
    }
}

pub struct Open {
    pub o: Outline,
    /// As it is in the database.
    saved: Outline,
    /// What `pace` and `advice` are about.
    seen: Outline,
    changed: f64,
    undo: Vec<Outline>,
    undoing: bool,
    pub codex: Codex,
    pub pace: Pace,
    pub advice: Vec<Advice>,
    /// The chapter, quest, act or scene on the outline page; `None` is the
    /// campaign itself.
    pub selected: Option<String>,
    pub today: String,
    pub message: Option<(bool, String)>,
    /// The last save didn't work.
    pub failed: bool,
}

impl Open {
    pub fn new(env: &Env, id: &str) -> Result<Open, DbError> {
        let (o, today) = env.runtime.block_on(async { Ok::<_, DbError>((env.db.campaign_outline(id).await?, env.db.today().await?)) })?;
        let codex = env.runtime.block_on(Codex::load(env.db, o.campaign.party_id.as_deref()))?;
        let mut open = Open {
            saved: o.clone(),
            seen: o.clone(),
            o,
            changed: 0.0,
            undo: Vec::new(),
            undoing: false,
            codex,
            pace: Pace::default(),
            advice: Vec::new(),
            selected: None,
            today,
            message: None,
            failed: false,
        };
        open.work_out();
        Ok(open)
    }

    pub fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    /// The linked party, once they've started.
    pub fn real(&self) -> Option<Real> {
        let started = self.o.nodes.iter().any(|n| n.status != Status::Planned && n.status != Status::Skipped);
        let party = self.o.campaign.party_id.as_deref().filter(|_| started)?;
        self.codex.party(party).map(|(_, real)| real)
    }

    fn work_out(&mut self) {
        self.pace = pace(&self.o, self.real());
        self.advice = check(&self.o, &self.pace);
    }

    /// Characters gain XP in the main program; NPCs and places are added.
    pub fn reload_codex(&mut self, env: &Env) {
        match env.runtime.block_on(Codex::load(env.db, self.o.campaign.party_id.as_deref())) {
            Ok(c) => self.codex = c,
            Err(e) => self.say(false, e.to_string()),
        }
        self.work_out();
    }

    /// After the pages: works out the levels again when something changed,
    /// and saves it when they pause.
    pub fn settle(&mut self, ctx: &egui::Context, env: &Env) {
        let now = ctx.input(|i| i.time);
        if self.o != self.seen {
            self.seen = self.o.clone();
            self.changed = now;
            self.work_out();
            self.failed = false;
            // what was drawn this frame is out of date
            ctx.request_repaint();
        }
        if self.o == self.saved || self.failed {
            return;
        }
        let wait = PAUSE - (now - self.changed);
        if wait > 0.0 || ctx.input(|i| i.pointer.any_down()) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.05)));
        } else {
            self.save(env);
        }
    }

    pub fn save(&mut self, env: &Env) {
        if self.o == self.saved {
            return;
        }
        match env.runtime.block_on(env.db.save_campaign_changes(&self.saved, &self.o)) {
            Ok(()) => {
                let before = std::mem::replace(&mut self.saved, self.o.clone());
                if !std::mem::take(&mut self.undoing) {
                    self.undo.push(before);
                    if self.undo.len() > MOST_UNDO {
                        self.undo.remove(0);
                    }
                }
                self.failed = false;
            }
            Err(e) => {
                self.failed = true;
                self.say(false, format!("not saved: {e}"));
            }
        }
    }

    pub fn is_saved(&self) -> bool {
        self.o == self.saved
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || !self.is_saved()
    }

    /// Back to how it was before the last time it was saved.
    pub fn undo(&mut self, env: &Env) {
        self.save(env);
        if self.failed {
            return;
        }
        if let Some(before) = self.undo.pop() {
            self.o = before;
            self.undoing = true;
            if self.selected.as_ref().is_some_and(|s| self.o.node(s).is_none()) {
                self.selected = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_party_is_its_finished_characters() {
        let c = |party: &str, level: u32, xp: u64, accepted: bool| CharacterSummary {
            id: String::new(),
            name: String::new(),
            player: String::new(),
            party: String::new(),
            player_id: String::new(),
            party_id: party.into(),
            origin: String::new(),
            level,
            xp,
            accepted,
        };
        let codex = Codex { characters: vec![c("a", 3, 350, true), c("a", 4, 0, true), c("a", 1, 0, false), c("b", 9, 0, true)], ..Default::default() };
        // the second was made at level 4: 600
        assert_eq!(codex.party("a"), Some((2, Real { xp: 475, level: 4 })));
        assert_eq!(codex.party("c"), None);
    }
}
