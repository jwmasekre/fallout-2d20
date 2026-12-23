//! At the table: what's open now, what was decided, and how the party keeps
//! up with the plan.

use eframe::egui;
use fallout_app::scale::px;
use fallout_app::widgets::header;
use fallout_core::campaign::{pace, EntryKind, Kind, LogKind, LogLine, Node, Status};
use fallout_db::new_id;

use crate::open::Open;
use crate::parts::status_color;

#[derive(Default)]
pub struct PlayPage {
    note: String,
    /// What the next line is about.
    about: Option<String>,
    decision: bool,
}

fn log(open: &mut Open, node: Option<String>, kind: LogKind, text: String) {
    let line = LogLine { id: new_id(), session: open.o.campaign.session, date: open.today.clone(), node, kind, text };
    open.o.log.push(line);
}

pub fn set_status(open: &mut Open, id: &str, to: Status) {
    let Some(n) = open.o.node_mut(id) else { return };
    if n.status == to {
        return;
    }
    n.status = to;
    let quest = n.kind == Kind::Quest;
    if quest {
        log(open, Some(id.to_string()), LogKind::Status, to.label().to_string());
    }
}

/// Quests under way, those they could start, and those that could be started
/// but are in a later chapter.
fn on_offer(open: &Open) -> [Vec<Node>; 3] {
    let quests = open.pace.order.iter().filter_map(|id| open.o.node(id)).filter(|n| n.kind == Kind::Quest);
    let left: Vec<&Node> = quests.filter(|n| !n.status.over() && !open.o.lineage(&n.id).iter().any(|p| p.status.over())).collect();
    // the chapter they're in has the first main quest that's left
    let chapters = open.o.children(None);
    let chapter = |n: &Node| open.o.lineage(&n.id).last().and_then(|top| chapters.iter().position(|c| c.id == top.id)).unwrap_or(0);
    let main = left.iter().filter(|n| !n.optional && open.pace.at.get(&n.id).is_some_and(|a| a.counted));
    let now = main.map(|n| chapter(n)).min().unwrap_or(usize::MAX);
    let mut out: [Vec<Node>; 3] = Default::default();
    for n in left {
        if n.status == Status::Active {
            out[0].push(n.clone());
        } else if open.o.unlocked(&n.id) {
            out[if chapter(n) <= now { 1 } else { 2 }].push(n.clone());
        }
    }
    out
}

/// A quest they could start.
fn offer(ui: &mut egui::Ui, open: &mut Open, q: &Node, go: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        if ui.link(q.title.as_str()).clicked() {
            *go = Some(q.id.clone());
        }
        let level = open.pace.at.get(&q.id).map_or(String::new(), |a| format!(", level {}", a.level));
        ui.weak(format!("{}{level}", if q.optional { "side quest" } else { "main quest" }));
        if ui.button("start").clicked() {
            set_status(open, &q.id, Status::Active);
        }
        if ui.button("skip").on_hover_text("they won't do it").clicked() {
            set_status(open, &q.id, Status::Skipped);
        }
    });
    if !q.slot("trigger").is_empty() {
        ui.weak(q.slot("trigger"));
    }
}

impl PlayPage {
    /// Returns a node to open.
    pub fn show(&mut self, ui: &mut egui::Ui, open: &mut Open) -> Option<String> {
        let mut go = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(format!("session {}", open.o.campaign.session));
                if ui.button("next session").clicked() {
                    open.o.campaign.session += 1;
                }
                if open.o.campaign.session > 1 && ui.button("back one").clicked() {
                    open.o.campaign.session -= 1;
                }
            });
            self.party(ui, open);
            let [active, next, later] = on_offer(open);
            ui.add_space(px(ui, 8.0));
            ui.label(header(ui, "UNDER WAY"));
            if active.is_empty() {
                ui.weak("no quest yet: start one below");
            }
            for q in &active {
                self.quest(ui, open, q, &mut go);
            }
            ui.add_space(px(ui, 8.0));
            ui.label(header(ui, "AVAILABLE NOW"));
            if next.is_empty() {
                ui.weak("nothing more until something is finished");
            }
            for q in &next {
                offer(ui, open, q, &mut go);
            }
            if !later.is_empty() {
                ui.collapsing("in later chapters", |ui| later.iter().for_each(|q| offer(ui, open, q, &mut go)));
            }
            let clocks: Vec<_> = open.o.entries.iter().filter(|e| e.kind == EntryKind::Deadline).collect();
            if !clocks.is_empty() {
                ui.add_space(px(ui, 8.0));
                ui.label(header(ui, "DEADLINES"));
                for e in clocks {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(e.name.as_str());
                        ui.label(e.notes.as_str());
                    });
                }
            }
            ui.add_space(px(ui, 8.0));
            self.log_ui(ui, open, &active);
        });
        go
    }

    fn party(&self, ui: &mut egui::Ui, open: &Open) {
        let Some(id) = open.o.campaign.party_id.as_deref() else {
            ui.weak("link the campaign to a party (at the top of the outline) to compare its real level with the plan");
            return;
        };
        let Some((n, real)) = open.codex.party(id) else {
            ui.weak("the party has no finished characters yet");
            return;
        };
        let plan = pace(&open.o, None);
        // where the plan says they'd be: at the first quest that isn't over
        let at = plan.order.iter().filter_map(|id| open.o.node(id)).find(|n| n.kind == Kind::Quest && !n.status.over() && plan.at.get(&n.id).is_some_and(|a| a.counted));
        let planned = at.and_then(|n| plan.at.get(&n.id)).map_or((plan.end.level, plan.end.xp), |a| (a.level, a.xp));
        let name = open.codex.party_name(id);
        let words = match real.xp - planned.1 {
            d if d.abs() < 20 => "right on the plan".to_string(),
            d if d > 0 => format!("{d} XP ahead of the plan"),
            d => format!("{} XP behind the plan", -d),
        };
        ui.label(format!("{name}: {n} characters, about level {} ({} XP); the plan was level {} by now. {words}", real.level, real.xp, planned.0));
        if n != open.o.campaign.characters {
            ui.weak(format!("fights are measured for {} characters: change that at the top of the outline", open.o.campaign.characters));
        }
    }

    fn quest(&mut self, ui: &mut egui::Ui, open: &mut Open, q: &Node, go: &mut Option<String>) {
        ui.horizontal_wrapped(|ui| {
            if ui.link(egui::RichText::new(q.title.as_str()).strong()).clicked() {
                *go = Some(q.id.clone());
            }
            for (label, to) in [("done", Status::Done), ("failed", Status::Failed), ("not started after all", Status::Planned)] {
                if ui.button(label).clicked() {
                    set_status(open, &q.id, to);
                    if to.over() {
                        // what comes of it is written down next
                        (self.about, self.decision) = (Some(q.id.clone()), true);
                    }
                }
            }
        });
        ui.indent(&q.id, |ui| {
            let scenes: Vec<Node> = open.pace.order.iter().filter_map(|id| open.o.node(id)).filter(|n| n.kind == Kind::Scene && open.o.lineage(&n.id).iter().any(|p| p.id == q.id)).cloned().collect();
            for s in scenes {
                ui.horizontal_wrapped(|ui| {
                    let mut done = s.status == Status::Done;
                    if ui.checkbox(&mut done, "").changed() {
                        set_status(open, &s.id, if done { Status::Done } else { Status::Planned });
                    }
                    if ui.link(egui::RichText::new(s.title.as_str()).color(status_color(ui, s.status))).clicked() {
                        *go = Some(s.id.clone());
                    }
                    if !s.fight.foes.is_empty() {
                        let level = open.pace.at.get(&s.id).map_or(1, |a| a.level);
                        let a = fallout_core::campaign::pacing::fight_advice(&s.fight, level, open.o.campaign.characters);
                        ui.weak(format!("fight: {} at level {level}", a.word));
                    }
                });
            }
            for key in ["decision", "outcomes", "fallout"] {
                if !q.slot(key).is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(key);
                        ui.label(q.slot(key));
                    });
                }
            }
        });
    }

    fn log_ui(&mut self, ui: &mut egui::Ui, open: &mut Open, active: &[Node]) {
        ui.label(header(ui, "WHAT HAPPENED"));
        if self.about.as_ref().is_some_and(|id| open.o.node(id).is_none()) {
            self.about = None;
        }
        ui.horizontal_wrapped(|ui| {
            let title = |id: &str| open.o.node(id).map_or(String::new(), |n| n.title.clone());
            egui::ComboBox::from_id_salt("about").selected_text(self.about.as_deref().map_or("in general".into(), title)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.about, None, "in general");
                let mut list: Vec<(String, String)> = active.iter().map(|q| (q.id.clone(), q.title.clone())).collect();
                if let Some(a) = self.about.clone().filter(|a| list.iter().all(|l| l.0 != *a)) {
                    let t = title(&a);
                    list.push((a, t));
                }
                for (id, t) in list {
                    ui.selectable_value(&mut self.about, Some(id), t);
                }
            });
            ui.checkbox(&mut self.decision, "a decision");
        });
        ui.add(egui::TextEdit::multiline(&mut self.note).id_salt("note").hint_text("what they did, chose or promised, and who noticed").desired_rows(2).desired_width(f32::INFINITY));
        if ui.add_enabled(!self.note.trim().is_empty(), egui::Button::new("write it down")).clicked() {
            let kind = if self.decision { LogKind::Decision } else { LogKind::Note };
            log(open, self.about.clone(), kind, std::mem::take(&mut self.note).trim().to_string());
            self.decision = false;
        }
        let mut gone = None;
        let mut session = None;
        for l in open.o.log.iter().rev() {
            if session != Some(l.session) {
                ui.add_space(px(ui, 6.0));
                ui.strong(format!("session {}", l.session));
                session = Some(l.session);
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak(l.date.as_str());
                if let Some(n) = l.node.as_deref().and_then(|id| open.o.node(id)) {
                    ui.label(egui::RichText::new(format!("{}:", n.title)).strong());
                }
                if l.kind == LogKind::Decision {
                    ui.label(egui::RichText::new("decision").color(ui.visuals().selection.stroke.color));
                }
                ui.label(l.text.as_str());
                if ui.small_button("x").on_hover_text("remove").clicked() {
                    gone = Some(l.id.clone());
                }
            });
        }
        if let Some(id) = gone {
            open.o.log.retain(|l| l.id != id);
        }
    }
}
