//! Encounter tracking (2.4.0), on the manage-campaign page: a party's
//! fights, saved so they can be picked up later.
//!
//! * combatants: party characters, party NPCs (companions and allies act on
//!   their owner's turn), NPCs from the codex (several at once, numbered) or
//!   built on the spot
//! * turn order by initiative; ties are the GM's call (move up / down); the
//!   character who started the fight takes a turn before round 1
//! * stepping through turns, with the combat stats of whoever is up
//! * range by zones or pair by pair, with each weapon's range difficulty
//! * HP, Luck, ammo and injuries (AP: the campaign page's pools, above);
//!   a damage helper applies resistance,
//!   critical hits (5+ damage), injuries and dying
//!
//! Characters' HP, Luck, radiation, injuries and ammo, and party NPCs' HP,
//! Luck and injuries, are written to the character / party NPC straight
//! away. NPCs added for the fight keep theirs in the encounter.

#[path = "aftermath.rs"]
mod aftermath;
#[path = "vehicle_fight.rs"]
mod vehicle_fight;

use std::collections::{HashMap, HashSet};

use eframe::egui;
use tokio::runtime::Runtime;

use crate::campaign_page::{combat_panel, Member};
use crate::npc_builder::{Builder, BuilderAction};
use crate::npc_page::block_ui;
use crate::review_page::weapons_table;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::combat::{dying_test, injuries_from_hit, resolve_hit, HitTable, InjuryKind, RangeBand};
use fallout_core::dice::Rng;
use fallout_core::{adjust, Attribute, defenses, derive, effective_facts, Limb};
use fallout_db::{
    ties, turn_order, Combatant, Db, DbError, Encounter, ItemDetails, ItemNames, NpcDraft, NpcKind, NpcRole,
    NpcSummary, PartyNpc, RangeMode, Ranges, Source, StackKind, VehicleRecord, Zone, IMMUNE,
};
use vehicle_fight::{Pending, VehicleOp};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// The characters table's injury slots, by location.
pub const INJURY_SLOT_NAMES: [&str; fallout_core::INJURY_SLOTS] = [
    "Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg", "Optics", "Body", "Arm 1", "Arm 2", "Arm 3",
    "Thruster", "Left Track", "Right Track", "Wheel",
];

const DAMAGE_TYPES: [(&str, &str); 4] = [("Ph", "Physical"), ("En", "Energy"), ("Rad", "Radiation"), ("Poi", "Poison")];

/// NPC character locations, in `LocationDr` order.
const NPC_LOCATIONS: [&str; 6] = ["Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg"];

/// What the encounter page needs from the campaign page.
pub struct Ctx<'a> {
    pub members: &'a mut Vec<Member>,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
    pub perks: &'a [fallout_core::Perk],
    pub traits: &'a std::collections::HashMap<i64, fallout_db::TraitRow>,
    pub party_ap: i64,
}

/// The list of a party's encounters, or one open.
pub struct EncounterTab {
    party_id: String,
    loaded: bool,
    list: Vec<Encounter>,
    new_name: String,
    confirm_delete: Option<String>,
    /// The encounter being renamed, and its new name so far.
    renaming: Option<(String, String)>,
    tracker: Option<Tracker>,
    message: Option<(bool, String)>,
}

impl EncounterTab {
    pub fn new(party_id: &str) -> EncounterTab {
        EncounterTab {
            party_id: party_id.to_string(),
            loaded: false,
            list: Vec::new(),
            new_name: String::new(),
            confirm_delete: None,
            renaming: None,
            tracker: None,
            message: None,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    fn reload(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        match runtime.block_on(db.encounters(&self.party_id)) {
            Ok(list) => self.list = list,
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    /// Read an open fight again: the party's vehicles may have changed.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        if let Some(t) = &mut self.tracker {
            t.reload(runtime, db);
        }
    }

    /// A result from the random encounter tables: open it as an encounter.
    pub fn receive(&mut self, runtime: &Runtime, db: &Db, ctx: &mut Ctx, fight: crate::encounter_tables_page::Fight) {
        let made = runtime.block_on(async {
            let mut enc = match &fight.into {
                Some(id) => db.encounter(id).await?,
                None => db.create_encounter(&self.party_id, &fight.name).await?,
            };
            if !enc.notes.trim().is_empty() {
                enc.notes.push('\n');
            }
            enc.notes.push_str(&fight.notes);
            db.save_encounter(&enc).await?;
            Ok::<_, DbError>(enc)
        });
        let mut t = match made {
            Ok(enc) => Tracker::open(runtime, db, enc),
            Err(e) => {
                self.message = Some((false, e.to_string()));
                return;
            }
        };
        let mut failed = None;
        for (kind, id, name, count) in &fight.npcs {
            match runtime.block_on(db.npc_draft(*kind, id)) {
                Ok(draft) => t.add_npcs(runtime, db, draft, name, *count),
                Err(e) => failed = Some(e.to_string()),
            }
        }
        if fight.with_party {
            let there: HashSet<&String> = t.combatants.iter().filter_map(|c| if let Source::Character(id) = &c.source { Some(id) } else { None }).collect();
            t.add_chars = ctx.members.iter().filter(|m| m.facts.is_some() && !there.contains(&m.record.id)).map(|m| m.record.id.clone()).collect();
            if !t.add_chars.is_empty() {
                t.add_characters(runtime, db, ctx);
            }
        }
        if let Some(e) = failed {
            t.say(false, format!("not everyone could be added: {e}"));
        }
        self.tracker = Some(t);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, ctx: &mut Ctx) {
        if !self.loaded {
            self.reload(runtime, db);
        }
        if let Some(t) = self.tracker.as_mut() {
            if t.show(ui, runtime, db, ctx) {
                self.tracker = None;
                self.reload(runtime, db);
            }
            return;
        }
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text.as_str());
        }
        ui.horizontal(|ui| {
            ui.label("new encounter");
            ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("name").desired_width(px(ui, 220.0)));
            if ui.button("create").clicked() {
                let name = if self.new_name.trim().is_empty() {
                    format!("encounter {}", self.list.len() + 1)
                } else {
                    self.new_name.trim().to_string()
                };
                match runtime.block_on(db.create_encounter(&self.party_id, &name)) {
                    Ok(e) => {
                        self.new_name.clear();
                        self.tracker = Some(Tracker::open(runtime, db, e));
                    }
                    Err(e) => self.message = Some((false, e.to_string())),
                }
            }
        });
        ui.separator();
        if self.list.is_empty() {
            ui.label(egui::RichText::new("no encounters yet").weak());
        }
        let mut open = None;
        let mut delete = None;
        let mut renamed = None;
        egui::Grid::new("encounter_list").num_columns(5).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
            for e in &self.list {
                if let Some((_, text)) = self.renaming.as_mut().filter(|(id, _)| *id == e.id) {
                    match rename_ui(ui, text) {
                        Some(true) => renamed = Some(Encounter { name: text.trim().to_string(), ..e.clone() }),
                        Some(false) => renamed = Some(e.clone()),
                        None => {}
                    }
                } else if ui.link(egui::RichText::new(e.name.as_str()).strong()).clicked() {
                    open = Some(e.clone());
                }
                let state = if e.ended {
                    "ended".to_string()
                } else if !e.started() {
                    "not started".to_string()
                } else if e.round == 0 {
                    "the initiator's turn".to_string()
                } else {
                    format!("round {}", e.round)
                };
                ui.label(state);
                ui.label(egui::RichText::new(e.created.as_str()).weak());
                if ui.button("rename").clicked() {
                    self.renaming = Some((e.id.clone(), e.name.clone()));
                }
                if self.confirm_delete.as_deref() == Some(e.id.as_str()) {
                    ui.horizontal(|ui| {
                        if ui.button("yes, delete").clicked() {
                            delete = Some(e.id.clone());
                        }
                        if ui.button("keep").clicked() {
                            self.confirm_delete = None;
                        }
                    });
                } else if ui.button("delete").clicked() {
                    self.confirm_delete = Some(e.id.clone());
                }
                ui.end_row();
            }
        });
        if let Some(e) = open {
            self.tracker = Some(Tracker::open(runtime, db, e));
        }
        if let Some(e) = renamed {
            self.renaming = None;
            if let Err(e) = runtime.block_on(db.save_encounter(&e)) {
                self.message = Some((false, e.to_string()));
            }
            self.reload(runtime, db);
        }
        if let Some(id) = delete {
            self.confirm_delete = None;
            if let Err(e) = runtime.block_on(db.delete_encounter(&id)) {
                self.message = Some((false, e.to_string()));
            }
            self.reload(runtime, db);
        }
    }
}

/// A box for an encounter's new name: `Some(true)` to keep it, `Some(false)`
/// to leave the old one.
fn rename_ui(ui: &mut egui::Ui, text: &mut String) -> Option<bool> {
    let mut done = None;
    ui.horizontal(|ui| {
        let id = ui.make_persistent_id("encounter_rename");
        let first = !ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
        let edit = ui.add(egui::TextEdit::singleline(text).id(id.with("text")).desired_width(px(ui, 220.0)));
        if first {
            edit.request_focus();
            ui.data_mut(|d| d.insert_temp(id, true));
        }
        let usable = !text.trim().is_empty();
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.add_enabled(usable, egui::Button::new("save")).clicked() || enter) && usable {
            done = Some(true);
        }
        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            done = Some(false);
        }
        if done.is_some() {
            ui.data_mut(|d| d.remove::<bool>(id));
        }
    });
    done
}

/// How a combatant is right now.
#[derive(Debug, Clone, Default)]
struct Live {
    hp: i64,
    max_hp: i64,
    luck: i64,
    max_luck: Option<i64>,
    injuries: Vec<String>,
    rads: Option<i64>,
    /// Characters: still in the party's list.
    missing: bool,
}

#[derive(Debug, Clone)]
struct DamageForm {
    target: Option<String>,
    amount: i64,
    dtype: usize,
    piercing: i64,
    location: Option<String>,
    last: Option<String>,
}

impl Default for DamageForm {
    fn default() -> Self {
        DamageForm { target: None, amount: 3, dtype: 0, piercing: 0, location: None, last: None }
    }
}

enum Op {
    Hp(String, i64),
    Luck(String, i64),
    AddInjury(String, String),
    RemoveInjury(String, String),
    Initiative(String, i64),
    Tie(String, i64),
    Zone(String, Option<String>),
    HitTable(String, Option<String>),
    Remove(String),
    Rename(String),
    Dying(String, bool),
    Dead(String, bool),
    Ammo(String, i64, i64),
    Damage,
    Start,
    Next,
    End,
    Reopen,
    Mode(RangeMode),
    Variable(bool, Option<String>),
    Roll(String, i64),
    ZoneDistance(String, String, i64),
    PairRange(String, String, RangeBand),
    AddZone,
    RemoveZone(String),
    Vehicle(String, VehicleOp),
    /// This one with others like it.
    Group(Vec<String>),
    Ungroup(String),
}

pub struct Tracker {
    enc: Encounter,
    combatants: Vec<Combatant>,
    ranges: Ranges,
    zones: Vec<Zone>,
    party_npcs: Vec<PartyNpc>,
    codex: Vec<NpcSummary>,
    add_chars: HashSet<String>,
    with_followers: bool,
    add_party_npc: Option<String>,
    codex_search: String,
    codex_pick: Option<usize>,
    codex_count: i64,
    /// Two to five of them act as one.
    codex_group: bool,
    after: aftermath::After,
    hazards: Option<crate::hazards_page::HazardList>,
    builder: Option<Builder>,
    expanded: HashSet<String>,
    initiator_pick: Option<String>,
    /// The encounter's new name, while it's being typed.
    renaming: Option<String>,
    /// Who's about to be removed, once that's confirmed.
    removing: Option<String>,
    dmg: DamageForm,
    zone_name: String,
    injury_pick: HashMap<String, String>,
    show_setup: bool,
    show_ranges: bool,
    message: Option<(bool, String)>,
    rng: Rng,
    // vehicles (vehicle_fight.rs)
    garage: Vec<VehicleRecord>,
    owned: Vec<fallout_db::PartyVehicle>,
    garage_find: String,
    board_find: String,
    pending: Vec<Pending>,
    drive_ap: i64,
    terrain: i64,
    terrain_big: bool,
    lost_zones: i64,
}

fn is_out(c: &Combatant, live: &Live) -> bool {
    c.dead || (!c.is_character() && live.hp <= 0)
}

impl Tracker {
    fn open(runtime: &Runtime, db: &Db, enc: Encounter) -> Tracker {
        let mut t = Tracker {
            show_setup: !enc.started(),
            enc,
            combatants: Vec::new(),
            ranges: Ranges::default(),
            zones: Vec::new(),
            party_npcs: Vec::new(),
            codex: Vec::new(),
            add_chars: HashSet::new(),
            with_followers: true,
            add_party_npc: None,
            codex_search: String::new(),
            codex_pick: None,
            codex_count: 1,
            codex_group: false,
            after: Default::default(),
            hazards: None,
            builder: None,
            expanded: HashSet::new(),
            initiator_pick: None,
            renaming: None,
            removing: None,
            dmg: DamageForm::default(),
            zone_name: String::new(),
            injury_pick: HashMap::new(),
            show_ranges: false,
            message: None,
            rng: Rng::from_time(),
            garage: runtime.block_on(db.vehicles()).unwrap_or_default(),
            owned: Vec::new(),
            garage_find: String::new(),
            board_find: String::new(),
            pending: Vec::new(),
            drive_ap: 0,
            terrain: 1,
            terrain_big: false,
            lost_zones: 0,
        };
        t.reload(runtime, db);
        t.codex = runtime.block_on(db.list_npcs()).unwrap_or_default();
        t.codex.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        t
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn reload(&mut self, runtime: &Runtime, db: &Db) {
        let r = runtime.block_on(async {
            Ok::<_, DbError>((
                db.encounter(&self.enc.id).await?,
                db.combatants(&self.enc.id).await?,
                db.ranges(&self.enc.id).await?,
                db.zones(&self.enc.id).await?,
                db.party_npcs(&self.enc.party_id).await?,
                db.party_vehicles(&self.enc.party_id).await?,
            ))
        });
        match r {
            Ok((enc, combatants, ranges, zones, party_npcs, owned)) => {
                self.owned = owned;
                self.enc = enc;
                self.combatants = combatants;
                self.ranges = ranges;
                self.zones = zones;
                self.party_npcs = party_npcs;
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn combatant(&self, id: &str) -> Option<&Combatant> {
        self.combatants.iter().find(|c| c.id == id)
    }

    fn member<'m>(ctx: &'m Ctx, c: &Combatant) -> Option<&'m Member> {
        match &c.source {
            Source::Character(id) => ctx.members.iter().find(|m| &m.record.id == id),
            _ => None,
        }
    }

    fn party_npc(&self, c: &Combatant) -> Option<&PartyNpc> {
        match &c.source {
            Source::PartyNpc(id) => self.party_npcs.iter().find(|n| &n.id == id),
            _ => None,
        }
    }

    /// The NPC stat block behind a combatant (party NPC or fight NPC).
    fn draft<'s>(&'s self, c: &'s Combatant) -> Option<&'s NpcDraft> {
        match &c.source {
            Source::PartyNpc(_) => self.party_npc(c).map(|n| &n.draft),
            Source::Npc => c.draft.as_ref(),
            Source::Character(_) | Source::Vehicle => None,
        }
    }

    fn live(&self, c: &Combatant, ctx: &Ctx) -> Live {
        match &c.source {
            Source::Character(_) => match Self::member(ctx, c) {
                Some(m) => {
                    let (max_hp, max_luck) = m
                        .facts
                        .as_ref()
                        .map(|f| {
                            let s = derive(&effective_facts(f));
                            (s.max_health as i64, Some(s.max_luck_points as i64))
                        })
                        .unwrap_or((m.record.current_health, None));
                    let mut injuries = Vec::new();
                    for (i, n) in m.record.injuries.iter().enumerate() {
                        for _ in 0..*n {
                            injuries.push(INJURY_SLOT_NAMES[i].to_string());
                        }
                    }
                    Live {
                        hp: m.record.current_health,
                        max_hp,
                        luck: m.record.luck_points,
                        max_luck,
                        injuries,
                        rads: Some(m.record.rad_points),
                        missing: false,
                    }
                }
                None => Live { missing: true, ..Default::default() },
            },
            Source::PartyNpc(_) => match self.party_npc(c) {
                Some(n) => Live {
                    hp: n.current_health,
                    max_hp: n.max_health(),
                    luck: n.luck_points,
                    max_luck: None,
                    injuries: n.injuries.clone(),
                    rads: None,
                    missing: false,
                },
                None => Live { missing: true, ..Default::default() },
            },
            Source::Npc | Source::Vehicle => Live {
                hp: c.current_health,
                max_hp: c.max_health,
                luck: c.luck_points,
                max_luck: None,
                injuries: c.injuries.clone(),
                rads: None,
                missing: false,
            },
        }
    }

    /// "S:5 P:6 E:4 C:7 I:5 A:8 L:5"; a creature's body and mind.
    fn attributes(&self, c: &Combatant, ctx: &Ctx) -> Option<String> {
        let special = |of: &dyn Fn(usize) -> i64| ["S", "P", "E", "C", "I", "A", "L"].iter().enumerate().map(|(i, a)| format!("{a}:{}", of(i))).collect::<Vec<_>>().join(" ");
        if let Some(m) = Self::member(ctx, c) {
            let eff = effective_facts(m.facts.as_ref()?);
            return Some(special(&|i| i64::from(eff.special[Attribute::ALL[i]])));
        }
        let d = self.draft(c)?;
        Some(match d.kind {
            fallout_db::NpcKind::Creature => format!("body:{} mind:{}", d.body, d.mind),
            _ => special(&|i| d.special[i]),
        })
    }

    fn hit_table(&self, c: &Combatant, ctx: &Ctx) -> HitTable {
        if let Some(t) = c.hit_table.as_deref().and_then(|n| HitTable::ALL.into_iter().find(|t| t.name() == n)) {
            return t;
        }
        if let Some(m) = Self::member(ctx, c) {
            if let Some(f) = &m.facts {
                if Limb::active_for(f.kind()).contains(&Limb::Optics) {
                    return HitTable::MisterHandy;
                }
            }
            return HitTable::Human;
        }
        match self.draft(c) {
            Some(d) => {
                let abilities: Vec<String> = d.abilities.iter().filter_map(|a| a.name.clone()).collect();
                HitTable::guess(&d.keywords, &abilities, d.is_creature())
            }
            None => HitTable::Human,
        }
    }

    /// Damage resistance at a location: (value, immune).
    fn resistance(&self, c: &Combatant, ctx: &Ctx, dtype: &str, location: &str) -> (i64, bool) {
        if let Some(m) = Self::member(ctx, c) {
            let Some(f) = &m.facts else { return (0, false) };
            let d = defenses(f, &m.worn);
            let core_immune = fallout_core::derived::IMMUNE;
            if dtype == "Poi" {
                return (d.poison as i64, d.poison >= core_immune);
            }
            let limb = Limb::active_for(f.kind()).into_iter().find(|l| l.name() == location);
            let r = limb.and_then(|l| d.limbs.get(&l).copied()).unwrap_or_default();
            let v = match dtype {
                "En" => r.energy,
                "Rad" => r.radiation,
                _ => r.physical,
            };
            return (v as i64, v >= core_immune);
        }
        if let Some(d) = &c.driven {
            return d.resistance(location, dtype);
        }
        let Some(d) = self.draft(c) else { return (0, false) };
        let loc = NPC_LOCATIONS.iter().position(|l| *l == location);
        let by_loc = |arr: &[Option<i64>; 6]| loc.and_then(|i| arr[i]);
        let v = match dtype {
            "En" => by_loc(&d.enrg_loc).or(d.enrg_dr),
            "Rad" => by_loc(&d.rads_loc).or(d.rads_dr),
            "Poi" => d.pois_dr,
            _ => by_loc(&d.phys_loc).or(d.phys_dr),
        }
        .unwrap_or(0);
        // a dog's armor
        let (physical, energy) = self.party_npc(c).map(|n| n.armor_at(location)).unwrap_or_default();
        let v = if v >= IMMUNE {
            v
        } else {
            v + match dtype {
                "En" => energy,
                "Rad" | "Poi" => 0,
                _ => physical,
            }
        };
        (v, v >= IMMUNE)
    }

    /// Order of leaders (who take turns), and everyone with followers.
    fn leaders(&self) -> Vec<String> {
        let order = turn_order(&self.combatants);
        order
            .into_iter()
            .filter(|id| {
                let c = self.combatant(id).expect("in the list");
                !c.follows.as_deref().is_some_and(|f| self.combatant(f).is_some() && f != c.id)
            })
            .collect()
    }

    fn first_in(&self, ctx: &Ctx, ids: &[String]) -> Option<String> {
        // a group goes on as long as one of them stands
        ids.iter()
            .find(|id| self.combatant(id).is_some_and(|c| !c.is_vehicle() && (!is_out(c, &self.live(c, ctx)) || !self.standing(c, ctx).is_empty())))
            .cloned()
    }

    /// Returns true when the page should go back to the list.
    fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, ctx: &mut Ctx) -> bool {
        if let Some(b) = self.builder.as_mut() {
            if let BuilderAction::Close(_) = b.show(ui, runtime, db) {
                let result = b.result.take();
                self.builder = None;
                if let Some(draft) = result {
                    let name = draft.name.trim().to_string();
                    self.add_npcs(runtime, db, draft, &name, 1);
                }
            }
            return false;
        }
        let mut ops: Vec<Op> = Vec::new();
        let mut back = false;
        self.header_ui(ui, ctx, &mut ops, &mut back);
        // one status line, always there, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => {
                ui.add(egui::Label::new(egui::RichText::new(text.as_str()).color(if *ok { OK } else { WARN })).truncate())
                    .on_hover_text(text.as_str());
            }
            None => {
                ui.label(" ");
            }
        }
        ui.separator();
        let height = (ui.available_height() - px(ui, 6.0)).max(px(ui, 200.0));
        let left_w = (ui.available_width() * 0.45).max(px(ui, 420.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(left_w, height));
                ui.set_max_width(left_w);
                egui::ScrollArea::vertical().id_salt("enc_left").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((left_w - px(ui, 14.0)).max(px(ui, 100.0)));
                    egui::CollapsingHeader::new(header(ui, "ADD TO THE FIGHT"))
                        .id_salt("enc_setup")
                        .open(Some(self.show_setup))
                        .show(ui, |ui| self.setup_ui(ui, runtime, db, ctx));
                    if ui.small_button(if self.show_setup { "hide adding" } else { "add combatants" }).clicked() {
                        self.show_setup = !self.show_setup;
                    }
                    egui::CollapsingHeader::new(header(ui, "RANGE"))
                        .id_salt("enc_ranges")
                        .open(Some(self.show_ranges))
                        .show(ui, |ui| self.ranges_ui(ui, &mut ops));
                    if ui.small_button(if self.show_ranges { "hide range" } else { "set range" }).clicked() {
                        self.show_ranges = !self.show_ranges;
                    }
                    self.notes_ui(ui, runtime, db);
                    ui.add_space(px(ui, 4.0));
                    self.order_ui(ui, ctx, &mut ops);
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width().max(px(ui, 200.0)), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let w = ui.available_width();
                    if self.after.open {
                        egui::ScrollArea::vertical().id_salt("enc_after").auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width((w - px(ui, 14.0)).max(px(ui, 100.0)));
                            self.after_ui(ui, height, runtime, db, ctx);
                        });
                        return;
                    }
                    egui::ScrollArea::vertical().id_salt("enc_right").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width((w - px(ui, 14.0)).max(px(ui, 100.0)));
                        self.damage_ui(ui, ctx, &mut ops);
                        ui.add_space(px(ui, 6.0));
                        self.turn_ui(ui, ctx, &mut ops);
                    });
                },
            );
        });
        self.apply(ops, runtime, db, ctx);
        back
    }

    fn header_ui(&mut self, ui: &mut egui::Ui, _ctx: &mut Ctx, ops: &mut Vec<Op>, back: &mut bool) {
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< encounters")).clicked() {
                *back = true;
            }
            if let Some(text) = self.renaming.as_mut() {
                match rename_ui(ui, text) {
                    Some(true) => ops.push(Op::Rename(self.renaming.take().unwrap_or_default())),
                    Some(false) => self.renaming = None,
                    None => {}
                }
            } else {
                ui.label(egui::RichText::new(self.enc.name.as_str()).heading());
                if ui.small_button("rename").clicked() {
                    self.renaming = Some(self.enc.name.clone());
                }
            }
            ui.separator();
            if self.enc.ended {
                ui.label("ended");
                if ui.small_button("reopen").clicked() {
                    ops.push(Op::Reopen);
                }
            } else if !self.enc.started() {
                ui.label("who started it?");
                let current = self
                    .initiator_pick
                    .as_deref()
                    .and_then(|id| self.combatant(id))
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "nobody (straight to round 1)".into());
                egui::ComboBox::from_id_salt("enc_initiator").selected_text(current).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.initiator_pick, None, "nobody (straight to round 1)");
                    for c in self.combatants.iter().filter(|c| !c.is_vehicle()) {
                        ui.selectable_value(&mut self.initiator_pick, Some(c.id.clone()), c.name.as_str());
                    }
                });
                let mut variable = self.enc.variable_initiative;
                if ui
                    .checkbox(&mut variable, "variable initiative")
                    .on_hover_text(
                        "GM's toolkit: at the start everyone rolls combat dice equal to their Initiative; highest goes first. \
                         A player character beats an NPC on the same total.",
                    )
                    .changed()
                {
                    ops.push(Op::Variable(variable, self.enc.advantage.clone()));
                }
                if variable {
                    let label = match self.enc.advantage.as_deref() {
                        Some("party") => "the party has the advantage",
                        Some("enemies") => "the enemies have the advantage",
                        _ => "no advantage",
                    };
                    egui::ComboBox::from_id_salt("enc_advantage").selected_text(label).show_ui(ui, |ui| {
                        for (v, l) in [(None, "no advantage"), (Some("party"), "the party has the advantage"), (Some("enemies"), "the enemies have the advantage")] {
                            if ui.selectable_label(self.enc.advantage.as_deref() == v, l).on_hover_text("a significant advantage, such as an ambush: +1 per Effect rolled").clicked() {
                                ops.push(Op::Variable(true, v.map(String::from)));
                            }
                        }
                    });
                }
                if ui.add_enabled(!self.combatants.is_empty(), egui::Button::new("start combat")).clicked() {
                    ops.push(Op::Start);
                }
            } else {
                let round = if self.enc.round == 0 { "initiator's turn".to_string() } else { format!("round {}", self.enc.round) };
                ui.label(egui::RichText::new(round).strong());
                if ui.button("next turn >").clicked() {
                    ops.push(Op::Next);
                }
                if ui.button("end encounter").clicked() {
                    ops.push(Op::End);
                }
            }
            if ui.selectable_label(self.after.open, "after the fight").on_hover_text("XP for the NPCs, and what's on the bodies").clicked() {
                self.after.open = !self.after.open;
            }
        });
    }

    fn notes_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        egui::CollapsingHeader::new(header(ui, "NOTES")).id_salt("enc_notes").default_open(!self.enc.notes.trim().is_empty()).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut self.enc.notes).id_salt("enc_notes_text").desired_rows(2).desired_width(f32::INFINITY);
            if ui.add(edit).changed() {
                if let Err(e) = runtime.block_on(db.save_encounter(&self.enc)) {
                    self.say(false, e.to_string());
                }
            }
        });
    }

    fn setup_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, ctx: &mut Ctx) {
        // party characters
        let in_fight: HashSet<String> = self
            .combatants
            .iter()
            .filter_map(|c| match &c.source {
                Source::Character(id) | Source::PartyNpc(id) => Some(id.clone()),
                Source::Npc | Source::Vehicle => None,
            })
            .collect();
        ui.label(egui::RichText::new("party characters").strong());
        let free: Vec<(String, String)> = ctx
            .members
            .iter()
            .filter(|m| m.facts.is_some() && !in_fight.contains(&m.record.id))
            .map(|m| (m.record.id.clone(), m.record.name.clone()))
            .collect();
        if free.is_empty() {
            ui.label(egui::RichText::new("all of the party's characters are in").weak());
        } else {
            ui.horizontal_wrapped(|ui| {
                for (id, name) in &free {
                    let mut on = self.add_chars.contains(id);
                    if ui.checkbox(&mut on, name.as_str()).changed() {
                        if on {
                            self.add_chars.insert(id.clone());
                        } else {
                            self.add_chars.remove(id);
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button("all").clicked() {
                    self.add_chars = free.iter().map(|(id, _)| id.clone()).collect();
                }
                ui.checkbox(&mut self.with_followers, "with their companion and allies");
                if ui.add_enabled(!self.add_chars.is_empty(), egui::Button::new("add characters")).clicked() {
                    self.add_characters(runtime, db, ctx);
                }
            });
        }
        // party NPCs
        let free_npcs: Vec<PartyNpc> = self.party_npcs.iter().filter(|n| !in_fight.contains(&n.id)).cloned().collect();
        let mut add_npc = None;
        if !free_npcs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("party NPCs").strong());
                let label = self
                    .add_party_npc
                    .as_deref()
                    .and_then(|id| free_npcs.iter().find(|n| n.id == id))
                    .map(|n| n.name().to_string())
                    .unwrap_or_else(|| "pick".into());
                egui::ComboBox::from_id_salt("enc_party_npc").selected_text(label).show_ui(ui, |ui| {
                    for n in &free_npcs {
                        ui.selectable_value(&mut self.add_party_npc, Some(n.id.clone()), format!("{} ({})", n.name(), n.role.label()));
                    }
                });
                if ui.add_enabled(self.add_party_npc.is_some(), egui::Button::new("add")).clicked() {
                    add_npc = self.add_party_npc.take();
                }
            });
        }
        if let Some(id) = add_npc {
            self.add_party_npcs(runtime, db, &[id]);
        }
        // codex NPCs
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("from the codex").strong());
            ui.add(egui::TextEdit::singleline(&mut self.codex_search).hint_text("search").desired_width(px(ui, 120.0)));
            let search = self.codex_search.trim().to_lowercase();
            let picked = self.codex_pick.and_then(|i| self.codex.get(i)).map(|s| format!("{} (lvl {})", s.name, s.level));
            egui::ComboBox::from_id_salt("enc_codex")
                .selected_text(picked.unwrap_or_else(|| "pick an NPC".into()))
                .width(px(ui, 220.0))
                .height(px(ui, 400.0))
                .show_ui(ui, |ui| {
                    for (i, s) in self.codex.iter().enumerate() {
                        if !search.is_empty() && !s.matches(&search) {
                            continue;
                        }
                        let label = format!("{}  ({} {}, {})", s.name, s.level, s.rank, s.sourcebook);
                        if ui.selectable_label(self.codex_pick == Some(i), label).clicked() {
                            self.codex_pick = Some(i);
                        }
                    }
                });
            ui.label("x");
            ui.add(egui::DragValue::new(&mut self.codex_count).range(1..=20));
            if self.codex_count > 1 {
                ui.checkbox(&mut self.codex_group, "grouped").on_hover_text("they act as one, five at most in a group (core rulebook p. 335)");
            }
            if ui.add_enabled(self.codex_pick.is_some(), egui::Button::new("add")).clicked() {
                if let Some(s) = self.codex_pick.and_then(|i| self.codex.get(i)).cloned() {
                    match runtime.block_on(db.npc_draft(s.kind, &s.id)) {
                        Ok(d) => {
                            let before: HashSet<String> = self.combatants.iter().map(|c| c.id.clone()).collect();
                            self.add_npcs(runtime, db, d, &s.name, self.codex_count);
                            if self.codex_group && self.codex_count > 1 {
                                let new: Vec<String> = self.combatants.iter().map(|c| c.id.clone()).filter(|id| !before.contains(id)).collect();
                                for ids in new.chunks(aftermath::GROUP) {
                                    if let Err(e) = self.group(runtime, db, ids) {
                                        self.say(false, e.to_string());
                                    }
                                }
                            }
                        }
                        Err(e) => self.say(false, e.to_string()),
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("a new NPC for this fight").strong());
            for (kind, label) in [(NpcKind::Creature, "new creature"), (NpcKind::Character, "new character")] {
                if ui.button(label).on_hover_text("build it in the NPC builder; it's kept with this encounter, not the codex").clicked() {
                    let mut b = Builder::new(runtime, db, NpcDraft::new(kind), format!("{label} for {}", self.enc.name));
                    b.detached = true;
                    self.builder = Some(b);
                }
            }
        });
        self.add_vehicle_ui(ui, runtime, db);
        let xp: i64 = self.combatants.iter().filter_map(|c| c.draft.as_ref()?.xp).sum();
        if xp > 0 {
            let party = crate::encounter_tables_page::party_size(ctx.members);
            ui.weak(format!("the NPCs so far: {}", crate::encounter_tables_page::difficulty_text(xp, party)));
        }
    }

    /// Someone joining a fight already under way with variable initiative
    /// rolls too.
    fn roll_newcomers(&mut self, runtime: &Runtime, db: &Db) {
        if self.enc.variable_initiative && self.enc.started() {
            if let Err(e) = self.roll_initiative(runtime, db, false) {
                self.say(false, e.to_string());
            }
        }
    }

    fn add_characters(&mut self, runtime: &Runtime, db: &Db, ctx: &mut Ctx) {
        let ids: Vec<String> = self.add_chars.drain().collect();
        let mut followers = Vec::new();
        let mut added = Vec::new();
        for id in &ids {
            let Some(m) = ctx.members.iter().find(|m| &m.record.id == id) else { continue };
            let Some(f) = &m.facts else { continue };
            let init = derive(&effective_facts(f)).initiative as i64;
            let c = Combatant::for_character(&self.enc.id, id, &m.record.name, init);
            if let Err(e) = runtime.block_on(db.save_combatant(&c)) {
                return self.say(false, e.to_string());
            }
            added.push(m.record.name.clone());
            if self.with_followers {
                followers.extend(
                    self.party_npcs
                        .iter()
                        .filter(|n| n.owner_id.as_deref() == Some(id.as_str()) && n.role != NpcRole::Npc)
                        .map(|n| n.id.clone()),
                );
            }
        }
        self.reload(runtime, db);
        if !followers.is_empty() {
            self.add_party_npcs(runtime, db, &followers);
        }
        self.roll_newcomers(runtime, db);
        self.say(true, format!("added {}", added.join(", ")));
    }

    fn add_party_npcs(&mut self, runtime: &Runtime, db: &Db, ids: &[String]) {
        for id in ids {
            let Some(n) = self.party_npcs.iter().find(|n| &n.id == id).cloned() else { continue };
            let owner = n.owner_id.as_deref().and_then(|o| {
                self.combatants.iter().find(|c| matches!(&c.source, Source::Character(x) if x == o))
            });
            let mut c = Combatant::for_party_npc(&self.enc.id, &n.id, n.name(), n.draft.initiative.unwrap_or(0));
            if n.role != NpcRole::Npc {
                if let Some(o) = owner {
                    c.follows = Some(o.id.clone());
                    c.initiative = o.initiative;
                    c.zone = o.zone.clone();
                    c.roll = o.roll;
                }
            }
            if let Err(e) = runtime.block_on(db.save_combatant(&c)) {
                return self.say(false, e.to_string());
            }
        }
        self.reload(runtime, db);
        self.roll_newcomers(runtime, db);
    }

    /// Add `count` copies of an NPC, numbered when there's more than one
    /// (carrying on from any already in the fight).
    fn add_npcs(&mut self, runtime: &Runtime, db: &Db, draft: NpcDraft, name: &str, count: i64) {
        let name = if name.trim().is_empty() { "NPC".to_string() } else { name.trim().to_string() };
        let existing = self
            .combatants
            .iter()
            .filter(|c| c.name == name || c.name.strip_prefix(&name).is_some_and(|r| r.trim().parse::<i64>().is_ok()))
            .count() as i64;
        let numbered = count > 1 || existing > 0;
        for k in 0..count {
            let label = if numbered { format!("{name} {}", existing + k + 1) } else { name.clone() };
            let mut d = draft.clone();
            d.name = label.clone();
            let c = Combatant::for_npc(&self.enc.id, d, &label);
            if let Err(e) = runtime.block_on(db.save_combatant(&c)) {
                return self.say(false, e.to_string());
            }
        }
        self.reload(runtime, db);
        self.roll_newcomers(runtime, db);
        self.say(true, format!("added {count} x {name}"));
    }

    fn order_ui(&mut self, ui: &mut egui::Ui, ctx: &mut Ctx, ops: &mut Vec<Op>) {
        ui.label(header(ui, "TURN ORDER"));
        if self.combatants.is_empty() {
            ui.label(egui::RichText::new("nobody in the fight yet").weak());
            return;
        }
        let order = turn_order(&self.combatants);
        let tie_groups = ties(&self.combatants);
        for id in &order {
            let Some(c) = self.combatant(id).cloned() else { continue };
            let live = self.live(&c, ctx);
            let follower = c.follows.as_deref().is_some_and(|f| self.combatant(f).is_some());
            let current = self.enc.current.as_deref() == Some(id.as_str())
                || (follower && self.enc.current.as_deref() == c.follows.as_deref());
            let mut frame = egui::Frame::group(ui.style()).fill(if current {
                ui.visuals().selection.bg_fill.gamma_multiply(0.35)
            } else {
                egui::Color32::TRANSPARENT
            });
            // the party's side (characters and party NPCs) gets a heavy border
            let party_side = self.party_side(&c);
            if party_side {
                frame = frame.stroke(egui::Stroke::new(px(ui, 2.5), ui.visuals().selection.stroke.color));
            }
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                if c.is_vehicle() {
                    self.vehicle_card(ui, &c, ops);
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    if follower {
                        ui.add_space(px(ui, 18.0));
                        ui.label(egui::RichText::new(if c.grouped { "group" } else { "with" }).weak());
                    } else {
                        ui.label(if current { ">" } else { " " });
                        match c.roll {
                            Some(rolled) => {
                                let mut v = rolled;
                                if ui
                                    .add(egui::DragValue::new(&mut v).range(0..=80))
                                    .on_hover_text(format!(
                                        "variable initiative: rolled {}CD (Initiative {}); a player may choose a lower total",
                                        c.initiative, c.initiative
                                    ))
                                    .changed()
                                {
                                    ops.push(Op::Roll(c.id.clone(), v));
                                }
                            }
                            None => {
                                let mut init = c.initiative;
                                if ui.add(egui::DragValue::new(&mut init).range(0..=40)).on_hover_text("initiative").changed() {
                                    ops.push(Op::Initiative(c.id.clone(), init));
                                }
                            }
                        }
                    }
                    let mut name = egui::RichText::new(c.name.as_str()).strong();
                    if is_out(&c, &live) || c.dead {
                        name = name.strikethrough();
                    }
                    let open = self.expanded.contains(&c.id);
                    if ui.selectable_label(open, name).on_hover_text("show / hide combat stats").clicked() {
                        if open {
                            self.expanded.remove(&c.id);
                        } else {
                            self.expanded.insert(c.id.clone());
                        }
                    }
                    if let Some(g) = tie_groups.iter().find(|g| g.contains(&c.id)) {
                        let pos = g.iter().position(|x| x == &c.id).unwrap_or(0);
                        ui.label(egui::RichText::new("tie").color(WARN)).on_hover_text(if c.roll.is_some() {
                            "same total on the same side: they choose their order"
                        } else {
                            "same initiative: the GM decides who goes first"
                        });
                        if ui.add_enabled(pos > 0, egui::Button::new("^").small()).clicked() {
                            ops.push(Op::Tie(c.id.clone(), -1));
                        }
                        if ui.add_enabled(pos + 1 < g.len(), egui::Button::new("v").small()).clicked() {
                            ops.push(Op::Tie(c.id.clone(), 1));
                        }
                    }
                    if live.missing {
                        ui.colored_label(WARN, "(not in the party any more)");
                    }
                    if c.dead {
                        ui.colored_label(WARN, "dead");
                    } else if c.dying {
                        ui.colored_label(WARN, "dying");
                    } else if live.hp <= 0 && !live.missing {
                        ui.colored_label(WARN, "defeated");
                    }
                    if let Some(text) = self.aboard_text(&c.id) {
                        ui.weak(text);
                    }
                    self.remove_ui(ui, &c.id, ops);
                });
                // attributes, for ties
                if let Some(text) = self.attributes(&c, ctx) {
                    ui.weak(text);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("HP");
                    if ui.small_button("-").clicked() {
                        ops.push(Op::Hp(c.id.clone(), -1));
                    }
                    let hp = egui::RichText::new(format!("{}/{}", live.hp, live.max_hp)).strong();
                    ui.label(if live.hp <= 0 { hp.color(WARN) } else { hp });
                    if ui.small_button("+").clicked() {
                        ops.push(Op::Hp(c.id.clone(), 1));
                    }
                    ui.label("luck");
                    if ui.small_button("-").clicked() {
                        ops.push(Op::Luck(c.id.clone(), -1));
                    }
                    ui.label(egui::RichText::new(match live.max_luck {
                        Some(m) => format!("{}/{m}", live.luck),
                        None => live.luck.to_string(),
                    }));
                    if ui.small_button("+").clicked() {
                        ops.push(Op::Luck(c.id.clone(), 1));
                    }
                    if let Some(r) = live.rads {
                        if r > 0 {
                            ui.label(egui::RichText::new(format!("rads {r}")).weak());
                        }
                    }
                    // aboard a vehicle, they're where it is
                    if self.vehicle_of(&c.id).is_none() {
                        self.zone_ui(ui, &c, ops);
                    }
                });
                // injuries
                ui.horizontal_wrapped(|ui| {
                    ui.label("injuries");
                    for inj in &live.injuries {
                        if ui
                            .small_button(format!("{inj} x"))
                            .on_hover_text(format!("{}\n(click once treated)", InjuryKind::of(inj).effect()))
                            .clicked()
                        {
                            ops.push(Op::RemoveInjury(c.id.clone(), inj.clone()));
                        }
                    }
                    let table = self.hit_table(&c, ctx);
                    let locations: Vec<&str> = if c.is_character() {
                        INJURY_SLOT_NAMES.to_vec()
                    } else {
                        table.locations()
                    };
                    let pick = self.injury_pick.entry(c.id.clone()).or_insert_with(|| locations[0].to_string());
                    if !locations.contains(&pick.as_str()) {
                        *pick = locations[0].to_string();
                    }
                    egui::ComboBox::from_id_salt(("enc_inj", &c.id)).selected_text(pick.as_str()).width(px(ui, 120.0)).show_ui(ui, |ui| {
                        for l in &locations {
                            ui.selectable_value(pick, l.to_string(), *l);
                        }
                    });
                    if ui.small_button("add").clicked() {
                        ops.push(Op::AddInjury(c.id.clone(), pick.clone()));
                    }
                });
                if self.expanded.contains(&c.id) {
                    ui.separator();
                    self.stats_ui(ui, &c, ctx);
                    ui.horizontal_wrapped(|ui| {
                        if !c.is_character() {
                            ui.label("hit locations");
                            let current = self.hit_table(&c, ctx);
                            egui::ComboBox::from_id_salt(("enc_table", &c.id)).selected_text(current.name()).show_ui(ui, |ui| {
                                for t in HitTable::ALL {
                                    if ui.selectable_label(t == current, t.name()).clicked() {
                                        ops.push(Op::HitTable(c.id.clone(), Some(t.name().to_string())));
                                    }
                                }
                            });
                        }
                        if c.is_character() {
                            if c.dying {
                                if ui.small_button("stable (no longer dying)").clicked() {
                                    ops.push(Op::Dying(c.id.clone(), false));
                                }
                            } else if ui.small_button("dying").clicked() {
                                ops.push(Op::Dying(c.id.clone(), true));
                            }
                        }
                        if c.dead {
                            if ui.small_button("not dead").clicked() {
                                ops.push(Op::Dead(c.id.clone(), false));
                            }
                        } else if ui.small_button("dead").clicked() {
                            ops.push(Op::Dead(c.id.clone(), true));
                        }
                        if self.in_group(&c.id) {
                            if ui.small_button("split the group").on_hover_text("everyone in it acts alone again").clicked() {
                                ops.push(Op::Ungroup(c.id.clone()));
                            }
                        } else if !follower && !c.dead {
                            let others = self.alike(&c, ctx);
                            let n = others.len().min(aftermath::GROUP - 1);
                            if n > 0 && ui.small_button(format!("group with {n} like it")).on_hover_text("they act as one (core rulebook p. 335)").clicked() {
                                ops.push(Op::Group(std::iter::once(c.id.clone()).chain(others.into_iter().take(n)).collect()));
                            }
                        }
                    });
                }
            });
        }
    }

    /// Takes someone out of the fight, after asking (7.3.2).
    fn remove_ui(&mut self, ui: &mut egui::Ui, id: &str, ops: &mut Vec<Op>) {
        if self.removing.as_deref() != Some(id) {
            if ui.small_button("remove").on_hover_text("take them out of the fight").clicked() {
                self.removing = Some(id.to_string());
            }
            return;
        }
        ui.colored_label(WARN, "remove?");
        if ui.small_button("yes").clicked() {
            self.removing = None;
            ops.push(Op::Remove(id.to_string()));
        }
        if ui.small_button("no").clicked() {
            self.removing = None;
        }
    }

    /// Which zone someone or something is in, when zones are used.
    fn zone_ui(&self, ui: &mut egui::Ui, c: &Combatant, ops: &mut Vec<Op>) {
        if self.enc.range_mode != RangeMode::Zones || self.zones.is_empty() {
            return;
        }
        let zone = c.zone.as_deref().and_then(|z| self.zones.iter().find(|x| x.id == z)).map(|z| z.name.clone());
        let mut pick = c.zone.clone();
        egui::ComboBox::from_id_salt(("enc_zone", &c.id))
            .selected_text(zone.unwrap_or_else(|| "zone?".into()))
            .width(px(ui, 110.0))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, None, "no zone");
                for z in &self.zones {
                    ui.selectable_value(&mut pick, Some(z.id.clone()), z.name.as_str());
                }
            });
        if pick != c.zone {
            ops.push(Op::Zone(c.id.clone(), pick));
        }
    }

    fn stats_ui(&self, ui: &mut egui::Ui, c: &Combatant, ctx: &Ctx) {
        if let Some(m) = Self::member(ctx, c) {
            if let Some(f) = &m.facts {
                combat_panel(ui, m, f);
                if let Some(plan) = &m.plan {
                    weapons_table(ui, &format!("enc_{}", c.id), &m.record.weapons, f, plan, ctx.details, ctx.names, &[], None);
                }
            }
            return;
        }
        if let Some(d) = self.draft(c) {
            let book = match c.source {
                Source::PartyNpc(_) => "party NPC",
                _ => "in this fight",
            };
            match self.party_npc(c) {
                Some(n) => block_ui(ui, &n.dressed().to_block(book)),
                None => block_ui(ui, &d.to_block(book)),
            }
        }
    }

    /// (name, ideal range) of each ranged weapon / attack.
    fn ranged_weapons(&self, c: &Combatant, ctx: &Ctx) -> Vec<(String, RangeBand)> {
        if let Some(m) = Self::member(ctx, c) {
            return m
                .record
                .weapons
                .iter()
                .filter_map(|w| {
                    let d = ctx.details.weapons.get(&w.weapon_id)?;
                    let band = RangeBand::parse(&d.range)?;
                    if d.skill_id == 8 || d.skill_id == 17 {
                        return None;
                    }
                    Some((d.name.clone(), band))
                })
                .collect();
        }
        self.draft(c)
            .map(|d| {
                d.attacks
                    .iter()
                    .filter_map(|a| Some((a.name.clone(), RangeBand::parse(a.range.as_deref()?)?)))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn turn_ui(&mut self, ui: &mut egui::Ui, ctx: &mut Ctx, ops: &mut Vec<Op>) {
        let Some(id) = self.enc.current.clone() else {
            ui.label(header(ui, "WHOSE TURN"));
            ui.label(
                egui::RichText::new(if self.enc.ended {
                    "this encounter has ended"
                } else {
                    "add combatants, pick who started the fight, and start combat"
                })
                .weak(),
            );
            return;
        };
        let Some(c) = self.combatant(&id).cloned() else {
            ui.label("whoever's turn it was has left the fight: next turn");
            return;
        };
        let live = self.live(&c, ctx);
        ui.label(header(ui, &format!("{}'S TURN", c.name.to_uppercase())));
        if self.enc.round == 0 {
            ui.label(egui::RichText::new("they started the fight: one turn before round 1").weak());
        }
        ui.label(
            egui::RichText::new("one minor action and one major action; AP buys more").weak(),
        );
        if c.dying && !c.dead {
            let (difficulty, comp) = dying_test(live.injuries.len() as i64);
            ui.colored_label(
                WARN,
                format!(
                    "dying: unconscious, no actions. Start of turn: END + Survival, difficulty {difficulty}, complication {comp}-20. \
                     Pass: still alive (still dying). Fail: dies."
                ),
            );
            ui.horizontal(|ui| {
                if ui.button("passed").clicked() {
                    self.say(true, format!("{} holds on", c.name));
                }
                if ui.button("failed: dies").clicked() {
                    ops.push(Op::Dead(c.id.clone(), true));
                }
            });
        }
        self.group_ui(ui, &self.standing(&c, ctx));
        self.aboard_ui(ui, &c, ctx, ops);
        // the character's options (3.1.2)
        if let Some(m) = Self::member(ctx, &c) {
            if let (Some(facts), Some(plan)) = (&m.facts, &m.plan) {
                crate::options_panel::show(
                    ui,
                    &crate::options_panel::Who {
                        record: &m.record,
                        facts,
                        plan,
                        perks: ctx.perks,
                        traits: ctx.traits,
                        details: ctx.details,
                        names: ctx.names,
                        party_ap: Some(ctx.party_ap),
                        dying: c.dying,
                        in_combat: true,
                    },
                );
            }
        }
        // ammo (characters)
        if let Some(m) = Self::member(ctx, &c) {
            let rows: Vec<(String, i64, String, u32, i64)> = m
                .record
                .weapons
                .iter()
                .filter_map(|w| {
                    let d = ctx.details.weapons.get(&w.weapon_id)?;
                    let ammo = ctx.details.weapon_ammo(w)?.loaded;
                    let qty = m.record.ammo.iter().find(|(id, _)| *id == ammo).map(|(_, q)| *q).unwrap_or(0);
                    let name = ctx.names.ammo.get(&ammo).cloned().unwrap_or_else(|| format!("ammo {ammo}"));
                    Some((d.name.clone(), ammo, name, qty, d.rate))
                })
                .collect();
            if !rows.is_empty() {
                ui.label(egui::RichText::new("ammo").strong());
                egui::Grid::new(("enc_ammo", &c.id)).num_columns(2).spacing([px(ui, 8.0), px(ui, 2.0)]).show(ui, |ui| {
                    for (weapon, ammo, name, qty, rate) in rows {
                        ui.horizontal(|ui| {
                            if ui.small_button("-1").on_hover_text("one shot").clicked() {
                                ops.push(Op::Ammo(c.id.clone(), ammo, -1));
                            }
                            if rate > 0 && ui.small_button(format!("-{}", rate + 1)).on_hover_text("a shot plus the whole fire rate").clicked() {
                                ops.push(Op::Ammo(c.id.clone(), ammo, -(rate + 1)));
                            }
                            if ui.small_button("+1").clicked() {
                                ops.push(Op::Ammo(c.id.clone(), ammo, 1));
                            }
                        });
                        // thrown weapons are their own ammo
                        ui.label(if name == weapon { format!("{weapon}: {qty}") } else { format!("{weapon} ({name}: {qty})") });
                        ui.end_row();
                    }
                });
            }
        }
        // ranges to everyone else
        let mut weapons = self.ranged_weapons(&c, ctx);
        weapons.extend(self.mounted_range(&c.id));
        let own = self.vehicle_of(&c.id).map(|v| v.id.clone());
        let others: Vec<Combatant> = self.combatants.iter().filter(|o| o.id != c.id && Some(&o.id) != own.as_ref()).cloned().collect();
        if !others.is_empty() {
            ui.label(egui::RichText::new("range").strong());
            // scrolls sideways rather than stretching the column
            egui::ScrollArea::horizontal().id_salt("enc_turn_range_scroll").show(ui, |ui| {
                egui::Grid::new(("enc_turn_range", &c.id)).striped(true).spacing([px(ui, 10.0), px(ui, 2.0)]).show(ui, |ui| {
                    ui.label(header(ui, "to"));
                    ui.label(header(ui, "range"));
                    for (w, b) in &weapons {
                        ui.label(header(ui, &format!("{w} ({})", b.letter())));
                    }
                    ui.end_row();
                    for o in &others {
                        party_mark(ui, self.party_side(o), |ui| ui.label(o.name.as_str()));
                        match self.range(&c, o) {
                            Some(b) => {
                                ui.label(b.name());
                                for (_, wb) in &weapons {
                                    let d = fallout_core::combat::range_difficulty(b, *wb);
                                    ui.label(if d == 0 { "+0".to_string() } else { format!("+{d}") });
                                }
                            }
                            None => {
                                ui.label(egui::RichText::new("?").weak());
                                for _ in &weapons {
                                    ui.label("");
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            ui.label(
                egui::RichText::new("+1 difficulty per band away from a weapon's ideal range; +2 to any non-melee test while an enemy is in Reach")
                    .weak(),
            );
        }
        ui.separator();
        self.stats_ui(ui, &c, ctx);
        // followers act on this turn too
        let followers: Vec<Combatant> =
            self.combatants.iter().filter(|f| f.follows.as_deref() == Some(c.id.as_str())).cloned().collect();
        for f in followers.into_iter().filter(|f| !f.is_vehicle() && !f.grouped) {
            ui.separator();
            ui.label(header(ui, &format!("WITH {}", f.name.to_uppercase())));
            ui.label(
                egui::RichText::new(
                    "acts on its owner's turn: free minor actions; major actions only at difficulty 0 (no roll) unless commanded (a major action); may Assist",
                )
                .weak(),
            );
            self.aboard_ui(ui, &f, ctx, ops);
            self.stats_ui(ui, &f, ctx);
        }
    }

    fn damage_ui(&mut self, ui: &mut egui::Ui, ctx: &mut Ctx, ops: &mut Vec<Op>) {
        ui.label(header(ui, "DAMAGE"));
        if self.combatants.is_empty() {
            return;
        }
        self.pending_ui(ui, ctx);
        let open = self.hazards.is_some();
        if ui.small_button(if open { "hide traps and hazards" } else { "a trap or hazard" }).clicked() {
            self.hazards = if open { None } else { Some(Default::default()) };
        }
        if let Some((h, s)) = self.hazards.as_mut().and_then(|list| list.show(ui, px(ui, 260.0))) {
            self.dmg.amount = s.damage;
            self.dmg.dtype = DAMAGE_TYPES.iter().position(|(k, _)| *k == h.dtype).unwrap_or(0);
            self.dmg.piercing = s.piercing;
            self.dmg.last = Some(format!("{}: {}", h.name, crate::hazards_page::strike_text(h, &s)));
        }
        let target = self.dmg.target.clone().and_then(|id| self.combatant(&id).cloned());
        ui.horizontal_wrapped(|ui| {
            ui.label("target");
            let label = target.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "pick".into());
            egui::ComboBox::from_id_salt("enc_dmg_target").selected_text(label).show_ui(ui, |ui| {
                for c in &self.combatants {
                    ui.selectable_value(&mut self.dmg.target, Some(c.id.clone()), c.name.as_str());
                }
            });
            ui.label("damage");
            ui.add(egui::DragValue::new(&mut self.dmg.amount).range(0..=99));
            // a combo box doesn't wrap by itself
            if ui.available_size_before_wrap().x < px(ui, 120.0) {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("enc_dmg_type").selected_text(DAMAGE_TYPES[self.dmg.dtype].1).show_ui(ui, |ui| {
                for (k, (_, n)) in DAMAGE_TYPES.iter().enumerate() {
                    ui.selectable_value(&mut self.dmg.dtype, k, *n);
                }
            });
            ui.label("piercing");
            ui.add(egui::DragValue::new(&mut self.dmg.piercing).range(0..=20));
        });
        if let Some(t) = &target {
            let (table, locations) = self.places(t, ctx);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("location ({table})"));
                if self.dmg.location.as_ref().is_none_or(|l| !locations.contains(l)) {
                    self.dmg.location = Some(locations[1.min(locations.len() - 1)].to_string());
                }
                let current = self.dmg.location.clone().unwrap_or_default();
                egui::ComboBox::from_id_salt("enc_dmg_loc").selected_text(current).show_ui(ui, |ui| {
                    for l in &locations {
                        ui.selectable_value(&mut self.dmg.location, Some(l.clone()), l.as_str());
                    }
                });
                if ui.button("roll d20").on_hover_text("a random hit location").clicked() {
                    let roll = self.rng.below(20) + 1;
                    let loc = self.place_at(t, ctx, roll);
                    self.dmg.location = Some(loc.clone());
                    self.dmg.last = Some(format!("rolled {roll}: {loc}"));
                }
                let loc = self.dmg.location.clone().unwrap_or_default();
                let (dr, immune) = self.resistance(t, ctx, DAMAGE_TYPES[self.dmg.dtype].0, &loc);
                ui.label(egui::RichText::new(if immune { "immune".to_string() } else { format!("DR {dr}") }).weak());
                if ui.button("apply").clicked() {
                    ops.push(Op::Damage);
                }
            });
            if let Some(note) = self.target_note(t) {
                ui.weak(note);
            }
        }
        if let Some(last) = &self.dmg.last {
            ui.add(egui::Label::new(last.as_str()).wrap());
        }
        ui.separator();
    }

    fn ranges_ui(&mut self, ui: &mut egui::Ui, ops: &mut Vec<Op>) {
        ui.horizontal(|ui| {
            ui.label("track range by");
            if ui.selectable_label(self.enc.range_mode == RangeMode::Zones, "zones").clicked() {
                ops.push(Op::Mode(RangeMode::Zones));
            }
            if ui.selectable_label(self.enc.range_mode == RangeMode::Pairs, "pairs").clicked() {
                ops.push(Op::Mode(RangeMode::Pairs));
            }
        });
        match self.enc.range_mode {
            RangeMode::Zones => {
                ui.label(
                    egui::RichText::new(
                        "put each combatant in a zone (in the turn order); same zone is Close, 1 zone apart Medium, 2 Long, 3+ Extreme",
                    )
                    .weak(),
                );
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.zone_name).hint_text("zone name").desired_width(px(ui, 160.0)));
                    if ui.button("add zone").clicked() {
                        ops.push(Op::AddZone);
                    }
                });
                if self.zones.len() >= 2 {
                    ui.label(egui::RichText::new("zones apart").strong());
                }
                egui::ScrollArea::horizontal().id_salt("enc_zone_scroll").show(ui, |ui| {
                egui::Grid::new("enc_zone_grid").spacing([px(ui, 8.0), px(ui, 3.0)]).show(ui, |ui| {
                    ui.label("");
                    for z in &self.zones {
                        ui.label(header(ui, &z.name));
                    }
                    ui.end_row();
                    for (i, a) in self.zones.iter().enumerate() {
                        ui.label(header(ui, &a.name));
                        for (j, b) in self.zones.iter().enumerate() {
                            if i == j {
                                ui.label("-");
                            } else if j < i {
                                ui.label(egui::RichText::new(self.ranges.zone_distance(&a.id, &b.id).to_string()).weak());
                            } else {
                                let d = self.ranges.zone_distance(&a.id, &b.id);
                                let label = if d >= 3 { "3+".to_string() } else { d.to_string() };
                                egui::ComboBox::from_id_salt(("enc_zd", &a.id, &b.id)).selected_text(label).width(px(ui, 50.0)).show_ui(ui, |ui| {
                                    for (v, l) in [(1, "1"), (2, "2"), (3, "3+")] {
                                        if ui.selectable_label(d == v, l).clicked() {
                                            ops.push(Op::ZoneDistance(a.id.clone(), b.id.clone(), v));
                                        }
                                    }
                                });
                            }
                        }
                        if ui.small_button("remove").clicked() {
                            ops.push(Op::RemoveZone(a.id.clone()));
                        }
                        ui.end_row();
                    }
                });
                });
            }
            RangeMode::Pairs => {
                ui.label(egui::RichText::new("set the range between each pair").weak());
                // whoever is aboard a vehicle is as far as it is
                let list: Vec<Combatant> = self.combatants.iter().filter(|c| self.vehicle_of(&c.id).is_none()).cloned().collect();
                egui::ScrollArea::horizontal().id_salt("enc_pair_scroll").show(ui, |ui| {
                egui::Grid::new("enc_pair_grid").spacing([px(ui, 6.0), px(ui, 3.0)]).show(ui, |ui| {
                    ui.label("");
                    for c in &list {
                        name_cell(ui, c, self.party_side(c)).on_hover_text(c.name.as_str());
                    }
                    ui.end_row();
                    for (i, a) in list.iter().enumerate() {
                        name_cell(ui, a, self.party_side(a)).on_hover_text(a.name.as_str());
                        for (j, b) in list.iter().enumerate() {
                            if i == j {
                                ui.label("-");
                                continue;
                            }
                            let current = self.ranges.between(RangeMode::Pairs, a, b);
                            if j < i {
                                ui.label(egui::RichText::new(current.map(|b| b.letter()).unwrap_or("?")).weak());
                                continue;
                            }
                            egui::ComboBox::from_id_salt(("enc_pr", &a.id, &b.id))
                                .selected_text(current.map(|b| b.letter()).unwrap_or("?"))
                                .width(px(ui, 44.0))
                                .show_ui(ui, |ui| {
                                    for band in RangeBand::ALL {
                                        if ui.selectable_label(current == Some(band), band.name()).clicked() {
                                            ops.push(Op::PairRange(a.id.clone(), b.id.clone(), band));
                                        }
                                    }
                                });
                        }
                        ui.end_row();
                    }
                });
                });
            }
        }
    }

    // ---- changes

    /// Change HP (and, for characters reaching 0, start dying).
    fn set_hp(&mut self, runtime: &Runtime, db: &Db, ctx: &mut Ctx, id: &str, value: i64) -> Result<(), DbError> {
        let Some(c) = self.combatant(id).cloned() else { return Ok(()) };
        let live = self.live(&c, ctx);
        let value = value.clamp(0, live.max_hp.max(0));
        match &c.source {
            Source::Character(cid) => {
                runtime.block_on(db.set_current_health(cid, value))?;
                if let Some(m) = ctx.members.iter_mut().find(|m| &m.record.id == cid) {
                    m.record.current_health = value;
                    if let Some(f) = m.facts.as_mut() {
                        f.current_health = Some(value as i32);
                    }
                }
                let dying = value == 0 && !c.dead;
                if dying != c.dying {
                    let mut c2 = c.clone();
                    c2.dying = dying;
                    runtime.block_on(db.save_combatant(&c2))?;
                    self.replace(c2);
                }
            }
            Source::PartyNpc(_) => {
                if let Some(mut n) = self.party_npc(&c).cloned() {
                    n.current_health = value;
                    runtime.block_on(db.save_party_npc(&n))?;
                    self.replace_party_npc(n);
                }
            }
            Source::Npc | Source::Vehicle => {
                let mut c2 = c.clone();
                c2.current_health = value;
                runtime.block_on(db.save_combatant(&c2))?;
                self.replace(c2);
            }
        }
        Ok(())
    }

    fn replace(&mut self, c: Combatant) {
        if let Some(slot) = self.combatants.iter_mut().find(|x| x.id == c.id) {
            *slot = c;
        }
    }

    fn replace_party_npc(&mut self, n: PartyNpc) {
        if let Some(slot) = self.party_npcs.iter_mut().find(|x| x.id == n.id) {
            *slot = n;
        }
    }

    fn change_injury(&mut self, runtime: &Runtime, db: &Db, ctx: &mut Ctx, id: &str, location: &str, add: bool) -> Result<(), DbError> {
        let Some(c) = self.combatant(id).cloned() else { return Ok(()) };
        match &c.source {
            Source::Character(cid) => {
                let Some(m) = ctx.members.iter_mut().find(|m| &m.record.id == cid) else { return Ok(()) };
                let slot = INJURY_SLOT_NAMES.iter().position(|n| *n == location).unwrap_or(3);
                let mut inj = m.record.injuries;
                inj[slot] = if add { inj[slot] + 1 } else { (inj[slot] - 1).max(0) };
                runtime.block_on(db.set_injuries(cid, &inj))?;
                m.record.injuries = inj;
            }
            Source::PartyNpc(_) => {
                if let Some(mut n) = self.party_npc(&c).cloned() {
                    edit_list(&mut n.injuries, location, add);
                    runtime.block_on(db.save_party_npc(&n))?;
                    self.replace_party_npc(n);
                }
            }
            Source::Npc | Source::Vehicle => {
                let mut c2 = c.clone();
                edit_list(&mut c2.injuries, location, add);
                runtime.block_on(db.save_combatant(&c2))?;
                self.replace(c2);
            }
        }
        Ok(())
    }

    fn damage(&mut self, runtime: &Runtime, db: &Db, ctx: &mut Ctx) -> Result<(), DbError> {
        let Some(c) = self.dmg.target.clone().and_then(|id| self.combatant(&id).cloned()) else { return Ok(()) };
        if c.is_vehicle() {
            return self.damage_vehicle(runtime, db, ctx, &c);
        }
        let live = self.live(&c, ctx);
        let (code, type_name) = DAMAGE_TYPES[self.dmg.dtype];
        let location = self.dmg.location.clone().unwrap_or_else(|| "Torso".into());
        let (dr, immune) = self.resistance(&c, ctx, code, &location);
        let hit = resolve_hit(self.dmg.amount, dr, immune, self.dmg.piercing);
        let mut text = format!("{}: {} {type_name} to the {location}", c.name, hit.damage);
        if hit.damage < self.dmg.amount {
            text.push_str(&format!(" (of {}, DR {})", self.dmg.amount, if immune { "immune".to_string() } else { dr.to_string() }));
        }
        // radiation on a character adds rads instead of taking HP
        if c.is_character() && code == "Rad" {
            if let Source::Character(cid) = &c.source {
                if let Some(m) = ctx.members.iter_mut().find(|m| &m.record.id == cid) {
                    let rads = m.record.rad_points + hit.damage;
                    let (max, health) = m.set_rads(runtime, db, rads)?;
                    text.push_str(&format!(" as rads: {health}/{max} HP now"));
                    // nothing left of the maximum: down, like any other way
                    if health == 0 && live.hp > 0 {
                        self.set_hp(runtime, db, ctx, &c.id, 0)?;
                        text.push_str(". Falls prone and is dying");
                    }
                    if max == 0 {
                        text.push_str(". They can't be stabilized until some of the rads are gone");
                    }
                }
            }
            self.dmg.last = Some(text);
            return Ok(());
        }
        let new_hp = (live.hp - hit.damage).max(0);
        let dropped = live.hp > 0 && new_hp == 0;
        let injuries = if c.is_character() {
            injuries_from_hit(hit.critical, dropped, c.dying, hit.damage)
        } else {
            i64::from(hit.critical)
        };
        self.set_hp(runtime, db, ctx, &c.id, new_hp)?;
        for _ in 0..injuries {
            self.change_injury(runtime, db, ctx, &c.id, &location, true)?;
        }
        if hit.critical {
            text.push_str(&format!(". Critical hit: {}", InjuryKind::of(&location).effect()));
        }
        if injuries > 0 {
            text.push_str(&format!(". +{injuries} injur{}", if injuries == 1 { "y" } else { "ies" }));
        }
        if dropped {
            text.push_str(if c.is_character() {
                ". Down to 0 HP: falls prone and is dying"
            } else {
                ". Down to 0 HP: defeated"
            });
        }
        self.dmg.last = Some(text);
        Ok(())
    }

    fn next(&mut self, ctx: &Ctx) {
        let leaders = self.leaders();
        if self.enc.round == 0 {
            self.enc.round = 1;
            self.enc.current = self.first_in(ctx, &leaders);
            return;
        }
        let pos = self.enc.current.as_deref().and_then(|cur| leaders.iter().position(|x| x == cur));
        let after: Vec<String> = match pos {
            Some(p) => leaders[p + 1..].to_vec(),
            None => leaders.clone(),
        };
        match self.first_in(ctx, &after) {
            Some(id) if pos.is_some() => self.enc.current = Some(id),
            _ => {
                self.enc.round += 1;
                self.enc.current = self.first_in(ctx, &leaders);
            }
        }
    }

    fn apply(&mut self, ops: Vec<Op>, runtime: &Runtime, db: &Db, ctx: &mut Ctx) {
        for op in ops {
            let r: Result<(), DbError> = match op {
                Op::Hp(id, d) => {
                    let hp = self.combatant(&id).map(|c| self.live(c, ctx).hp).unwrap_or(0);
                    self.set_hp(runtime, db, ctx, &id, hp + d)
                }
                Op::Luck(id, d) => {
                    let Some(c) = self.combatant(&id).cloned() else { continue };
                    let live = self.live(&c, ctx);
                    let value = adjust(live.luck, d, 0, live.max_luck.unwrap_or(i64::MAX));
                    match &c.source {
                        Source::Character(cid) => runtime.block_on(db.set_luck_points(cid, value)).map(|()| {
                            if let Some(m) = ctx.members.iter_mut().find(|m| &m.record.id == cid) {
                                m.record.luck_points = value;
                            }
                        }),
                        Source::PartyNpc(_) => match self.party_npc(&c).cloned() {
                            Some(mut n) => {
                                n.luck_points = value;
                                let r = runtime.block_on(db.save_party_npc(&n));
                                self.replace_party_npc(n);
                                r
                            }
                            None => Ok(()),
                        },
                        Source::Npc | Source::Vehicle => {
                            let mut c2 = c.clone();
                            c2.luck_points = value;
                            let r = runtime.block_on(db.save_combatant(&c2));
                            self.replace(c2);
                            r
                        }
                    }
                }
                Op::AddInjury(id, loc) => self.change_injury(runtime, db, ctx, &id, &loc, true),
                Op::RemoveInjury(id, loc) => self.change_injury(runtime, db, ctx, &id, &loc, false),
                Op::Initiative(id, v) => self.update(runtime, db, &id, |c| c.initiative = v),
                Op::Tie(id, dir) => {
                    // swap places with the neighbor in the tie group
                    let groups = ties(&self.combatants);
                    let Some(g) = groups.into_iter().find(|g| g.contains(&id)) else { continue };
                    let pos = g.iter().position(|x| x == &id).unwrap_or(0) as i64;
                    let other = (pos + dir).clamp(0, g.len() as i64 - 1) as usize;
                    // renumber the group in its new order
                    let mut ordered = g.clone();
                    ordered.swap(pos as usize, other);
                    let mut r = Ok(());
                    for (k, cid) in ordered.iter().enumerate() {
                        r = r.and(self.update(runtime, db, cid, |c| c.tiebreak = k as i64));
                    }
                    r
                }
                Op::Zone(id, z) => self.move_to(runtime, db, &id, z),
                Op::Vehicle(id, op) => self.vehicle_op(runtime, db, &id, op),
                Op::HitTable(id, t) => self.update(runtime, db, &id, |c| c.hit_table = t.clone()),
                Op::Dying(id, v) => self.update(runtime, db, &id, |c| c.dying = v),
                Op::Dead(id, v) => self.update(runtime, db, &id, |c| {
                    c.dead = v;
                    if v {
                        c.dying = false;
                    }
                }),
                Op::Group(ids) => self.group(runtime, db, &ids),
                Op::Ungroup(id) => self.ungroup(runtime, db, &id),
                Op::Remove(id) => {
                    // the rest of a group goes on under its next member
                    let group = self.in_group(&id);
                    let r = self.clear_seats(runtime, db, &id).and_then(|()| runtime.block_on(db.remove_combatant(&self.enc, &id)));
                    if !group && self.enc.current.as_deref() == Some(id.as_str()) {
                        self.next(ctx);
                        let _ = runtime.block_on(db.save_encounter(&self.enc));
                    }
                    self.reload(runtime, db);
                    r
                }
                Op::Rename(name) => {
                    self.enc.name = name.trim().to_string();
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::Ammo(id, ammo, d) => {
                    let Some(Source::Character(cid)) = self.combatant(&id).map(|c| c.source.clone()) else { continue };
                    let Some(m) = ctx.members.iter_mut().find(|m| m.record.id == cid) else { continue };
                    let qty = m.record.ammo.iter().find(|(a, _)| *a == ammo).map(|(_, q)| *q as i64).unwrap_or(0);
                    let value = (qty + d).max(0) as u32;
                    let r = runtime.block_on(db.set_stack(&cid, StackKind::Ammo, ammo, value));
                    if r.is_ok() {
                        match m.record.ammo.iter_mut().find(|(a, _)| *a == ammo) {
                            Some(slot) => slot.1 = value,
                            None => m.record.ammo.push((ammo, value)),
                        }
                        m.record.ammo.retain(|(_, q)| *q > 0);
                    }
                    r
                }
                Op::Damage => self.damage(runtime, db, ctx),
                Op::Start => {
                    self.enc.ended = false;
                    if self.enc.variable_initiative {
                        if let Err(e) = self.roll_initiative(runtime, db, true) {
                            self.say(false, e.to_string());
                        }
                    }
                    match self.initiator_pick.clone() {
                        Some(i) => {
                            self.enc.round = 0;
                            self.enc.initiator = Some(i.clone());
                            self.enc.current = Some(i);
                        }
                        None => {
                            self.enc.round = 1;
                            self.enc.initiator = None;
                            let leaders = self.leaders();
                            self.enc.current = self.first_in(ctx, &leaders);
                        }
                    }
                    self.show_setup = false;
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::Next => {
                    let round = self.enc.round;
                    self.next(ctx);
                    runtime.block_on(db.save_encounter(&self.enc)).and_then(|()| self.vehicles_next(runtime, db, ctx, round))
                }
                Op::End => {
                    self.enc.ended = true;
                    self.enc.current = None;
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::Reopen => {
                    self.enc.ended = false;
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::Variable(on, adv) => {
                    self.enc.variable_initiative = on;
                    self.enc.advantage = adv;
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::Roll(id, v) => self.update(runtime, db, &id, |c| c.roll = Some(v.max(0))),
                Op::Mode(m) => {
                    self.enc.range_mode = m;
                    runtime.block_on(db.save_encounter(&self.enc))
                }
                Op::ZoneDistance(a, b, d) => {
                    let r = runtime.block_on(db.set_zone_distance(&self.enc.id, &a, &b, d));
                    self.reload(runtime, db);
                    r
                }
                Op::PairRange(a, b, band) => {
                    let r = runtime.block_on(db.set_pair_range(&self.enc.id, &a, &b, band));
                    self.reload(runtime, db);
                    r
                }
                Op::AddZone => {
                    let name = if self.zone_name.trim().is_empty() {
                        format!("zone {}", self.zones.len() + 1)
                    } else {
                        self.zone_name.trim().to_string()
                    };
                    let r = runtime.block_on(db.add_zone(&self.enc.id, &name)).map(|_| ());
                    self.zone_name.clear();
                    self.reload(runtime, db);
                    r
                }
                Op::RemoveZone(id) => {
                    let r = runtime.block_on(db.remove_zone(&id));
                    self.reload(runtime, db);
                    r
                }
            };
            if let Err(e) = r {
                self.say(false, format!("couldn't save that: {e}"));
            }
        }
    }

    /// Variable initiative: roll combat dice equal to each combatant's
    /// Initiative (all of them, or only those without a roll yet).
    fn roll_initiative(&mut self, runtime: &Runtime, db: &Db, everyone: bool) -> Result<(), DbError> {
        let leaders = self.leaders();
        for id in leaders {
            let Some(c) = self.combatant(&id).cloned() else { continue };
            if !everyone && c.roll.is_some() {
                continue;
            }
            let advantage = match self.enc.advantage.as_deref() {
                Some("party") => c.is_party(),
                Some("enemies") => !c.is_party(),
                _ => false,
            };
            let roll = fallout_core::combat::roll_variable_initiative(&mut self.rng, c.initiative, advantage);
            self.update(runtime, db, &id, |x| x.roll = Some(roll))?;
        }
        Ok(())
    }

    fn update(&mut self, runtime: &Runtime, db: &Db, id: &str, f: impl FnOnce(&mut Combatant)) -> Result<(), DbError> {
        let Some(mut c) = self.combatant(id).cloned() else { return Ok(()) };
        f(&mut c);
        runtime.block_on(db.save_combatant(&c))?;
        // followers keep their owner's initiative and zone
        let initiative = c.initiative;
        let zone = c.zone.clone();
        let roll = c.roll;
        let followers: Vec<Combatant> = self
            .combatants
            .iter()
            .filter(|x| {
                x.follows.as_deref() == Some(c.id.as_str()) && (x.initiative != initiative || x.zone != zone || x.roll != roll)
            })
            .cloned()
            .collect();
        self.replace(c);
        for mut f in followers {
            f.initiative = initiative;
            // a vehicle and whoever is in it move by themselves
            if !f.is_vehicle() && self.vehicle_of(&f.id).is_none() {
                f.zone = zone.clone();
            }
            f.roll = roll;
            runtime.block_on(db.save_combatant(&f))?;
            self.replace(f);
        }
        Ok(())
    }
}

/// "Bailey Bigsmile" -> "BB", "Angler 12" -> "A12", "Tommy \"Happy\" Doyle" -> "THD":
/// the first letter or digit of each word, with numbers kept whole.
pub fn abbreviate(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace() {
        if word.chars().all(|c| c.is_ascii_digit()) {
            out.push_str(word);
        } else if let Some(c) = word.chars().find(|c| c.is_alphanumeric()) {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() {
        "?".into()
    } else {
        out
    }
}

/// A widget with the party's heavy border around it when `party`.
fn party_mark(ui: &mut egui::Ui, party: bool, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    if !party {
        return add(ui);
    }
    let stroke = egui::Stroke::new(px(ui, 2.0), ui.visuals().selection.stroke.color);
    egui::Frame::default().stroke(stroke).inner_margin(px(ui, 1.0)).show(ui, add).inner
}

/// A short name in the range table: the party's side outlined (as in the
/// turn order), everyone else in the usual header style.
fn name_cell(ui: &mut egui::Ui, c: &Combatant, party: bool) -> egui::Response {
    let short = abbreviate(&c.name);
    if party {
        party_mark(ui, true, |ui| ui.label(egui::RichText::new(short).strong()))
    } else {
        ui.label(header(ui, &short))
    }
}

fn edit_list(list: &mut Vec<String>, item: &str, add: bool) {
    if add {
        list.push(item.to_string());
    } else if let Some(i) = list.iter().position(|x| x == item) {
        list.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::abbreviate;

    #[test]
    fn short_names() {
        assert_eq!(abbreviate("Bailey Bigsmile"), "BB");
        assert_eq!(abbreviate("Angler 12"), "A12");
        assert_eq!(abbreviate("Tommy \"Happy\" Doyle"), "THD");
        assert_eq!(abbreviate("'Benny' Benson White"), "BBW");
        assert_eq!(abbreviate("Mrs. Claws, the Gift Assaultron"), "MCTGA");
        assert_eq!(abbreviate("  "), "?");
    }
}
