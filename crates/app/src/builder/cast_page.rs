//! People, places, factions, clues and deadlines.

use eframe::egui;
use crate::books;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::campaign::{Entry, EntryKind};
use fallout_db::{copy_location, new_id, DbError, Location};

use super::open::{kind_text, Env, Open};
use super::parts::roll_into;

const MOST: usize = 30;

#[derive(Default)]
pub struct CastPage {
    selected: Option<String>,
    search: String,
    /// Looking for one in the database.
    find: String,
}

fn heading(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Person => "PEOPLE",
        EntryKind::Place => "PLACES",
        EntryKind::Faction => "FACTIONS",
        EntryKind::Clue => "CLUES",
        EntryKind::Deadline => "DEADLINES",
    }
}

/// What there is of this kind in the database: (what it is, id, name, more
/// about it).
fn known(open: &Open, kind: EntryKind, search: &str) -> Vec<(String, String, String, String)> {
    let s = search.trim().to_lowercase();
    let mut out: Vec<(String, String, String, String)> = match kind {
        EntryKind::Person => {
            let npcs = open.codex.npcs.iter().filter(|n| n.matches(search));
            npcs.map(|n| (kind_text(n.kind).into(), n.id.clone(), n.name.clone(), format!("level {}, {}", n.level, n.sourcebook))).collect()
        }
        EntryKind::Place => {
            let places = open.codex.places.iter().filter(|l| l.name.to_lowercase().contains(&s) || l.category.contains(&s));
            places.map(|l| ("location".into(), l.id.clone(), l.name.clone(), format!("level {}, {}", l.level, l.category))).collect()
        }
        EntryKind::Faction => {
            let factions = open.codex.factions.iter().filter(|f| f.name.to_lowercase().contains(&s));
            factions.map(|f| ("faction".into(), f.id.clone(), f.name.clone(), String::new())).collect()
        }
        EntryKind::Clue | EntryKind::Deadline => Vec::new(),
    };
    out.sort_by_key(|x| x.2.to_lowercase());
    out
}

impl CastPage {
    /// Returns a node to open.
    pub fn show(&mut self, ui: &mut egui::Ui, open: &mut Open, env: &Env) -> Option<String> {
        let wide = ui.available_width();
        egui::SidePanel::left("cast").resizable(true).default_width((wide * 0.34).min(px(ui, 400.0))).width_range(px(ui, 160.0)..=wide * 0.6).show_inside(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("find").desired_width(f32::INFINITY));
            egui::ScrollArea::vertical().id_salt("cast_rows").auto_shrink([false, false]).show(ui, |ui| self.list(ui, open));
        });
        let mut go = None;
        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(("entry", self.selected.as_deref())).auto_shrink([false, false]).show(ui, |ui| go = self.entry(ui, open, env));
        });
        go
    }

    fn list(&mut self, ui: &mut egui::Ui, open: &mut Open) {
        let s = self.search.trim().to_lowercase();
        let mut new = None;
        for kind in EntryKind::ALL {
            ui.horizontal(|ui| {
                ui.label(header(ui, heading(*kind)));
                if ui.small_button("add").clicked() {
                    new = Some(*kind);
                }
            });
            let mut list: Vec<&Entry> = open.o.entries.iter().filter(|e| e.kind == *kind).filter(|e| e.name.to_lowercase().contains(&s) || e.notes.to_lowercase().contains(&s)).collect();
            list.sort_by_key(|e| e.name.to_lowercase());
            for e in list {
                let name = if e.name.trim().is_empty() { "(no name)" } else { e.name.as_str() };
                if ui.selectable_label(self.selected.as_deref() == Some(&e.id), name).clicked() {
                    self.selected = Some(e.id.clone());
                    self.find.clear();
                }
            }
            ui.add_space(px(ui, 8.0));
        }
        if let Some(kind) = new {
            let e = Entry { id: new_id(), kind, ..Default::default() };
            self.selected = Some(e.id.clone());
            self.find.clear();
            self.search.clear();
            open.o.entries.push(e);
        }
    }

    fn entry(&mut self, ui: &mut egui::Ui, open: &mut Open, env: &Env) -> Option<String> {
        let mut go = None;
        let Some(k) = self.selected.as_ref().and_then(|id| open.o.entries.iter().position(|e| e.id == *id)) else {
            ui.weak("who's who and what's where: add somebody, then put them in scenes from the outline");
            return None;
        };
        let mut e = open.o.entries[k].clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, &e.kind.label().to_uppercase()));
            if ui.button("delete").on_hover_text("undo brings it back").clicked() {
                self.selected = None;
            }
        });
        if self.selected.is_none() {
            for n in &mut open.o.nodes {
                n.entries.retain(|x| *x != e.id);
            }
            open.o.entries.remove(k);
            return None;
        }
        ui.add(egui::TextEdit::singleline(&mut e.name).id_salt((&e.id, "name")).hint_text("name").font(egui::TextStyle::Heading).desired_width(f32::INFINITY));
        ui.label(match e.kind {
            EntryKind::Person => "What do they want, what are they hiding, and how do they talk?",
            EntryKind::Place => "What is it known for, who runs it, and what has changed lately?",
            EntryKind::Faction => "What do they want, what will they do for it, and what do they think of the characters?",
            EntryKind::Clue => "What does it tell them, where is it, and where else could they learn the same?",
            EntryKind::Deadline => "When is it, what happens then, and how do the characters know?",
        });
        ui.add(egui::TextEdit::multiline(&mut e.notes).id_salt((&e.id, "notes")).desired_rows(6).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            let table = match e.kind {
                EntryKind::Person => Some("giver"),
                EntryKind::Place => Some("place"),
                EntryKind::Faction => Some("motive"),
                _ => None,
            };
            if let Some(t) = table {
                if ui.button("roll an idea").clicked() {
                    roll_into(&mut e.notes, t, &mut fallout_core::Rng::from_time());
                }
            }
        });
        ui.add_space(px(ui, 8.0));
        self.source(ui, open, env, &mut e);
        ui.add_space(px(ui, 8.0));
        let there: Vec<_> = open.pace.order.iter().filter_map(|id| open.o.node(id)).filter(|n| n.entries.contains(&e.id)).collect();
        if !there.is_empty() {
            ui.strong("appears in");
        }
        for n in there {
            if ui.link(n.title.as_str()).clicked() {
                go = Some(n.id.clone());
            }
        }
        if e != open.o.entries[k] {
            open.o.entries[k] = e;
        }
        go
    }

    /// Where it is in the database, and sending a place to the party.
    fn source(&mut self, ui: &mut egui::Ui, open: &mut Open, env: &Env, e: &mut Entry) {
        if matches!(e.kind, EntryKind::Clue | EntryKind::Deadline) {
            return;
        }
        if let Some((what, id)) = e.source.clone() {
            let found = known(open, e.kind, "").into_iter().find(|x| x.0 == what && x.1 == id);
            ui.horizontal_wrapped(|ui| {
                match &found {
                    Some((_, _, name, more)) => {
                        ui.label(if env.web { format!("linked to {name}") } else { format!("{name} in the main program") });
                        ui.weak(more.as_str());
                        match what.as_str() {
                            "creature" => books::line(ui, "npc_creatures", &id),
                            "character" => books::line(ui, "npc_characters", &id),
                            "location" => {
                                if let Some((b, p)) = open.codex.places.iter().find(|l| l.id == id).and_then(|l| l.sourcebook_id.zip(l.page)) {
                                    books::page_link(ui, b, p);
                                }
                            }
                            _ => {}
                        }
                    }
                    None => {
                        ui.weak("what it was linked to isn't in the database any more");
                    }
                }
                if ui.button("unlink").clicked() {
                    e.source = None;
                }
            });
        } else {
            let from = match e.kind {
                EntryKind::Person => "the codex",
                EntryKind::Place => "the books' places",
                _ => "the party's factions",
            };
            egui::CollapsingHeader::new(format!("link it to one of {from}")).id_salt((&e.id, "find")).show(ui, |ui| {
                if e.kind == EntryKind::Faction && open.o.campaign.party_id.is_none() {
                    ui.weak("link the campaign to a party first (at the top of the outline)");
                    return;
                }
                ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("search").desired_width(px(ui, 260.0)));
                let found = known(open, e.kind, &self.find);
                egui::ScrollArea::vertical().id_salt("found").max_height(px(ui, 240.0)).auto_shrink([false, true]).show(ui, |ui| {
                    for (what, id, name, more) in found.iter().take(MOST) {
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("link").clicked() {
                                e.source = Some((what.clone(), id.clone()));
                                if e.name.trim().is_empty() {
                                    e.name = name.clone();
                                }
                            }
                            ui.label(name.as_str());
                            ui.weak(more.as_str());
                        });
                    }
                    if found.is_empty() {
                        ui.weak("nothing like that");
                    } else if found.len() > MOST {
                        ui.weak(format!("and {} more: search to narrow it down", found.len() - MOST));
                    }
                });
            });
        }
        if e.kind == EntryKind::Place {
            let party = open.o.campaign.party_id.clone();
            let r = ui.add_enabled(party.is_some() && !e.name.trim().is_empty(), egui::Button::new(format!("add the place to the {}", env.table())));
            if r.on_hover_text("with the party's places to scavenge").on_disabled_hover_text("link the campaign to a party first (at the top of the outline), and give it a name").clicked() {
                let party = party.unwrap_or_default();
                let list = to_place(&open.codex.places, e, &party);
                let done = env.runtime.block_on(async {
                    for l in &list {
                        env.db.save_location(l).await?;
                    }
                    Ok::<_, DbError>(())
                });
                match done {
                    Ok(()) => open.say(true, format!("\"{}\" is in the {}, under scavenging", e.name, env.table())),
                    Err(err) => open.say(false, format!("not added: {err}")),
                }
            }
        }
    }
}

/// The place for a party, with everything inside it, under the GM's name.
fn to_place(places: &[Location], e: &Entry, party: &str) -> Vec<Location> {
    let mut list = match &e.source {
        Some((what, id)) if what == "location" => copy_location(places, id, party),
        _ => Vec::new(),
    };
    if list.is_empty() {
        list.push(Location { about: e.notes.clone(), ..Location::new(party, &e.name) });
    }
    list[0].name = e.name.trim().to_string();
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_goes_under_the_gms_name() {
        let mut book = Location::new("", "Old mill");
        (book.id, book.party_id) = ("mill".into(), None);
        let mut cellar = book.clone();
        (cellar.id, cellar.parent, cellar.name) = ("cellar".into(), Some("mill".into()), "Cellar".into());
        let places = [book, cellar];
        let mut e = Entry { name: "Joe's mill".into(), notes: "dusty".into(), source: Some(("location".into(), "mill".into())), ..Default::default() };
        let list = to_place(&places, &e, "p");
        assert_eq!(list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Joe's mill", "Cellar"]);
        assert_eq!(list[1].parent.as_ref(), Some(&list[0].id));
        assert!(list.iter().all(|l| l.party_id.as_deref() == Some("p")));
        e.source = None;
        let list = to_place(&places, &e, "p");
        assert_eq!((list.len(), list[0].about.as_str()), (1, "dusty"));
    }
}
