//! Places to scavenge (4.2.0), on the manage-campaign page: a party's
//! places, rolled up by the Toolkit's rules or copied from the books, with
//! what's in the way, the search, and what was found and who has it.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Test};
use fallout_core::encounter_tables::difficulty_text;
use fallout_core::scavenging::{category, level_dice, time_text, CATEGORIES, COMPLICATIONS, DEGREES, SCALES, WEAPONS};
use fallout_core::Rng;
use fallout_db::casting::kind_key;
use fallout_db::scavenge::{self, difficulty_of, minutes_of, new_line, strike, summary, HAZARDS, OBSTACLES, RESIDENTS};
use fallout_db::{with_searches, Db, DbError, Location, NpcKind, NpcSummary, Problem, Resident};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::encounter_tables_page::{kind_of, party_size, ref_kind, Fight};
use crate::loot_page::LootPage;
use crate::scale::px;
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// The dice of a search.
struct Search {
    dice: Vec<u32>,
    /// (name, test, die) of everyone helping.
    help: Vec<(String, Test, u32)>,
    test: Test,
    taken: bool,
}

pub struct PlacesTab {
    party_id: String,
    loaded: bool,
    places: Vec<Location>,
    books: Vec<Location>,
    npcs: Vec<NpcSummary>,
    by_id: HashMap<(NpcKind, String), usize>,
    open: Option<Location>,
    /// As it was last saved.
    saved: Option<Location>,
    loot: LootPage,
    rng: Rng,
    message: Option<(bool, String)>,
    confirm_delete: Option<String>,
    // a new place
    new_name: String,
    new_category: &'static str,
    new_scale: usize,
    new_degree: usize,
    new_problems: bool,
    book: Option<String>,
    // the search
    leader: Option<String>,
    helpers: HashSet<String>,
    count: u32,
    search: Option<Search>,
    ap: u32,
    /// What a hazard's dice came to, by problem.
    hurt: HashMap<usize, String>,
    find_npc: String,
    /// Who was in the party last time.
    members: Vec<String>,
}

enum Ask {
    Open(String),
    Close,
    Create(Option<String>),
    FromBook,
    Copy(String),
    Delete(String),
    Level,
    Loot,
    /// One roll on a line.
    Find(usize),
    /// The minimum of each.
    Take,
    Roll,
    Passed,
    Fresh,
    Inhabitants(usize),
    Obstacle(usize),
    Hazard(usize),
    /// One of the books' traps and hazards.
    Listed(usize),
    Hurt(usize),
    AddNpc(usize, usize),
    Fight(usize),
}

/// PER + Survival: (target, critical up to).
fn survival(m: &Member) -> Option<(u32, u32)> {
    Some(scavenge::survival(&m.record, m.facts.as_ref()?))
}

impl PlacesTab {
    pub fn new(party_id: &str) -> PlacesTab {
        PlacesTab {
            party_id: party_id.to_string(),
            loaded: false,
            places: Vec::new(),
            books: Vec::new(),
            npcs: Vec::new(),
            by_id: HashMap::new(),
            open: None,
            saved: None,
            loot: LootPage::default(),
            rng: Rng::from_time(),
            message: None,
            confirm_delete: None,
            new_name: String::new(),
            new_category: "residential",
            new_scale: 2,
            new_degree: 1,
            new_problems: true,
            book: None,
            leader: None,
            helpers: HashSet::new(),
            count: 2,
            search: None,
            ap: 0,
            hurt: HashMap::new(),
            find_npc: String::new(),
            members: Vec::new(),
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        self.loot.ready(runtime, db, &self.party_id);
        let read = runtime.block_on(async { Ok::<_, DbError>((db.locations(&self.party_id).await?, db.book_locations().await?, db.list_npcs().await?)) });
        match read {
            Ok((places, books, npcs)) => {
                self.places = places;
                self.books = books;
                self.by_id = npcs.iter().enumerate().map(|(i, n)| ((n.kind, n.id.clone()), i)).collect();
                self.npcs = npcs;
            }
            Err(e) => self.say(false, format!("could not read the places: {e}")),
        }
    }

    fn table_name(&self, table: &str) -> String {
        if table == WEAPONS {
            "Weapons (any)".into()
        } else {
            self.loot.loot.table_name(table).to_string()
        }
    }

    fn npc(&self, r: &Resident) -> Option<&NpcSummary> {
        let (kind, id) = r.npcs.first()?;
        self.by_id.get(&(kind_of(kind), id.clone())).map(|i| &self.npcs[*i])
    }

    fn store(&mut self, l: &Location, runtime: &Runtime, db: &Db) {
        match runtime.block_on(db.save_location(l)) {
            Ok(()) => match self.places.iter_mut().find(|p| p.id == l.id) {
                Some(p) => *p = l.clone(),
                None => self.places.push(l.clone()),
            },
            Err(e) => self.say(false, format!("not saved: {e}")),
        }
    }

    /// Saves the open one, with what was done there on the web since it was read.
    fn keep(&mut self, runtime: &Runtime, db: &Db) {
        let Some(l) = self.open.clone() else { return };
        let was = self.saved.clone().filter(|w| w.id == l.id);
        let done = runtime.block_on(async {
            let there = db.location(&l.id).await?;
            let now = match &was {
                Some(was) if *was != there => with_searches(&l, was, &there),
                _ => l.clone(),
            };
            db.save_location(&now).await?;
            Ok::<_, DbError>(now)
        });
        match done {
            Ok(now) => {
                if now.haul != l.haul {
                    self.loot.import_finds(&now.haul);
                }
                if let Some(p) = self.places.iter_mut().find(|p| p.id == now.id) {
                    *p = now.clone();
                }
                self.saved = Some(now.clone());
                self.open = Some(now);
            }
            Err(DbError::NotFound(_)) => {
                self.places.retain(|p| p.id != l.id);
                (self.open, self.saved) = (None, None);
                self.say(false, format!("{} was deleted on the web", l.name));
            }
            Err(e) => {
                self.saved = Some(l);
                self.say(false, format!("not saved: {e}"));
            }
        }
    }

    /// Something changed on the web: reads them all again, and keeps what isn't
    /// saved yet.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        self.keep(runtime, db);
        self.loaded = false;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) -> Option<Fight> {
        if !self.loaded {
            self.load(runtime, db);
        }
        let ids: Vec<String> = members.iter().map(|m| m.record.id.clone()).collect();
        if self.members != ids {
            self.members = ids;
            self.loot.new_people();
        }
        self.loot.ready(runtime, db, &self.party_id);
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.add(egui::Label::new(egui::RichText::new(text).color(if *ok { OK } else { WARN })).truncate()),
            None => ui.label(" "),
        };
        let mut ask = None;
        match self.open.take() {
            Some(mut l) => {
                self.place_ui(ui, &mut l, runtime, db, members, &mut ask);
                l.haul = self.loot.export_finds();
                self.open = Some(l);
            }
            None => self.list_ui(ui, &mut ask),
        }
        let fight = ask.and_then(|a| self.answer(a, runtime, db, members));
        // not in the middle of a drag
        if self.open.is_some() && self.saved != self.open && !ui.input(|i| i.pointer.any_down()) {
            self.keep(runtime, db);
        }
        fight
    }

    fn list_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("place_category").selected_text(category(self.new_category).name).width(px(ui, 120.0)).show_ui(ui, |ui| {
                for c in &CATEGORIES {
                    ui.selectable_value(&mut self.new_category, c.key, format!("{} ({})", c.name, c.example));
                }
            });
            let scales = |i: usize| format!("{} ({}, {} rolls)", SCALES[i].name, SCALES[i].example, 6 * (i + 1));
            egui::ComboBox::from_id_salt("place_scale").selected_text(SCALES[self.new_scale].name).width(px(ui, 90.0)).show_ui(ui, |ui| {
                for i in 0..SCALES.len() {
                    ui.selectable_value(&mut self.new_scale, i, scales(i));
                }
            });
            egui::ComboBox::from_id_salt("place_degree").selected_text(DEGREES[self.new_degree]).width(px(ui, 150.0)).show_ui(ui, |ui| {
                for (i, d) in DEGREES.iter().enumerate() {
                    ui.selectable_value(&mut self.new_degree, i, format!("{d} (difficulty {i})"));
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("place_name").hint_text("name").desired_width(px(ui, 200.0)));
            ui.checkbox(&mut self.new_problems, "with problems").on_hover_text("it gets one at random (inhabitants, an obstacle or a hazard) and tends to a higher level");
            if ui.button(egui::RichText::new("new place").strong()).on_hover_text("rolls its level and what's in it; change anything after").clicked() {
                *ask = Some(Ask::Create(None));
            }
            books::page_link(ui, books::TOOLKIT, 17);
        });
        ui.horizontal_wrapped(|ui| {
            let current = self.book.as_ref().and_then(|id| self.books.iter().find(|b| b.id == *id)).map(|b| b.name.clone());
            egui::ComboBox::from_id_salt("place_book").selected_text(current.unwrap_or_else(|| "one from the books".into())).width(px(ui, 280.0)).height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                for b in self.books.iter().filter(|b| b.parent.is_none()) {
                    let inside = self.books.iter().filter(|c| c.parent.as_ref() == Some(&b.id)).count();
                    let more = if inside > 0 { format!(", {inside} inside") } else { String::new() };
                    let level = if b.level == 0 { "the party's level".to_string() } else { format!("level {}", b.level) };
                    if ui.selectable_label(self.book.as_ref() == Some(&b.id), format!("{} ({level}{more})", b.name)).clicked() {
                        self.book = Some(b.id.clone());
                    }
                }
            });
            if ui.add_enabled(self.book.is_some(), egui::Button::new("add it")).clicked() {
                *ask = Some(Ask::FromBook);
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("places").auto_shrink([false, false]).show(ui, |ui| {
            if self.places.is_empty() {
                ui.weak("no places yet");
            }
            let tops: Vec<String> = self.places.iter().filter(|p| !self.places.iter().any(|o| Some(&o.id) == p.parent.as_ref())).map(|p| p.id.clone()).collect();
            for id in tops {
                self.row_ui(ui, &id, 0, ask);
            }
        });
    }

    fn row_ui(&mut self, ui: &mut egui::Ui, id: &str, depth: usize, ask: &mut Option<Ask>) {
        let Some(l) = self.places.iter().find(|p| p.id == id).cloned() else { return };
        ui.horizontal_wrapped(|ui| {
            ui.add_space(px(ui, 22.0 * depth as f32));
            if ui.button("open").clicked() {
                *ask = Some(Ask::Open(l.id.clone()));
            }
            if ui.button("copy").on_hover_text("as it is now, with what's inside it").clicked() {
                *ask = Some(Ask::Copy(l.id.clone()));
            }
            if self.confirm_delete.as_ref() == Some(&l.id) {
                if ui.button("yes, delete").clicked() {
                    *ask = Some(Ask::Delete(l.id.clone()));
                }
                if ui.button("keep").clicked() {
                    self.confirm_delete = None;
                }
            } else if ui.button("delete").clicked() {
                self.confirm_delete = Some(l.id.clone());
            }
            ui.label(egui::RichText::new(&l.name).strong());
            ui.weak(summary(&l));
            let (taken, max): (u32, u32) = (l.lines.iter().map(|x| x.taken).sum(), l.lines.iter().map(|x| x.max).sum());
            if l.empty() {
                ui.weak("- searched out");
            } else if l.searches > 0 || taken > 0 {
                ui.colored_label(OK, format!("- {taken} of {max} found"));
            }
            let left: Vec<&str> = l.problems.iter().filter(|p| !p.done).map(|p| p.title.as_str()).collect();
            if !left.is_empty() {
                ui.colored_label(WARN, format!("- {}", left.join(", ").to_lowercase()));
            }
        });
        let children: Vec<String> = self.places.iter().filter(|p| p.parent.as_deref() == Some(id)).map(|p| p.id.clone()).collect();
        for c in children {
            self.row_ui(ui, &c, depth + 1, ask);
        }
    }

    fn place_ui(&mut self, ui: &mut egui::Ui, l: &mut Location, runtime: &Runtime, db: &Db, members: &[Member], ask: &mut Option<Ask>) {
        let (full, height) = (ui.available_width(), ui.available_height());
        let right = px(ui, 470.0);
        if full - right >= px(ui, 480.0) {
            let left = full - right - px(ui, 20.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(left, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_size(egui::vec2(left, height));
                    ui.set_max_width(left);
                    egui::ScrollArea::vertical().id_salt("place_left").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width(left - px(ui, 14.0));
                        self.head_ui(ui, l, members, ask);
                        self.problems_ui(ui, l, members, ask);
                        self.lines_ui(ui, l, ask);
                        self.inside_ui(ui, l, ask);
                    });
                });
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    let top = ui.cursor().top();
                    self.search_ui(ui, l, members, ask);
                    if self.loot.any_found() {
                        ui.separator();
                        let room = (height - (ui.cursor().top() - top)).max(px(ui, 200.0));
                        self.loot.finds_ui(ui, room, runtime, db);
                    }
                });
            });
        } else {
            egui::ScrollArea::vertical().id_salt("place_narrow").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(full - px(ui, 14.0));
                self.head_ui(ui, l, members, ask);
                self.problems_ui(ui, l, members, ask);
                self.search_ui(ui, l, members, ask);
                self.lines_ui(ui, l, ask);
                if self.loot.any_found() {
                    self.loot.finds_ui(ui, px(ui, 460.0), runtime, db);
                }
                self.inside_ui(ui, l, ask);
            });
        }
    }

    fn head_ui(&mut self, ui: &mut egui::Ui, l: &mut Location, members: &[Member], ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< places")).clicked() {
                *ask = Some(Ask::Close);
            }
            if let Some(p) = l.parent.as_ref().and_then(|id| self.places.iter().find(|p| p.id == *id)) {
                if ui.add(crate::widgets::inverted(ui, format!("< {}", p.name))).clicked() {
                    *ask = Some(Ask::Open(p.id.clone()));
                }
            }
            ui.add(egui::TextEdit::singleline(&mut l.name).id_salt("place_title").font(egui::TextStyle::Heading).desired_width(px(ui, 300.0)));
            if let (Some(book), Some(page)) = (l.sourcebook_id, l.page) {
                books::page_link(ui, book, page);
            }
            if let (Some(book), Some(page)) = (l.sourcebook_id, l.map_page) {
                ui.weak("|");
                books::map_link(ui, book, page);
            }
        });
        // the pickers don't wrap, so they start the row
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("place_c").selected_text(category(&l.category).name).width(px(ui, 110.0)).show_ui(ui, |ui| {
                for c in &CATEGORIES {
                    ui.selectable_value(&mut l.category, c.key.to_string(), format!("{} ({})", c.name, c.example));
                }
            });
            egui::ComboBox::from_id_salt("place_s").selected_text(SCALES[l.scale].name).width(px(ui, 80.0)).show_ui(ui, |ui| {
                for (i, s) in SCALES.iter().enumerate() {
                    ui.selectable_value(&mut l.scale, i, format!("{} ({})", s.name, s.example));
                }
            });
            egui::ComboBox::from_id_salt("place_d").selected_text(DEGREES[l.degree]).width(px(ui, 140.0)).show_ui(ui, |ui| {
                for (i, d) in DEGREES.iter().enumerate() {
                    ui.selectable_value(&mut l.degree, i, *d);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("level");
            ui.add(egui::DragValue::new(&mut l.level).range(0..=40)).on_hover_text("1 Luck point moves a loot roll by up to this much");
            let dice = level_dice(party_size(members).1, l.degree);
            if ui.button(format!("roll {dice} CD")).on_hover_text("the party's level and the search's difficulty; with problems, +1 for each Effect").clicked() {
                *ask = Some(Ask::Level);
            }
            ui.label("difficulty");
            let mut difficulty = difficulty_of(l);
            if ui.add(egui::DragValue::new(&mut difficulty).range(0..=5)).changed() {
                l.difficulty = Some(difficulty).filter(|d| *d != l.degree as u32);
            }
            ui.label("complications from");
            ui.add(egui::DragValue::new(&mut l.complication).range(10..=20));
            ui.label("a search takes");
            let mut minutes = minutes_of(l);
            if ui.add(egui::DragValue::new(&mut minutes).range(1..=1440).suffix(" min")).changed() {
                l.minutes = Some(minutes).filter(|m| *m != SCALES[l.scale].minutes);
            }
        });
        ui.add(egui::TextEdit::multiline(&mut l.about).id_salt("place_about").hint_text("what it's like, what's special about it").desired_rows(2).desired_width(f32::INFINITY));
    }

    fn problems_ui(&mut self, ui: &mut egui::Ui, l: &mut Location, members: &[Member], ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "PROBLEMS"));
        ui.horizontal_wrapped(|ui| {
            let add = |ui: &mut egui::Ui, id: &str, label: &str, names: Vec<&str>| {
                let mut picked = None;
                egui::ComboBox::from_id_salt(id).selected_text(label).width(px(ui, 130.0)).show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(false, n.to_lowercase()).clicked() {
                            picked = Some(i);
                        }
                    }
                });
                picked
            };
            if l.scale > 0 && l.level > 0 {
                if let Some(i) = add(ui, "add_who", "+ inhabitants", RESIDENTS.iter().map(|r| r.0).collect()) {
                    *ask = Some(Ask::Inhabitants(i));
                }
            } else {
                ui.weak(if l.scale == 0 { "too small for anyone to live in" } else { "nobody lives at level 0" });
            }
            if let Some(i) = add(ui, "add_obstacle", "+ obstacle", OBSTACLES.iter().map(|r| r.0).collect()) {
                *ask = Some(Ask::Obstacle(i));
            }
            if let Some(i) = add(ui, "add_hazard", "+ hazard", HAZARDS.iter().map(|r| r.0).collect()) {
                *ask = Some(Ask::Hazard(i));
            }
            if let Some(i) = add(ui, "add_listed", "+ from the books", fallout_core::hazards::HAZARDS.iter().map(|h| h.name).collect()) {
                *ask = Some(Ask::Listed(i));
            }
        });
        let party = party_size(members);
        let minutes = minutes_of(l);
        let mut remove = None;
        for (i, p) in l.problems.iter_mut().enumerate() {
            ui.push_id(("problem", i), |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut p.done, "").on_hover_text("dealt with");
                        ui.add(egui::TextEdit::singleline(&mut p.title).id_salt("title").desired_width(px(ui, 220.0)));
                        ui.weak(p.kind.as_str());
                        if ui.small_button("x").on_hover_text("take it out").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.add_enabled(!p.done, egui::TextEdit::multiline(&mut p.text).id_salt("text").desired_rows(1).desired_width(f32::INFINITY));
                    if p.kind == "hazard" && !p.done {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::DragValue::new(&mut p.dice).range(0..=20).suffix(" CD"));
                            if p.dice > 0 {
                                ui.label(if p.every > 0 { "every" } else { "when it strikes" });
                            }
                            if p.every > 0 {
                                ui.add(egui::DragValue::new(&mut p.every).range(1..=120).suffix(" min"));
                            }
                            if p.dice > 0 {
                                let dice = strike(p, minutes);
                                let label = if p.every > 0 { format!("a search here: roll {dice} CD") } else { format!("roll {dice} CD") };
                                if ui.button(label).clicked() {
                                    *ask = Some(Ask::Hurt(i));
                                }
                            }
                            if let Some(h) = self.hurt.get(&i) {
                                ui.label(egui::RichText::new(h).strong());
                            }
                        });
                    }
                    if p.kind == "inhabitants" && !p.done {
                        self.residents_ui(ui, i, p, party, ask);
                    }
                });
            });
        }
        if let Some(i) = remove {
            l.problems.remove(i);
            self.hurt.clear();
        }
    }

    fn residents_ui(&mut self, ui: &mut egui::Ui, i: usize, p: &mut Problem, party: (i64, i64), ask: &mut Option<Ask>) {
        let mut remove = None;
        for (k, r) in p.who.iter_mut().enumerate() {
            let Some(npc) = self.npc(r).cloned() else { continue };
            ui.push_id(k, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("x").clicked() {
                        remove = Some(k);
                    }
                    let mut n = r.n.unwrap_or(1);
                    if ui.add(egui::DragValue::new(&mut n).range(0..=60)).changed() {
                        r.n = Some(n);
                    }
                    if r.npcs.len() > 1 {
                        let mut pick = None;
                        egui::ComboBox::from_id_salt("who").selected_text(npc.name.as_str()).width(px(ui, 180.0)).show_ui(ui, |ui| {
                            for (j, (kind, id)) in r.npcs.iter().enumerate() {
                                let Some(n) = self.by_id.get(&(kind_of(kind), id.clone())).map(|x| &self.npcs[*x]) else { continue };
                                if ui.selectable_label(j == 0, format!("{} (level {}, {} XP)", n.name, n.level, n.xp)).clicked() {
                                    pick = Some(j);
                                }
                            }
                        });
                        if let Some(j) = pick {
                            r.npcs.swap(0, j);
                        }
                    } else {
                        let label = ui.label(npc.name.as_str());
                        books::source(label, ref_kind(npc.kind), &npc.id);
                    }
                    ui.weak(format!("level {}, {} XP{}", npc.level, npc.xp, if r.friendly { "; not looking for a fight" } else { "" }));
                });
            });
        }
        if let Some(k) = remove {
            p.who.remove(k);
        }
        let xp: i64 = p.who.iter().filter(|r| !r.friendly).filter_map(|r| Some(self.npc(r)?.xp * i64::from(r.n.unwrap_or(1)))).sum();
        if xp > 0 {
            ui.weak(difficulty_text(xp, party));
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("more").selected_text("+ someone else").width(px(ui, 150.0)).height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.find_npc).id_salt("more_find").hint_text("find").desired_width(px(ui, 200.0)));
                for (j, n) in self.npcs.iter().enumerate().filter(|(_, n)| n.matches(&self.find_npc)) {
                    if ui.selectable_label(false, format!("{} (level {}, {})", n.name, n.level, n.sourcebook)).clicked() {
                        *ask = Some(Ask::AddNpc(i, j));
                    }
                }
            });
            if ui.add_enabled(p.who.iter().any(|r| r.n != Some(0)), egui::Button::new("to the tracker")).on_hover_text("an encounter with them and the party").clicked() {
                *ask = Some(Ask::Fight(i));
            }
            ui.weak("sneaking in: AGI + Sneak against their PER + Survival");
            books::page_link(ui, 1, 197);
        });
    }

    fn lines_ui(&mut self, ui: &mut egui::Ui, l: &mut Location, ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHAT'S HERE"));
            let (min, max): (u32, u32) = (l.lines.iter().map(|x| x.min).sum(), l.lines.iter().map(|x| x.max).sum());
            ui.weak(format!("{min} to {max} rolls"));
            if ui.button("roll it up again").on_hover_text("from its kind, scale and degree; this replaces the list").clicked() {
                *ask = Some(Ask::Loot);
            }
        });
        let mut remove = None;
        for (i, line) in l.lines.iter_mut().enumerate() {
            ui.push_id(("line", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("x").clicked() {
                        remove = Some(i);
                    }
                    ui.add(egui::DragValue::new(&mut line.min).range(0..=line.max));
                    ui.label("to");
                    ui.add(egui::DragValue::new(&mut line.max).range(line.min.max(1)..=99));
                    ui.label(egui::RichText::new(self.table_name(&line.table)).strong());
                    if !line.items.is_empty() {
                        let names: Vec<String> = line.items.iter().map(|x| self.loot.loot.lying_name(x)).collect();
                        ui.weak(names.join(", "));
                    } else if !line.quantity.is_empty() {
                        ui.weak(&line.quantity);
                    }
                    if !line.label.is_empty() {
                        ui.weak(format!("- {}", line.label));
                    }
                    if line.taken > 0 {
                        ui.colored_label(OK, format!("{} found", line.taken));
                    }
                    if line.taken < line.max {
                        let label = if self.ap > 0 { "+1 for 1 AP" } else { "+1" };
                        if ui.small_button(label).on_hover_text("one more roll").clicked() {
                            *ask = Some(Ask::Find(i));
                        }
                    }
                });
            });
        }
        if let Some(i) = remove {
            l.lines.remove(i);
        }
        let own = self.loot.own_tables();
        egui::ComboBox::from_id_salt("add_line").selected_text("+ loot").width(px(ui, 170.0)).height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
            for t in own.iter().map(String::as_str).chain(scavenge::TABLES) {
                if ui.selectable_label(false, self.table_name(t)).clicked() {
                    l.lines.push(new_line(t, 0, 1));
                }
            }
        });
    }

    fn inside_ui(&mut self, ui: &mut egui::Ui, l: &Location, ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "INSIDE IT"));
            if l.scale > 0 && ui.button("+ a place inside").on_hover_text("a safe, a sealed wing: smaller, untouched, two levels higher. The party learns of it after their first good search").clicked() {
                *ask = Some(Ask::Create(Some(l.id.clone())));
            }
        });
        for c in self.places.iter().filter(|c| c.parent.as_ref() == Some(&l.id)) {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("open {}", c.name)).clicked() {
                    *ask = Some(Ask::Open(c.id.clone()));
                }
                ui.weak(summary(c));
                if c.empty() {
                    ui.weak("- searched out");
                }
            });
        }
    }

    fn search_ui(&mut self, ui: &mut egui::Ui, l: &mut Location, members: &[Member], ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "SEARCH"));
            ui.weak(format!("PER + Survival, difficulty {}, {}", difficulty_of(l), time_text(minutes_of(l))));
            books::page_link(ui, 1, 196);
        });
        if l.empty() {
            ui.label("there's nothing more to find here");
        }
        let able: Vec<(&Member, (u32, u32))> = members.iter().filter_map(|m| Some((m, survival(m)?))).collect();
        // the best at it leads, unless the GM says otherwise
        if !able.iter().any(|(m, _)| Some(&m.record.id) == self.leader.as_ref()) {
            self.leader = able.iter().max_by_key(|(_, t)| t.0).map(|(m, _)| m.record.id.clone());
        }
        if !able.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let name = |m: &Member, t: (u32, u32)| format!("{} ({})", m.record.name, t.0);
                let current = able.iter().find(|(m, _)| Some(&m.record.id) == self.leader.as_ref()).map(|(m, t)| name(m, *t)).unwrap_or_default();
                egui::ComboBox::from_id_salt("search_leader").selected_text(current).width(px(ui, 180.0)).show_ui(ui, |ui| {
                    for (m, t) in &able {
                        if ui.selectable_label(Some(&m.record.id) == self.leader.as_ref(), name(m, *t)).clicked() {
                            self.leader = Some(m.record.id.clone());
                        }
                    }
                });
                for n in 2..=5 {
                    ui.selectable_value(&mut self.count, n, format!("{n}d20"));
                }
                if ui.button(egui::RichText::new("search").strong()).clicked() {
                    *ask = Some(Ask::Roll);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.weak("helping:");
                for (m, _) in able.iter().filter(|(m, _)| Some(&m.record.id) != self.leader.as_ref()) {
                    let mut on = self.helpers.contains(&m.record.id);
                    if ui.checkbox(&mut on, m.record.name.as_str()).changed() {
                        if on {
                            self.helpers.insert(m.record.id.clone());
                        } else {
                            self.helpers.remove(&m.record.id);
                        }
                    }
                }
            });
        }
        let mut again: Option<Option<usize>> = None;
        let left = scavenge::left(l);
        if let Some(s) = &self.search {
            if let Some(i) = test_dice(ui, &s.test, &s.dice) {
                again = Some(Some(i));
            }
            let (successes, complications, ap) = Self::outcome(s);
            for (name, test, die) in &s.help {
                let r = test.result(&[*die]);
                ui.weak(format!("{name} helps: {die}{}", match r.successes {
                    0 => ", no success".to_string(),
                    1 => ", 1 success".into(),
                    n => format!(", {n} successes"),
                }));
            }
            let passed = successes >= s.test.difficulty;
            let plural = if successes == 1 { "" } else { "es" };
            ui.label(egui::RichText::new(format!("{successes} success{plural}: {}", if passed { format!("they find something, {ap} AP over") } else { "they find nothing this time".into() })).strong());
            if complications > 0 {
                ui.colored_label(WARN, format!("{complications} complication{}:", if complications == 1 { "" } else { "s, for each" }));
                ui.weak(COMPLICATIONS.join("; "));
            }
            if passed && !s.taken && !l.empty() && ui.button(egui::RichText::new(format!("take what they find ({left} roll{})", if left == 1 { "" } else { "s" })).strong()).clicked() {
                *ask = Some(Ask::Take);
            }
        } else if ui.button("they made the test at the table").on_hover_text("take the minimum, then set their AP").clicked() {
            *ask = Some(Ask::Passed);
        }
        if let (Some(Some(i)), Some(s)) = (again, &mut self.search) {
            if !s.taken {
                s.dice[i] = d20s(&mut self.rng, 1)[0];
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("AP for more loot");
            ui.add(egui::DragValue::new(&mut self.ap).range(0..=30)).on_hover_text("each buys one more roll below; 2 AP instead halve the time");
            ui.checkbox(&mut l.closed, "searched out").on_hover_text("nothing more to find, or a complication says so");
            if (l.searches > 0 || l.closed) && ui.button("fresh again").on_hover_text("new people moved in, time has passed: what's rolled for can be found again").clicked() {
                *ask = Some(Ask::Fresh);
            }
        });
    }

    /// (successes, complications, AP) with everyone's help.
    fn outcome(s: &Search) -> (u32, u32, u32) {
        scavenge::outcome(&s.test, &s.dice, &s.help.iter().map(|(_, t, d)| (*t, *d)).collect::<Vec<_>>())
    }

    fn take(&mut self, l: &mut Location) {
        for haul in scavenge::take(l, &self.loot.loot, &mut self.rng).into_iter().rev() {
            self.loot.add(haul);
        }
        l.haul = self.loot.export_finds();
    }

    fn open_place(&mut self, id: &str) {
        self.open = self.places.iter().find(|p| p.id == id).cloned();
        self.saved = self.open.clone();
        self.search = None;
        self.ap = 0;
        self.hurt.clear();
        if let Some(l) = &self.open {
            self.loot.import_finds(&l.haul);
        }
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db, members: &[Member]) -> Option<Fight> {
        self.message = None;
        let party = party_size(members);
        // whatever is open was changed before the click
        if self.open.is_some() && self.open != self.saved {
            self.keep(runtime, db);
        }
        match ask {
            Ask::Open(id) => self.open_place(&id),
            Ask::Close => {
                self.open = None;
                self.saved = None;
            }
            Ask::Create(parent) => {
                let l = match parent.and_then(|id| self.places.iter().find(|p| p.id == id)) {
                    Some(outer) => scavenge::inside(outer, &mut self.rng),
                    None => scavenge::made(&self.party_id, &self.new_name, self.new_category, self.new_scale, self.new_degree, self.new_problems, party, &self.npcs, &mut self.rng),
                };
                self.store(&l, runtime, db);
                self.new_name.clear();
                self.open_place(&l.id);
            }
            Ask::FromBook => {
                let id = self.book.clone()?;
                let copies = scavenge::from_book(&self.books, &id, &self.party_id, party, &mut self.rng);
                for c in &copies {
                    self.store(c, runtime, db);
                }
                if let Some(first) = copies.first() {
                    self.open_place(&first.id.clone());
                }
            }
            Ask::Copy(id) => {
                let copies = scavenge::copied(&self.places, &id, &self.party_id);
                for c in &copies {
                    self.store(c, runtime, db);
                }
            }
            Ask::Delete(id) => {
                self.confirm_delete = None;
                match runtime.block_on(async {
                    db.delete_location(&id).await?;
                    db.locations(&self.party_id).await
                }) {
                    Ok(places) => self.places = places,
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            Ask::Roll => {
                let l = self.open.as_ref()?;
                let test = |t: (u32, u32), difficulty: u32| Test { target: t.0, critical: t.1, complication: l.complication, difficulty };
                let difficulty = difficulty_of(l);
                let who = |id: &String| members.iter().find(|m| m.record.id == *id).and_then(|m| Some((m.record.name.clone(), survival(m)?)));
                let (_, target) = self.leader.as_ref().and_then(who)?;
                let mut help = Vec::new();
                for m in members.iter().filter(|m| self.helpers.contains(&m.record.id) && Some(&m.record.id) != self.leader.as_ref()) {
                    if let Some((name, t)) = who(&m.record.id) {
                        help.push((name, test(t, 0), d20s(&mut self.rng, 1)[0]));
                    }
                }
                self.search = Some(Search { dice: d20s(&mut self.rng, self.count), help, test: test(target, difficulty), taken: false });
                self.ap = 0;
            }
            Ask::Take | Ask::Passed => {
                if let Some(s) = &mut self.search {
                    s.taken = true;
                    self.ap = Self::outcome(s).2;
                }
                let mut l = self.open.take()?;
                self.take(&mut l);
                self.open = Some(l);
            }
            Ask::Find(i) => {
                let mut l = self.open.take()?;
                if let Some(mut line) = l.lines.get(i).cloned() {
                    let haul = scavenge::find(&mut line, &self.loot.loot, &mut self.rng);
                    self.loot.add(haul);
                    l.lines[i] = line;
                    self.ap = self.ap.saturating_sub(1);
                    l.haul = self.loot.export_finds();
                }
                self.open = Some(l);
            }
            Ask::Fresh => {
                scavenge::fresh(self.open.as_mut()?);
                self.search = None;
            }
            Ask::Level => {
                let l = self.open.as_mut()?;
                l.level = scavenge::rolled_level(l, party.1, &mut self.rng);
            }
            Ask::Loot => {
                let l = self.open.as_mut()?;
                l.lines = scavenge::stocked(l, &mut self.rng);
            }
            Ask::Inhabitants(which) => {
                let l = self.open.clone()?;
                let p = scavenge::residents(&self.npcs, which, &l, party.0);
                self.open.as_mut()?.problems.push(p);
            }
            Ask::Obstacle(which) => {
                let l = self.open.as_mut()?;
                let p = scavenge::obstacle(which, l.level);
                l.problems.push(p);
            }
            Ask::Hazard(which) => {
                let l = self.open.as_mut()?;
                let p = scavenge::hazard(which, l.level);
                l.problems.push(p);
            }
            Ask::Listed(which) => {
                let p = scavenge::listed(which);
                self.open.as_mut()?.problems.push(p);
            }
            Ask::Hurt(i) => {
                let l = self.open.as_ref()?;
                let faces = combat_dice(&mut self.rng, strike(l.problems.get(i)?, minutes_of(l)));
                let (total, effects) = combat_total(&faces);
                self.hurt.insert(i, format!("{total} damage, {effects} Effect{}", if effects == 1 { "" } else { "s" }));
            }
            Ask::AddNpc(i, j) => {
                let n = self.npcs.get(j)?;
                let kind = kind_key(n.kind);
                let r = Resident { npcs: vec![(kind.into(), n.id.clone())], count: "1".into(), n: Some(1), friendly: false };
                self.open.as_mut()?.problems.get_mut(i)?.who.push(r);
            }
            Ask::Fight(i) => {
                let l = self.open.as_ref()?;
                let p = l.problems.get(i)?;
                let npcs = p.who.iter().filter(|r| r.n != Some(0)).filter_map(|r| self.npc(r).map(|n| (n.kind, n.id.clone(), n.name.clone(), i64::from(r.n.unwrap_or(1))))).collect();
                return Some(Fight { name: format!("{}: {}", l.name, p.title.to_lowercase()), notes: format!("{}: {}", p.title, p.text), npcs, into: None, with_party: true });
            }
        }
        None
    }
}
