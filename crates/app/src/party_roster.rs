//! A party's NPCs (2.3.0): companions, allies and recurring NPCs, with
//! their HP, Luck points, injuries, notes, each party character's
//! reputation with them, and companion levelling and perks.
//!
//! Used on the manage-campaign page (the whole party) and in a window from
//! the character sheet (the character's companion and allies). Every change
//! is written to the database straight away.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use tokio::runtime::Runtime;

use crate::npc_builder::{Builder, BuilderAction};
use crate::npc_page::block_ui;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::companion;
use fallout_db::{
    Db, NamedText, NpcRole, NpcSummary, PartyMember, PartyNpc, Reputation, DEFAULT_REPUTATION,
    REPUTATION_RANKS, SKILL_COLUMNS, SPECIAL_NAMES,
};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);


#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Panel {
    Block,
    Reputation,
    Notes,
    Companion,
}

impl Panel {
    fn label(self) -> &'static str {
        match self {
            Panel::Block => "stat block",
            Panel::Reputation => "reputation",
            Panel::Notes => "notes",
            Panel::Companion => "companion level / perks",
        }
    }
}

enum Op {
    Save(Box<PartyNpc>),
    Remove(String),
    Swap(usize, usize),
    SetRep(String, Reputation),
    Edit(usize),
    Character(usize),
    SyncLevel(usize),
    /// Dog armor on or off: (NPC id, apparel id).
    Dress(String, i64),
    Undress(String, i64),
}

pub struct Roster {
    party_id: String,
    /// Only this character's companion and allies (the sheet window).
    owner: Option<String>,
    loaded: bool,
    npcs: Vec<PartyNpc>,
    members: Vec<PartyMember>,
    reputation: HashMap<String, Vec<Reputation>>,
    companion_perks: Vec<NamedText>,
    /// The dog armor each dog's owner carries, by NPC id.
    dog_armor: HashMap<String, Vec<(i64, String)>>,
    codex: Vec<NpcSummary>,
    open: HashMap<String, HashSet<Panel>>,
    // the add form
    search: String,
    pick: Option<usize>,
    role: NpcRole,
    add_owner: Option<String>,
    // per-NPC pickers
    injury_pick: HashMap<String, usize>,
    perk_pick: HashMap<String, usize>,
    skill_pick: HashMap<String, usize>,
    confirm_remove: Option<String>,
    /// Who's getting another name, and what's typed.
    renaming: Option<(String, String)>,
    message: Option<(bool, String)>,
    builder: Option<Builder>,
    /// Allow opening the NPC builder (not inside the sheet's window).
    pub allow_edit: bool,
    /// Asked to make a player's character from this one.
    pub to_character: Option<Box<fallout_db::NpcDraft>>,
}

/// A name being typed: `Some(true)` to keep it, `Some(false)` to leave it.
pub(crate) fn rename_ui(ui: &mut egui::Ui, text: &mut String) -> Option<bool> {
    let r = ui.add(egui::TextEdit::singleline(text).desired_width(px(ui, 200.0)).hint_text("name"));
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let ready = !text.trim().is_empty();
    if ui.add_enabled(ready, egui::Button::new("ok").small()).clicked() || (enter && ready) {
        return Some(true);
    }
    ui.small_button("cancel").clicked().then_some(false)
}

impl Roster {
    /// Read everyone again at the next look.
    pub fn refresh(&mut self) {
        self.loaded = false;
    }

    pub fn new(party_id: &str, owner: Option<String>) -> Roster {
        Roster {
            party_id: party_id.to_string(),
            add_owner: owner.clone(),
            owner,
            loaded: false,
            npcs: Vec::new(),
            members: Vec::new(),
            reputation: HashMap::new(),
            companion_perks: Vec::new(),
            dog_armor: HashMap::new(),
            codex: Vec::new(),
            open: HashMap::new(),
            search: String::new(),
            pick: None,
            role: NpcRole::Ally,
            injury_pick: HashMap::new(),
            perk_pick: HashMap::new(),
            skill_pick: HashMap::new(),
            confirm_remove: None,
            renaming: None,
            message: None,
            builder: None,
            allow_edit: true,
            to_character: None,
        }
    }

    pub fn editing(&self) -> bool {
        self.builder.is_some()
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    pub fn reload(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        let result = runtime.block_on(async {
            let npcs = match &self.owner {
                Some(owner) => db.npcs_owned_by(owner).await?,
                None => db.party_npcs(&self.party_id).await?,
            };
            let members = db.party_members(&self.party_id).await?;
            let mut reputation = HashMap::new();
            for n in &npcs {
                reputation.insert(n.id.clone(), db.npc_reputation(&n.id).await?);
            }
            let mut armor = HashMap::new();
            for n in npcs.iter().filter(|n| n.is_dog()) {
                if let Some(owner) = &n.owner_id {
                    armor.insert(n.id.clone(), db.dog_armor_of(owner).await?);
                }
            }
            Ok::<_, fallout_db::DbError>((npcs, members, reputation, armor))
        });
        match result {
            Ok((npcs, members, reputation, armor)) => {
                self.dog_armor = armor;
                self.npcs = npcs;
                self.members = members;
                self.reputation = reputation;
            }
            Err(e) => self.say(false, format!("couldn't load the party's NPCs: {e}")),
        }
        if self.codex.is_empty() {
            self.codex = runtime.block_on(db.list_npcs()).unwrap_or_default();
            self.codex.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }
        if self.companion_perks.is_empty() {
            self.companion_perks = runtime.block_on(db.companion_perk_list()).unwrap_or_default();
        }
    }

    fn member_name(&self, id: &str) -> String {
        self.members.iter().find(|m| m.id == id).map(|m| m.name.clone()).unwrap_or_else(|| "(not in the party)".into())
    }

    fn member_level(&self, id: &str) -> Option<i64> {
        self.members.iter().find(|m| m.id == id).map(|m| m.level)
    }

    /// Draw the roster. Returns true while the NPC builder is open (the
    /// caller may want to hide its own controls).
    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> bool {
        if !self.loaded {
            self.reload(runtime, db);
        }
        if let Some(b) = self.builder.as_mut() {
            if let BuilderAction::Close(_) = b.show(ui, runtime, db) {
                self.builder = None;
                self.reload(runtime, db);
            }
            return true;
        }
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text.as_str());
        }
        self.recruit_ui(ui, runtime, db);
        self.add_form(ui, runtime, db);
        ui.separator();
        let mut ops: Vec<Op> = Vec::new();
        if self.npcs.is_empty() {
            ui.label(egui::RichText::new(if self.owner.is_some() {
                "no companion or allies yet"
            } else {
                "no NPCs in this party yet: add one from the codex above"
            }).weak());
        }
        let n = self.npcs.len();
        for i in 0..n {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.card(ui, i, n, &mut ops);
            });
        }
        self.apply(ops, runtime, db);
        false
    }

    /// A companion for whoever has a perk that gives one and none yet.
    fn recruit_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        let mut chosen: Option<(String, &'static str)> = None;
        for m in &self.members {
            if self.owner.as_ref().is_some_and(|o| *o != m.id) || m.companion_perks.is_empty() {
                continue;
            }
            if self.npcs.iter().any(|n| n.role == NpcRole::Companion && n.owner_id.as_deref() == Some(m.id.as_str())) {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("{} can have a companion:", m.name)).strong());
                for perk in &m.companion_perks {
                    let label = match *perk {
                        companion::DOGMEAT => "choose a dog (Dogmeat)",
                        companion::ROBOT_WRANGLER => "choose a robot (Robot Wrangler)",
                        _ => "choose someone (Hired Help)",
                    };
                    ui.menu_button(label, |ui| {
                        let mut pick = |ui: &mut egui::Ui, suits: bool| {
                            for k in companion::of_perk(*perk).filter(|k| k.suits(m.origin) == suits) {
                                if ui.button(k.name).clicked() {
                                    chosen = Some((m.id.clone(), k.name));
                                    ui.close_menu();
                                }
                            }
                        };
                        pick(ui, true);
                        if companion::of_perk(*perk).any(|k| !k.suits(m.origin)) {
                            ui.separator();
                            ui.weak("in the book for other origins");
                            pick(ui, false);
                        }
                    });
                }
            });
        }
        if let Some((owner, name)) = chosen {
            let found = self.codex.iter().find(|s| s.name == name && s.keywords.iter().any(|k| k == "Companion")).cloned();
            match found {
                Some(s) => self.add_npc(runtime, db, &s, NpcRole::Companion, Some(owner)),
                None => self.say(false, format!("{name} isn't in the codex")),
            }
        }
    }

    fn add_form(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        ui.horizontal_wrapped(|ui| {
            ui.label("add from the codex:");
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("search").desired_width(px(ui, 150.0)));
            let search = self.search.trim().to_lowercase();
            let picked = self.pick.and_then(|i| self.codex.get(i)).map(|s| format!("{} (lvl {})", s.name, s.level));
            crate::widgets::wrap_combo(ui, 260.0);
            egui::ComboBox::from_id_salt(("roster_pick", &self.party_id, &self.owner))
                .selected_text(picked.unwrap_or_else(|| "pick an NPC".into()))
                .width(px(ui, 260.0))
                .height(crate::scale::dropdown(ui.ctx(), 16))
                .show_ui(ui, |ui| {
                    for (i, s) in self.codex.iter().enumerate() {
                        if !search.is_empty() && !s.matches(&search) {
                            continue;
                        }
                        let label = format!("{}  ({} {}, {})", s.name, s.level, s.rank, s.sourcebook);
                        if ui.selectable_label(self.pick == Some(i), label).clicked() {
                            self.pick = Some(i);
                        }
                    }
                });
            crate::widgets::wrap_combo(ui, 130.0);
            ui.label("as");
            egui::ComboBox::from_id_salt(("roster_role", &self.party_id, &self.owner))
                .selected_text(self.role.label())
                .show_ui(ui, |ui| {
                    for r in NpcRole::ALL {
                        if self.owner.is_some() && r == NpcRole::Npc {
                            continue;
                        }
                        ui.selectable_value(&mut self.role, r, r.label());
                    }
                });
            if self.role != NpcRole::Npc && self.owner.is_none() {
                crate::widgets::wrap_combo(ui, 130.0);
                ui.label("of");
                let current = self.add_owner.as_deref().map(|id| self.member_name(id)).unwrap_or_else(|| "pick".into());
                egui::ComboBox::from_id_salt(("roster_owner", &self.party_id)).selected_text(current).show_ui(ui, |ui| {
                    for m in &self.members {
                        let on = self.add_owner.as_deref() == Some(m.id.as_str());
                        if ui.selectable_label(on, format!("{} (lvl {})", m.name, m.level)).clicked() {
                            self.add_owner = Some(m.id.clone());
                        }
                    }
                });
            }
            let ready = self.pick.is_some() && (self.role == NpcRole::Npc || self.add_owner.is_some());
            if ui.add_enabled(ready, egui::Button::new("add")).clicked() {
                self.add(runtime, db);
            }
        });
        if self.role == NpcRole::Companion {
            ui.label(
                egui::RichText::new(
                    "a companion follows one character (one each), is levelled up to their level, and takes companion perks",
                )
                .weak(),
            );
        }
    }

    fn add(&mut self, runtime: &Runtime, db: &Db) {
        let Some(s) = self.pick.and_then(|i| self.codex.get(i)).cloned() else { return };
        let owner = if self.role == NpcRole::Npc { None } else { self.add_owner.clone() };
        self.add_npc(runtime, db, &s, self.role, owner);
    }

    fn add_npc(&mut self, runtime: &Runtime, db: &Db, s: &NpcSummary, role: NpcRole, owner: Option<String>) {
        let draft = match runtime.block_on(db.npc_draft(s.kind, &s.id)) {
            Ok(d) => d,
            Err(e) => return self.say(false, format!("couldn't load {}: {e}", s.name)),
        };
        let npc = PartyNpc::new(&self.party_id, draft, Some(s.name.clone()), role, owner);
        match runtime.block_on(db.add_party_npc(npc)) {
            Ok((npc, notes)) => {
                let mut text = format!("added {} as a {}", npc.name(), npc.role.label());
                if !notes.is_empty() {
                    text.push_str(&format!(" ({})", notes.join(", ")));
                }
                self.open.entry(npc.id.clone()).or_default().insert(Panel::Block);
                if npc.role == NpcRole::Companion && (npc.pending_attributes > 0 || npc.pending_skills > 0 || npc.perks_left() > 0) {
                    self.open.entry(npc.id.clone()).or_default().insert(Panel::Companion);
                }
                self.say(true, text);
                self.pick = None;
                self.reload(runtime, db);
            }
            Err(e) => self.say(false, format!("couldn't add {}: {e}", s.name)),
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, i: usize, n: usize, ops: &mut Vec<Op>) {
        let npc = self.npcs[i].clone();
        let id = npc.id.clone();
        // line one: order, name, role, owner, level
        ui.horizontal_wrapped(|ui| {
            if self.owner.is_none() {
                if ui.add_enabled(i > 0, egui::Button::new("^").small()).clicked() {
                    ops.push(Op::Swap(i, i - 1));
                }
                if ui.add_enabled(i + 1 < n, egui::Button::new("v").small()).clicked() {
                    ops.push(Op::Swap(i, i + 1));
                }
            }
            if let Some((_, text)) = self.renaming.as_mut().filter(|(who, _)| *who == npc.id) {
                match rename_ui(ui, text) {
                    Some(true) => {
                        let mut changed = npc.clone();
                        changed.draft.name = text.trim().to_string();
                        ops.push(Op::Save(Box::new(changed)));
                        self.renaming = None;
                    }
                    Some(false) => self.renaming = None,
                    None => {}
                }
            } else {
                ui.label(egui::RichText::new(npc.title()).strong());
                if self.allow_edit && ui.small_button("rename").clicked() {
                    self.renaming = Some((npc.id.clone(), npc.name().to_string()));
                }
            }
            ui.label(egui::RichText::new(format!("level {} {}", npc.draft.level, npc.draft.rank_label())).weak());
            let mut role = npc.role;
            crate::widgets::wrap_combo(ui, 100.0);
            egui::ComboBox::from_id_salt(("role", &id)).selected_text(role.label()).show_ui(ui, |ui| {
                for r in NpcRole::ALL {
                    ui.selectable_value(&mut role, r, r.label());
                }
            });
            let mut owner = npc.owner_id.clone();
            if role != NpcRole::Npc {
                crate::widgets::wrap_combo(ui, 130.0);
                ui.label("of");
                let current = owner.as_deref().map(|o| self.member_name(o)).unwrap_or_else(|| "pick".into());
                egui::ComboBox::from_id_salt(("owner", &id)).selected_text(current).show_ui(ui, |ui| {
                    for m in &self.members {
                        let on = owner.as_deref() == Some(m.id.as_str());
                        if ui.selectable_label(on, m.name.as_str()).clicked() {
                            owner = Some(m.id.clone());
                        }
                    }
                });
            } else {
                owner = None;
            }
            if role != npc.role || owner != npc.owner_id {
                if role != NpcRole::Npc && owner.is_none() {
                    // wait for an owner to be picked
                    self.message = Some((false, format!("pick who {} follows", npc.name())));
                    let mut changed = npc.clone();
                    changed.role = role;
                    self.npcs[i] = changed;
                } else {
                    let mut changed = npc.clone();
                    changed.role = role;
                    changed.owner_id = owner;
                    ops.push(Op::Save(Box::new(changed)));
                }
            }
        });
        // line two: HP, Luck, injuries
        ui.horizontal_wrapped(|ui| {
            let max = npc.max_health();
            ui.label("HP");
            let mut hp = npc.current_health;
            if ui.small_button("-").clicked() {
                hp -= 1;
            }
            let text = egui::RichText::new(format!("{}/{max}", npc.current_health)).strong();
            ui.label(if npc.defeated() { text.color(WARN) } else { text });
            if ui.small_button("+").clicked() {
                hp += 1;
            }
            if npc.defeated() {
                ui.colored_label(WARN, "defeated");
                if ui.small_button("after the fight: 1 HP").clicked() {
                    hp = 1;
                }
            }
            ui.separator();
            ui.label("luck");
            let mut luck = npc.luck_points;
            if ui.small_button("-").clicked() {
                luck -= 1;
            }
            ui.label(egui::RichText::new(luck.to_string()).strong());
            if ui.small_button("+").clicked() {
                luck += 1;
            }
            ui.separator();
            ui.label("injuries");
            let mut injuries = npc.injuries.clone();
            let mut remove = None;
            for (k, inj) in injuries.iter().enumerate() {
                if ui.small_button(format!("{inj} x")).on_hover_text(format!("{}\n(click once treated)", fallout_core::combat::injury_effect(inj))).clicked() {
                    remove = Some(k);
                }
            }
            if let Some(k) = remove {
                injuries.remove(k);
            }
            let places = npc.draft.hits().locations();
            let pick = self.injury_pick.entry(id.clone()).or_insert(0);
            if *pick >= places.len() {
                *pick = 0;
            }
            crate::widgets::wrap_combo(ui, 110.0);
            egui::ComboBox::from_id_salt(("injury", &id))
                .selected_text(places[*pick])
                .width(px(ui, 110.0))
                .show_ui(ui, |ui| {
                    for (k, loc) in places.iter().enumerate() {
                        ui.selectable_value(pick, k, *loc);
                    }
                });
            if ui.small_button("add injury").clicked() {
                injuries.push(places[*pick].to_string());
            }
            let hp = hp.clamp(0, max);
            let luck = luck.max(0);
            if hp != npc.current_health || luck != npc.luck_points || injuries != npc.injuries {
                let mut changed = npc.clone();
                changed.current_health = hp;
                changed.luck_points = luck;
                changed.injuries = injuries;
                ops.push(Op::Save(Box::new(changed)));
            }
        });
        if npc.is_dog() && npc.owner_id.is_some() {
            self.armor_ui(ui, &npc, ops);
        }
        // line three: panels and buttons
        ui.horizontal_wrapped(|ui| {
            let mut panels = vec![Panel::Block, Panel::Reputation, Panel::Notes];
            if npc.role == NpcRole::Companion {
                panels.push(Panel::Companion);
            }
            let open = self.open.entry(id.clone()).or_default();
            for p in panels {
                let on = open.contains(&p);
                let mut label = p.label().to_string();
                if p == Panel::Companion && (npc.pending_attributes > 0 || npc.pending_skills > 0 || npc.perks_left() > 0) {
                    label.push_str(" (!)");
                }
                if p == Panel::Notes && !npc.notes.trim().is_empty() {
                    label.push_str(" *");
                }
                if ui.selectable_label(on, label).clicked() {
                    if on {
                        open.remove(&p);
                    } else {
                        open.insert(p);
                    }
                }
            }
            ui.separator();
            if self.allow_edit && ui.button("edit").on_hover_text("change the party's copy in the NPC builder").clicked() {
                ops.push(Op::Edit(i));
            }
            if self.allow_edit && ui.button("make a character").on_hover_text("character creation, with what this npc has filled in; the npc stays").clicked() {
                ops.push(Op::Character(i));
            }
            if self.confirm_remove.as_deref() == Some(id.as_str()) {
                ui.colored_label(WARN, format!("remove {}?", npc.name()));
                if ui.button("yes, remove").clicked() {
                    ops.push(Op::Remove(id.clone()));
                    self.confirm_remove = None;
                }
                if ui.button("keep").clicked() {
                    self.confirm_remove = None;
                }
            } else if ui.button("remove").clicked() {
                self.confirm_remove = Some(id.clone());
            }
        });
        let open = self.open.get(&id).cloned().unwrap_or_default();
        if open.contains(&Panel::Companion) && npc.role == NpcRole::Companion {
            ui.separator();
            self.companion_panel(ui, i, ops);
        }
        if open.contains(&Panel::Reputation) {
            ui.separator();
            self.reputation_panel(ui, &npc, ops);
        }
        if open.contains(&Panel::Notes) {
            ui.separator();
            let mut notes = npc.notes.clone();
            if ui.add(egui::TextEdit::multiline(&mut notes).desired_rows(3).desired_width(f32::INFINITY)).changed() {
                let mut changed = npc.clone();
                changed.notes = notes;
                ops.push(Op::Save(Box::new(changed)));
            }
        }
        if open.contains(&Panel::Block) {
            ui.separator();
            let book = npc.source.clone().map(|s| format!("party copy of {s}")).unwrap_or_else(|| "party copy".into());
            block_ui(ui, &npc.dressed().to_block(&book));
        }
    }

    /// What a dog wears, from its owner's inventory.
    fn armor_ui(&self, ui: &mut egui::Ui, npc: &PartyNpc, ops: &mut Vec<Op>) {
        ui.horizontal_wrapped(|ui| {
            ui.label("wears");
            if npc.armor.is_empty() {
                ui.weak("nothing");
            }
            for a in &npc.armor {
                let tip = format!(
                    "+{} physical and +{} energy resistance, {}; click to take it off",
                    a.physical,
                    a.energy,
                    if a.head { "head" } else { "torso and legs" }
                );
                if ui.small_button(format!("{} x", a.name)).on_hover_text(tip).clicked() {
                    ops.push(Op::Undress(npc.id.clone(), a.id));
                }
            }
            let carried = self.dog_armor.get(&npc.id).map(Vec::as_slice).unwrap_or_default();
            if carried.is_empty() {
                ui.weak("(its owner carries no other dog armor)");
            } else {
                ui.menu_button("put on", |ui| {
                    for (id, name) in carried {
                        if ui.button(name).clicked() {
                            ops.push(Op::Dress(npc.id.clone(), *id));
                            ui.close_menu();
                        }
                    }
                });
            }
        });
    }

    fn reputation_panel(&mut self, ui: &mut egui::Ui, npc: &PartyNpc, ops: &mut Vec<Op>) {
        ui.label(header(ui, "REPUTATION"));
        if self.members.is_empty() {
            ui.label(egui::RichText::new("no characters in this party").weak());
            return;
        }
        let rows = self.reputation.get(&npc.id).cloned().unwrap_or_default();
        egui::Grid::new(("rep", &npc.id)).num_columns(4).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            for m in &self.members {
                let current = rows.iter().find(|r| r.character_id == m.id).cloned().unwrap_or(Reputation {
                    character_id: m.id.clone(),
                    rank: DEFAULT_REPUTATION,
                    negative: 0,
                    notes: String::new(),
                });
                let mut rep = current.clone();
                ui.label(m.name.as_str());
                let (name, _) = REPUTATION_RANKS[rep.rank.clamp(0, 5) as usize];
                egui::ComboBox::from_id_salt(("rank", &npc.id, &m.id))
                    .selected_text(format!("{} {name}", rep.rank))
                    .width(px(ui, 130.0))
                    .show_ui(ui, |ui| {
                        for (k, (name, text)) in REPUTATION_RANKS.iter().enumerate() {
                            ui.selectable_value(&mut rep.rank, k as i64, format!("{k} {name}")).on_hover_text(*text);
                        }
                    })
                    .response
                    .on_hover_text(REPUTATION_RANKS[rep.rank.clamp(0, 5) as usize].1);
                ui.horizontal(|ui| {
                    ui.label("negative influences");
                    if ui.small_button("-").clicked() {
                        rep.negative = (rep.negative - 1).max(0);
                    }
                    ui.label(egui::RichText::new(rep.negative.to_string()).strong());
                    if ui.small_button("+").clicked() {
                        rep.negative += 1;
                    }
                })
                .response
                .on_hover_text("each one increases the complication range of the next reputation test by 1");
                ui.add(egui::TextEdit::singleline(&mut rep.notes).hint_text("notes").desired_width(px(ui, 260.0)));
                ui.end_row();
                if rep != current {
                    ops.push(Op::SetRep(npc.id.clone(), rep));
                }
            }
        });
        ui.label(
            egui::RichText::new(
                "a character may use ATTRIBUTE + reputation rank in place of a skill when dealing with this NPC",
            )
            .weak(),
        );
    }

    fn companion_panel(&mut self, ui: &mut egui::Ui, i: usize, ops: &mut Vec<Op>) {
        let npc = self.npcs[i].clone();
        let id = npc.id.clone();
        let owner_level = npc.owner_id.as_deref().and_then(|o| self.member_level(o));
        ui.horizontal(|ui| {
            ui.label(header(ui, "COMPANION"));
            ui.label("name");
            let mut name = npc.draft.name.clone();
            if ui.add(egui::TextEdit::singleline(&mut name).id_salt(("companion_name", &id)).desired_width(px(ui, 200.0))).changed() {
                let mut changed = npc.clone();
                changed.draft.name = name;
                ops.push(Op::Save(Box::new(changed)));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("level {}", npc.draft.level));
            match owner_level {
                Some(l) if l > npc.draft.level => {
                    ui.colored_label(WARN, format!("behind its owner (level {l})"));
                    if ui.button(format!("level up to {l}")).clicked() {
                        ops.push(Op::SyncLevel(i));
                    }
                }
                Some(l) => {
                    ui.label(egui::RichText::new(format!("same as its owner ({l})")).weak());
                }
                None => {
                    ui.label(egui::RichText::new("no owner").weak());
                }
            }
        });
        let creature = npc.draft.is_creature();
        if npc.pending_attributes > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} attribute point(s) to spend:", npc.pending_attributes));
                let names: Vec<&str> = if creature { vec!["Body", "Mind"] } else { SPECIAL_NAMES.to_vec() };
                for (k, name) in names.iter().enumerate() {
                    let tip = if (creature && k == 0) || (!creature && k == 2) { " (also +1 HP)" } else { "" };
                    if ui.small_button(format!("+{name}")).on_hover_text(format!("+1 {name}{tip}")).clicked() {
                        let mut changed = npc.clone();
                        if changed.spend_attribute(k).is_ok() {
                            ops.push(Op::Save(Box::new(changed)));
                        }
                    }
                }
            });
        }
        if npc.pending_skills > 0 && !creature {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} skill rank(s) to spend:", npc.pending_skills));
                let pick = self.skill_pick.entry(id.clone()).or_insert(0);
                egui::ComboBox::from_id_salt(("skill", &id))
                    .selected_text(format!("{} ({})", SKILL_COLUMNS[*pick].1, npc.draft.skills[*pick]))
                    .show_ui(ui, |ui| {
                        for (k, (_, name)) in SKILL_COLUMNS.iter().enumerate() {
                            ui.selectable_value(pick, k, format!("{name} ({})", npc.draft.skills[k]));
                        }
                    });
                if ui.small_button("+1").clicked() {
                    let mut changed = npc.clone();
                    if changed.spend_skill(*pick).is_ok() {
                        ops.push(Op::Save(Box::new(changed)));
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "companion perks: {} of {} (one at level 5 and every 5 levels)",
                npc.companion_perks.len(),
                npc.perks_allowed()
            ));
            if !npc.companion_perks.is_empty() {
                ui.label(egui::RichText::new(npc.companion_perks.join(", ")).strong());
            }
        });
        if npc.perks_left() > 0 {
            ui.horizontal_wrapped(|ui| {
                let available: Vec<&NamedText> = self
                    .companion_perks
                    .iter()
                    .filter(|p| !p.name.as_deref().is_some_and(|name| npc.companion_perks.iter().any(|t| t == name) || npc.draft.has_ability(name)))
                    .collect();
                let pick = self.perk_pick.entry(id.clone()).or_insert(0);
                if *pick >= available.len() {
                    *pick = 0;
                }
                if let Some(current) = available.get(*pick) {
                    egui::ComboBox::from_id_salt(("perk", &id))
                        .selected_text(current.name.clone().unwrap_or_default())
                        .width(px(ui, 200.0))
                        .show_ui(ui, |ui| {
                            for (k, p) in available.iter().enumerate() {
                                ui.selectable_value(pick, k, p.name.clone().unwrap_or_default())
                                    .on_hover_text(p.text.as_str());
                            }
                        })
                        .response
                        .on_hover_text(current.text.as_str());
                    if ui.button("take perk").clicked() {
                        let mut changed = npc.clone();
                        match changed.add_companion_perk(current) {
                            Ok(()) => ops.push(Op::Save(Box::new(changed))),
                            Err(e) => self.message = Some((false, e)),
                        }
                    }
                }
            });
        }
        ui.label(
            egui::RichText::new(
                "companions act on their owner's turn, take free minor actions, and only take major actions at \
                 difficulty 0 unless commanded; at 0 HP they are defeated, and back at 1 HP after the fight",
            )
            .weak(),
        );
    }

    fn apply(&mut self, ops: Vec<Op>, runtime: &Runtime, db: &Db) {
        if ops.is_empty() {
            return;
        }
        let mut reload = false;
        for op in ops {
            let result = match op {
                Op::Save(npc) => {
                    let r = runtime.block_on(db.save_party_npc(&npc));
                    if r.is_ok() {
                        if let Some(slot) = self.npcs.iter_mut().find(|n| n.id == npc.id) {
                            *slot = *npc;
                        }
                    } else {
                        reload = true;
                    }
                    r
                }
                Op::Dress(..) | Op::Undress(..) => {
                    reload = true;
                    let r = match &op {
                        Op::Dress(id, piece) => runtime.block_on(db.dress_dog(id, *piece)),
                        Op::Undress(id, piece) => runtime.block_on(db.undress_dog(id, *piece)),
                        _ => unreachable!(),
                    };
                    r.map(|npc| {
                        // the owner's inventory changed
                        if let Some(owner) = &npc.owner_id {
                            fallout_net::mark_changed(owner);
                        }
                    })
                }
                Op::Remove(id) => {
                    reload = true;
                    if let Some(owner) = self.npcs.iter().find(|n| n.id == id && !n.armor.is_empty()).and_then(|n| n.owner_id.as_ref()) {
                        fallout_net::mark_changed(owner);
                    }
                    runtime.block_on(db.remove_party_npc(&id))
                }
                Op::Swap(a, b) => {
                    reload = true;
                    runtime.block_on(db.swap_party_npcs(&self.npcs[a], &self.npcs[b]))
                }
                Op::SetRep(npc_id, rep) => {
                    let r = runtime.block_on(db.set_npc_reputation(&npc_id, &rep));
                    if r.is_ok() {
                        let rows = self.reputation.entry(npc_id).or_default();
                        match rows.iter_mut().find(|x| x.character_id == rep.character_id) {
                            Some(x) => *x = rep,
                            None => rows.push(rep),
                        }
                    }
                    r
                }
                Op::Character(i) => {
                    self.to_character = self.npcs.get(i).map(|n| Box::new(n.draft.clone()));
                    Ok(())
                }
                Op::Edit(i) => {
                    let npc = self.npcs[i].clone();
                    let title = format!("editing {} (party copy)", npc.name());
                    self.builder = Some(Builder::for_party(runtime, db, npc, title));
                    Ok(())
                }
                Op::SyncLevel(i) => {
                    let mut npc = self.npcs[i].clone();
                    match runtime.block_on(db.sync_companion_level(&mut npc)) {
                        Ok(notes) => {
                            let r = runtime.block_on(db.save_party_npc(&npc));
                            if r.is_ok() {
                                self.message = Some((true, format!("{}: {}", npc.name(), notes.join(", "))));
                                self.npcs[i] = npc;
                            }
                            r
                        }
                        Err(e) => Err(e),
                    }
                }
            };
            if let Err(e) = result {
                self.say(false, e.to_string());
            }
        }
        if reload {
            self.reload(runtime, db);
        }
    }
}

#[cfg(computer)]
#[path = "tui/page_roster.rs"]
pub(crate) mod tui;

#[cfg(test)]
mod tests {
    use super::*;

    /// On a copy of the database in FALLOUT_DB: an open reputation list stays
    /// the way it is from frame to frame, at any width.
    #[test]
    #[ignore]
    fn the_reputation_list_holds_still_and_npcs_get_names() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_roster_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        let db = rt.block_on(Db::open_and_migrate(&path)).unwrap();
        let party = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted && c.party_id != fallout_db::NIL_ID).unwrap().party_id;
        let mut d = fallout_db::NpcDraft::new(fallout_db::NpcKind::Character);
        (d.name, d.health) = ("Mario Luigi".into(), Some(10));
        let npc = PartyNpc::new(&party, d, Some("Doctor".into()), NpcRole::Npc, None);
        rt.block_on(db.save_party_npc(&npc)).unwrap();
        let mut roster = Roster::new(&party, None);
        roster.open.insert(npc.id.clone(), HashSet::from([Panel::Reputation]));
        for width in [500.0, 700.0, 900.0, 1300.0] {
            let ctx = egui::Context::default();
            let mut frame = || {
                let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 3000.0)));
                let out = ctx.run(egui::RawInput { screen_rect, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| roster.show(ui, &rt, &db));
                });
                let place = |s: &egui::epaint::ClippedShape| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos.round())),
                    _ => None,
                };
                out.shapes.iter().filter_map(place).collect::<Vec<_>>()
            };
            (0..4).for_each(|_| drop(frame()));
            let (a, b, c) = (frame(), frame(), frame());
            assert!(a.iter().any(|(t, _)| t == "Mario Luigi (Doctor)") && a.iter().any(|(t, _)| t == "negative influences"), "{a:?}");
            assert_eq!(a, b, "at {width}");
            assert_eq!(b, c, "at {width}");
        }
        let _ = std::fs::remove_file(path);
    }
}
