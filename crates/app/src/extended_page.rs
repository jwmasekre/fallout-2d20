//! Extended tests (GM's toolkit, 2.5.0), on the manage-campaign page.
//!
//! An extended test has effort (its "health", 5-20), a number of
//! breakthroughs needed (1-5), resistance, a base difficulty and possibly a
//! time limit. Each successful skill test rolls 2 + skill rank combat dice;
//! resistance comes off, the rest comes off the effort, and 5+ in one roll,
//! or reaching 0, is a breakthrough. At a breakthrough the GM may grant a
//! benefit (difficulty -1, resistance -2, or +1 challenge die).

use eframe::egui;
use tokio::runtime::Runtime;

use crate::campaign_page::Member;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::combat::{extended, roll_combat_dice_detail};
use fallout_core::dice::Rng;
use fallout_core::{effective_facts, Attribute, Skill};
use fallout_db::{with_effort, Attempt, Db, ExtendedTest, TestSkill};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

pub struct ExtendedTab {
    party_id: String,
    loaded: bool,
    list: Vec<ExtendedTest>,
    new_name: String,
    confirm_delete: Option<i64>,
    open: Option<TestPage>,
    message: Option<(bool, String)>,
}

impl ExtendedTab {
    pub fn new(party_id: &str) -> ExtendedTab {
        ExtendedTab {
            party_id: party_id.to_string(),
            loaded: false,
            list: Vec::new(),
            new_name: String::new(),
            confirm_delete: None,
            open: None,
            message: None,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    /// Something changed on the web: reads them again. What isn't saved yet in
    /// the open one is kept.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        self.reload(runtime, db);
        let Some(p) = &mut self.open else { return };
        if !self.list.iter().any(|t| t.id == p.test.id) {
            self.message = Some((false, format!("{} was deleted on the web", p.test.name)));
            self.open = None;
        } else {
            p.catch_up(runtime, db);
        }
    }

    fn reload(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        match runtime.block_on(db.extended_tests(&self.party_id)) {
            Ok(l) => self.list = l,
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], ap: &mut (i64, i64), ap_max: i64) {
        if !self.loaded {
            self.reload(runtime, db);
        }
        if let Some(p) = self.open.as_mut() {
            if p.show(ui, runtime, db, members, ap, ap_max) {
                self.open = None;
                self.reload(runtime, db);
            }
            return;
        }
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text.as_str());
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("new extended test");
            ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("name").desired_width(px(ui, 220.0)));
            let mut create = None;
            if ui.button("create").clicked() {
                let mut t = ExtendedTest::example(&self.party_id);
                t.name = if self.new_name.trim().is_empty() {
                    format!("extended test {}", self.list.len() + 1)
                } else {
                    self.new_name.trim().to_string()
                };
                // a blank test with the toolkit's defaults
                t.required = 3;
                t.effort = 10;
                t.effort_left = 10;
                t.resistance = 0;
                t.skills.clear();
                t.notes.clear();
                create = Some(t);
            }
            if ui.button("from the example (scavenging the ruins)").clicked() {
                create = Some(ExtendedTest::example(&self.party_id));
            }
            if let Some(mut t) = create {
                t.participants = members.iter().filter(|m| m.facts.is_some()).map(|m| m.record.id.clone()).collect();
                match runtime.block_on(db.create_extended_test(&t)) {
                    Ok(t) => {
                        self.new_name.clear();
                        self.open = Some(TestPage::open(runtime, db, t));
                    }
                    Err(e) => self.message = Some((false, e.to_string())),
                }
            }
        });
        ui.separator();
        if self.list.is_empty() {
            ui.label(egui::RichText::new("no extended tests yet").weak());
        }
        let mut open = None;
        let mut delete = None;
        egui::Grid::new("ext_list").num_columns(4).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
            for t in &self.list {
                if ui.link(egui::RichText::new(t.name.as_str()).strong()).clicked() {
                    open = Some(t.clone());
                }
                ui.label(status(t));
                ui.label(format!("effort {}/{}, breakthroughs {}/{}", t.effort_left, t.effort, t.achieved, t.required));
                if self.confirm_delete == Some(t.id) {
                    ui.horizontal(|ui| {
                        if ui.button("yes, delete").clicked() {
                            delete = Some(t.id);
                        }
                        if ui.button("keep").clicked() {
                            self.confirm_delete = None;
                        }
                    });
                } else if ui.button("delete").clicked() {
                    self.confirm_delete = Some(t.id);
                }
                ui.end_row();
            }
        });
        if let Some(t) = open {
            self.open = Some(TestPage::open(runtime, db, t));
        }
        if let Some(id) = delete {
            self.confirm_delete = None;
            if let Err(e) = runtime.block_on(db.delete_extended_test(id)) {
                self.message = Some((false, e.to_string()));
            }
            self.reload(runtime, db);
        }
    }
}

fn status(t: &ExtendedTest) -> &'static str {
    if t.passed() {
        "passed"
    } else if t.out_of_time() {
        "out of time"
    } else if t.ended {
        "ended"
    } else {
        "in progress"
    }
}

/// Every attribute + skill pair, for "another test".
fn any_test() -> Vec<TestSkill> {
    let mut out = Vec::new();
    for s in Skill::ALL {
        out.push(TestSkill { attribute: s.attribute().abbreviation().into(), skill: s.name().into(), note: String::new() });
    }
    out
}

struct TestPage {
    test: ExtendedTest,
    /// As it was read or saved last.
    saved: ExtendedTest,
    attempts: Vec<Attempt>,
    who: Option<String>,
    /// Index into the test's skills, or (past their end) `any_test()`.
    pick: usize,
    attribute: Option<Attribute>,
    extra_ap: i64,
    reduce_time: bool,
    additional: bool,
    spend_ap: bool,
    manual: i64,
    /// Breakthroughs not yet given a benefit (or passed over).
    pending_benefits: i64,
    last: Option<String>,
    message: Option<(bool, String)>,
    rng: Rng,
}

impl TestPage {
    fn open(runtime: &Runtime, db: &Db, test: ExtendedTest) -> TestPage {
        let attempts = runtime.block_on(db.test_attempts(test.id)).unwrap_or_default();
        TestPage {
            who: test.participants.first().cloned(),
            saved: test.clone(),
            test,
            attempts,
            pick: 0,
            attribute: None,
            extra_ap: 0,
            reduce_time: false,
            additional: false,
            spend_ap: true,
            manual: 0,
            pending_benefits: 0,
            last: None,
            message: None,
            rng: Rng::from_time(),
        }
    }

    /// Takes over what the web did since it was read.
    fn catch_up(&mut self, runtime: &Runtime, db: &Db) {
        let Ok(there) = runtime.block_on(db.extended_test(self.test.id)) else { return };
        if there != self.saved {
            self.test = with_effort(&self.test, &self.saved, &there);
            self.saved = there;
        }
        self.attempts = runtime.block_on(db.test_attempts(self.test.id)).unwrap_or_default();
    }

    /// (it may be saved a bit differently, such as a name without the space
    /// that's being typed)
    fn read_back(&mut self, runtime: &Runtime, db: &Db) {
        self.saved = runtime.block_on(db.extended_test(self.test.id)).unwrap_or_else(|_| self.test.clone());
    }

    fn save(&mut self, runtime: &Runtime, db: &Db) {
        self.catch_up(runtime, db);
        match runtime.block_on(db.save_extended_test(&self.test)) {
            Ok(()) => self.read_back(runtime, db),
            Err(e) => self.message = Some((false, format!("couldn't save: {e}"))),
        }
    }

    /// The test chosen in the attempt form.
    fn chosen(&self) -> TestSkill {
        let all = any_test();
        let n = self.test.skills.len();
        if self.pick < n {
            self.test.skills[self.pick].clone()
        } else {
            all.get(self.pick - n).cloned().unwrap_or_default()
        }
    }

    /// (target number, skill rank, tagged) for a character on a test.
    fn numbers(member: &Member, test: &TestSkill) -> Option<(i64, i64, bool)> {
        let f = member.facts.as_ref()?;
        let plan = member.plan.as_ref()?;
        let eff = effective_facts(f);
        let attr = Attribute::parse(&test.attribute)?;
        let skill = Skill::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(test.skill.trim()))?;
        let rank = plan.effective(skill) as i64;
        Some((eff.special[attr] as i64 + rank, rank, plan.is_tagged(skill)))
    }

    /// Returns true to go back to the list.
    fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], ap: &mut (i64, i64), ap_max: i64) -> bool {
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< extended tests")).clicked() {
                back = true;
            }
            ui.label(egui::RichText::new(self.test.name.as_str()).heading());
            ui.separator();
            let st = status(&self.test);
            ui.label(egui::RichText::new(st).strong().color(match st {
                "passed" => OK,
                "out of time" => WARN,
                _ => ui.visuals().text_color(),
            }));
            if self.test.ended {
                if ui.small_button("reopen").clicked() {
                    self.test.ended = false;
                    self.save(runtime, db);
                }
            } else if ui.small_button("end").clicked() {
                self.test.ended = true;
                self.save(runtime, db);
            }
        });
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
        self.progress_ui(ui);
        ui.separator();
        let height = (ui.available_height() - px(ui, 6.0)).max(px(ui, 200.0));
        let left_w = (ui.available_width() * 0.5).max(px(ui, 420.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(left_w, height));
                ui.set_max_width(left_w);
                egui::ScrollArea::vertical().id_salt("ext_left").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((left_w - px(ui, 14.0)).max(px(ui, 100.0)));
                    self.setup_ui(ui, runtime, db, members);
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width().max(px(ui, 200.0)), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let w = ui.available_width();
                    egui::ScrollArea::vertical().id_salt("ext_right").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width((w - px(ui, 14.0)).max(px(ui, 100.0)));
                        self.attempt_ui(ui, runtime, db, members, ap, ap_max);
                        ui.add_space(px(ui, 6.0));
                        self.log_ui(ui);
                    });
                },
            );
        });
        back
    }

    fn progress_ui(&self, ui: &mut egui::Ui) {
        let t = &self.test;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("effort").strong());
            let frac = if t.effort > 0 { t.effort_left as f32 / t.effort as f32 } else { 0.0 };
            ui.add(
                egui::ProgressBar::new(frac)
                    .desired_width(px(ui, 200.0))
                    .text(format!("{}/{}", t.effort_left, t.effort)),
            );
            ui.separator();
            ui.label(egui::RichText::new("breakthroughs").strong());
            let boxes: String = (0..t.required.max(t.achieved))
                .map(|i| if i < t.achieved { "[x]" } else { "[ ]" })
                .collect::<Vec<_>>()
                .join(" ");
            ui.label(egui::RichText::new(boxes).monospace().strong());
            ui.separator();
            let mut diff = format!("difficulty {}", t.current_difficulty());
            if t.difficulty_reduction > 0 {
                diff.push_str(&format!(" (base {})", t.difficulty));
            }
            ui.label(diff);
            let mut res = format!("resistance {}", t.current_resistance());
            if t.resistance_reduction > 0 {
                res.push_str(&format!(" (base {})", t.resistance));
            }
            ui.label(res);
            if t.extra_dice > 0 {
                ui.label(format!("+{}CD on every roll", t.extra_dice));
            }
            if t.timed() {
                let text = format!("time {}/{} min", t.minutes_used, t.time_limit);
                ui.label(if t.out_of_time() { egui::RichText::new(text).color(WARN) } else { egui::RichText::new(text) });
            } else if t.minutes_used > 0 {
                ui.label(format!("time spent {} min", t.minutes_used));
            }
        });
    }

    fn setup_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) {
        let before = self.test.clone();
        let t = &mut self.test;
        ui.label(header(ui, "THE TEST"));
        egui::Grid::new("ext_setup").num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(px(ui, 240.0)));
            ui.end_row();
            ui.label("effort");
            ui.horizontal(|ui| {
                let old = t.effort;
                ui.add(egui::DragValue::new(&mut t.effort).range(1..=40)).on_hover_text("how much work it takes: 5 to 20");
                if t.effort != old && t.effort_left == old {
                    t.effort_left = t.effort;
                }
                ui.label("left");
                ui.add(egui::DragValue::new(&mut t.effort_left).range(0..=t.effort));
            });
            ui.end_row();
            ui.label("breakthroughs needed");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut t.required).range(1..=5)).on_hover_text("the milestones: 1 to 5");
                ui.label("achieved");
                ui.add(egui::DragValue::new(&mut t.achieved).range(0..=10));
            });
            ui.end_row();
            ui.label("resistance");
            ui.add(egui::DragValue::new(&mut t.resistance).range(0..=10))
                .on_hover_text("like armor: usually 0, sometimes 1 or 2");
            ui.end_row();
            ui.label("base difficulty");
            ui.add(egui::DragValue::new(&mut t.difficulty).range(0..=5));
            ui.end_row();
            ui.label("time limit");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut t.time_limit).range(0..=100_000).suffix(" min"))
                    .on_hover_text("0: no time limit");
                ui.label("per test");
                ui.add(egui::DragValue::new(&mut t.minutes_per_test).range(0..=10_000).suffix(" min"));
                let suggested = extended::suggested_time_limit(t.minutes_per_test, t.required);
                if suggested > 0
                    && t.time_limit != suggested
                    && ui
                        .small_button(format!("limit {suggested}"))
                        .on_hover_text("just enough time for the breakthroughs needed (the toolkit's rule of thumb)")
                        .clicked()
                {
                    t.time_limit = suggested;
                }
            });
            ui.end_row();
            ui.label("time used");
            ui.add(egui::DragValue::new(&mut t.minutes_used).range(0..=100_000).suffix(" min"));
            ui.end_row();
            ui.label("benefits so far");
            ui.horizontal_wrapped(|ui| {
                ui.label("difficulty -");
                ui.add(egui::DragValue::new(&mut t.difficulty_reduction).range(0..=5));
                ui.label("resistance -2 x");
                ui.add(egui::DragValue::new(&mut t.resistance_reduction).range(0..=5));
                ui.label("+CD");
                ui.add(egui::DragValue::new(&mut t.extra_dice).range(0..=5));
            });
            ui.end_row();
        });
        ui.label("notes");
        ui.add(egui::TextEdit::multiline(&mut t.notes).desired_rows(3).desired_width(f32::INFINITY));

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "POSSIBLE SKILLS"));
        let mut remove = None;
        let attrs: Vec<&str> = Attribute::ALL.iter().map(|a| a.abbreviation()).collect();
        for (k, s) in t.skills.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt(("ext_attr", k)).selected_text(s.attribute.as_str()).width(px(ui, 60.0)).show_ui(ui, |ui| {
                    for a in &attrs {
                        ui.selectable_value(&mut s.attribute, a.to_string(), *a);
                    }
                });
                ui.label("+");
                egui::ComboBox::from_id_salt(("ext_skill", k)).selected_text(s.skill.as_str()).width(px(ui, 140.0)).show_ui(ui, |ui| {
                    for sk in Skill::ALL {
                        ui.selectable_value(&mut s.skill, sk.name().to_string(), sk.name());
                    }
                });
                if ui.small_button("remove").clicked() {
                    remove = Some(k);
                }
            });
            ui.add(egui::TextEdit::singleline(&mut s.note).hint_text("what it represents").desired_width(f32::INFINITY));
        }
        if let Some(k) = remove {
            t.skills.remove(k);
        }
        if ui.small_button("add a skill").clicked() {
            t.skills.push(TestSkill { attribute: "PER".into(), skill: "Survival".into(), note: String::new() });
        }

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "WORKING ON IT"));
        ui.horizontal_wrapped(|ui| {
            for m in members.iter().filter(|m| m.facts.is_some()) {
                let mut on = t.participants.contains(&m.record.id);
                if ui.checkbox(&mut on, m.record.name.as_str()).changed() {
                    if on {
                        t.participants.push(m.record.id.clone());
                    } else {
                        t.participants.retain(|x| x != &m.record.id);
                    }
                }
            }
        });
        if self.test != before && !self.test.name.trim().is_empty() {
            self.save(runtime, db);
        }
    }

    fn attempt_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], ap: &mut (i64, i64), ap_max: i64) {
        ui.label(header(ui, "AN ATTEMPT"));
        if self.test.passed() {
            ui.colored_label(OK, "enough breakthroughs: the extended test is passed");
        }
        if self.test.out_of_time() {
            ui.colored_label(WARN, "out of time: further progress may be impossible, or worse");
        }
        let people: Vec<&Member> = members.iter().filter(|m| self.test.participants.contains(&m.record.id)).collect();
        if people.is_empty() {
            ui.label(egui::RichText::new("tick who's working on it (left)").weak());
            return;
        }
        if self.who.as_deref().is_none_or(|w| !people.iter().any(|m| m.record.id == w)) {
            self.who = Some(people[0].record.id.clone());
        }
        let member = people.iter().find(|m| Some(&m.record.id) == self.who.as_ref()).copied().expect("picked");
        let n = self.test.skills.len();
        let all = any_test();
        ui.horizontal_wrapped(|ui| {
            ui.label("who");
            egui::ComboBox::from_id_salt("ext_who").selected_text(member.record.name.as_str()).show_ui(ui, |ui| {
                for m in &people {
                    ui.selectable_value(&mut self.who, Some(m.record.id.clone()), m.record.name.as_str());
                }
            });
            ui.label("test");
            let current = self.chosen();
            egui::ComboBox::from_id_salt("ext_test")
                .selected_text(current.label())
                .height(crate::scale::dropdown(ui.ctx(), 16))
                .show_ui(ui, |ui| {
                    for (k, s) in self.test.skills.iter().enumerate() {
                        let mut r = ui.selectable_value(&mut self.pick, k, s.label());
                        if !s.note.is_empty() {
                            r = r.on_hover_text(s.note.as_str());
                        }
                        let _ = r;
                    }
                    if n > 0 {
                        ui.separator();
                        ui.label(egui::RichText::new("another test").weak());
                    }
                    for (k, s) in all.iter().enumerate() {
                        ui.selectable_value(&mut self.pick, n + k, s.label());
                    }
                });
        });
        let chosen = self.chosen();
        if !chosen.note.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(chosen.note.as_str()).weak()).wrap());
        }
        let numbers = Self::numbers(member, &chosen);
        let rank = numbers.map(|(_, r, _)| r).unwrap_or(0);
        let dice = extended::dice(rank, self.test.extra_dice + self.extra_ap);
        match numbers {
            Some((tn, rank, tagged)) => {
                ui.label(format!(
                    "{}: TN {tn}{}, difficulty {}; on a success roll {dice}CD (2 + rank {rank}{}{})",
                    chosen.label(),
                    if tagged { " (tagged: crits up to the rank)" } else { "" },
                    self.test.current_difficulty(),
                    if self.test.extra_dice > 0 { format!(" + {} challenge", self.test.extra_dice) } else { String::new() },
                    if self.extra_ap > 0 { format!(" + {} AP", self.extra_ap) } else { String::new() },
                ));
            }
            None => {
                ui.label(egui::RichText::new("no numbers for that test (character still in creation?)").weak());
            }
        }
        ui.label(egui::RichText::new("action points").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("extra damage");
            ui.add(egui::DragValue::new(&mut self.extra_ap).range(0..=3).suffix(" AP"))
                .on_hover_text("up to 3 AP, +1CD each");
            ui.checkbox(&mut self.reduce_time, "reduce time (2 AP)").on_hover_text("halve the time this attempt takes");
            ui.add_enabled_ui(!self.test.extra_test_used, |ui| {
                ui.checkbox(&mut self.additional, "additional test (2 AP)")
                    .on_hover_text("one more skill test straight away; once per extended test");
            });
            ui.checkbox(&mut self.spend_ap, "take it from the party pool");
        });
        ui.label(
            egui::RichText::new("bonus d20s for the test itself: the first costs 1 AP, the second 2, the third 3").weak(),
        );
        let ap_cost = self.extra_ap + if self.reduce_time { 2 } else { 0 } + if self.additional { 2 } else { 0 };
        let minutes = if self.reduce_time { self.test.minutes_per_test / 2 } else { self.test.minutes_per_test };
        let mut result: Option<(bool, i64)> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("failed").clicked() {
                self.last = None;
                result = Some((false, 0));
            }
            if ui.button(format!("succeeded: roll {dice}CD")).clicked() {
                let (total, effects) = roll_combat_dice_detail(&mut self.rng, dice);
                self.last = Some(format!("rolled {total} ({effects} Effect{})", if effects == 1 { "" } else { "s" }));
                result = Some((true, total));
            }
            ui.separator();
            ui.label("or rolled");
            ui.add(egui::DragValue::new(&mut self.manual).range(0..=60));
            if ui.button("succeeded: record").clicked() {
                self.last = None;
                result = Some((true, self.manual));
            }
        });
        if let Some((success, rolled)) = result {
            if self.spend_ap && ap_cost > 0 {
                if ap.0 < ap_cost {
                    self.message = Some((false, format!("the party pool has {} AP; that needs {ap_cost}", ap.0)));
                    return;
                }
                // (they may have been used on the web since)
                *ap = runtime.block_on(db.load_party_ap(&self.test.party_id)).unwrap_or(*ap);
                let players = fallout_core::adjust(ap.0, -ap_cost, 0, ap_max);
                if let Err(e) = runtime.block_on(db.set_party_ap(&self.test.party_id, players, ap.1)) {
                    self.message = Some((false, e.to_string()));
                    return;
                }
                ap.0 = players;
            }
            if self.additional {
                self.test.extra_test_used = true;
            }
            self.catch_up(runtime, db);
            let (damage, breakthroughs) = self.test.resolve(success, rolled, minutes);
            let a = Attempt {
                id: 0,
                character_id: Some(member.record.id.clone()),
                who: member.record.name.clone(),
                test: chosen.label(),
                success,
                dice: if success { dice } else { 0 },
                rolled: if success { rolled } else { 0 },
                damage,
                breakthroughs,
                effort_left: self.test.effort_left,
                ap_spent: if self.spend_ap { ap_cost } else { 0 },
                minutes,
                note: String::new(),
                created: String::new(),
            };
            match runtime.block_on(db.record_attempt(&self.test, &a)) {
                Ok(()) => {
                    self.read_back(runtime, db);
                    self.attempts = runtime.block_on(db.test_attempts(self.test.id)).unwrap_or_default();
                    let mut text = if success {
                        format!("{}: {damage} effort (of {rolled}, resistance {})", a.who, self.test.current_resistance())
                    } else {
                        format!("{}: failed", a.who)
                    };
                    if breakthroughs > 0 {
                        text.push_str(&format!(
                            ". {breakthroughs} breakthrough{}!",
                            if breakthroughs == 1 { "" } else { "s" }
                        ));
                        self.pending_benefits += breakthroughs;
                    }
                    if self.test.passed() {
                        text.push_str(" The extended test is passed.");
                    }
                    self.message = Some((true, text));
                    self.extra_ap = 0;
                    self.reduce_time = false;
                    self.additional = false;
                }
                Err(e) => self.message = Some((false, e.to_string())),
            }
        }
        if let Some(l) = &self.last {
            ui.label(egui::RichText::new(l.as_str()).weak());
        }
        if self.pending_benefits > 0 && !self.test.passed() {
            ui.separator();
            ui.label(egui::RichText::new(format!(
                "breakthrough benefit ({} to give, the GM's call)",
                self.pending_benefits
            ))
            .strong());
            ui.horizontal_wrapped(|ui| {
                let mut picked = false;
                if ui.button("difficulty -1").on_hover_text("remaining skill tests are 1 easier").clicked() {
                    self.test.difficulty_reduction += 1;
                    picked = true;
                }
                if ui.button("resistance -2").on_hover_text("the test's resistance drops by 2").clicked() {
                    self.test.resistance_reduction += 1;
                    picked = true;
                }
                if ui.button("+1 challenge die").on_hover_text("from now on rolls gain +1CD").clicked() {
                    self.test.extra_dice += 1;
                    picked = true;
                }
                if ui.button("no benefit").clicked() {
                    self.pending_benefits -= 1;
                }
                if picked {
                    self.pending_benefits -= 1;
                    self.save(runtime, db);
                }
            });
        }
    }

    fn log_ui(&self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(header(ui, "ATTEMPTS"));
        if self.attempts.is_empty() {
            ui.label(egui::RichText::new("none yet").weak());
            return;
        }
        egui::ScrollArea::horizontal().id_salt("ext_log_scroll").show(ui, |ui| {
        egui::Grid::new("ext_log").striped(true).spacing([px(ui, 10.0), px(ui, 2.0)]).show(ui, |ui| {
            for h in ["who", "test", "result", "left", "AP", "time"] {
                ui.label(header(ui, h));
            }
            ui.end_row();
            for a in &self.attempts {
                ui.label(a.who.as_str());
                ui.label(a.test.as_str());
                let result = if a.success {
                    let mut r = format!("{}CD: {} -> {}", a.dice, a.rolled, a.damage);
                    if a.breakthroughs > 0 {
                        r.push_str(&format!(", {} breakthrough{}", a.breakthroughs, if a.breakthroughs == 1 { "" } else { "s" }));
                    }
                    r
                } else {
                    "failed".to_string()
                };
                ui.label(result);
                ui.label(a.effort_left.to_string());
                ui.label(if a.ap_spent > 0 { a.ap_spent.to_string() } else { "-".into() });
                ui.label(if a.minutes > 0 { format!("{} min", a.minutes) } else { "-".into() });
                ui.end_row();
            }
        });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs FALLOUT_DB; works on a copy.
    #[test]
    #[ignore]
    fn the_open_one_takes_over_what_the_web_did() {
        let path = std::env::temp_dir().join(format!("fallout_extended_{}.db", fallout_db::new_id()));
        std::fs::copy(std::env::var("FALLOUT_DB").unwrap(), &path).unwrap();
        let rt = Runtime::new().unwrap();
        let db = rt.block_on(Db::open_and_migrate(&path)).unwrap();
        let party = rt.block_on(db.load_parties()).unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap().id;
        let test = rt.block_on(db.create_extended_test(&ExtendedTest::example(&party))).unwrap();
        let mut tab = ExtendedTab::new(&party);
        tab.open = Some(TestPage::open(&rt, &db, test.clone()));
        // in the middle of typing
        tab.open.as_mut().unwrap().test.name = "The ruins ".into();
        tab.open.as_mut().unwrap().save(&rt, &db);
        assert_eq!(tab.open.as_ref().unwrap().test.name, "The ruins ");
        // an attempt somewhere else
        let mut there = rt.block_on(db.extended_test(test.id)).unwrap();
        let (damage, breakthroughs) = there.resolve(true, 7, 5);
        rt.block_on(db.record_attempt(&there, &Attempt { who: "Nora".into(), success: true, damage, breakthroughs, ..Default::default() })).unwrap();
        tab.refresh(&rt, &db);
        let p = tab.open.as_ref().unwrap();
        assert_eq!((p.test.effort_left, p.test.achieved, p.attempts.len(), p.test.name.as_str()), (15, 1, 1, "The ruins "));
        rt.block_on(db.delete_extended_test(test.id)).unwrap();
        tab.refresh(&rt, &db);
        assert!(tab.open.is_none() && tab.message.is_some());
        rt.block_on(db.pool().close());
        let _ = std::fs::remove_file(path);
    }
}
