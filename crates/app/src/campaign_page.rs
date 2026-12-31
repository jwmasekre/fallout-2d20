//! Manage campaign: the GM's view of one party.
//!
//! * party viewing (1.1.0): one card per character, the name opening the
//!   full sheet, with buttons for a combat summary, SPECIAL and skills, and
//!   weapons and gear
//! * party stat management (1.2.0): the party's and the GM's action points,
//!   each character's health, luck and rads, and XP / caps awards for the
//!   chosen characters
//!
//! Every change is written to the database first, then the copy on screen
//! is updated.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use tokio::runtime::Runtime;

use crate::review_page::weapons_table;
use crate::scale::px;
use crate::widgets::{header, special_strip};
use fallout_core::derived::{full_health, health_with_rads, max_health, xp_to_next_level, IMMUNE};
use fallout_core::{
    adjust, defenses, derive, effective_facts, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, Limb, Perk,
    Skill, SkillPlan,
};
use fallout_db::{Db, DbError, ItemDetails, ItemNames, PartyRow, PlayerRow, NIL_ID, PARTY_AP_MAX};

/// The most the party pool may hold: six, plus one when anyone in the party
/// has Inspirational.
pub fn party_ap_max(members: &[&CharacterFacts]) -> i64 {
    use fallout_core::ids::perk;
    let any = |id| i64::from(members.iter().any(|f| f.perk_rank(id) > 0));
    PARTY_AP_MAX + any(perk::INSPIRATIONAL) + any(perk::BEWARE_THE_MAN_HANDLER)
}

pub enum CampaignAction {
    None,
    Back,
    Open(String),
    /// A new character from this npc, in this party.
    FromNpc(Box<fallout_db::NpcDraft>, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Panel {
    Combat,
    SpecialSkills,
    WeaponsGear,
}

impl Panel {
    const ALL: [Panel; 3] = [Panel::Combat, Panel::SpecialSkills, Panel::WeaponsGear];

    fn label(self) -> &'static str {
        match self {
            Panel::Combat => "combat",
            Panel::SpecialSkills => "special / skills",
            Panel::WeaponsGear => "weapons / gear",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Characters,
    PartyNpcs,
    Encounters,
    Tables,
    Places,
    ExtendedTests,
    Stores,
    Settlements,
    Factions,
    Vehicles,
    Travel,
    Gambling,
}

/// One character in the party, with what its cards need.
pub(crate) struct Member {
    pub(crate) record: CharacterRecord,
    /// `None` while the character has no SPECIAL (still in creation).
    pub(crate) facts: Option<CharacterFacts>,
    pub(crate) plan: Option<SkillPlan>,
    pub(crate) worn: Vec<ApparelPiece>,
    pub(crate) player: String,
}

impl Member {
    /// Saves their rads and cuts current HP to what those leave of the
    /// maximum. (maximum, current)
    pub(crate) fn set_rads(&mut self, runtime: &Runtime, db: &Db, rads: i64) -> Result<(i64, i64), DbError> {
        let health = match &self.facts {
            Some(f) => health_with_rads(i64::from(full_health(f)), rads, self.record.current_health),
            None => self.record.current_health,
        };
        runtime.block_on(db.set_rads(&self.record.id, rads, health))?;
        (self.record.rad_points, self.record.current_health) = (rads, health);
        let Some(f) = self.facts.as_mut() else { return Ok((health, health)) };
        f.rads = rads.clamp(0, i32::MAX as i64) as i32;
        f.current_health = Some(health as i32);
        Ok((i64::from(max_health(f)), health))
    }
}

/// A change to make once the frame is drawn.
enum Change {
    Health(usize, i64),
    Luck(usize, i64),
    Rads(usize, i64),
    PartyAp(i64),
    GmAp(i64),
}

pub struct CampaignPage {
    loaded: bool,
    parties: Vec<PartyRow>,
    players: Vec<PlayerRow>,
    perks: Vec<Perk>,
    traits: HashMap<i64, fallout_db::TraitRow>,
    details: ItemDetails,
    names: ItemNames,
    party_id: Option<String>,
    /// The party to open on.
    last: String,
    ap: (i64, i64),
    members: Vec<Member>,
    open: HashMap<String, HashSet<Panel>>,
    chosen: HashSet<String>,
    xp_text: String,
    caps_text: String,
    message: Option<(bool, String)>,
    /// Which view: characters, party NPCs or encounters.
    view: View,
    roster: Option<crate::party_roster::Roster>,
    encounters: Option<crate::encounter_page::EncounterTab>,
    tables: Option<crate::encounter_tables_page::TablesTab>,
    places: Option<crate::scavenging_page::PlacesTab>,
    settlements: Option<crate::settlement_page::SettlementTab>,
    factions: Option<crate::faction_page::FactionTab>,
    garage: Option<crate::garage_page::GarageTab>,
    travel: Option<crate::travel_page::TravelTab>,
    gambling: Option<crate::gambling_page::GamblingTab>,
    /// The party plays with the optional thirst rules (6.3.0).
    parched: bool,
    rule_wish: Option<(String, fallout_db::PartyRule, bool)>,
    /// The party plays with specific junk (5.3.0).
    specific_junk: bool,
    /// Whose generic junk is being sorted out.
    sorting: Option<(String, crate::junk_ui::SortJunk)>,
    extended: Option<crate::extended_page::ExtendedTab>,
    stores: Option<crate::store_page::StoreTab>,
    /// `fallout_net::generation()` last seen: players' changes reload the party.
    sync_generation: u64,
}

impl CampaignPage {
    /// Opens on this party, or on the first one if it's gone.
    pub fn on(party: &str) -> CampaignPage {
        CampaignPage { last: party.to_string(), ..CampaignPage::new() }
    }

    /// The party it's showing.
    pub fn party(&self) -> Option<&str> {
        self.party_id.as_deref()
    }

    /// Back from a character's sheet: they may have changed.
    pub fn returned(&mut self, runtime: &Runtime, db: &Db) {
        self.sync_generation = fallout_net::generation();
        self.reread(runtime, db);
        self.refresh_views(runtime, db);
    }

    /// In a browser (8.21.0): a table to save on the server.
    pub fn table_wish(&mut self) -> Option<crate::table_editor::TableWish> {
        self.tables.as_mut()?.table_wish()
    }

    /// And a rule to change for a party (8.22.0). It's another one here once
    /// the server says so.
    pub fn rule_wish(&mut self) -> Option<(String, fallout_db::PartyRule, bool)> {
        self.rule_wish.take()
    }

    pub fn table_done(&mut self, how: Result<String, String>) {
        if let Some(t) = &mut self.tables {
            t.table_done(how);
        }
    }

    /// Views that show the same things read them again.
    fn refresh_views(&mut self, runtime: &Runtime, db: &Db) {
        if let Some(t) = &mut self.tables {
            t.refresh();
        }
        self.refresh_shared(runtime, db);
    }

    /// What the GM also runs on the web.
    fn refresh_shared(&mut self, runtime: &Runtime, db: &Db) {
        // (a fight, a journey and the vehicles tab change the same vehicles)
        if let Some(g) = &mut self.garage {
            g.refresh(runtime, db);
        }
        if let Some(t) = &mut self.travel {
            t.refresh(runtime, db);
        }
        if let Some(t) = &mut self.extended {
            t.refresh(runtime, db);
        }
        if let Some(e) = &mut self.encounters {
            e.refresh(runtime, db);
        }
        if let Some(s) = &mut self.settlements {
            s.refresh(runtime, db);
        }
        if let Some(p) = &mut self.places {
            p.refresh(runtime, db);
        }
        // (cards drawn from the deck)
        if let Some(t) = &mut self.tables {
            t.refresh();
        }
        if let Some(f) = &mut self.factions {
            f.refresh(runtime, db);
        }
        if let Some(r) = &mut self.roster {
            r.refresh();
        }
        if let Some(s) = &mut self.stores {
            s.refresh(runtime, db);
        }
    }

    /// Whether the other side changed one of the members since, or someone
    /// joined or left the party.
    fn party_changed(&self, runtime: &Runtime, db: &Db, since: u64) -> bool {
        let Some(party) = &self.party_id else { return false };
        // (the party's own id: its action points, fights and places, on the web)
        if fallout_net::changed_after(party, since) || self.members.iter().any(|m| fallout_net::changed_after(&m.record.id, since)) {
            return true;
        }
        let Ok(list) = runtime.block_on(db.list_characters()) else { return false };
        let now: HashSet<&str> = list.iter().filter(|c| c.party_id == *party).map(|c| c.id.as_str()).collect();
        now != self.members.iter().map(|m| m.record.id.as_str()).collect()
    }

    pub fn new() -> CampaignPage {
        CampaignPage {
            last: String::new(),
            loaded: false,
            parties: Vec::new(),
            players: Vec::new(),
            perks: Vec::new(),
            traits: HashMap::new(),
            details: ItemDetails::default(),
            names: ItemNames::default(),
            party_id: None,
            ap: (0, 0),
            members: Vec::new(),
            open: HashMap::new(),
            chosen: HashSet::new(),
            xp_text: String::new(),
            caps_text: String::new(),
            message: None,
            view: View::Characters,
            roster: None,
            tables: None,
            places: None,
            settlements: None,
            factions: None,
            garage: None,
            specific_junk: false,
            travel: None,
            gambling: None,
            parched: false,
            rule_wish: None,
            sorting: None,
            encounters: None,
            extended: None,
            stores: None,
            sync_generation: fallout_net::generation(),
        }
    }

    pub fn set_error(&mut self, text: String) {
        self.say(false, text);
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load_catalog(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        let loaded = runtime.block_on(async {
            Ok::<_, DbError>((
                db.load_parties().await?,
                db.load_players().await?,
                db.load_perks().await?,
                db.load_traits().await?,
                db.load_item_details().await?,
                db.load_item_names().await?,
            ))
        });
        match loaded {
            Ok((parties, players, perks, traits, details, names)) => {
                // the GM tools are for real parties, not the "no party" row
                self.parties = parties.into_iter().filter(|p| p.id != NIL_ID).collect();
                self.players = players;
                self.perks = perks;
                self.traits = traits.into_iter().map(|t| (t.id, t)).collect();
                self.details = details;
                self.names = names;
                if self.party_id.is_none() {
                    let last = self.parties.iter().find(|p| p.id == self.last);
                    if let Some(first) = last.or(self.parties.first()).map(|p| p.id.clone()) {
                        self.choose_party(runtime, db, &first);
                    }
                }
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    pub(crate) fn member_of(&self, record: CharacterRecord) -> Member {
        let perks = &self.perks;
        let facts = record.facts(|id| perks.iter().find(|p| p.id == id).map(|p| p.name.clone())).map(|f| self.details.geared(f, &record));
        let plan = record.plan();
        let worn: Vec<ApparelPiece> = self.details.worn_set(&record.apparel);
        let player = self
            .players
            .iter()
            .find(|p| p.id == record.player_id)
            .map(|p| p.username.clone())
            .unwrap_or_default();
        Member { record, facts, plan, worn, player }
    }

    fn choose_party(&mut self, runtime: &Runtime, db: &Db, id: &str) {
        self.party_id = Some(id.to_string());
        let loaded = runtime.block_on(async {
            let ap = db.load_party_ap(id).await?;
            let mut records = Vec::new();
            for c in db.list_characters().await? {
                if c.party_id == id {
                    records.push(db.load_character(&c.id).await?);
                }
            }
            Ok::<_, DbError>((ap, records, db.specific_junk(id).await?, db.parched(id).await?))
        });
        match loaded {
            Ok((ap, records, specific_junk, parched)) => {
                self.parched = parched;
                self.specific_junk = specific_junk;
                self.ap = ap;
                self.members = records.into_iter().map(|r| self.member_of(r)).collect();
                self.chosen = self.members.iter().map(|m| m.record.id.clone()).collect();
            }
            Err(e) => {
                self.members.clear();
                self.say(false, e.to_string());
            }
        }
    }

    /// Another rule for the whole party.
    fn choose_rule(&mut self, runtime: &Runtime, db: &Db, rule: fallout_db::PartyRule, on: bool) {
        let Some(party) = self.party_id.clone() else { return };
        if crate::platform::web() {
            self.rule_wish = Some((party, rule, on));
            return;
        }
        if let Err(e) = runtime.block_on(db.set_party_rule(&party, rule, on)) {
            return self.say(false, e.to_string());
        }
        // open sheets and joined players read it again
        for m in &self.members {
            fallout_net::mark_changed(&m.record.id);
        }
        self.reread(runtime, db);
    }

    /// The junk is specific now, or it isn't any more.
    fn say_junk(&mut self) {
        let on = self.specific_junk;
        let who: Vec<&str> = self.members.iter().filter(|m| crate::junk_ui::generic_text(&m.record).is_some()).map(|m| m.record.name.as_str()).collect();
        let text = match (on, who.is_empty()) {
            (false, _) => "generic junk: what was specific is remembered in case you switch back".to_string(),
            (true, true) => "specific junk: nobody has any generic junk to sort out".to_string(),
            (true, false) => format!("specific junk: {} still have to say what theirs is (on their sheets, or here)", who.join(", ")),
        };
        self.say(true, text);
    }

    /// What the travel page asks of this one.
    fn grant(&mut self, runtime: &Runtime, db: &Db, party: &str, wish: Option<crate::travel_page::Wish>) {
        use crate::travel_page::Wish;
        match wish {
            None => {}
            Some(Wish::Places) => self.view = View::Places,
            Some(Wish::Reread) => self.reread(runtime, db),
            Some(Wish::Table(id)) => {
                // whoever was changed on the way there
                self.reread(runtime, db);
                if self.tables.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                    self.tables = Some(crate::encounter_tables_page::TablesTab::new(party));
                }
                self.tables.as_mut().expect("just set").roll_on(runtime, db, &id, &self.members);
                self.view = View::Tables;
            }
            Some(Wish::Parched(on)) => self.choose_rule(runtime, db, fallout_db::PartyRule::Parched, on),
        }
    }

    /// The members as they are now, with the same ones ticked, and whoever
    /// is new.
    fn reread(&mut self, runtime: &Runtime, db: &Db) {
        let unticked: HashSet<String> =
            self.members.iter().map(|m| m.record.id.clone()).filter(|id| !self.chosen.contains(id)).collect();
        if let Some(id) = self.party_id.clone() {
            let junk = self.specific_junk;
            self.choose_party(runtime, db, &id);
            self.chosen.retain(|id| !unticked.contains(id));
            if self.specific_junk != junk {
                self.say_junk();
            }
        }
    }

    fn sort_window(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let Some((id, w)) = self.sorting.as_mut() else { return };
        let Some(m) = self.members.iter().find(|m| m.record.id == *id) else {
            self.sorting = None;
            return;
        };
        match w.show(ctx, &m.record) {
            crate::junk_ui::Sorted::Not => {}
            crate::junk_ui::Sorted::Later => self.sorting = None,
            crate::junk_ui::Sorted::Is(what) => {
                let done = runtime.block_on(db.identify_junk(id, &what));
                fallout_net::mark_changed(id);
                self.sorting = None;
                match done {
                    Ok(()) => self.reread(runtime, db),
                    Err(e) => self.say(false, e.to_string()),
                }
            }
        }
    }

    fn apply(&mut self, runtime: &Runtime, db: &Db, change: Change) {
        let result: Result<(), DbError> = match change {
            Change::Health(i, d) => {
                let Some(m) = self.members.get_mut(i) else { return };
                let max = m.facts.as_ref().map(|f| derive(f).max_health as i64).unwrap_or(i64::MAX);
                let value = adjust(m.record.current_health, d, 0, max);
                runtime.block_on(db.set_current_health(&m.record.id, value)).map(|()| {
                    m.record.current_health = value;
                    if let Some(f) = m.facts.as_mut() {
                        f.current_health = Some(value as i32);
                    }
                })
            }
            Change::Luck(i, d) => {
                let Some(m) = self.members.get_mut(i) else { return };
                let max = m.facts.as_ref().map(|f| derive(f).max_luck_points as i64).unwrap_or(i64::MAX);
                let value = adjust(m.record.luck_points, d, 0, max);
                runtime
                    .block_on(db.set_luck_points(&m.record.id, value))
                    .map(|()| m.record.luck_points = value)
            }
            Change::Rads(i, d) => {
                let Some(m) = self.members.get_mut(i) else { return };
                let value = adjust(m.record.rad_points, d, 0, i64::MAX);
                m.set_rads(runtime, db, value).map(|_| ())
            }
            Change::PartyAp(d) | Change::GmAp(d) => {
                let Some(id) = self.party_id.clone() else { return };
                let facts: Vec<&CharacterFacts> = self.members.iter().filter_map(|m| m.facts.as_ref()).collect();
                let max = party_ap_max(&facts);
                // (they may have been used on the web since)
                let (mut players, mut gm) = runtime.block_on(db.load_party_ap(&id)).unwrap_or(self.ap);
                if matches!(change, Change::PartyAp(_)) {
                    players = adjust(players, d, 0, max);
                } else {
                    gm = adjust(gm, d, 0, i64::MAX);
                }
                let r = runtime.block_on(db.set_party_ap(&id, players, gm));
                if r.is_ok() {
                    self.ap = (players, gm);
                }
                r
            }
        };
        if let Err(e) = result {
            self.say(false, format!("could not save that: {e}"));
        }
    }

    fn award(&mut self, runtime: &Runtime, db: &Db, xp: i64, caps: i64) {
        let ids: Vec<String> = self
            .members
            .iter()
            .filter(|m| self.chosen.contains(&m.record.id))
            .map(|m| m.record.id.clone())
            .collect();
        if ids.is_empty() {
            self.say(false, "choose at least one character");
            return;
        }
        match runtime.block_on(db.award(&ids, xp, caps)) {
            Ok(()) => {
                for m in self.members.iter_mut().filter(|m| ids.contains(&m.record.id)) {
                    m.record.xp = (m.record.xp as i64 + xp).max(0) as u64;
                    m.record.caps = (m.record.caps + caps).max(0);
                }
                let what = if xp != 0 { format!("{xp:+} xp") } else { format!("{caps:+} caps") };
                self.say(true, format!("{what} for {} character(s)", ids.len()));
            }
            Err(e) => self.say(false, format!("could not award that: {e}")),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> CampaignAction {
        if !self.loaded {
            self.load_catalog(runtime, db);
        }
        let mut action = CampaignAction::None;
        let mut changes: Vec<Change> = Vec::new();
        // a player in a hosted game changed one of these characters, or
        // brought in another: reload
        let generation = fallout_net::generation();
        if generation != self.sync_generation {
            let since = self.sync_generation;
            self.sync_generation = generation;
            // (vehicles to choose from, in the garage and in a fight)
            if fallout_net::changed_after(fallout_net::MODELS, since) {
                if let Some(g) = &mut self.garage {
                    g.refresh(runtime, db);
                }
                if let Some(e) = &mut self.encounters {
                    e.refresh(runtime, db);
                }
            }
            // (parties made, renamed or deleted on the web)
            if fallout_net::changed_after(fallout_net::OWNERS, since) {
                if let Ok(parties) = runtime.block_on(db.load_parties()) {
                    self.parties = parties.into_iter().filter(|p| p.id != NIL_ID).collect();
                }
                if !self.party_id.as_ref().is_some_and(|id| self.parties.iter().any(|p| p.id == *id)) {
                    self.party_id = None;
                    match self.parties.first().map(|p| p.id.clone()) {
                        Some(first) => self.choose_party(runtime, db, &first),
                        None => self.members.clear(),
                    }
                }
            }
            if self.party_changed(runtime, db, since) {
                // a new player's name is wanted too
                if let Ok(players) = runtime.block_on(db.load_players()) {
                    self.players = players;
                }
                self.reread(runtime, db);
                // (also said when it was one of their companions)
                if let Some(r) = &mut self.roster {
                    r.refresh();
                }
                self.refresh_shared(runtime, db);
            }
        }

        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, if crate::platform::web() { "< characters" } else { "< gm tools" })).clicked() {
                action = CampaignAction::Back;
            }
            ui.heading("manage campaign");
        });
        let typing = ui.memory(|m| m.focused().is_some());
        if !typing && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = CampaignAction::Back;
        }
        if let Some((ok, text)) = &self.message {
            let color = if *ok { egui::Color32::from_rgb(120, 220, 140) } else { egui::Color32::from_rgb(255, 120, 100) };
            ui.colored_label(color, text.as_str());
        }
        if self.parties.is_empty() {
            ui.label(if crate::platform::web() { "no party is online yet: make one on the site, under players, or put one online in the desktop app" } else { "there are no parties yet; make one in manage parties" });
            return action;
        }

        // ---- party picker and action points
        let mut specific = None;
        let mut sort = None;
        let mut pick: Option<String> = None;
        let facts: Vec<&CharacterFacts> = self.members.iter().filter_map(|m| m.facts.as_ref()).collect();
        let ap_max = party_ap_max(&facts);
        ui.horizontal_wrapped(|ui| {
            ui.label("party");
            let current = self
                .party_id
                .as_ref()
                .and_then(|id| self.parties.iter().find(|p| &p.id == id))
                .map(|p| p.name.clone())
                .unwrap_or_default();
            egui::ComboBox::from_id_salt("campaign_party")
                .selected_text(current)
                .width(px(ui, 240.0))
                .show_ui(ui, |ui| {
                    for p in &self.parties {
                        let on = self.party_id.as_deref() == Some(p.id.as_str());
                        if ui.selectable_label(on, p.name.as_str()).clicked() && !on {
                            pick = Some(p.id.clone());
                        }
                    }
                });
            ui.separator();
            ui.label("party AP");
            if ui.small_button("-").clicked() {
                changes.push(Change::PartyAp(-1));
            }
            ui.label(egui::RichText::new(format!("{}/{}", self.ap.0, ap_max)).strong());
            if ui.small_button("+").clicked() {
                changes.push(Change::PartyAp(1));
            }
            ui.separator();
            ui.label("GM AP");
            if ui.small_button("-").clicked() {
                changes.push(Change::GmAp(-1));
            }
            ui.label(egui::RichText::new(self.ap.1.to_string()).strong());
            if ui.small_button("+").clicked() {
                changes.push(Change::GmAp(1));
            }
            // the word and both choices stay together
            if ui.available_size_before_wrap().x < px(ui, 190.0) {
                ui.end_row();
            } else {
                ui.separator();
            }
            ui.label("junk");
            for (on, label, tip) in [
                (false, "generic", "common, uncommon and rare; what's known about the junk is kept"),
                (true, "specific", "steel, screws, circuitry... (Wanderer's Guide p. 120): everyone says what their junk is before using it"),
            ] {
                if ui.selectable_label(self.specific_junk == on, label).on_hover_text(tip).clicked() && self.specific_junk != on {
                    specific = Some(on);
                }
            }
        });
        if let Some(on) = specific {
            self.choose_rule(runtime, db, fallout_db::PartyRule::SpecificJunk, on);
        }
        self.sort_window(ui.ctx(), runtime, db);
        if ap_max > PARTY_AP_MAX {
            ui.label(egui::RichText::new("inspirational: the party pool holds one more").weak());
        }

        // ---- awards
        let mut award: Option<(i64, i64)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("award to the ticked characters:");
            ui.add(egui::TextEdit::singleline(&mut self.xp_text).desired_width(px(ui, 70.0)).hint_text("xp"));
            if ui.button("xp").clicked() {
                match self.xp_text.trim().parse::<i64>() {
                    Ok(n) => award = Some((n, 0)),
                    Err(_) => self.message = Some((false, "xp must be a whole number (negative takes away)".into())),
                }
            }
            // quests and challenges fill in the box (core rulebook p. 329)
            let levels: Vec<i64> = self.members.iter().map(|m| i64::from(m.record.level as i32)).collect();
            let level = fallout_core::encounter_tables::party_level(&levels);
            ui.menu_button("for...", |ui| {
                ui.weak(format!("at the party's level, {level}"));
                let quest = |major| fallout_core::rewards::quest_xp(level, major);
                let test = |d| fallout_core::rewards::challenge_xp(level, d);
                for (label, xp, tip) in [
                    ("a minor quest", quest(false), "one or two sessions"),
                    ("a major quest", quest(true), "three to five sessions"),
                    ("a challenge, difficulty 3", test(3), "overcome without a fight; easier ones aren't worth XP"),
                    ("a challenge, difficulty 4", test(4), "overcome without a fight"),
                    ("a challenge, difficulty 5", test(5), "overcome without a fight"),
                ] {
                    if ui.button(format!("{label}: {xp}")).on_hover_text(tip).clicked() {
                        self.xp_text = xp.to_string();
                        ui.close_menu();
                    }
                }
                ui.weak("for NPCs beaten in a fight: \"after the fight\" in the encounter");
            });
            ui.add(egui::TextEdit::singleline(&mut self.caps_text).desired_width(px(ui, 70.0)).hint_text("caps"));
            if ui.button("caps").clicked() {
                match self.caps_text.trim().parse::<i64>() {
                    Ok(n) => award = Some((0, n)),
                    Err(_) => self.message = Some((false, "caps must be a whole number (negative takes away)".into())),
                }
            }
            if ui.small_button("tick all").clicked() {
                self.chosen = self.members.iter().map(|m| m.record.id.clone()).collect();
            }
            if ui.small_button("tick none").clicked() {
                self.chosen.clear();
            }
        });
        ui.add_space(px(ui, 4.0));
        crate::widgets::thick_line(ui);

        ui.horizontal_wrapped(|ui| {
            for (v, label, tip) in [
                (View::Characters, "characters", "the party's characters"),
                (View::PartyNpcs, "party NPCs", "companions, allies and recurring NPCs"),
                (View::Encounters, "encounters", "combat: turn order, range, damage"),
                (View::Tables, "random encounters", "roll on the books' encounter tables, or draw from the encounter deck"),
                (View::Places, "scavenging", "places to search: loot, obstacles, hazards and who lives there"),
                (View::Travel, "travel", "journeys, camps, hunger and thirst on the way, weather and terrain"),
                (View::ExtendedTests, "extended tests", "long tasks worn down by skill tests (GM's toolkit)"),
                (View::Stores, "storefronts", "stores with stock and prices"),
                (View::Gambling, "gambling", "blackjack, caravan, craps, roulette, poker, or any other game"),
                (View::Settlements, "settlements", "run a settlement day by day"),
                (View::Factions, "factions", "reputation with factions and places"),
                (View::Vehicles, "vehicles", "the party's vehicles: fuel, repairs, mods and trunk"),
            ] {
                if ui.selectable_label(self.view == v, label).on_hover_text(tip).clicked() {
                    self.view = v;
                    self.refresh_views(runtime, db);
                }
            }
        });
        crate::widgets::thick_line(ui);
        ui.add_space(px(ui, 4.0));
        if self.view != View::Characters {
            if let Some(party) = self.party_id.clone() {
                if self.view == View::PartyNpcs {
                    if self.roster.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.roster = Some(crate::party_roster::Roster::new(&party, None));
                    }
                    let roster = self.roster.as_mut().expect("just set");
                    if roster.editing() {
                        // the builder lays out its own scrolling columns
                        roster.show(ui, runtime, db);
                    } else {
                        egui::ScrollArea::vertical().id_salt("party_npcs").auto_shrink([false, false]).show(ui, |ui| {
                            roster.show(ui, runtime, db);
                        });
                    }
                    if let Some(draft) = roster.to_character.take() {
                        action = CampaignAction::FromNpc(draft, party.clone());
                    }
                } else if self.view == View::ExtendedTests {
                    if self.extended.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.extended = Some(crate::extended_page::ExtendedTab::new(&party));
                    }
                    let tab = self.extended.as_mut().expect("just set");
                    let facts: Vec<&CharacterFacts> = self.members.iter().filter_map(|m| m.facts.as_ref()).collect();
                    let ap_max = party_ap_max(&facts);
                    tab.show(ui, runtime, db, &self.members, &mut self.ap, ap_max);
                } else if self.view == View::Factions {
                    if self.factions.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.factions = Some(crate::faction_page::FactionTab::new(&party));
                    }
                    self.factions.as_mut().expect("just set").show(ui, runtime, db, &self.members);
                } else if self.view == View::Vehicles {
                    if self.garage.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.garage = Some(crate::garage_page::GarageTab::new(&party));
                    }
                    self.garage.as_mut().expect("just set").show(ui, runtime, db, &self.members);
                } else if self.view == View::Travel {
                    if self.travel.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.travel = Some(crate::travel_page::TravelTab::new(&party));
                    }
                    let tab = self.travel.as_mut().expect("just set");
                    let wish = tab.show(ui, runtime, db, &self.members, &self.names, self.parched);
                    self.grant(runtime, db, &party, wish);
                } else if self.view == View::Gambling {
                    if self.gambling.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.gambling = Some(crate::gambling_page::GamblingTab::new(&party));
                    }
                    if self.gambling.as_mut().expect("just set").show(ui, runtime, db, &self.members) {
                        self.reread(runtime, db);
                    }
                } else if self.view == View::Stores {
                    if self.stores.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        let books = self.parties.iter().find(|p| p.id == party).map(|p| p.sourcebook_ids.clone()).unwrap_or_default();
                        self.stores = Some(crate::store_page::StoreTab::new(&party, &books));
                    }
                    let tab = self.stores.as_mut().expect("just set");
                    tab.show(ui, runtime, db, &self.members, &self.details, &self.names);
                } else {
                    let mut fight = None;
                    if self.view == View::Tables {
                        if self.tables.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                            self.tables = Some(crate::encounter_tables_page::TablesTab::new(&party));
                        }
                        let tab = self.tables.as_mut().expect("just set");
                        fight = tab.show(ui, runtime, db, &self.members);
                    }
                    if self.view == View::Places {
                        if self.places.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                            self.places = Some(crate::scavenging_page::PlacesTab::new(&party));
                        }
                        let tab = self.places.as_mut().expect("just set");
                        fight = tab.show(ui, runtime, db, &self.members);
                    }
                    if self.view == View::Settlements {
                        if self.settlements.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                            self.settlements = Some(crate::settlement_page::SettlementTab::new(&party));
                        }
                        let tab = self.settlements.as_mut().expect("just set");
                        fight = tab.show(ui, runtime, db, &self.members, &self.perks);
                    }
                    if self.encounters.as_ref().map(|r| r.party_id() != party).unwrap_or(true) {
                        self.encounters = Some(crate::encounter_page::EncounterTab::new(&party));
                    }
                    let tab = self.encounters.as_mut().expect("just set");
                    let mut ctx = crate::encounter_page::Ctx {
                        members: &mut self.members,
                        details: &self.details,
                        names: &self.names,
                        perks: &self.perks,
                        traits: &self.traits,
                        party_ap: self.ap.0,
                    };
                    if let Some(fight) = fight {
                        tab.receive(runtime, db, &mut ctx, fight);
                        self.view = View::Encounters;
                    } else if self.view == View::Encounters {
                        tab.show(ui, runtime, db, &mut ctx);
                    }
                }
            }
            if let Some(id) = pick {
                self.choose_party(runtime, db, &id);
            }
            for change in changes {
                self.apply(runtime, db, change);
            }
            if let Some((xp, caps)) = award {
                self.award(runtime, db, xp, caps);
            }
            return action;
        }

        // ---- one card per character
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.members.is_empty() {
                ui.label("no characters in this party");
            }
            for (i, m) in self.members.iter().enumerate() {
                let id = m.record.id.clone();
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // line one: who, and the tick for awards
                    ui.horizontal_wrapped(|ui| {
                        let mut ticked = self.chosen.contains(&id);
                        if ui.checkbox(&mut ticked, "").on_hover_text("include in awards").changed() {
                            if ticked {
                                self.chosen.insert(id.clone());
                            } else {
                                self.chosen.remove(&id);
                            }
                        }
                        let name = if m.record.name.trim().is_empty() { "(unnamed)" } else { m.record.name.trim() };
                        if ui.link(egui::RichText::new(name).strong()).on_hover_text("open the character sheet").clicked() {
                            action = CampaignAction::Open(id.clone());
                        }
                        if !m.player.is_empty() {
                            ui.label(format!("- {}", m.player));
                        }
                        ui.label(format!("level {}  |  xp {}  |  caps {}", m.record.level, m.record.xp, m.record.caps));
                        if m.record.accepted && xp_to_next_level(m.record.level, m.record.xp) <= 0 {
                            ui.label(egui::RichText::new("level up ready").strong());
                        }
                        if !m.record.accepted {
                            ui.label(egui::RichText::new("(in creation)").weak());
                        }
                        if m.record.specific_junk {
                            if let Some(text) = crate::junk_ui::generic_text(&m.record) {
                                if ui.small_button("sort out junk").on_hover_text(format!("{text} generic: can't be used until it's said what it is")).clicked() {
                                    sort = Some(id.clone());
                                }
                            }
                        }
                    });
                    let Some(facts) = m.facts.as_ref() else {
                        return;
                    };
                    let stats = derive(&effective_facts(facts));
                    // line two: health, luck, rads, and the panel buttons
                    ui.horizontal_wrapped(|ui| {
                        stepper(ui, "hp", m.record.current_health, Some(stats.max_health as i64), |d| {
                            changes.push(Change::Health(i, d))
                        });
                        if m.record.rad_points > 0 {
                            ui.weak(format!("of {}", full_health(facts))).on_hover_text(crate::sheet_page::RADS_HOLD);
                        }
                        ui.separator();
                        stepper(ui, "luck", m.record.luck_points, Some(stats.max_luck_points as i64), |d| {
                            changes.push(Change::Luck(i, d))
                        });
                        ui.separator();
                        stepper(ui, "rads", m.record.rad_points, None, |d| changes.push(Change::Rads(i, d)));
                        ui.separator();
                        let open = self.open.entry(id.clone()).or_default();
                        for panel in Panel::ALL {
                            let on = open.contains(&panel);
                            if ui.selectable_label(on, panel.label()).clicked() {
                                if on {
                                    open.remove(&panel);
                                } else {
                                    open.insert(panel);
                                }
                            }
                        }
                    });
                    let open = self.open.get(&id).cloned().unwrap_or_default();
                    for panel in Panel::ALL {
                        if !open.contains(&panel) {
                            continue;
                        }
                        ui.separator();
                        match panel {
                            Panel::Combat => combat_panel(ui, m, facts),
                            Panel::SpecialSkills => special_panel(ui, m, facts),
                            Panel::WeaponsGear => gear_panel(ui, m, facts, &self.details, &self.names),
                        }
                    }
                });
            }
        });
        if let Some(id) = sort {
            self.sorting = Some((id, crate::junk_ui::SortJunk::new()));
        }

        if let Some(id) = pick {
            self.choose_party(runtime, db, &id);
        }
        for change in changes {
            self.apply(runtime, db, change);
        }
        if let Some((xp, caps)) = award {
            self.award(runtime, db, xp, caps);
        }
        action
    }
}

/// "label [-] 3/5 [+]"
fn stepper(ui: &mut egui::Ui, label: &str, current: i64, max: Option<i64>, mut change: impl FnMut(i64)) {
    ui.label(label);
    if ui.small_button("-").clicked() {
        change(-1);
    }
    match max {
        Some(max) => ui.label(egui::RichText::new(format!("{current}/{max}")).strong()),
        None => ui.label(egui::RichText::new(current.to_string()).strong()),
    };
    if ui.small_button("+").clicked() {
        change(1);
    }
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE {
        "imm".to_string()
    } else {
        value.to_string()
    }
}

pub(crate) fn combat_panel(ui: &mut egui::Ui, m: &Member, facts: &CharacterFacts) {
    let stats = derive(&effective_facts(facts));
    let d = defenses(facts, &m.worn);
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("defense {}", stats.defense));
        ui.separator();
        ui.label(format!("initiative {}", stats.initiative));
        ui.separator();
        ui.label(format!("melee +{} CD", stats.melee_damage.base));
        ui.separator();
        ui.label(format!("poison DR {}", resistance(d.poison)));
    });
    for (perk, what) in fallout_core::situational(facts) {
        ui.weak(format!("{perk}: {what}"));
    }
    egui::Grid::new(("campaign_dr", m.record.id.as_str())).striped(true).show(ui, |ui| {
        ui.label(header(ui, "location"));
        ui.label(header(ui, "P"));
        ui.label(header(ui, "E"));
        ui.label(header(ui, "R"));
        ui.label(header(ui, "worn"));
        ui.end_row();
        for limb in Limb::active_for(facts.kind()) {
            let r = d.limbs.get(&limb).copied().unwrap_or_default();
            ui.label(limb.name());
            ui.label(r.physical.to_string());
            ui.label(r.energy.to_string());
            ui.label(resistance(r.radiation));
            let worn: Vec<&str> = m
                .worn
                .iter()
                .filter(|p| p.covers.contains(&limb))
                .map(|p| p.name.as_str())
                .collect();
            ui.label(if worn.is_empty() { "-".to_string() } else { worn.join(", ") });
            ui.end_row();
        }
    });
}

pub(crate) fn special_panel(ui: &mut egui::Ui, m: &Member, facts: &CharacterFacts) {
    let eff = effective_facts(facts);
    let values: Vec<(Attribute, i32)> = Attribute::ALL.iter().map(|a| (*a, eff.special[*a])).collect();
    special_strip(ui, &values);
    let Some(plan) = m.plan.as_ref() else {
        return;
    };
    // skills with ranks or a tag, with the target number (attribute + rank)
    let rows: Vec<String> = Skill::ALL
        .iter()
        .filter(|s| plan.effective(**s) > 0 || plan.is_tagged(**s))
        .map(|s| {
            let rank = plan.effective(*s);
            let tn = eff.special[s.attribute()] + rank;
            let mark = if plan.is_tagged(*s) { "*" } else { " " };
            format!("{mark} {} {rank} (TN {tn})", s.name())
        })
        .collect();
    if rows.is_empty() {
        ui.label("no skills have ranks");
        return;
    }
    let cols = crate::layout::columns_that_fit(ui, 260.0, 4).max(1);
    ui.columns(cols, |columns| {
        for (i, row) in rows.iter().enumerate() {
            columns[i % cols].label(egui::RichText::new(row.as_str()).monospace());
        }
    });
}

pub(crate) fn gear_panel(ui: &mut egui::Ui, m: &Member, facts: &CharacterFacts, details: &ItemDetails, names: &ItemNames) {
    if let Some(plan) = m.plan.as_ref() {
        weapons_table(ui, &format!("campaign_{}", m.record.id), &m.record.weapons, facts, plan, details, names, &[], None);
    }
    let r = &m.record;
    let list = |ids: &[(i64, u32)], map: &HashMap<i64, String>| -> Vec<String> {
        ids.iter()
            .map(|(id, qty)| {
                let name = map.get(id).cloned().unwrap_or_else(|| format!("item {id}"));
                if *qty > 1 { format!("{name} x{qty}") } else { name }
            })
            .collect()
    };
    let worn: Vec<String> = m.worn.iter().map(|p| p.name.clone()).collect();
    let lines = [
        ("worn", worn),
        ("ammo", list(&r.ammo, &names.ammo)),
        ("consumables", list(&r.consumables, &names.consumables)),
        ("gear", list(&r.gear, &names.gear)),
        ("misc", r.misc.clone()),
    ];
    for (title, items) in lines {
        if items.is_empty() {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{title}:")).strong());
            ui.label(items.join(", "));
        });
    }
    ui.label(format!(
        "caps {}  |  junk {} common, {} uncommon, {} rare",
        r.caps, r.junk[0], r.junk[1], r.junk[2]
    ));
    if r.specific_junk && !r.materials.is_empty() {
        ui.weak(fallout_core::junk::text(&r.materials));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspirational_raises_the_party_pool() {
        let plain = CharacterFacts::default();
        let mut inspiring = CharacterFacts::default();
        inspiring.perk_ranks.insert(fallout_core::ids::perk::INSPIRATIONAL, 1);
        assert_eq!(party_ap_max(&[]), 6);
        assert_eq!(party_ap_max(&[&plain]), 6);
        assert_eq!(party_ap_max(&[&plain, &inspiring]), 7);
        let mut reader = CharacterFacts::default();
        reader.perk_ranks.insert(fallout_core::ids::perk::BEWARE_THE_MAN_HANDLER, 1);
        assert_eq!(party_ap_max(&[&reader, &inspiring]), 8);
    }
}
