//! Places to scavenge (4.2.0), on the manage-campaign page: a party's
//! places, rolled up by the Toolkit's rules or copied from the books, with
//! what's in the way, the search, and what was found and who has it.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Test};
use fallout_core::encounter_tables::{difficulty_text, HowMany};
use fallout_core::scavenging::{
    category, hazard_dice, hazard_every, level, level_dice, loot_lines, obstacle_difficulty, time_text, CATEGORIES, COMPLICATIONS, DEGREES, SCALES,
    WEAPONS, WEAPON_TABLES,
};
use fallout_core::{effective_facts, Attribute, Rng, Skill};
use fallout_db::{copy_location, Db, DbError, Location, LootLine, NpcKind, NpcSummary, Problem, Resident};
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

/// Who might live somewhere (core p. 198), by codex name; the closest to
/// the place's level is put there first.
const RESIDENTS: [(&str, &str, &[&str]); 6] = [
    (
        "animals",
        "They've nested here, and defend it from anything that isn't them.",
        &["Radroach", "Mole Rat", "Bloatfly", "Gecko", "Mongrel Dog", "Radrat", "Bloodbug", "Stingwing", "Mirelurk", "Radscorpion", "Cazador", "Deathclaw", "Yao Guai"],
    ),
    ("feral ghouls", "Many lie still, like corpses, until someone comes close.", &["Feral Ghoul", "Feral Ghoul Roamer", "Feral Ghoul Stalker", "Glowing One"]),
    ("raiders", "It's their base: more loot, and people quick to shoot.", &["Raider", "Raider Scavver", "Raider Psycho", "Raider Veteran", "Raider Boss"]),
    ("super mutants", "Gore and bags of meat outside give them away. They keep hounds.", &["Mutant Hound", "Super Mutant", "Super Mutant Suicider", "Super Mutant Brute", "Super Mutant Master"]),
    ("robots", "Old military or security robots, still on duty.", &["Eyebot", "Protectron", "Mister Gutsy", "Assaultron", "Sentry Bot"]),
    ("scavengers", "Here first, and they'd like to keep it that way.", &["Scavenger", "Wastelander", "Mercenary", "Gunner"]),
];

const OBSTACLES: [(&str, &str); 4] = [
    ("Lock", "PER + Lockpick, or the key. A bad old lock has more complications."),
    ("Electronic lock", "INT + Science at its terminal, or the password."),
    ("Collapsed", "PER + Survival for a way around, or STR or AGI + Athletics to get through."),
    ("Barricade", "STR + Athletics to clear it."),
];

const HAZARDS: [(&str, &str, bool); 6] = [
    ("Radiation", "Radiation damage.", true),
    ("Toxic air", "Poison damage; a gas mask may help.", true),
    ("Extreme heat or cold", "Energy damage.", true),
    ("Unstable building", "Physical damage when something comes down: on a failed search or a complication.", false),
    ("Gas and sparks", "Energy damage when it goes up: on a failed search or a complication.", false),
    ("Trap", "Physical damage. Once seen it's an obstacle: AGI + Small Guns, Survival or Explosives, difficulty 2, disarms it; failing sets it off.", false),
];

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
    let per = effective_facts(m.facts.as_ref()?).special[Attribute::Perception];
    let rank = m.record.skill_ranks.as_ref().map(|s| s[Skill::Survival]).unwrap_or(0);
    let tagged = m.record.tags.iter().any(|(s, _)| *s == Skill::Survival);
    Some(((i64::from(per) + i64::from(rank)).max(0) as u32, if tagged { (rank as u32).max(1) } else { 1 }))
}

fn difficulty_of(l: &Location) -> u32 {
    l.difficulty.unwrap_or(l.degree as u32)
}

fn minutes_of(l: &Location) -> u32 {
    l.minutes.unwrap_or(SCALES[l.scale].minutes)
}

/// "average residential, partly searched, level 5"
fn summary(l: &Location) -> String {
    format!("{} {}, {}, level {}", SCALES[l.scale].name, category(&l.category).name, DEGREES[l.degree], l.level)
}

fn new_line(table: &str, min: u32, max: u32) -> LootLine {
    LootLine { table: table.into(), min, max, ..Default::default() }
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
            self.loot.name_of(table)
        }
    }

    fn npc(&self, r: &Resident) -> Option<&NpcSummary> {
        let (kind, id) = r.npcs.first()?;
        self.by_id.get(&(kind_of(kind), id.clone())).map(|i| &self.npcs[*i])
    }

    /// Settles what a book leaves to the party: its level and numbers.
    fn settle(&mut self, l: &mut Location, (pcs, party_level): (i64, i64)) {
        if l.level == 0 {
            l.level = party_level;
        }
        for r in l.problems.iter_mut().flat_map(|p| p.who.iter_mut()).filter(|r| r.n.is_none()) {
            let n = match HowMany::read(&r.count, pcs as u32, &mut self.rng) {
                Some(HowMany::Book(n) | HowMany::Ours(n)) => n,
                _ => 1,
            };
            r.n = Some(n);
        }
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
        if let Some(l) = self.open.clone() {
            if self.saved.as_ref() != Some(&l) && !ui.input(|i| i.pointer.any_down()) {
                self.store(&l, runtime, db);
                self.saved = Some(l);
            }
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
            egui::ComboBox::from_id_salt("place_book").selected_text(current.unwrap_or_else(|| "one from the books".into())).width(px(ui, 280.0)).height(px(ui, 400.0)).show_ui(ui, |ui| {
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
            let tops: Vec<String> = self.places.iter().filter(|p| p.parent.is_none()).map(|p| p.id.clone()).collect();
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
                                let dice = Self::strike(p, minutes);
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

    /// The combat dice when a hazard strikes, or for the time of a search.
    fn strike(p: &Problem, minutes: u32) -> u32 {
        if p.every > 0 {
            p.dice * minutes.div_ceil(p.every)
        } else {
            p.dice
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
            egui::ComboBox::from_id_salt("more").selected_text("+ someone else").width(px(ui, 150.0)).height(px(ui, 300.0)).show_ui(ui, |ui| {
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
                        let names: Vec<String> = line.items.iter().map(|x| self.loot.lying_name(x)).collect();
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
        let tables: Vec<&str> = [WEAPONS].into_iter().chain(WEAPON_TABLES).chain(["core_ammo", "core_armor", "core_clothing", "core_food", "core_beverages", "core_chems", "core_oddities", "core_junk", "core_nuka_cola", "atom_winter_wasteland", "atom_boston_sewers", "atom_glowing_sea", "atom_whately"]).collect();
        let own = self.loot.own_tables();
        egui::ComboBox::from_id_salt("add_line").selected_text("+ loot").width(px(ui, 170.0)).height(px(ui, 400.0)).show_ui(ui, |ui| {
            for t in own.iter().map(String::as_str).chain(tables) {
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
        let left: u32 = l.lines.iter().map(|x| x.min.min(x.max.saturating_sub(x.taken))).sum();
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
        let own = s.test.result(&s.dice);
        let help: Vec<_> = s.help.iter().map(|(_, t, d)| t.result(&[*d])).collect();
        // help only counts when the leader gets somewhere
        let successes = own.successes + if own.successes > 0 { help.iter().map(|r| r.successes).sum() } else { 0 };
        let complications = own.complications + help.iter().map(|r| r.complications).sum::<u32>();
        (successes, complications, successes.saturating_sub(s.test.difficulty))
    }

    fn find(&mut self, line: &mut LootLine) {
        line.taken += 1;
        if line.items.is_empty() {
            let table = if line.table == WEAPONS { WEAPON_TABLES[self.rng.below(3) as usize] } else { line.table.as_str() };
            self.loot.find_on(table, &line.quantity);
            return;
        }
        // junk and materials in the order listed: the first is what's plain to see
        let ordered = line.items.iter().all(|i| matches!(i.kind.as_str(), "junk" | "materials"));
        let i = if ordered { 0 } else { self.rng.below(line.items.len() as u32) as usize };
        let item = line.items.remove(i);
        self.loot.find_lying(&line.table, &item);
    }

    fn take(&mut self, l: &mut Location) {
        l.searches += 1;
        let mut lines = std::mem::take(&mut l.lines);
        for line in &mut lines {
            for _ in 0..line.min.min(line.max.saturating_sub(line.taken)) {
                self.find(line);
            }
        }
        l.lines = lines;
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

    fn obstacle(which: usize, level: i64) -> Problem {
        let difficulty = obstacle_difficulty(level);
        let (title, text) = OBSTACLES[which];
        Problem {
            kind: "obstacle".into(),
            title: title.into(),
            text: format!("{text} Difficulty {difficulty}, {}.", time_text(difficulty as u32 * 10)),
            ..Default::default()
        }
    }

    fn hazard(which: usize, level: i64) -> Problem {
        let (title, text, always) = HAZARDS[which];
        let (dice, every) = if always { (1, hazard_every(level)) } else { (hazard_dice(level), 0) };
        Problem { kind: "hazard".into(), title: title.into(), text: text.into(), dice, every, ..Default::default() }
    }

    fn residents(&mut self, which: usize, l: &Location, pcs: i64) -> Problem {
        let (title, text, names) = RESIDENTS[which];
        let mut found: Vec<&NpcSummary> = names.iter().filter_map(|n| self.npcs.iter().filter(|x| x.name == *n && x.sourcebook_id != fallout_db::CUSTOM_BOOK).min_by_key(|x| x.sourcebook_id)).collect();
        found.sort_by_key(|n| n.level);
        // the toughest that isn't above the place's level
        let pick = found.iter().rposition(|n| n.level <= l.level).unwrap_or(0);
        let mut npcs: Vec<(String, String)> = found.iter().map(|n| (if n.kind == NpcKind::Creature { "creature" } else { "character" }.to_string(), n.id.clone())).collect();
        if !npcs.is_empty() {
            let first = npcs.remove(pick);
            npcs.insert(0, first);
        }
        let (low, high) = SCALES[l.scale].inhabitants;
        let n = (pcs as u32).clamp(low, high);
        Problem {
            kind: "inhabitants".into(),
            title: title[..1].to_uppercase() + &title[1..],
            text: format!("{text} A {} place has {low} to {high}.", SCALES[l.scale].name),
            who: vec![Resident { npcs, count: n.to_string(), n: Some(n), friendly: false }],
            ..Default::default()
        }
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db, members: &[Member]) -> Option<Fight> {
        self.message = None;
        let party = party_size(members);
        // whatever is open was changed before the click
        if let (Some(l), true) = (self.open.clone(), self.open != self.saved) {
            self.store(&l, runtime, db);
            self.saved = Some(l);
        }
        match ask {
            Ask::Open(id) => self.open_place(&id),
            Ask::Close => {
                self.open = None;
                self.saved = None;
            }
            Ask::Create(parent) => {
                let outer = parent.as_ref().and_then(|id| self.places.iter().find(|p| p.id == *id)).cloned();
                let name = self.new_name.trim().to_string();
                let mut l = match &outer {
                    Some(o) => {
                        let mut l = Location::new(&self.party_id, if o.scale == 1 { "safe" } else { "back room" });
                        l.parent = parent;
                        l.scale = o.scale - 1;
                        l.degree = 0;
                        l.category = if o.scale == 1 { "other".into() } else { o.category.clone() };
                        l.level = o.level + 2;
                        l.problems.push(Self::obstacle(0, l.level));
                        l
                    }
                    None => {
                        let c = category(self.new_category);
                        let mut l = Location::new(&self.party_id, if name.is_empty() { c.name } else { &name });
                        l.category = c.key.into();
                        l.scale = self.new_scale;
                        l.degree = self.new_degree;
                        l.level = level(level_dice(party.1, l.degree), self.new_problems, &mut self.rng);
                        l
                    }
                };
                l.lines = loot_lines(category(&l.category), l.scale, l.degree, &mut self.rng).into_iter().map(|(t, min, max)| new_line(t, min, max)).collect();
                if outer.is_none() && self.new_problems {
                    let p = match self.rng.below(3) {
                        0 if l.level > 0 && l.scale > 0 => {
                            let which = self.rng.below(RESIDENTS.len() as u32) as usize;
                            self.residents(which, &l, party.0)
                        }
                        1 => Self::hazard(self.rng.below(HAZARDS.len() as u32) as usize, l.level),
                        _ => Self::obstacle(self.rng.below(OBSTACLES.len() as u32) as usize, l.level),
                    };
                    l.problems.push(p);
                }
                self.store(&l, runtime, db);
                self.new_name.clear();
                self.open_place(&l.id);
            }
            Ask::FromBook => {
                let id = self.book.clone()?;
                let mut copies = copy_location(&self.books, &id, &self.party_id);
                for c in &mut copies {
                    self.settle(c, party);
                    self.store(c, runtime, db);
                }
                if let Some(first) = copies.first() {
                    self.open_place(&first.id.clone());
                }
            }
            Ask::Copy(id) => {
                let mut copies = copy_location(&self.places, &id, &self.party_id);
                if let Some(first) = copies.first_mut() {
                    // beside the one it was made from
                    first.parent = self.places.iter().find(|p| p.id == id).and_then(|p| p.parent.clone());
                    first.name.push_str(" (copy)");
                }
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
                    self.find(&mut line);
                    l.lines[i] = line;
                    self.ap = self.ap.saturating_sub(1);
                    l.haul = self.loot.export_finds();
                }
                self.open = Some(l);
            }
            Ask::Fresh => {
                let l = self.open.as_mut()?;
                l.closed = false;
                l.searches = 0;
                for line in l.lines.iter_mut() {
                    // what still lies there waits; what was all found is rolled for now
                    if line.items.is_empty() && line.taken > 0 && !line.table.is_empty() {
                        line.taken = 0;
                    }
                }
                self.search = None;
            }
            Ask::Level => {
                let l = self.open.as_mut()?;
                l.level = level(level_dice(party.1, l.degree), !l.problems.is_empty(), &mut self.rng);
            }
            Ask::Loot => {
                let l = self.open.as_mut()?;
                l.lines = loot_lines(category(&l.category), l.scale, l.degree, &mut self.rng).into_iter().map(|(t, min, max)| new_line(t, min, max)).collect();
            }
            Ask::Inhabitants(which) => {
                let l = self.open.clone()?;
                let p = self.residents(which, &l, party.0);
                self.open.as_mut()?.problems.push(p);
            }
            Ask::Obstacle(which) => {
                let l = self.open.as_mut()?;
                let p = Self::obstacle(which, l.level);
                l.problems.push(p);
            }
            Ask::Hazard(which) => {
                let l = self.open.as_mut()?;
                let p = Self::hazard(which, l.level);
                l.problems.push(p);
            }
            Ask::Listed(which) => {
                let h = &fallout_core::hazards::HAZARDS[which];
                let p = Problem { kind: "hazard".into(), title: h.name.into(), text: h.summary(), dice: h.dice as u32, ..Default::default() };
                self.open.as_mut()?.problems.push(p);
            }
            Ask::Hurt(i) => {
                let l = self.open.as_ref()?;
                let faces = combat_dice(&mut self.rng, Self::strike(l.problems.get(i)?, minutes_of(l)));
                let (total, effects) = combat_total(&faces);
                self.hurt.insert(i, format!("{total} damage, {effects} Effect{}", if effects == 1 { "" } else { "s" }));
            }
            Ask::AddNpc(i, j) => {
                let n = self.npcs.get(j)?;
                let kind = if n.kind == NpcKind::Creature { "creature" } else { "character" };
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
