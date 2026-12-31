//! Factions (4.4.0), on the manage-campaign page: where the party, or a
//! character, stands with each, what they did since the last reputation test,
//! the test, and asking for help or supplies.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::faction::{Deed, Faction, RepTest, KNOWN, RATINGS};
use fallout_core::settlement::REPUTATION;
use fallout_core::{effective_facts, Attribute, Rng, Skill};
use fallout_db::{with_deeds, Db, DbError, FactionRecord};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::scale::px;
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// Orange when it's bad, green when it's good.
pub(crate) fn rank_color(ui: &egui::Ui, rank: i32) -> egui::Color32 {
    match rank {
        ..=1 => WARN,
        2 => ui.visuals().text_color(),
        _ => OK,
    }
}

fn rank_name(rank: i32) -> String {
    let rank = rank.clamp(0, 5);
    format!("{rank} {}", REPUTATION[rank as usize])
}

fn charisma(m: &Member) -> i32 {
    m.facts.as_ref().map(|f| i32::from(effective_facts(f).special[Attribute::Charisma])).unwrap_or(0)
}

/// What to add: one from the books, or the GM's own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum New {
    Known(usize),
    Faction,
    Place,
}

pub struct FactionTab {
    party_id: String,
    loaded: bool,
    list: Vec<FactionRecord>,
    open: Option<usize>,
    saved: Option<FactionRecord>,
    message: Option<(bool, String)>,
    confirm_delete: Option<String>,
    rng: Rng,
    new: New,
    new_name: String,
    /// Who did it: None for the party.
    who: Option<String>,
    deed: String,
    harder: u32,
    /// Rolled, by whose standing.
    rolled: HashMap<Option<String>, Vec<u32>>,
    // asking for help or supplies
    asks: Option<String>,
    supplies: bool,
    offers: bool,
    by_rank: bool,
    dice: u32,
    asked: Option<(Test, Vec<u32>)>,
}

impl FactionTab {
    pub fn new(party_id: &str) -> FactionTab {
        FactionTab {
            party_id: party_id.into(),
            loaded: false,
            list: Vec::new(),
            open: None,
            saved: None,
            message: None,
            confirm_delete: None,
            rng: Rng::from_time(),
            new: New::Known(0),
            new_name: String::new(),
            who: None,
            deed: String::new(),
            harder: 0,
            rolled: HashMap::new(),
            asks: None,
            supplies: false,
            offers: true,
            by_rank: false,
            dice: 2,
            asked: None,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    fn done(&mut self, what: Result<(), DbError>) {
        if let Err(e) = what {
            self.message = Some((false, e.to_string()));
        }
    }

    fn open_one(&mut self, i: usize) {
        self.open = Some(i);
        self.saved = Some(self.list[i].clone());
        self.message = None;
        self.who = None;
        self.deed.clear();
        self.harder = 0;
        self.rolled.clear();
        self.asked = None;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) {
        if !self.loaded {
            self.loaded = true;
            match runtime.block_on(db.factions(&self.party_id)) {
                Ok(list) => self.list = list,
                Err(e) => self.message = Some((false, format!("could not read the factions: {e}"))),
            }
        }
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.add(egui::Label::new(egui::RichText::new(text).color(if *ok { OK } else { WARN })).truncate()),
            None => ui.label(" "),
        };
        let Some(i) = self.open else {
            self.list_ui(ui, runtime, db, members);
            return;
        };
        let mut f = self.list[i].clone();
        let close = self.one_ui(ui, &mut f, members);
        let changed = self.saved.as_ref() != Some(&f);
        self.list[i] = f.clone();
        // not in the middle of a drag
        if changed && (close || !ui.input(|i| i.pointer.any_down())) {
            self.store(i, runtime, db);
        }
        if close {
            self.open = None;
        }
    }

    /// Saves one, with what was done to it on the web since it was read.
    fn store(&mut self, i: usize, runtime: &Runtime, db: &Db) {
        let f = self.list[i].clone();
        let was = self.saved.clone().filter(|w| w.id == f.id);
        let done = runtime.block_on(async {
            let there = db.faction(&f.id).await?;
            let now = match &was {
                Some(was) if *was != there => with_deeds(&f, was, &there),
                _ => f.clone(),
            };
            db.save_faction(&now).await?;
            Ok::<_, DbError>(now)
        });
        match done {
            Ok(now) => {
                self.saved = Some(now.clone());
                self.list[i] = now;
            }
            Err(DbError::NotFound(_)) => {
                self.list.remove(i);
                (self.open, self.saved) = (None, None);
                self.message = Some((false, format!("{} was deleted on the web", f.name)));
            }
            Err(e) => self.done(Err(e)),
        }
    }

    /// Something changed on the web: reads them all again, and keeps what isn't
    /// saved yet.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        if let Some(i) = self.open {
            self.store(i, runtime, db);
        }
        let open = self.open.map(|i| self.list[i].id.clone());
        match runtime.block_on(db.factions(&self.party_id)) {
            Ok(list) => {
                self.open = list.iter().position(|f| Some(&f.id) == open.as_ref());
                self.list = list;
            }
            Err(e) => self.done(Err(e)),
        }
        self.rolled.clear();
    }

    // --------------------------------------------------------------- list

    fn list_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) {
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            let name = |n: New| match n {
                New::Known(i) => KNOWN[i].name,
                New::Faction => "your own faction",
                New::Place => "your own settlement",
            };
            egui::ComboBox::from_id_salt("faction_new").selected_text(name(self.new)).width(px(ui, 250.0)).height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                for n in [New::Faction, New::Place] {
                    ui.selectable_value(&mut self.new, n, name(n));
                }
                for place in [false, true] {
                    ui.separator();
                    ui.weak(if place { "settlements" } else { "factions" });
                    for (i, k) in KNOWN.iter().enumerate().filter(|(_, k)| k.place == place) {
                        if self.list.iter().any(|f| f.state.key == k.key) {
                            ui.weak(k.name);
                        } else {
                            ui.selectable_value(&mut self.new, New::Known(i), k.name);
                        }
                    }
                }
            });
            if !matches!(self.new, New::Known(_)) {
                ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("faction_name").hint_text("name").desired_width(px(ui, 200.0)));
            }
            let free = match self.new {
                New::Known(i) => !self.list.iter().any(|f| f.state.key == KNOWN[i].key),
                _ => !self.new_name.trim().is_empty(),
            };
            add = ui.add_enabled(free, egui::Button::new(egui::RichText::new("add").strong())).clicked();
            match self.new {
                New::Known(i) => {
                    ui.weak(format!("starts at {}", rank_name(KNOWN[i].start)));
                    books::page_link(ui, KNOWN[i].book, KNOWN[i].page);
                }
                New::Faction => books::page_link(ui, books::TOOLKIT, 7),
                New::Place => books::page_link(ui, 5, 38),
            }
        });
        if add {
            let (name, state) = match self.new {
                New::Known(i) => (KNOWN[i].name.to_string(), Faction::of(&KNOWN[i])),
                n => (self.new_name.trim().to_string(), Faction::custom(n == New::Place)),
            };
            let f = FactionRecord::new(&self.party_id, &name, state);
            match runtime.block_on(db.save_faction(&f)) {
                Ok(()) => {
                    self.list.push(f);
                    self.list.sort_by_key(|f| f.name.to_lowercase());
                    self.new_name.clear();
                    self.message = Some((true, format!("added {name}")));
                }
                Err(e) => self.done(Err(e)),
            }
        }
        ui.separator();
        if self.list.is_empty() {
            ui.weak("add the factions and settlements the party has dealings with");
        }
        let (mut open, mut delete) = (None, None);
        egui::ScrollArea::vertical().id_salt("factions").auto_shrink([false, false]).show(ui, |ui| {
            for place in [false, true] {
                if !self.list.iter().any(|f| f.state.place == place) {
                    continue;
                }
                ui.label(header(ui, if place { "SETTLEMENTS" } else { "FACTIONS" }));
                for (i, f) in self.list.iter().enumerate().filter(|(_, f)| f.state.place == place) {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("open").clicked() {
                            open = Some(i);
                        }
                        if self.confirm_delete.as_ref() == Some(&f.id) {
                            if ui.button("yes, delete it").clicked() {
                                delete = Some(i);
                            }
                            if ui.button("keep").clicked() {
                                self.confirm_delete = None;
                            }
                        } else if ui.button("delete").clicked() {
                            self.confirm_delete = Some(f.id.clone());
                        }
                        ui.label(egui::RichText::new(&f.name).strong());
                        let rank = f.state.party.rank;
                        ui.colored_label(rank_color(ui, rank), rank_name(rank)).on_hover_text(f.state.meaning(rank));
                        for m in members.iter().filter(|m| f.state.has_own(&m.record.id)) {
                            let rank = f.state.standing(Some(&m.record.id)).rank;
                            ui.weak(format!("{}:", m.record.name));
                            ui.colored_label(rank_color(ui, rank), rank_name(rank)).on_hover_text(f.state.meaning(rank));
                        }
                        if !f.state.deeds.is_empty() {
                            ui.weak(format!("{} to settle", f.state.deeds.len()));
                        }
                        if !f.visible {
                            ui.weak("hidden from players");
                        }
                    });
                }
                ui.add_space(px(ui, 6.0));
            }
        });
        if let Some(i) = delete {
            self.confirm_delete = None;
            match runtime.block_on(db.delete_faction(&self.list[i].id)) {
                Ok(()) => {
                    self.list.remove(i);
                }
                Err(e) => self.done(Err(e)),
            }
        } else if let Some(i) = open {
            self.open_one(i);
        }
    }

    // ---------------------------------------------------------------- one

    /// Whether to go back to the list.
    fn one_ui(&mut self, ui: &mut egui::Ui, f: &mut FactionRecord, members: &[Member]) -> bool {
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            close = ui.add(crate::widgets::inverted(ui, "< factions")).clicked();
            ui.add(egui::TextEdit::singleline(&mut f.name).id_salt("faction_title").font(egui::TextStyle::Heading).desired_width(px(ui, 320.0)));
            ui.checkbox(&mut f.visible, "players see it").on_hover_text("in a hosted game and on the web: the party's rank, their own characters' ranks and what you write for them; not your notes, the deeds or the log");
            let (book, page) = f.state.source();
            books::page_link(ui, book, page);
        });
        if let Some(note) = f.state.known().map(|k| k.note).filter(|n| !n.is_empty()) {
            ui.weak(note);
        }
        ui.separator();
        let (full, height) = (ui.available_width(), ui.available_height());
        if full >= px(ui, 1000.0) {
            let w = (full - px(ui, 24.0)) / 2.0;
            ui.horizontal_top(|ui| {
                for side in 0..2 {
                    ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        ui.set_min_size(egui::vec2(w, height));
                        ui.set_max_width(w);
                        egui::ScrollArea::vertical().id_salt(("faction_side", side)).auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width(w - px(ui, 14.0));
                            if side == 0 {
                                self.standing_ui(ui, &mut f.state, members);
                                Self::ratings_ui(ui, &mut f.state);
                                self.ask_ui(ui, &mut f.state, members);
                                Self::notes_ui(ui, &mut f.state);
                            } else {
                                self.deeds_ui(ui, &mut f.state, members);
                                self.test_ui(ui, &mut f.state, members);
                            }
                        });
                    });
                    if side == 0 {
                        ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                    }
                }
            });
        } else {
            egui::ScrollArea::vertical().id_salt("faction_narrow").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(full - px(ui, 14.0));
                self.standing_ui(ui, &mut f.state, members);
                Self::ratings_ui(ui, &mut f.state);
                self.deeds_ui(ui, &mut f.state, members);
                self.test_ui(ui, &mut f.state, members);
                self.ask_ui(ui, &mut f.state, members);
                Self::notes_ui(ui, &mut f.state);
            });
        }
        close
    }

    /// Outlook, defenses and water, for a place.
    fn ratings_ui(ui: &mut egui::Ui, f: &mut Faction) {
        if !f.place {
            return;
        }
        ui.add_space(px(ui, 4.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHAT IT'S LIKE"));
            books::page_link(ui, 7, 48);
            let mut on = f.ratings.is_some();
            if ui.checkbox(&mut on, "keep track").on_hover_text("outlook, defenses and water, from 0 to 5").changed() {
                f.ratings = on.then(|| f.known().and_then(|k| k.ratings).unwrap_or([3; 3]));
            }
        });
        let Some(now) = f.ratings else { return };
        let mut change = None;
        egui::Grid::new("ratings").num_columns(3).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
            for (k, (what, words, zero)) in RATINGS.iter().enumerate() {
                let n = now[k].clamp(0, 5);
                ui.label(*what);
                ui.horizontal(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new("-").small()).clicked() {
                        change = Some((k, n - 1));
                    }
                    ui.strong(n.to_string());
                    if ui.add_enabled(n < 5, egui::Button::new("+").small()).clicked() {
                        change = Some((k, n + 1));
                    }
                });
                ui.horizontal(|ui| {
                    ui.colored_label(rank_color(ui, n), words[n as usize]);
                    if n == 0 {
                        ui.weak(*zero);
                    }
                });
                ui.end_row();
            }
        });
        if let Some((k, n)) = change {
            f.rate(k, n);
        }
    }

    fn standing_ui(&mut self, ui: &mut egui::Ui, f: &mut Faction, members: &[Member]) {
        ui.label(header(ui, "WHERE THEY STAND"));
        let pick = |ui: &mut egui::Ui, f: &mut Faction, who: Option<&str>, name: &str| {
            let rank = f.standing(who).rank;
            let mut to = rank;
            let text = egui::RichText::new(rank_name(rank)).color(rank_color(ui, rank));
            egui::ComboBox::from_id_salt("rank").selected_text(text).width(px(ui, 130.0)).show_ui(ui, |ui| {
                for r in 0..=5 {
                    ui.selectable_value(&mut to, r, rank_name(r)).on_hover_text(f.meaning(r));
                }
            });
            if to != rank {
                f.set_rank(who, name, to, "the GM's call");
            }
        };
        ui.horizontal(|ui| {
            pick(ui, f, None, "the party");
            ui.label(egui::RichText::new("the party").strong());
        });
        ui.label(f.meaning(f.party.rank));
        for m in members {
            let id = m.record.id.as_str();
            ui.push_id(id, |ui| {
                ui.horizontal(|ui| {
                    let mut own = f.has_own(id);
                    if own {
                        pick(ui, f, Some(id), &m.record.name);
                    }
                    let label = if own { m.record.name.clone() } else { format!("{}: as the party", m.record.name) };
                    if ui.checkbox(&mut own, label).on_hover_text("a rank of their own, apart from the party's").changed() {
                        f.set_own(id, own);
                        self.rolled.clear();
                    }
                });
                if f.has_own(id) && f.standing(Some(id)).rank != f.party.rank {
                    ui.weak(f.meaning(f.standing(Some(id)).rank));
                }
            });
        }
    }

    fn deeds_ui(&mut self, ui: &mut egui::Ui, f: &mut Faction, members: &[Member]) {
        ui.label(header(ui, "SINCE THE LAST TEST"));
        ui.weak("click what happened, as it happens or at the end of the quest");
        if self.who.as_ref().is_some_and(|w| !members.iter().any(|m| m.record.id == *w)) {
            self.who = None;
        }
        let name_of = |who: &Option<String>| match who {
            None => "the party".to_string(),
            Some(id) => members.iter().find(|m| m.record.id == *id).map(|m| m.record.name.clone()).unwrap_or_else(|| "someone who left".into()),
        };
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("deed_who").selected_text(name_of(&self.who)).width(px(ui, 200.0)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.who, None, "the party");
                for m in members {
                    ui.selectable_value(&mut self.who, Some(m.record.id.clone()), &m.record.name);
                }
            });
            ui.weak("did this:");
        });
        let mut add = None;
        let (good, bad) = f.questions();
        for (is_good, list) in [(true, good), (false, bad)] {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(if is_good { OK } else { WARN }, if is_good { "for them:" } else { "against them:" });
                for what in list {
                    if ui.small_button(*what).clicked() {
                        add = Some((is_good, what.to_string()));
                    }
                }
            });
            ui.add_space(px(ui, 3.0));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.deed).id_salt("deed").hint_text("something else").desired_width(px(ui, 220.0)));
            for (is_good, label) in [(true, "for them"), (false, "against them")] {
                if ui.add_enabled(!self.deed.trim().is_empty(), egui::Button::new(label)).clicked() {
                    add = Some((is_good, std::mem::take(&mut self.deed).trim().to_string()));
                }
            }
        });
        if let Some((good, what)) = add {
            f.deeds.push(Deed { good, what, who: self.who.clone() });
            self.rolled.clear();
        }
        let mut gone = None;
        for (i, d) in f.deeds.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("x").on_hover_text("take it off the list").clicked() {
                    gone = Some(i);
                }
                ui.colored_label(if d.good { OK } else { WARN }, if d.good { "+" } else { "-" });
                ui.label(format!("{} {}", name_of(&d.who), d.what));
            });
        }
        if let Some(i) = gone {
            f.deeds.remove(i);
            self.rolled.clear();
        }
    }

    fn test_ui(&mut self, ui: &mut egui::Ui, f: &mut Faction, members: &[Member]) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "REPUTATION TEST"));
            let (book, page) = if f.place { (5, 39) } else { (books::TOOLKIT, 8) };
            books::page_link(ui, book, page);
            ui.label("harder by");
            ui.add(egui::DragValue::new(&mut self.harder).range(0..=9)).on_hover_text("such as 2 for a hunted Enclave remnant with the NCR or the Brotherhood (Royal Flush p. 11)");
        });
        ui.weak(if f.place {
            "2d20 and one more for each thing done for them, against 1 and one more for each thing against. A failure costs a rank if there's more against than for."
        } else {
            "a d20 for each thing done for them, against one difficulty for each thing against. With more against than for, each complication costs a rank."
        });
        let best = members.iter().map(charisma).max().unwrap_or(0);
        let mut who: Vec<(Option<String>, String, i32)> = vec![(None, "the party".into(), best)];
        who.extend(members.iter().filter(|m| f.has_own(&m.record.id)).map(|m| (Some(m.record.id.clone()), m.record.name.clone(), charisma(m))));
        for (id, name, cha) in who {
            let key = id.as_deref();
            let test = RepTest::new(f, key, cha, self.harder);
            let mut to = None;
            ui.push_id(("test", &id), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&name).strong());
                    if f.standing(key).owes {
                        ui.colored_label(WARN, "got help at a cost: no test this time");
                        if ui.button("pay with a rank").clicked() {
                            to = Some((f.standing(key).rank - 1, "paid for help"));
                        }
                        if ui.small_button("let it go").clicked() {
                            f.standing_mut(key).owes = false;
                        }
                        return;
                    }
                    ui.label(format!("{}d20, CHA {cha}{} + rank {} = {}, difficulty {}", test.dice(), if id.is_none() { " (the best)" } else { "" }, test.rank, test.target, test.difficulty));
                    if test.good + test.bad == 0 {
                        ui.weak("nothing to weigh yet");
                    } else if test.dice() == 0 {
                        ui.weak("nothing done for them means no dice: lower the rank yourself if it's fair");
                    } else if ui.button("roll").clicked() {
                        self.rolled.insert(id.clone(), d20s(&mut self.rng, test.dice()));
                    }
                });
                let Some(dice) = self.rolled.get_mut(&id).filter(|d| d.len() == test.dice() as usize) else { return };
                let shown = Test { target: test.target, critical: test.rank as u32, complication: test.complication, difficulty: test.difficulty };
                if let Some(i) = test_dice(ui, &shown, dice) {
                    dice[i] = d20s(&mut self.rng, 1)[0];
                }
                let o = test.outcome(dice);
                ui.horizontal_wrapped(|ui| {
                    let (word, color) = if o.passed { ("passed", OK) } else { ("failed", WARN) };
                    ui.colored_label(color, format!("{word} with {}", o.successes));
                    if o.complications > 0 {
                        ui.colored_label(WARN, format!("{} complication{}", o.complications, if o.complications == 1 { "" } else { "s" }));
                    }
                    if o.gm_ap > 0 {
                        ui.label(format!("+{} AP for the GM", o.gm_ap));
                    }
                    let new = (test.rank + o.change).clamp(0, 5);
                    if new == test.rank {
                        ui.weak("the rank stays");
                    } else if ui.button(egui::RichText::new(format!("make it {}", rank_name(new))).strong()).clicked() {
                        to = Some((new, "a reputation test"));
                    }
                });
            });
            if let Some((rank, why)) = to {
                f.set_rank(key, &name, rank, why);
                f.standing_mut(key).owes = false;
                self.rolled.remove(&id);
                self.message = Some((true, format!("{name}: {}. Clear the list when everyone has rolled", rank_name(rank))));
            }
        }
        if !f.deeds.is_empty() && ui.button("clear the list for the next quest").clicked() {
            f.deeds.clear();
            self.rolled.clear();
            self.message = None;
        }
    }

    fn ask_ui(&mut self, ui: &mut egui::Ui, f: &mut Faction, members: &[Member]) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "ASK THEM FOR SOMETHING"));
            books::page_link(ui, books::TOOLKIT, 8);
        });
        let before = (self.asks.clone(), self.supplies, self.offers, self.by_rank);
        let Some(m) = members.iter().filter(|m| m.facts.is_some()).find(|m| Some(&m.record.id) == self.asks.as_ref()).or_else(|| members.iter().find(|m| m.facts.is_some())) else {
            ui.weak("no characters in the party");
            return;
        };
        let id = m.record.id.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("asks").selected_text(&m.record.name).width(px(ui, 200.0)).show_ui(ui, |ui| {
                for m in members.iter().filter(|m| m.facts.is_some()) {
                    if ui.selectable_label(m.record.id == id, &m.record.name).clicked() {
                        self.asks = Some(m.record.id.clone());
                    }
                }
            });
            ui.selectable_value(&mut self.supplies, false, "help");
            ui.selectable_value(&mut self.supplies, true, "supplies");
        });
        let skill = if self.supplies { Skill::Barter } else { Skill::Speech };
        let rank = f.standing(Some(&id)).rank.clamp(0, 5);
        let ranks = m.record.skill_ranks.as_ref().map(|s| i32::from(s[skill])).unwrap_or(0);
        let tagged = m.record.tags.iter().any(|(s, _)| *s == skill);
        let difficulty = f.asking(rank, self.offers, !self.supplies);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.offers, "offers something in return");
            ui.label("rolls CHA +");
            ui.selectable_value(&mut self.by_rank, false, format!("{} ({ranks})", skill.name()));
            ui.selectable_value(&mut self.by_rank, true, format!("reputation ({rank})")).on_hover_text("when they know of the character; it works with any attribute");
        });
        if before != (self.asks.clone(), self.supplies, self.offers, self.by_rank) {
            self.asked = None;
        }
        if difficulty == 0 {
            ui.colored_label(OK, "difficulty 0: they just get it");
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("difficulty {difficulty}"));
                for n in 2..=5 {
                    ui.selectable_value(&mut self.dice, n, format!("{n}d20"));
                }
                if ui.button("roll").clicked() {
                    let plus = if self.by_rank { rank } else { ranks };
                    let critical = if tagged && !self.by_rank { ranks.max(1) as u32 } else { 1 };
                    let test = Test { target: (charisma(m) + plus).max(0) as u32, critical, complication: 20, difficulty };
                    self.asked = Some((test, d20s(&mut self.rng, self.dice)));
                }
            });
        }
        let mut paid = false;
        if let Some((test, dice)) = &mut self.asked {
            if let Some(i) = test_dice(ui, test, dice) {
                dice[i] = d20s(&mut self.rng, 1)[0];
            }
            let r = test.result(dice);
            ui.horizontal_wrapped(|ui| {
                if r.passed {
                    ui.colored_label(OK, format!("they agree; {} AP", r.ap));
                } else {
                    ui.colored_label(WARN, format!("{} of {}: they say no", r.successes, test.difficulty));
                    if f.standing(Some(&id)).owes {
                        ui.weak("and they already owe a rank");
                    } else {
                        paid = ui.button("get it at a cost").on_hover_text("instead of a reputation test after this quest, the rank drops by 1").clicked();
                    }
                }
            });
        }
        let shared = !f.has_own(&id);
        let name = if shared { "the party".to_string() } else { m.record.name.clone() };
        if paid {
            f.standing_mut(Some(&id)).owes = true;
            self.rolled.clear();
            self.asked = None;
            self.message = Some((true, format!("they get it; {name} will pay a rank after this quest")));
        }
        let refused = ui.button(format!("{name} turned down their request: -1 rank")).on_hover_text("when the faction asks for help and doesn't get it; below neutral they may turn on you");
        if refused.clicked() {
            f.set_rank(Some(&id), &name, rank - 1, "refused to help");
        }
    }

    fn notes_ui(ui: &mut egui::Ui, f: &mut Faction) {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "NOTES"));
        let wide = ui.available_width();
        ui.add(egui::TextEdit::multiline(&mut f.about).id_salt("faction_about").hint_text("for everyone: who they are, whom you know").desired_rows(2).desired_width(wide));
        ui.add(egui::TextEdit::multiline(&mut f.notes).id_salt("faction_notes").hint_text("yours: goals, plans, who their enemies are").desired_rows(3).desired_width(wide));
        if !f.log.is_empty() {
            egui::CollapsingHeader::new("how it got here").id_salt("faction_log").show(ui, |ui| {
                for l in &f.log {
                    ui.weak(l);
                }
            });
        }
    }
}
