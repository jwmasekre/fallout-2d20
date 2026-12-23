//! The outline: everything in the campaign on the left, and the questions
//! about one part of it on the right.

use std::collections::HashSet;

use eframe::egui;
use fallout_app::scale::px;
use fallout_app::widgets::header;
use fallout_core::campaign::check::gap_text;
use fallout_core::campaign::slots::{slots_of, CAMPAIGN};
use fallout_core::campaign::{templates, Kind, Node, Status};
use fallout_core::campaign::pacing::quest_reward;
use fallout_core::Rng;
use fallout_db::new_id;

use crate::campaigns_page::{link_party, party_box};
use crate::fight;
use crate::open::{Env, Open};
use crate::parts::{examples, level_box, slot_ui, status_color, WARN};

pub struct OutlinePage {
    /// Quests and acts that show what's in them, and chapters that don't.
    toggled: HashSet<String>,
    search: String,
    picker: fight::Picker,
    /// The shape of the next quest.
    shape: String,
    side: bool,
    rng: Rng,
}

impl Default for OutlinePage {
    fn default() -> OutlinePage {
        OutlinePage { toggled: HashSet::new(), search: String::new(), picker: Default::default(), shape: "job".into(), side: false, rng: Rng::from_time() }
    }
}

enum Do {
    Up,
    Down,
    Copy,
    Remove,
    Into(Option<String>),
    Add(Kind),
    AddQuest,
    Select(Option<String>),
    Send,
}

/// What a node of this kind can be put in.
fn homes<'a>(open: &'a Open, n: &Node) -> Vec<&'a Node> {
    open.pace.order.iter().filter_map(|id| open.o.node(id)).filter(|p| p.kind.holds().contains(&n.kind)).collect()
}

impl OutlinePage {
    fn shows_inside(&self, n: &Node) -> bool {
        (n.kind == Kind::Chapter) != self.toggled.contains(&n.id)
    }

    /// Selects a node, and opens everything it's in.
    pub fn reveal(&mut self, open: &mut Open, id: &str) {
        for n in open.o.lineage(id).into_iter().skip(1) {
            if !self.shows_inside(n) && !self.toggled.remove(&n.id) {
                self.toggled.insert(n.id.clone());
            }
        }
        open.selected = Some(id.to_string());
        self.picker = Default::default();
    }

    pub fn show(&mut self, ui: &mut egui::Ui, open: &mut Open, env: &Env) {
        let wide = ui.available_width();
        egui::SidePanel::left("tree").resizable(true).default_width((wide * 0.36).min(px(ui, 430.0))).width_range(px(ui, 180.0)..=wide * 0.6).show_inside(ui, |ui| {
            self.tree(ui, open);
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            // each part starts at its top
            egui::ScrollArea::vertical().id_salt(("part", open.selected.as_deref())).auto_shrink([false, false]).show(ui, |ui| {
                match open.selected.clone().filter(|id| open.o.node(id).is_some()) {
                    Some(id) => self.node_ui(ui, open, env, &id),
                    None => self.campaign_ui(ui, open),
                }
            });
        });
    }

    fn tree(&mut self, ui: &mut egui::Ui, open: &mut Open) {
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("find").desired_width(f32::INFINITY));
        let mut go = None;
        egui::ScrollArea::both().id_salt("tree_rows").auto_shrink([false, false]).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let name = egui::RichText::new(open.o.campaign.name.as_str()).strong();
            if ui.selectable_label(open.selected.is_none(), name).clicked() {
                go = Some(Do::Select(None));
            }
            let search = self.search.trim().to_lowercase();
            for n in open.pace.order.iter().filter_map(|id| open.o.node(id)) {
                let inside = open.o.lineage(&n.id);
                if search.is_empty() {
                    if inside.iter().skip(1).any(|p| !self.shows_inside(p)) {
                        continue;
                    }
                } else if !n.title.to_lowercase().contains(&search) && !n.slots.values().any(|t| t.to_lowercase().contains(&search)) {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.add_space(px(ui, 14.0) * inside.len() as f32);
                    if n.kind != Kind::Scene && search.is_empty() {
                        let shown = self.shows_inside(n);
                        if ui.small_button(if shown { "-" } else { "+" }).on_hover_text("show / hide what's in it").clicked() && !self.toggled.remove(&n.id) {
                            self.toggled.insert(n.id.clone());
                        }
                    }
                    let at = open.pace.at.get(&n.id);
                    let mut text = egui::RichText::new(if n.title.trim().is_empty() { "(no title)" } else { n.title.as_str() }).color(status_color(ui, n.status));
                    if n.kind == Kind::Chapter {
                        text = text.strong();
                    }
                    if n.status == Status::Skipped {
                        text = text.strikethrough();
                    }
                    if ui.selectable_label(open.selected.as_deref() == Some(&n.id), text).clicked() {
                        go = Some(Do::Select(Some(n.id.clone())));
                    }
                    if let Some(a) = at.filter(|_| n.kind != Kind::Act) {
                        let r = ui.weak(format!("level {}{}", a.level, if n.optional { ", optional" } else { "" }));
                        r.on_hover_text(if a.counted { "about where they'll be by then" } else { "about where they'd be by then; it isn't counted, because they aren't expected to do it" });
                    }
                    if open.pace.gaps.iter().any(|g| g.node.as_deref() == Some(&n.id)) {
                        ui.colored_label(WARN, "!").on_hover_text("not the level it's written for");
                    }
                });
            }
            ui.add_space(px(ui, 6.0));
            if ui.button("add a chapter").clicked() {
                go = Some(Do::Add(Kind::Chapter));
            }
        });
        match go {
            Some(Do::Select(Some(id))) => self.reveal(open, &id),
            Some(Do::Select(None)) => open.selected = None,
            Some(Do::Add(kind)) => self.add(open, None, kind, "A new chapter"),
            _ => {}
        }
    }

    fn add(&mut self, open: &mut Open, parent: Option<&str>, kind: Kind, title: &str) {
        let mut n = Node::new(new_id(), kind, title);
        n.parent = parent.map(str::to_string);
        n.sort = open.o.next_sort(parent);
        let id = n.id.clone();
        open.o.nodes.push(n);
        self.reveal(open, &id);
    }

    fn campaign_ui(&mut self, ui: &mut egui::Ui, open: &mut Open) {
        ui.label(header(ui, "CAMPAIGN"));
        let c = &mut open.o.campaign;
        ui.add(egui::TextEdit::singleline(&mut c.name).font(egui::TextStyle::Heading).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            ui.label("starts at level");
            ui.add(egui::DragValue::new(&mut c.start_level).range(1..=50));
            ui.label("with");
            ui.add(egui::DragValue::new(&mut c.characters).range(1..=12).suffix(" characters"));
            ui.label("and should end at");
            level_box(ui, &mut c.end_level, open.pace.end.level);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("levels come from");
            ui.radio_value(&mut c.milestones, false, "XP");
            ui.radio_value(&mut c.milestones, true, "milestones").on_hover_text("tick \"they gain a level after this\" on quests");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("party");
            if let Some(p) = party_box(ui, "party", &open.codex, c.party_id.as_deref()) {
                link_party(c, &open.codex, p);
            }
            if let Some((n, real)) = c.party_id.as_deref().and_then(|p| open.codex.party(p)) {
                ui.weak(format!("{n} characters, about level {}", real.level));
                if (c.characters, c.start_level) != (n, real.level) && ui.button("start with them as they are").clicked() {
                    (c.characters, c.start_level) = (n, real.level);
                }
            }
        });
        ui.label(format!("they'll be about level {} at the end", open.pace.end.text()));
        for a in open.advice.iter().filter(|a| a.node.is_none()) {
            ui.colored_label(ui.visuals().warn_fg_color, a.text.as_str());
        }
        if let Some(s) = templates::campaign_shape(&c.template) {
            examples(ui, s.examples);
        }
        ui.separator();
        for s in CAMPAIGN {
            edit_slot(ui, "campaign", s, &mut c.slots, &mut self.rng);
        }
    }

    fn node_ui(&mut self, ui: &mut egui::Ui, open: &mut Open, env: &Env, id: &str) {
        let mut act: Option<Do> = None;
        let Some(old) = open.o.node(id).cloned() else { return };
        let mut n = old.clone();
        ui.horizontal_wrapped(|ui| {
            for p in open.o.lineage(id).into_iter().skip(1).collect::<Vec<_>>().into_iter().rev() {
                if ui.link(p.title.as_str()).clicked() {
                    act = Some(Do::Select(Some(p.id.clone())));
                }
                ui.weak(">");
            }
            ui.label(header(ui, &n.kind.label().to_uppercase()));
        });
        ui.add(egui::TextEdit::singleline(&mut n.title).id_salt((id, "title")).font(egui::TextStyle::Heading).desired_width(f32::INFINITY));
        if !n.guide.is_empty() {
            ui.weak(n.guide.as_str());
        }
        ui.horizontal_wrapped(|ui| {
            for (label, tip, what) in [("up", "earlier", Do::Up), ("down", "later", Do::Down), ("copy", "a second one, right after it", Do::Copy), ("delete", "with everything in it; undo brings it back", Do::Remove)] {
                if ui.button(label).on_hover_text(tip).clicked() {
                    act = Some(what);
                }
            }
            let places = homes(open, &n);
            if n.kind != Kind::Chapter && places.len() > 1 {
                ui.label("in");
                let now = n.parent.as_deref().and_then(|p| open.o.node(p)).map_or("", |p| p.title.as_str());
                egui::ComboBox::from_id_salt("home").selected_text(now).show_ui(ui, |ui| {
                    for p in places {
                        if ui.selectable_label(n.parent.as_deref() == Some(&p.id), p.title.as_str()).clicked() {
                            act = Some(Do::Into(Some(p.id.clone())));
                        }
                    }
                });
            }
            ui.label("it's");
            egui::ComboBox::from_id_salt("status").selected_text(n.status.label()).show_ui(ui, |ui| {
                for s in Status::ALL {
                    ui.selectable_value(&mut n.status, *s, s.label());
                }
            });
        });
        let at = open.pace.at.get(id).copied().unwrap_or_default();
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new(format!("characters will be roughly level {} here", at.text())).strong())
            .on_hover_text("the range is with as little as possible before it, and with everything there is");
        if !at.counted {
            ui.weak("not counted for what comes after: it's on a path they aren't expected to take, or was skipped");
        }
        self.facts(ui, open, &mut n, at.level);
        for a in open.advice.iter().filter(|a| a.node.as_deref() == Some(id)) {
            ui.colored_label(ui.visuals().warn_fg_color, a.text.as_str());
        }
        self.links(ui, open, id, &mut act);
        self.inside(ui, open, &n, &mut act);
        ui.separator();
        for s in slots_of(n.kind) {
            edit_slot(ui, id, s, &mut n.slots, &mut self.rng);
        }
        ui.add_space(px(ui, 10.0));
        self.cast(ui, open, &mut n);
        if n.kind == Kind::Scene {
            ui.add_space(px(ui, 10.0));
            ui.label(header(ui, "FIGHT AND CHALLENGES"));
            fight::show(ui, &mut n.fight, &mut self.picker, &open.codex.npcs, at.level, open.o.campaign.characters);
            if !n.fight.foes.is_empty() {
                let party = open.o.campaign.party_id.is_some();
                let r = ui.add_enabled(party, egui::Button::new("send the fight to the main program"));
                if r.on_hover_text("a new encounter for the party, ready to run").on_disabled_hover_text("link the campaign to a party first (at the top of the outline)").clicked() {
                    act = Some(Do::Send);
                }
            }
        }
        ui.add_space(px(ui, 40.0));
        if n != old {
            if let Some(there) = open.o.node_mut(id) {
                *there = n;
            }
        }
        if let Some(a) = act {
            self.apply(open, env, id, a);
        }
    }

    fn facts(&mut self, ui: &mut egui::Ui, open: &Open, n: &mut Node, level: i64) {
        let milestones = open.o.campaign.milestones;
        ui.horizontal_wrapped(|ui| {
            match n.kind {
                Kind::Quest => {
                    ui.radio_value(&mut n.optional, false, "main quest");
                    ui.radio_value(&mut n.optional, true, "side quest");
                }
                Kind::Scene | Kind::Act => {
                    ui.checkbox(&mut n.optional, "optional");
                }
                Kind::Chapter => {}
            }
            if n.optional {
                ui.checkbox(&mut n.expected, "I expect them to do it").on_hover_text("counts towards the level they'll be afterwards");
            }
        });
        if n.kind == Kind::Quest {
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut n.major, false, "minor").on_hover_text("done in a session or two");
                ui.radio_value(&mut n.major, true, "major").on_hover_text("several sessions, twice the XP");
                if !milestones {
                    ui.weak(format!("finishing it gives everyone about {} XP", quest_reward(&open.o, n, level)));
                }
            });
        }
        if matches!(n.kind, Kind::Quest | Kind::Chapter) {
            ui.horizontal_wrapped(|ui| {
                ui.label("written for level");
                level_box(ui, &mut n.level, level);
                ui.label("up to");
                let from = n.level.unwrap_or(level);
                level_box(ui, &mut n.level_to, from + 2);
            });
            for g in open.pace.gaps.iter().filter(|g| g.node.as_deref() == Some(&n.id) && !g.over) {
                ui.weak(format!("the levels page can fill this: {}", gap_text(&open.o, g)));
            }
        }
        if milestones && n.kind != Kind::Scene {
            ui.checkbox(&mut n.milestone, "they gain a level after this");
        }
        if n.kind == Kind::Chapter && !milestones {
            ui.horizontal_wrapped(|ui| {
                ui.label("XP from random encounters and the like");
                ui.add(egui::DragValue::new(&mut n.allowance).range(0..=20_000).speed(5)).on_hover_text("what isn't written down here: spread over the chapter's quests");
            });
        }
    }

    fn links(&mut self, ui: &mut egui::Ui, open: &Open, id: &str, act: &mut Option<Do>) {
        for l in open.o.links.iter().filter(|l| l.from == id || l.to == id) {
            let from_here = l.from == id;
            let other = if from_here { &l.to } else { &l.from };
            let Some(o) = open.o.node(other) else { continue };
            use fallout_core::campaign::LinkKind::*;
            let word = match (l.kind, from_here) {
                (Unlocks, true) => "unlocks",
                (Unlocks, false) => "after",
                (Choice, true) => "one way on",
                (Choice, false) => "one way on from",
                (Leads, true) => "points to",
                (Leads, false) => "pointed to by",
            };
            ui.horizontal_wrapped(|ui| {
                ui.weak(word);
                if ui.link(o.title.as_str()).on_hover_text("links are made on the map").clicked() {
                    *act = Some(Do::Select(Some(o.id.clone())));
                }
                if !l.label.is_empty() {
                    ui.weak(format!("({})", l.label));
                }
            });
        }
    }

    fn inside(&mut self, ui: &mut egui::Ui, open: &Open, n: &Node, act: &mut Option<Do>) {
        ui.horizontal_wrapped(|ui| match n.kind {
            Kind::Chapter => {
                if ui.button("add a quest").clicked() {
                    *act = Some(Do::AddQuest);
                }
                let shape = templates::quest_shape(&self.shape);
                egui::ComboBox::from_id_salt("shape").width(px(ui, 200.0)).selected_text(shape.map_or("", |s| s.label)).show_ui(ui, |ui| {
                    for s in templates::QUESTS {
                        ui.selectable_value(&mut self.shape, s.key.to_string(), s.label).on_hover_text(s.about);
                    }
                });
                ui.checkbox(&mut self.side, "side quest");
                if let Some(s) = shape {
                    ui.weak(s.about);
                    examples(ui, s.examples);
                }
            }
            Kind::Quest => {
                for (label, kind) in [("add an act", Kind::Act), ("add a scene", Kind::Scene)] {
                    if ui.button(label).clicked() {
                        *act = Some(Do::Add(kind));
                    }
                }
            }
            Kind::Act => {
                if ui.button("add a scene").clicked() {
                    *act = Some(Do::Add(Kind::Scene));
                }
            }
            Kind::Scene => {}
        });
        for k in open.o.children(Some(&n.id)) {
            ui.horizontal_wrapped(|ui| {
                ui.weak("-");
                if ui.link(k.title.as_str()).clicked() {
                    *act = Some(Do::Select(Some(k.id.clone())));
                }
                if let Some(a) = open.pace.at.get(&k.id) {
                    ui.weak(format!("level {}", a.level));
                }
            });
        }
    }

    /// Who and what from the cast page appears here.
    fn cast(&mut self, ui: &mut egui::Ui, open: &Open, n: &mut Node) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("in it");
            let mut gone = None;
            for e in n.entries.iter().filter_map(|e| open.o.entry(e)) {
                if ui.button(format!("{} x", e.name)).on_hover_text(format!("{}\n(click to take it out)", e.notes)).clicked() {
                    gone = Some(e.id.clone());
                }
            }
            if let Some(g) = gone {
                n.entries.retain(|e| *e != g);
            }
            let left: Vec<_> = open.o.entries.iter().filter(|e| !n.entries.contains(&e.id)).collect();
            if open.o.entries.is_empty() {
                ui.weak("people, places and clues from the cast page can be put here");
            } else if !left.is_empty() {
                egui::ComboBox::from_id_salt("cast").selected_text("add").show_ui(ui, |ui| {
                    for e in left {
                        if ui.selectable_label(false, format!("{} ({})", e.name, e.kind.label())).clicked() {
                            n.entries.push(e.id.clone());
                        }
                    }
                });
            }
        });
    }

    fn apply(&mut self, open: &mut Open, env: &Env, id: &str, act: Do) {
        match act {
            Do::Select(Some(to)) => self.reveal(open, &to),
            Do::Select(None) => open.selected = None,
            Do::Up => step(open, id, -1),
            Do::Down => step(open, id, 1),
            Do::Copy => {
                if let Some(new) = templates::duplicate(&mut open.o, id, &mut new_id) {
                    self.reveal(open, &new);
                }
            }
            Do::Remove => {
                let up = open.o.node(id).and_then(|n| n.parent.clone());
                open.o.remove(id);
                open.selected = up;
            }
            Do::Into(parent) => {
                let sort = open.o.next_sort(parent.as_deref());
                if let Some(n) = open.o.node_mut(id) {
                    (n.parent, n.sort, n.place) = (parent, sort, None);
                }
                self.reveal(open, id);
            }
            Do::Add(kind) => self.add(open, Some(id), kind, if kind == Kind::Act { "A new act" } else { "A new scene" }),
            Do::AddQuest => {
                let new = templates::add_quest(&mut open.o, Some(id), &self.shape, self.side, &mut new_id);
                self.reveal(open, &new);
            }
            Do::Send => {
                let (Some(n), Some(party)) = (open.o.node(id), open.o.campaign.party_id.clone()) else { return };
                let (npcs, note) = fight::to_stage(&n.fight);
                let mut notes = vec![format!("From \"{}\"", open.o.campaign.name)];
                notes.extend(["happens", "stakes"].iter().map(|k| n.slot(k).to_string()));
                notes.push(note);
                notes.retain(|t| !t.is_empty());
                let title = if n.title.trim().is_empty() { "A fight".to_string() } else { n.title.clone() };
                match env.runtime.block_on(env.db.stage_fight(&party, &title, &notes.join("\n"), &npcs)) {
                    Ok(_) => open.say(true, format!("\"{title}\" is in the main program, with the party's encounters")),
                    Err(e) => open.say(false, format!("not sent: {e}")),
                }
            }
        }
    }
}

fn edit_slot(ui: &mut egui::Ui, id: &str, s: &fallout_core::campaign::Slot, slots: &mut std::collections::BTreeMap<String, String>, rng: &mut Rng) {
    let mut text = slots.get(s.key).cloned().unwrap_or_default();
    let before = text.clone();
    slot_ui(ui, id, s, &mut text, rng);
    if text != before {
        if text.is_empty() {
            slots.remove(s.key);
        } else {
            slots.insert(s.key.to_string(), text);
        }
    }
}

/// Changes places with the one before or after it.
pub fn step(open: &mut Open, id: &str, by: i64) {
    let Some(parent) = open.o.node(id).map(|n| n.parent.clone()) else { return };
    let mut ids: Vec<String> = open.o.children(parent.as_deref()).iter().map(|n| n.id.clone()).collect();
    let Some(at) = ids.iter().position(|i| i == id) else { return };
    let to = at as i64 + by;
    if to < 0 || to >= ids.len() as i64 {
        return;
    }
    ids.swap(at, to as usize);
    for (k, i) in ids.iter().enumerate() {
        if let Some(n) = open.o.node_mut(i) {
            n.sort = k as i64;
        }
    }
}
