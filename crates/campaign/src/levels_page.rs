//! The course of the campaign: the level at every point, and where more XP
//! is needed.

use eframe::egui;
use fallout_app::scale::px;
use fallout_app::widgets::header;
use fallout_core::campaign::check::gap_text;
use fallout_core::campaign::{templates, Kind};
use fallout_db::new_id;

use crate::open::Open;
use crate::parts::{status_color, OK, WARN};

/// Returns a node to open.
pub fn show(ui: &mut egui::Ui, open: &mut Open) -> Option<String> {
    let mut go = None;
    let mut fill = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let c = &open.o.campaign;
        ui.heading("levels");
        let who = if c.characters == 1 { "One character".to_string() } else { format!("{} characters", c.characters) };
        ui.label(format!("{who}, from level {} to about level {}", c.start_level, open.pace.end.text()));
        if let Some(real) = open.real() {
            ui.label(format!("The party is at level {} now ({} XP on average): everything still ahead is counted from there.", real.level, real.xp));
        }
        if c.milestones {
            ui.weak("levels come from milestones: tick \"they gain a level after this\" on quests, acts or chapters");
        } else {
            let s = open.pace.sources;
            let share = |x: i64| if s.total() > 0 { x * 100 / s.total() } else { 0 };
            ui.label(format!(
                "{} XP for everyone: {} from fights ({}%), {} for finishing quests ({}%), {} from challenges ({}%), {} from random encounters ({}%)",
                s.total(),
                s.fights,
                share(s.fights),
                s.quests,
                share(s.quests),
                s.challenges,
                share(s.challenges),
                s.allowance,
                share(s.allowance)
            ));
        }
        ui.add_space(px(ui, 8.0));
        ui.label(header(ui, "WHERE IT DOESN'T FIT"));
        if open.pace.gaps.is_empty() {
            ui.colored_label(OK, "nowhere: they'll be ready for everything that has a level");
        }
        for (i, g) in open.pace.gaps.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                match g.node.as_deref().and_then(|id| open.o.node(id)) {
                    Some(n) => {
                        if ui.link(format!("{}:", n.title)).clicked() {
                            go = Some(n.id.clone());
                        }
                    }
                    None => {
                        ui.strong("the end:");
                    }
                }
                ui.label(gap_text(&open.o, g));
                if g.short > 0 && ui.button("add side quests for it").on_hover_text("right before it, with average fights you can fill in later").clicked() {
                    fill = Some(i);
                }
            });
        }
        ui.add_space(px(ui, 12.0));
        ui.label(header(ui, "QUEST BY QUEST"));
        egui::Grid::new("course").num_columns(6).striped(true).spacing([px(ui, 18.0), px(ui, 4.0)]).show(ui, |ui| {
            for h in ["", "before", "after", "written for", "XP", "could be"] {
                ui.strong(h);
            }
            ui.end_row();
            for n in open.pace.order.iter().filter_map(|id| open.o.node(id)) {
                if !matches!(n.kind, Kind::Chapter | Kind::Quest) {
                    continue;
                }
                let Some(a) = open.pace.at.get(&n.id) else { continue };
                ui.horizontal(|ui| {
                    if n.kind == Kind::Quest {
                        ui.add_space(px(ui, 16.0));
                    }
                    let mut text = egui::RichText::new(n.title.as_str()).color(status_color(ui, n.status));
                    if n.kind == Kind::Chapter {
                        text = text.strong();
                    }
                    if ui.add(egui::Label::new(text).sense(egui::Sense::CLICK)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        go = Some(n.id.clone());
                    }
                    if n.optional {
                        ui.weak("side");
                    }
                    if !a.counted {
                        ui.weak("not counted").on_hover_text("a path they aren't expected to take, or it was skipped");
                    }
                });
                ui.label(a.level.to_string());
                ui.label(a.level_after.to_string());
                let off = open.pace.gaps.iter().any(|g| g.node.as_deref() == Some(&n.id));
                let want = n.levels_text().unwrap_or_default();
                if off {
                    ui.colored_label(WARN, want);
                } else {
                    ui.label(want);
                }
                ui.label(format!("+{}", a.xp_after - a.xp));
                ui.weak(if a.low < a.high { format!("{} to {}", a.low, a.high) } else { String::new() }).on_hover_text("with as little as possible before it, and with everything there is");
                ui.end_row();
            }
            ui.strong("the end");
            ui.strong(open.pace.end.level.to_string());
            ui.label("");
            ui.label(c.end_level.map(|l| format!("level {l}")).unwrap_or_default());
            ui.label("");
            ui.weak(if open.pace.end.low < open.pace.end.high { format!("{} to {}", open.pace.end.low, open.pace.end.high) } else { String::new() });
            ui.end_row();
        });
    });
    if let Some(i) = fill {
        let gap = open.pace.gaps[i].clone();
        let made = templates::fill_gap(&mut open.o, &gap, &mut new_id);
        if made.is_empty() {
            open.say(false, "there's nothing before it to put a quest in: raise the starting level, or lower what it's written for");
        } else {
            open.say(true, format!("added {}: give {} a story, and pick the enemies", if made.len() == 1 { "a side quest".into() } else { format!("{} side quests", made.len()) }, if made.len() == 1 { "it" } else { "them" }));
        }
    }
    go
}
