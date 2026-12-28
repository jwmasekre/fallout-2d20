//! On the road (6.3.0): a party's journeys and camps, what the hours do to
//! everyone, and the weather and terrain to look up. Encounters are rolled
//! on the random encounters page, which this one opens.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use fallout_core::camp::{camp_trait, Camp, Has, Style, MATERIALS, SITES, TRAITS};
use fallout_core::crafting::{Ingredient, Need as Uses};
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Test, TestResult};
use fallout_core::exposure;
use fallout_core::journey::{ap_spends, walking_hours, walking_mph, Journey, Leg, Method, Pace, Spends, Travelers, GUIDES, KNOWN};
use fallout_core::rules::matches;
use fallout_core::scavenging::time_text;
use fallout_core::weather::{weather, Going, TERRAIN, WEATHER};
use fallout_core::{effective_facts, Attribute, Climate, Need, Needs, Rng, Skill};
use fallout_db::{Db, DbError, Gift, ItemNames, PartyVehicle, StackKind};
use tokio::runtime::Runtime;

use crate::books::page_link;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::scale::px;
use crate::widgets::{header, inverted};

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

/// What the campaign page does for this one.
pub enum Wish {
    /// Roll on an encounter table there.
    Table(String),
    /// The scavenging page.
    Places,
    /// Characters were changed: read them again.
    Reread,
    /// The optional thirst rules, on or off.
    Parched(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Journeys,
    Camps,
    Time,
    Look,
}

/// A test rolled here, with everyone's help.
struct Rolled {
    test: Test,
    dice: Vec<u32>,
    help: Vec<(String, Test, u32)>,
}

impl Rolled {
    /// Help counts only when whoever leads has a success of their own.
    fn result(&self) -> TestResult {
        let mut r = self.test.result(&self.dice);
        for (_, t, die) in &self.help {
            let h = t.result(&[*die]);
            if r.successes > 0 {
                r.successes += h.successes;
            }
            r.complications += h.complications;
        }
        r.passed = r.successes >= self.test.difficulty;
        r.ap = if r.passed { r.successes - self.test.difficulty } else { 0 };
        r
    }
}

/// The hours to live through.
struct Hours {
    hours: i64,
    climate: Climate,
    asleep: bool,
    safe: bool,
    /// Out in the weather: core rules, a test at the end, or sheltered.
    exposure: Exposure,
    /// Into `exposure::FACTORS`, for everyone.
    factors: HashSet<usize>,
    /// Fatigue for pressing on.
    pressed: i64,
    left_out: HashSet<String>,
    meals: HashMap<String, u32>,
    drinks: HashMap<String, u32>,
    /// Each one's test: (difficulty changed by hand, passed).
    tests: HashMap<String, (i64, Option<bool>)>,
    said: HashMap<String, String>,
    /// So that what's shown is what happens.
    seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exposure {
    None,
    Core,
    Test,
}

impl Hours {
    fn new(seed: u64) -> Hours {
        Hours {
            hours: 8,
            climate: Climate::Mild,
            asleep: false,
            safe: true,
            exposure: Exposure::None,
            factors: HashSet::new(),
            pressed: 0,
            left_out: HashSet::new(),
            meals: HashMap::new(),
            drinks: HashMap::new(),
            tests: HashMap::new(),
            said: HashMap::new(),
            seed,
        }
    }
}

pub struct TravelTab {
    party_id: String,
    loaded: bool,
    view: View,
    journeys: Vec<(String, Journey)>,
    camps: Vec<(String, Camp)>,
    /// Open, with what's saved of it.
    journey: Option<(String, Journey, Journey)>,
    camp: Option<(String, Camp, Camp)>,
    vehicles: Vec<PartyVehicle>,
    new_name: String,
    new_method: Method,
    new_style: Style,
    deleting: Option<String>,
    count: u32,
    rolled: Option<Rolled>,
    /// AP spent out of the test: by place in `ap_spends`.
    spent: Vec<u32>,
    /// For each complication with the Toolkit: slower, or likelier trouble.
    slower: u32,
    /// Combat dice for an encounter after the last stage, and how they fell.
    trouble: Option<(u32, Option<u32>)>,
    /// Who pays for the camp, and gets things back.
    payer: Option<String>,
    skill: Skill,
    hours: Hours,
    away: i64,
    take_ap: u32,
    find: String,
    rng: Rng,
    message: Option<(bool, String)>,
}

/// (target number, critical) for a test.
pub(crate) fn target(m: &Member, a: Attribute, s: Skill) -> Option<(u32, u32)> {
    let special = effective_facts(m.facts.as_ref()?).special[a];
    let rank = m.record.skill_ranks.as_ref().map(|x| x[s]).unwrap_or(0);
    let tagged = m.record.tags.iter().any(|(x, _)| *x == s);
    Some(((i64::from(special) + i64::from(rank)).max(0) as u32, if tagged { (rank as u32).max(1) } else { 1 }))
}

fn robot(m: &Member) -> bool {
    m.facts.as_ref().is_some_and(|f| f.kind().is_robot())
}

pub(crate) fn plural(n: i64, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// "4 common, 2 uncommon"
fn materials_text(m: &[u32; 3]) -> String {
    let parts: Vec<String> = m.iter().zip(["common", "uncommon", "rare"]).filter(|(n, _)| **n > 0).map(|(n, w)| format!("{n} {w}")).collect();
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(", ")
    }
}

fn signed(n: i64) -> String {
    format!("{n:+}")
}

/// Everyone's best at something, for choosing who leads.
fn able(members: &[Member], a: Attribute, s: Skill) -> Vec<(&Member, (u32, u32))> {
    members.iter().filter_map(|m| Some((m, target(m, a, s)?))).collect()
}

impl TravelTab {
    pub fn new(party_id: &str) -> TravelTab {
        let mut rng = Rng::from_time();
        let hours = Hours::new(rng.next_u64());
        TravelTab {
            party_id: party_id.to_string(),
            loaded: false,
            view: View::Journeys,
            journeys: Vec::new(),
            camps: Vec::new(),
            journey: None,
            camp: None,
            vehicles: Vec::new(),
            new_name: String::new(),
            new_method: Method::Toolkit,
            new_style: Style::Mojave,
            deleting: None,
            count: 2,
            rolled: None,
            spent: Vec::new(),
            slower: 0,
            trouble: None,
            payer: None,
            skill: Skill::Repair,
            hours,
            away: 12,
            take_ap: 0,
            find: String::new(),
            rng,
            message: None,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    /// The vehicles may have changed on their own page, and any of it on the
    /// web: reads it all again. What's open and isn't saved yet counts.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        self.write(runtime, db);
        self.load(runtime, db);
        let journey = self.journey.take().map(|(id, ..)| id);
        let camp = self.camp.take().map(|(id, ..)| id);
        let gone = |had: &Option<String>, there: bool| had.is_some() && !there;
        self.journey = journey.as_ref().and_then(|id| self.journeys.iter().find(|(x, _)| x == id)).map(|(id, j)| (id.clone(), j.clone(), j.clone()));
        self.camp = camp.as_ref().and_then(|id| self.camps.iter().find(|(x, _)| x == id)).map(|(id, c)| (id.clone(), c.clone(), c.clone()));
        if gone(&journey, self.journey.is_some()) || gone(&camp, self.camp.is_some()) {
            self.say(false, "it was deleted on the web");
        }
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        let read = runtime.block_on(async {
            Ok::<_, DbError>((db.travels::<Journey>(&self.party_id).await?, db.travels::<Camp>(&self.party_id).await?, db.party_vehicles(&self.party_id).await?))
        });
        match read {
            Ok((journeys, camps, vehicles)) => (self.journeys, self.camps, self.vehicles) = (journeys, camps, vehicles),
            Err(e) => self.say(false, e.to_string()),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], names: &ItemNames, parched: bool) -> Option<Wish> {
        if !self.loaded {
            self.load(runtime, db);
        }
        ui.horizontal_wrapped(|ui| {
            for (v, label, tip) in [
                (View::Journeys, "journeys", "how far, how long, and whether they find the way"),
                (View::Camps, "camps", "somewhere to sleep, and who turns up"),
                (View::Time, "time and exposure", "what the hours do: hunger, thirst, tiredness, heat and cold"),
                (View::Look, "weather and terrain", "what each does, to look up"),
            ] {
                if ui.selectable_label(self.view == v, label).on_hover_text(tip).clicked() {
                    self.view = v;
                    self.rolled = None;
                    self.message = None;
                }
            }
        });
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => {
                ui.add(egui::Label::new(egui::RichText::new(text.as_str()).color(if *ok { OK } else { WARN })).wrap());
            }
            None => {
                ui.label(" ");
            }
        }
        let mut wish = None;
        egui::ScrollArea::vertical().id_salt("travel").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - px(ui, 10.0));
            match self.view {
                View::Journeys => self.journeys_ui(ui, runtime, db, members, &mut wish),
                View::Camps => self.camps_ui(ui, runtime, db, members, names, &mut wish),
                View::Time => self.time_ui(ui, runtime, db, members, parched, &mut wish),
                View::Look => self.look_ui(ui),
            }
        });
        self.keep(ui, runtime, db);
        wish
    }

    /// Saves what's open once it's changed, but not in the middle of a drag.
    fn keep(&mut self, ui: &egui::Ui, runtime: &Runtime, db: &Db) {
        if ui.input(|i| i.pointer.any_down()) {
            return;
        }
        self.write(runtime, db);
    }

    fn write(&mut self, runtime: &Runtime, db: &Db) {
        let mut failed = None;
        if let Some((id, now, saved)) = &mut self.journey {
            if now != saved {
                failed = runtime.block_on(db.save_travel(id, now)).err();
                *saved = now.clone();
                if let Some(slot) = self.journeys.iter_mut().find(|(x, _)| x == id) {
                    slot.1 = now.clone();
                }
            }
        }
        if let Some((id, now, saved)) = &mut self.camp {
            if now != saved {
                failed = failed.or(runtime.block_on(db.save_travel(id, now)).err());
                *saved = now.clone();
                if let Some(slot) = self.camps.iter_mut().find(|(x, _)| x == id) {
                    slot.1 = now.clone();
                }
            }
        }
        if let Some(e) = failed {
            self.say(false, format!("couldn't save that: {e}"));
        }
    }

    /// Two columns with room for them, one under the other without.
    fn halves<R>(ui: &mut egui::Ui, state: &mut R, left: impl FnOnce(&mut egui::Ui, &mut R), right: impl FnOnce(&mut egui::Ui, &mut R)) {
        let w = ui.available_width();
        if w < px(ui, 860.0) {
            left(ui, state);
            ui.separator();
            right(ui, state);
            return;
        }
        let half = (w - px(ui, 20.0)) * 0.5;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(half);
                left(ui, state);
            });
            ui.add_space(px(ui, 14.0));
            ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(half);
                right(ui, state);
            });
        });
    }

    // ---------------------------------------------------------- the lists

    /// The list with its open and delete buttons: (open, delete).
    fn list_ui(ui: &mut egui::Ui, rows: &[(String, String, String)], deleting: &mut Option<String>) -> (Option<String>, Option<String>) {
        let (mut open, mut delete) = (None, None);
        egui::Grid::new("travel_list").num_columns(3).spacing([px(ui, 14.0), px(ui, 5.0)]).show(ui, |ui| {
            for (id, name, state) in rows {
                if ui.link(egui::RichText::new(name).strong()).clicked() {
                    open = Some(id.clone());
                }
                ui.label(state);
                if deleting.as_ref() == Some(id) {
                    ui.horizontal(|ui| {
                        if ui.button("yes, delete").clicked() {
                            delete = Some(id.clone());
                        }
                        if ui.button("keep").clicked() {
                            *deleting = None;
                        }
                    });
                } else if ui.button("delete").clicked() {
                    *deleting = Some(id.clone());
                }
                ui.end_row();
            }
        });
        (open, delete)
    }

    fn remove(&mut self, runtime: &Runtime, db: &Db, id: &str) {
        self.deleting = None;
        if let Err(e) = runtime.block_on(db.delete_travel(id)) {
            self.say(false, e.to_string());
        }
        self.load(runtime, db);
    }

    // ---------------------------------------------------------- journeys

    fn journeys_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], wish: &mut Option<Wish>) {
        if let Some((id, mut j, saved)) = self.journey.take() {
            if self.journey_ui(ui, &mut j, runtime, db, members, wish) {
                self.journey = Some((id, j, saved));
            } else {
                self.journey = Some((id, j, saved));
                self.write(runtime, db);
                self.journey = None;
                self.rolled = None;
                self.trouble = None;
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("a journey to");
            ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("journey_to").hint_text("where").desired_width(px(ui, 200.0)));
            for m in Method::ALL {
                ui.selectable_value(&mut self.new_method, m, m.label()).on_hover_text(m.about());
            }
            if ui.button("set off").clicked() {
                let to = if self.new_name.trim().is_empty() { "somewhere" } else { self.new_name.trim() };
                let j = Journey::new(to, self.new_method);
                match runtime.block_on(db.create_travel(&self.party_id, &j)) {
                    Ok(id) => {
                        self.new_name.clear();
                        self.load(runtime, db);
                        self.journey = Some((id, j.clone(), j));
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
        });
        ui.weak(self.new_method.about());
        ui.separator();
        if self.journeys.is_empty() {
            ui.weak("no journeys yet");
        }
        let rows: Vec<(String, String, String)> = self
            .journeys
            .iter()
            .map(|(id, j)| {
                let state = if j.arrived {
                    "arrived".to_string()
                } else if j.lost > 0 {
                    format!("lost, {} on the road", time_text(j.spent as u32))
                } else if j.spent > 0 {
                    format!("{} on the road", time_text(j.spent as u32))
                } else {
                    "not started".to_string()
                };
                (id.clone(), j.to.clone(), format!("{}, {state}", j.method.label()))
            })
            .collect();
        let (open, delete) = Self::list_ui(ui, &rows, &mut self.deleting);
        if let Some((id, j)) = open.and_then(|id| self.journeys.iter().find(|(x, _)| *x == id).cloned()) {
            self.journey = Some((id, j.clone(), j));
            self.message = None;
        }
        if let Some(id) = delete {
            self.remove(runtime, db, &id);
        }
    }

    /// Who sets the pace: the slowest AGI and the lowest END, by name.
    fn travelers(&self, j: &Journey, members: &[Member]) -> (Travelers, String) {
        if let Some(v) = j.vehicle.as_ref().and_then(|id| self.vehicles.iter().find(|v| v.id == *id)) {
            let mph = v.state.built().mph.max(1);
            return (Travelers { mph, hours: None }, format!("{} at {mph} mph", v.name));
        }
        let of = |a: Attribute| members.iter().filter_map(|m| Some((i64::from(effective_facts(m.facts.as_ref()?).special[a]), m.record.name.as_str()))).min();
        let (agi, slow) = of(Attribute::Agility).unwrap_or((6, "nobody"));
        let (end, tired) = of(Attribute::Endurance).unwrap_or((5, "nobody"));
        let who = Travelers { mph: walking_mph(agi), hours: Some(walking_hours(end)) };
        (who, format!("on foot at {} mph ({slow}, AGI {agi}), {} hours a day without tiring ({tired}, END {end})", who.mph, walking_hours(end)))
    }

    /// Returns false to go back to the list.
    fn journey_ui(&mut self, ui: &mut egui::Ui, j: &mut Journey, runtime: &Runtime, db: &Db, members: &[Member], wish: &mut Option<Wish>) -> bool {
        let mut stay = true;
        ui.horizontal_wrapped(|ui| {
            if ui.add(inverted(ui, "< journeys")).clicked() {
                stay = false;
            }
            ui.add(egui::TextEdit::singleline(&mut j.to).id_salt("journey_name").font(egui::TextStyle::Heading).desired_width(px(ui, 260.0)));
            for m in Method::ALL {
                if ui.selectable_label(j.method == m, m.label()).on_hover_text(m.about()).clicked() && j.method != m {
                    j.method = m;
                    self.rolled = None;
                }
            }
            let (book, page) = j.method.page();
            page_link(ui, book, page);
        });
        let mut state = (self, j, wish);
        Self::halves(ui, &mut state, |ui, (page, j, _)| page.way_ui(ui, j, members), |ui, (page, j, wish)| page.road_ui(ui, j, runtime, db, members, wish));
        stay
    }

    fn way_ui(&mut self, ui: &mut egui::Ui, j: &mut Journey, members: &[Member]) {
        ui.label(header(ui, "THE WAY"));
        let mut gone = None;
        let many = j.legs.len() > 1;
        for (i, l) in j.legs.iter_mut().enumerate() {
            ui.push_id(("leg", i), |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(many, egui::Button::new("x").small()).on_hover_text("take this part out").clicked() {
                        gone = Some(i);
                    }
                    ui.add(egui::DragValue::new(&mut l.miles).range(0..=5000).suffix(" miles"));
                    egui::ComboBox::from_id_salt("going").selected_text(l.going.label()).show_ui(ui, |ui| {
                        for g in Going::ALL {
                            ui.selectable_value(&mut l.going, g, g.label()).on_hover_text(g.about());
                        }
                    });
                });
            });
        }
        if let Some(i) = gone {
            j.legs.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("+ more of the way").on_hover_text("over other ground").clicked() {
                j.legs.push(Leg::default());
            }
            let mut set = j.set_hours.is_some();
            if ui.checkbox(&mut set, "I say how long").on_hover_text("hours instead of what the miles come to").changed() {
                j.set_hours = set.then_some(12);
            }
            if let Some(h) = &mut j.set_hours {
                ui.add(egui::DragValue::new(h).range(1..=2000).suffix(" h"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("by");
            let current = j.vehicle.as_ref().and_then(|id| self.vehicles.iter().find(|v| v.id == *id)).map(|v| v.name.as_str()).unwrap_or("foot");
            egui::ComboBox::from_id_salt("journey_by").selected_text(current).show_ui(ui, |ui| {
                ui.selectable_value(&mut j.vehicle, None, "foot");
                for v in &self.vehicles {
                    ui.selectable_value(&mut j.vehicle, Some(v.id.clone()), v.name.as_str());
                }
            });
            ui.label("pace");
            for p in Pace::ALL {
                // the Toolkit has no slow pace
                if p == Pace::Cautious && j.method == Method::Toolkit {
                    if j.pace == p {
                        j.pace = Pace::Normal;
                    }
                    continue;
                }
                let tip = match (j.method, p) {
                    (Method::Toolkit, Pace::Hurried) => "twice as fast; 1 Fatigue for each hour of it past the first in a day",
                    (_, Pace::Cautious) => "twice as long, 2 easier, and no complications",
                    (Method::Toolkit, _) => "",
                    (_, Pace::Normal) => "1 easier; complications on 19-20",
                    (_, Pace::Hurried) => "half as long; complications on 17-20",
                };
                let r = ui.selectable_value(&mut j.pace, p, p.label());
                if !tip.is_empty() {
                    r.on_hover_text(tip);
                }
            }
        });
        let (who, how) = self.travelers(j, members);
        if j.method == Method::Toolkit {
            ui.horizontal_wrapped(|ui| {
                ui.label("hours each day");
                let mut h = j.hours_a_day(who);
                if ui.add(egui::DragValue::new(&mut h).range(1..=24)).on_hover_text("each hour more than they can manage costs 1 Fatigue").changed() {
                    j.day_hours = h;
                }
                if j.day_hours > 0 && ui.small_button("as long as they can").clicked() {
                    j.day_hours = 0;
                }
            });
        }
        ui.weak(how);
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "FINDING IT"));
        match j.method {
            Method::Toolkit => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("they steer by");
                    egui::ComboBox::from_id_salt("journey_guide").selected_text(GUIDES[j.guide.min(4)].0).show_ui(ui, |ui| {
                        for (k, (name, about)) in GUIDES.iter().enumerate() {
                            ui.selectable_value(&mut j.guide, k, format!("{name}: {}", k + 1)).on_hover_text(*about);
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("they know it:");
                    egui::ComboBox::from_id_salt("journey_known").selected_text(KNOWN[j.known.min(4)].0).show_ui(ui, |ui| {
                        for (k, (name, n)) in KNOWN.iter().enumerate() {
                            ui.selectable_value(&mut j.known, k, format!("{name}: {}", signed(*n)));
                        }
                    });
                });
            }
            _ => {
                for (key, what, n) in j.factors() {
                    let mut on = j.ticked(key);
                    if ui.checkbox(&mut on, format!("{what} ({})", signed(*n))).changed() {
                        if on {
                            j.factors.push(key.to_string());
                        } else {
                            j.factors.retain(|f| f != key);
                        }
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("poor visibility");
            ui.add(egui::DragValue::new(&mut j.sight).range(0..=5).prefix("+")).on_hover_text("fog, darkness, forest, winding canyons");
        });
        self.weather_ui(ui, j);
        if !j.log.is_empty() {
            ui.add_space(px(ui, 4.0));
            ui.label(header(ui, "SO FAR"));
            for line in j.log.iter().rev() {
                ui.label(line);
            }
        }
    }

    fn weather_ui(&mut self, ui: &mut egui::Ui, j: &mut Journey) {
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "WEATHER"));
        ui.horizontal_wrapped(|ui| {
            let now = j.weather.as_ref().and_then(|(k, _)| weather(k));
            egui::ComboBox::from_id_salt("journey_weather").selected_text(now.map(|w| w.name).unwrap_or("fair")).height(px(ui, 400.0)).show_ui(ui, |ui| {
                if ui.selectable_label(now.is_none(), "fair").clicked() {
                    j.weather = None;
                }
                for w in WEATHER {
                    if ui.selectable_label(now == Some(w), w.name).on_hover_text(w.text).clicked() {
                        j.weather = Some((w.key.to_string(), 0));
                    }
                }
            });
            if let Some((_, h)) = &mut j.weather {
                ui.add(egui::DragValue::new(h).range(0..=72).suffix(" h left")).on_hover_text("0: until you change it");
            }
            if ui.button("roll the desert's").on_hover_text("Royal Flush's table, for 1+2 CD hours").clicked() {
                let faces = combat_dice(&mut self.rng, 2);
                let (hours, effects) = combat_total(&faces);
                let key = match self.rng.below(20) + 1 {
                    1..=4 => "rainfall",
                    5..=8 => "extreme",
                    9..=12 => "haze",
                    13..=16 => "flood",
                    _ if effects > 0 => "raddust",
                    _ => "dust",
                };
                j.weather = Some((key.into(), 1 + i64::from(hours)));
            }
        });
        if let Some(w) = j.weather.as_ref().and_then(|(k, _)| weather(k)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(w.text);
                page_link(ui, w.book, w.page);
            });
        }
    }

    /// Picks who leads, who helps and how many dice; true when "roll" is
    /// pressed.
    fn crew_ui(ui: &mut egui::Ui, able: &[(&Member, (u32, u32))], leader: &mut Option<String>, helpers: &mut Vec<String>, count: &mut u32) -> bool {
        // the best at it leads, unless the GM says otherwise
        if !able.iter().any(|(m, _)| Some(&m.record.id) == leader.as_ref()) {
            *leader = able.iter().max_by_key(|(_, t)| t.0).map(|(m, _)| m.record.id.clone());
        }
        let mut roll = false;
        ui.horizontal_wrapped(|ui| {
            let name = |m: &Member, t: (u32, u32)| format!("{} ({})", m.record.name, t.0);
            let current = able.iter().find(|(m, _)| Some(&m.record.id) == leader.as_ref()).map(|(m, t)| name(m, *t)).unwrap_or_else(|| "nobody".into());
            egui::ComboBox::from_id_salt("travel_leader").selected_text(current).width(px(ui, 180.0)).show_ui(ui, |ui| {
                for (m, t) in able {
                    if ui.selectable_label(Some(&m.record.id) == leader.as_ref(), name(m, *t)).clicked() {
                        *leader = Some(m.record.id.clone());
                    }
                }
            });
            for n in 2..=5 {
                ui.selectable_value(count, n, format!("{n}d20"));
            }
            roll = ui.add_enabled(!able.is_empty(), egui::Button::new(egui::RichText::new("roll").strong())).clicked();
        });
        if able.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.weak("helping:");
                for (m, _) in able.iter().filter(|(m, _)| Some(&m.record.id) != leader.as_ref()) {
                    let mut on = helpers.contains(&m.record.id);
                    if ui.checkbox(&mut on, m.record.name.as_str()).changed() {
                        if on {
                            helpers.push(m.record.id.clone());
                        } else {
                            helpers.retain(|h| *h != m.record.id);
                        }
                    }
                }
            });
        }
        roll
    }

    fn throw(&mut self, able: &[(&Member, (u32, u32))], leader: &Option<String>, helpers: &[String], difficulty: i64, complication: u32) {
        let test = |t: (u32, u32)| Test { target: t.0, critical: t.1, complication, difficulty: difficulty.max(0) as u32 };
        let Some((_, t)) = able.iter().find(|(m, _)| Some(&m.record.id) == leader.as_ref()) else { return };
        let help = able
            .iter()
            .filter(|(m, _)| helpers.contains(&m.record.id) && Some(&m.record.id) != leader.as_ref())
            .map(|(m, t)| (m.record.name.clone(), test(*t), d20s(&mut self.rng, 1)[0]))
            .collect();
        self.rolled = Some(Rolled { test: test(*t), dice: d20s(&mut self.rng, self.count), help });
        self.spent.clear();
        self.slower = 0;
        self.trouble = None;
    }

    /// The dice and what they came to.
    fn rolled_ui(&mut self, ui: &mut egui::Ui) -> Option<TestResult> {
        let r = self.rolled.as_mut()?;
        if let Some(i) = test_dice(ui, &r.test, &r.dice) {
            r.dice[i] = d20s(&mut self.rng, 1)[0];
        }
        for (name, t, die) in &r.help {
            ui.weak(format!("{name} helps: {die}, {}", plural(i64::from(t.result(&[*die]).successes), "success").replace("successs", "successes")));
        }
        let out = r.result();
        let text = if out.passed { format!("passed, {} AP over", out.ap) } else { format!("failed: {} of {}", out.successes, r.test.difficulty) };
        ui.colored_label(if out.passed { OK } else { WARN }, egui::RichText::new(text).strong());
        if out.complications > 0 {
            ui.colored_label(WARN, plural(i64::from(out.complications), "complication"));
        }
        Some(out)
    }

    fn road_ui(&mut self, ui: &mut egui::Ui, j: &mut Journey, runtime: &Runtime, db: &Db, members: &[Member], wish: &mut Option<Wish>) {
        let (who, _) = self.travelers(j, members);
        ui.label(header(ui, "ON THE ROAD"));
        let whole = j.minutes(who);
        ui.horizontal_wrapped(|ui| {
            let miles = if j.set_hours.is_some() { String::new() } else { format!("{} miles, ", j.miles()) };
            ui.strong(format!("{miles}{}", time_text(whole as u32)));
            if j.method == Method::Toolkit && who.hours.is_some() {
                let day = j.hours_a_day(who) * 60;
                let days = (whole + day - 1) / day;
                ui.label(format!("about {} of travel", plural(days, "day")));
            }
            if j.spent > 0 {
                ui.weak(format!("{} so far", time_text(j.spent as u32)));
            }
        });
        if j.done > 0 && !j.arrived {
            ui.label(format!("{} to go", time_text(j.left(who) as u32)));
        }
        if let Some(v) = j.vehicle.as_ref().and_then(|id| self.vehicles.iter().find(|v| v.id == *id)) {
            let reach = v.state.reach(j.rough());
            let left = j.miles() - j.miles() * j.done / whole.max(1);
            if j.set_hours.is_none() && reach < left {
                ui.colored_label(WARN, format!("{} only gets {reach} more miles on its fuel", v.name));
            }
        }
        if j.arrived {
            ui.colored_label(OK, egui::RichText::new("they're there").strong());
            if ui.button("travel it again").on_hover_text("the same way from the start").clicked() {
                (j.done, j.spent, j.days, j.lost, j.eased, j.arrived) = (0, 0, 0, 0, 0, false);
            }
            self.after_ui(ui, j, wish);
            return;
        }
        if j.lost > 0 {
            ui.colored_label(WARN, "they're lost");
            if j.method != Method::Toolkit {
                ui.weak("say how long it is from here, on the left, and try again");
            }
        }
        let (difficulty, parts) = j.difficulty(who);
        let (attribute, test) = match j.method {
            Method::Toolkit => (Attribute::Perception, "PER + Survival"),
            _ => (Attribute::Endurance, "END + Survival"),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("the navigation test:");
            ui.strong(format!("{test}, difficulty {difficulty}"));
        });
        if !parts.is_empty() {
            ui.weak(parts.iter().map(|(what, n)| format!("{what} {}", signed(*n))).collect::<Vec<_>>().join(", "));
        }
        let able = able(members, attribute, Skill::Survival);
        let (mut leader, mut helpers) = (j.navigator.clone(), j.helpers.clone());
        let roll = Self::crew_ui(ui, &able, &mut leader, &mut helpers, &mut self.count);
        // choosing the best by itself isn't a change to save
        if j.navigator.is_some() || leader != able.iter().max_by_key(|(_, t)| t.0).map(|(m, _)| m.record.id.clone()) {
            j.navigator = leader.clone();
        }
        j.helpers = helpers.clone();
        if j.method != Method::Toolkit {
            ui.weak("no AP for more dice on this test");
        }
        if roll {
            self.throw(&able, &leader, &helpers, difficulty, j.complication());
        }
        let result = self.rolled_ui(ui);
        let mut go: Option<bool> = None;
        match result {
            Some(r) => {
                if r.passed {
                    self.spends_ui(ui, j, r.ap);
                }
                if r.complications > 0 {
                    self.troubles_ui(ui, j, r, wish);
                }
                if ui.button(egui::RichText::new(if r.passed { "go on" } else { "wander, lost" }).strong()).clicked() {
                    go = Some(r.passed);
                }
            }
            None => {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("rolled at the table:");
                    if ui.button("passed").clicked() {
                        go = Some(true);
                    }
                    if ui.button("failed").clicked() {
                        go = Some(false);
                    }
                });
            }
        }
        if let Some(passed) = go {
            self.go(j, passed, result, who, runtime, db);
        }
        self.after_ui(ui, j, wish);
    }

    fn spends_ui(&mut self, ui: &mut egui::Ui, j: &Journey, ap: u32) {
        let list = ap_spends(j.method);
        self.spent.resize(list.len(), 0);
        let cost = |k: usize| list[k].1.trim_end_matches('+').parse::<u32>().unwrap_or(1);
        let used: u32 = self.spent.iter().enumerate().map(|(k, n)| n * cost(k)).sum();
        ui.label(format!("AP to spend here: {} of {ap} (the party's pool can pay too)", ap.saturating_sub(used)));
        for (k, (name, price, what)) in list.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if price.ends_with('+') {
                    ui.add(egui::DragValue::new(&mut self.spent[k]).range(0..=9).suffix("x"));
                } else {
                    let mut on = self.spent[k] > 0;
                    if ui.checkbox(&mut on, "").changed() {
                        self.spent[k] = u32::from(on);
                    }
                }
                ui.label(format!("{name} ({price} AP): {what}"));
            });
        }
        if used > ap {
            ui.weak(format!("{} from the party's pool", used - ap));
        }
    }

    fn troubles_ui(&mut self, ui: &mut egui::Ui, j: &Journey, r: TestResult, wish: &mut Option<Wish>) {
        if j.method == Method::Toolkit {
            ui.horizontal_wrapped(|ui| {
                ui.label("for each: half as long again");
                ui.add(egui::DragValue::new(&mut self.slower).range(0..=r.complications));
                ui.label(format!("or one more encounter die: {}", r.complications - self.slower.min(r.complications)));
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            // Winter of Atom has encounters for the lost, troubles for the rest
            let table = if j.method == Method::Winter && !r.passed { j.method.encounters() } else { j.method.trouble().unwrap_or_default() };
            if ui.button("roll what goes wrong").on_hover_text("on the random encounters page").clicked() {
                *wish = Some(Wish::Table(table.into()));
            }
            if j.method == Method::Winter {
                ui.weak("or 2 AP for you, for each");
            }
        });
    }

    fn go(&mut self, j: &mut Journey, passed: bool, r: Option<TestResult>, who: Travelers, runtime: &Runtime, db: &Db) {
        let n = |k: usize| self.spent.get(k).copied().unwrap_or(0);
        let paid = passed && r.is_some();
        let spends = match j.method {
            _ if !paid => Spends { slower: self.slower, ..Default::default() },
            Method::Toolkit => Spends { fast: n(0) > 0, slower: self.slower, guidance: i64::from(n(3) > 0), site: i64::from(n(4) > 0) },
            _ => Spends { site: i64::from(n(0)), guidance: i64::from(n(1)), ..Default::default() },
        };
        let calm = if paid && j.method == Method::Toolkit { n(1) } else { 0 };
        let found = paid && (if j.method == Method::Toolkit { n(2) } else { n(3) }) > 0;
        let was_lost = j.lost > 0;
        let stage = j.resolve(passed, spends, who);
        let mut line = match (passed, stage.arrived) {
            (_, true) => format!("{}: they arrive", time_text(stage.minutes as u32)),
            (true, _) => format!("day {}: {} on the way", j.days, time_text(stage.minutes as u32)),
            (false, _) => format!("{}: {}", time_text(stage.minutes as u32), if was_lost { "still lost" } else { "lost" }),
        };
        if stage.miles > 0 && j.set_hours.is_none() {
            line.push_str(&format!(", {} nearer", plural(stage.miles, "mile")));
        }
        if stage.fatigue > 0 {
            line.push_str(&format!(", {} Fatigue for pressing on", stage.fatigue));
        }
        if found {
            line.push_str(", and something worth a look off the path");
        }
        // the fuel for it
        if let Some(v) = j.vehicle.clone().and_then(|id| self.vehicles.iter_mut().find(|v| v.id == id)) {
            // lost, they still drive
            let miles = if passed { stage.miles } else { stage.minutes * who.mph / 60 };
            if j.set_hours.is_none() && miles > 0 {
                let trip = v.state.trip(miles, j.rough());
                v.state.drive(&trip);
                line.push_str(&format!("; {} uses {} fuel, {} left", v.name, trip.fuel, v.state.fuel));
                if let Err(e) = runtime.block_on(db.save_party_vehicle(v)) {
                    line.push_str(&format!(" (couldn't save the vehicle: {e})"));
                }
            }
        }
        let climate = j.weather.as_ref().and_then(|(k, _)| weather(k)).and_then(|w| w.climate);
        self.fresh_hours(((stage.minutes + 59) / 60).max(1), stage.fatigue);
        if let Some(c) = climate {
            self.hours.climate = c;
            self.hours.exposure = if j.method == Method::Toolkit { Exposure::Core } else { Exposure::Test };
        }
        j.weather_passes(stage.minutes);
        j.log.push(line.clone());
        self.say(true, line);
        let extra = r.map(|r| r.complications.saturating_sub(self.slower)).unwrap_or(0);
        self.trouble = (j.method == Method::Toolkit).then(|| ((1 + extra).saturating_sub(calm), None));
        self.rolled = None;
        self.spent.clear();
        self.slower = 0;
    }

    /// What's next once a stage is behind them.
    fn after_ui(&mut self, ui: &mut egui::Ui, j: &mut Journey, wish: &mut Option<Wish>) {
        if j.spent == 0 {
            return;
        }
        ui.separator();
        ui.label(header(ui, "NOW"));
        if j.good_site > 0 {
            ui.label("they found a good place to stop: making camp is easier");
        }
        if let Some((dice, fell)) = self.trouble {
            ui.horizontal_wrapped(|ui| match (dice, fell) {
                (0, _) => {
                    ui.label("no encounter: an uneventful day");
                }
                (n, None) => {
                    if ui.button(format!("does anything happen? ({n} CD)")).clicked() {
                        self.trouble = Some((n, Some(combat_total(&combat_dice(&mut self.rng, n)).1)));
                    }
                }
                (_, Some(0)) => {
                    ui.label("no Effect: nothing happens");
                }
                (_, Some(_)) => {
                    ui.colored_label(WARN, "an Effect: something happens");
                    if ui.button("see what").clicked() {
                        *wish = Some(Wish::Table(j.method.encounters().into()));
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("live through the {} h", self.hours.hours)).on_hover_text("hunger, thirst, tiredness and the weather, for everyone").clicked() {
                self.view = View::Time;
            }
            if ui.button("make camp").on_hover_text(if j.good_site > 0 { "they found a good place for it" } else { "" }).clicked() {
                self.view = View::Camps;
                self.rolled = None;
            }
            if self.trouble.is_none() && ui.button("an encounter").clicked() {
                *wish = Some(Wish::Table(j.method.encounters().into()));
            }
            if ui.button("somewhere to scavenge").clicked() {
                *wish = Some(Wish::Places);
            }
        });
    }

    fn fresh_hours(&mut self, hours: i64, pressed: i64) {
        self.hours = Hours { hours, pressed, left_out: std::mem::take(&mut self.hours.left_out), ..Hours::new(self.rng.next_u64()) };
    }

    // ---------------------------------------------------------- time

    /// What the hours do to someone: (their needs after, Fatigue from
    /// exposure).
    fn live(&self, m: &Member) -> (Needs, i64) {
        let h = &self.hours;
        let id = &m.record.id;
        let mut n = m.record.needs;
        // the same dice each time, for each of them
        let mut rng = Rng::new(h.seed ^ id.bytes().fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(u64::from(b))));
        let minutes = h.hours * 60;
        let get = |map: &HashMap<String, u32>| map.get(id).copied().unwrap_or(0);
        n.pass(minutes, get(&h.meals), get(&h.drinks), h.climate, h.asleep, &mut rng);
        if h.asleep {
            if h.hours >= 6 {
                n.sleep(h.safe && h.hours >= 8);
            } else if n.state(Need::Sleep) > 2 {
                n.step(Need::Sleep, -1);
            }
        }
        let survival = m.record.skill_ranks.as_ref().map(|s| i64::from(s[Skill::Survival])).unwrap_or(0);
        let mut out = match h.exposure {
            Exposure::None => 0,
            Exposure::Core => h.climate.fatigue(survival, minutes),
            Exposure::Test => match h.tests.get(id) {
                Some((_, Some(false))) => exposure::fatigue(h.climate.is_hot(), h.hours, m.record.current_health),
                _ => 0,
            },
        };
        if h.climate.is_hot() && m.record.needs.symptom_list().any(|(n, _)| *n == "Can't sweat") {
            out *= 2;
        }
        n.adjust_exposure(out + h.pressed);
        (n, out)
    }

    fn exposure_difficulty(&self, m: &Member) -> i64 {
        let h = &self.hours;
        let thirst = m.record.needs.state(Need::Thirst);
        let own = if thirst >= 2 { 3 } else { 7 };
        let by_hand = h.tests.get(&m.record.id).map(|t| t.0).unwrap_or(0);
        (exposure::difficulty(h.climate.is_hot(), h.hours, h.factors.iter().copied().chain([own])) + by_hand).max(0)
    }

    fn time_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], parched: bool, wish: &mut Option<Wish>) {
        ui.horizontal_wrapped(|ui| {
            ui.label("thirst:");
            for (on, label, tip) in [
                (false, "core rules", "quenched, hydrated, thirsty, dehydrated"),
                (true, "optional rules", "Royal Flush: three states, a step down every four hours, Fatigue as soon as they're thirsty, and a dehydration table"),
            ] {
                // (the rules a party plays with are the desktop app's)
                let here = !crate::platform::web() || parched == on;
                if ui.add_enabled(here, egui::SelectableLabel::new(parched == on, label)).on_hover_text(tip).on_disabled_hover_text("choose the rules in the desktop app").clicked() && parched != on {
                    *wish = Some(Wish::Parched(on));
                }
            }
            page_link(ui, if parched { 7 } else { 1 }, if parched { 42 } else { 191 });
        });
        ui.separator();
        let hot = self.hours.climate.is_hot();
        ui.horizontal_wrapped(|ui| {
            let h = &mut self.hours;
            ui.add(egui::DragValue::new(&mut h.hours).range(1..=240).suffix(" hours"));
            ui.selectable_value(&mut h.asleep, false, "awake");
            ui.selectable_value(&mut h.asleep, true, "asleep");
            if h.asleep && h.hours >= 8 {
                ui.checkbox(&mut h.safe, "safe and comfortable").on_hover_text("they wake up well rested");
            }
            ui.label("it's");
            egui::ComboBox::from_id_salt("time_climate").selected_text(h.climate.label()).show_ui(ui, |ui| {
                for c in Climate::ALL {
                    ui.selectable_value(&mut h.climate, c, c.label());
                }
            });
        });
        if self.hours.climate == Climate::Mild {
            self.hours.exposure = Exposure::None;
        } else {
            ui.horizontal_wrapped(|ui| {
                for (e, label, tip) in [
                    (Exposure::None, "sheltered", "warm clothes, shade, a fire: whatever it takes"),
                    (Exposure::Core, "out in it: by the hour", "core rules: 1 Fatigue for as many hours as they have Survival ranks (10 minutes a rank when it's severe)"),
                    (Exposure::Test, "out in it: one test", "END + Survival at the end; failing costs 1 Fatigue an hour"),
                ] {
                    ui.selectable_value(&mut self.hours.exposure, e, label).on_hover_text(tip);
                }
                match self.hours.exposure {
                    Exposure::Test if hot => page_link(ui, 7, 44),
                    Exposure::Test => page_link(ui, 5, 28),
                    _ => page_link(ui, 1, 192),
                }
            });
        }
        if self.hours.exposure == Exposure::Test {
            ui.horizontal_wrapped(|ui| {
                for (k, f) in exposure::FACTORS.iter().enumerate() {
                    let by = if hot { f.2 } else { f.1 };
                    // thirst counts by itself
                    if by == 0 || k == 3 || k == 7 {
                        continue;
                    }
                    let mut on = self.hours.factors.contains(&k);
                    if ui.checkbox(&mut on, format!("{} ({})", f.0, signed(by))).changed() {
                        if on {
                            self.hours.factors.insert(k);
                        } else {
                            self.hours.factors.remove(&k);
                        }
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Fatigue for pressing on");
            ui.add(egui::DragValue::new(&mut self.hours.pressed).range(0..=20));
            ui.weak("- food and drink had on the way are only counted here: take them off the sheets too");
        });
        ui.add_space(px(ui, 4.0));
        let testing = self.hours.exposure == Exposure::Test;
        let mut roll = Vec::new();
        egui::ScrollArea::horizontal().id_salt("time_rows").show(ui, |ui| {
            egui::Grid::new("time_grid").striped(true).spacing([px(ui, 12.0), px(ui, 5.0)]).show(ui, |ui| {
                ui.label("");
                for h in ["name", "meals", "drinks", "hunger", "thirst", "sleep"] {
                    ui.label(header(ui, h));
                }
                ui.label(header(ui, "fatigue"));
                if testing {
                    ui.horizontal(|ui| {
                        ui.label(header(ui, "END + Survival"));
                        if ui.small_button("everyone rolls").clicked() {
                            roll.extend(members.iter().filter(|m| !robot(m) && !self.hours.left_out.contains(&m.record.id)).map(|m| m.record.id.clone()));
                        }
                    });
                }
                ui.end_row();
                for m in members {
                    let id = m.record.id.clone();
                    let machine = robot(m);
                    let mut on = !machine && !self.hours.left_out.contains(&id);
                    if ui.add_enabled(!machine, egui::Checkbox::new(&mut on, "")).changed() {
                        if on {
                            self.hours.left_out.remove(&id);
                        } else {
                            self.hours.left_out.insert(id.clone());
                        }
                    }
                    ui.label(m.record.name.as_str());
                    if machine {
                        ui.weak("a robot");
                        ui.weak("needs none");
                        ui.end_row();
                        continue;
                    }
                    ui.add_enabled(on, egui::DragValue::new(self.hours.meals.entry(id.clone()).or_insert(0)).range(0..=20)).on_hover_text("each a step better, spread over the hours");
                    ui.add_enabled(on, egui::DragValue::new(self.hours.drinks.entry(id.clone()).or_insert(0)).range(0..=40)).on_hover_text("each a step better, spread over the hours");
                    let before = m.record.needs;
                    let (after, out) = self.live(m);
                    for need in Need::ALL {
                        let (a, b) = (need.states()[before.state(need) as usize], need.states()[after.state(need) as usize]);
                        let text = if a == b { a.to_string() } else { format!("{a} > {b}") };
                        let mut text = egui::RichText::new(text);
                        if !on {
                            text = text.weak();
                        } else if need.is_source(after.state(need)) {
                            text = text.color(WARN);
                        }
                        let r = ui.label(text);
                        if need == Need::Thirst && after.symptoms != before.symptoms {
                            r.on_hover_text(after.symptom_list().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("\n"));
                        }
                    }
                    let (a, b) = (before.total_fatigue(), after.total_fatigue());
                    let mut text = if a == b { a.to_string() } else { format!("{a} > {b}") };
                    if out > 0 {
                        text.push_str(&format!(" ({out} from {})", if hot { "the heat" } else { "the cold" }));
                    }
                    ui.label(if b > a && on { egui::RichText::new(text).color(WARN) } else { egui::RichText::new(text) });
                    if testing {
                        ui.horizontal(|ui| {
                            let d = self.exposure_difficulty(m);
                            let t = self.hours.tests.entry(id.clone()).or_default();
                            let tn = target(m, Attribute::Endurance, Skill::Survival).map(|t| t.0).unwrap_or(0);
                            ui.label(format!("TN {tn}, difficulty {d}"));
                            let sign = if t.0 >= 0 { "+" } else { "" };
                            ui.add(egui::DragValue::new(&mut t.0).range(-5..=5).prefix(sign)).on_hover_text("harder or easier for this one");
                            if ui.small_button("roll").clicked() {
                                roll.push(id.clone());
                            }
                            for (v, label) in [(true, "pass"), (false, "fail")] {
                                if ui.selectable_label(t.1 == Some(v), label).clicked() {
                                    t.1 = if t.1 == Some(v) { None } else { Some(v) };
                                    self.hours.said.remove(&id);
                                }
                            }
                            if let Some(s) = self.hours.said.get(&id) {
                                ui.weak(s);
                            }
                        });
                    }
                    ui.end_row();
                }
            });
        });
        for id in roll {
            let Some(m) = members.iter().find(|m| m.record.id == id) else { continue };
            let Some((tn, critical)) = target(m, Attribute::Endurance, Skill::Survival) else { continue };
            let test = Test { target: tn, critical, complication: 20, difficulty: self.exposure_difficulty(m) as u32 };
            let dice = d20s(&mut self.rng, 2);
            let r = test.result(&dice);
            let mut said = dice.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            if r.complications > 0 && !r.passed && !hot {
                said.push_str(": a complication, so this Fatigue takes 24 hours in a warm shelter");
            }
            self.hours.tests.entry(id.clone()).or_default().1 = Some(r.passed);
            self.hours.said.insert(id, said);
        }
        ui.add_space(px(ui, 6.0));
        let who: Vec<&Member> = members.iter().filter(|m| !robot(m) && !self.hours.left_out.contains(&m.record.id)).collect();
        let open = testing && who.iter().any(|m| self.hours.tests.get(&m.record.id).is_none_or(|t| t.1.is_none()));
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!who.is_empty() && !open, egui::Button::new(egui::RichText::new(format!("{} pass", plural(self.hours.hours, "hour"))).strong())).on_disabled_hover_text("everyone ticked needs a pass or a fail").clicked() {
                let done: Result<(), DbError> = who.iter().try_for_each(|m| {
                    runtime.block_on(db.set_needs(&m.record.id, &self.live(m).0))?;
                    fallout_net::mark_changed(&m.record.id);
                    Ok(())
                });
                let text = format!("{} for {}", plural(self.hours.hours, "hour"), plural(who.len() as i64, "character"));
                match done {
                    Ok(()) => self.say(true, text),
                    Err(e) => self.say(false, e.to_string()),
                }
                self.fresh_hours(8, 0);
                *wish = Some(Wish::Reread);
            }
            ui.weak("each track starts from the beginning of the state it's in");
        });
    }

    // ---------------------------------------------------------- camps

    fn camps_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], names: &ItemNames, wish: &mut Option<Wish>) {
        if let Some((id, mut c, saved)) = self.camp.take() {
            let stay = self.camp_ui(ui, &mut c, runtime, db, members, names, wish);
            self.camp = Some((id, c, saved));
            if !stay {
                self.write(runtime, db);
                self.camp = None;
                self.rolled = None;
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("a camp at");
            ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("camp_at").hint_text("where").desired_width(px(ui, 200.0)));
            ui.selectable_value(&mut self.new_style, Style::Winter, "winter").on_hover_text("Winter of Atom");
            ui.selectable_value(&mut self.new_style, Style::Mojave, "desert").on_hover_text("Royal Flush: more traits, and what becomes of a camp left alone");
            if ui.button("make camp").clicked() {
                let name = if self.new_name.trim().is_empty() { "the roadside" } else { self.new_name.trim() };
                let c = Camp::new(name, self.new_style);
                match runtime.block_on(db.create_travel(&self.party_id, &c)) {
                    Ok(id) => {
                        self.new_name.clear();
                        self.load(runtime, db);
                        self.camp = Some((id, c.clone(), c));
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("finding a place: PER + Survival, difficulty 1 or more where it's dangerous. For a complication:");
            if ui.button("who's here already?").clicked() {
                *wish = Some(Wish::Table("rf_camp".into()));
            }
            page_link(ui, 7, 18);
        });
        ui.weak(SITES.iter().map(|(t, s)| format!("{t}: {s}")).collect::<Vec<_>>().join(". "));
        ui.separator();
        if self.camps.is_empty() {
            ui.weak("no camps yet");
        }
        let rows: Vec<(String, String, String)> =
            self.camps.iter().map(|(id, c)| (id.clone(), c.name.clone(), if c.up() { format!("level {}, {}", c.level, plural(c.traits.len() as i64, "trait")) } else { "not up".into() })).collect();
        let (open, delete) = Self::list_ui(ui, &rows, &mut self.deleting);
        if let Some((id, c)) = open.and_then(|id| self.camps.iter().find(|(x, _)| *x == id).cloned()) {
            self.camp = Some((id, c.clone(), c));
            self.message = None;
        }
        if let Some(id) = delete {
            self.remove(runtime, db, &id);
        }
    }

    fn camp_ui(&mut self, ui: &mut egui::Ui, c: &mut Camp, runtime: &Runtime, db: &Db, members: &[Member], names: &ItemNames, wish: &mut Option<Wish>) -> bool {
        let mut stay = true;
        ui.horizontal_wrapped(|ui| {
            if ui.add(inverted(ui, "< camps")).clicked() {
                stay = false;
            }
            ui.add(egui::TextEdit::singleline(&mut c.name).id_salt("camp_name").font(egui::TextStyle::Heading).desired_width(px(ui, 260.0)));
            if c.up() {
                ui.strong(format!("level {}", c.level));
            }
            match c.style {
                Style::Winter => page_link(ui, 5, 36),
                Style::Mojave => page_link(ui, 7, 19),
            }
        });
        ui.add(egui::TextEdit::multiline(&mut c.about).id_salt("camp_about").hint_text("what the place is like").desired_rows(1).desired_width(f32::INFINITY));
        // who pays, and who gets things
        ui.horizontal_wrapped(|ui| {
            ui.label("materials from, and finds to");
            let current = members.iter().find(|m| Some(&m.record.id) == self.payer.as_ref());
            let text = |m: &Member| format!("{} ({})", m.record.name, materials_text(&m.record.junk.map(|n| n.max(0) as u32)));
            egui::ComboBox::from_id_salt("camp_payer").selected_text(current.map(text).unwrap_or_else(|| "nobody: I'll do it by hand".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.payer, None, "nobody: I'll do it by hand");
                for m in members {
                    ui.selectable_value(&mut self.payer, Some(m.record.id.clone()), text(m));
                }
            });
        });
        ui.separator();
        if !c.up() {
            self.build_ui(ui, c, runtime, db, members, wish);
            return stay;
        }
        let mut state = (self, c, wish);
        Self::halves(
            ui,
            &mut state,
            |ui, (page, c, wish)| page.traits_ui(ui, c, runtime, db, members, names, wish),
            |ui, (page, c, wish)| page.stay_ui(ui, c, runtime, db, names, wish),
        );
        stay
    }

    /// Takes materials from whoever pays. False when they can't.
    fn pay(&mut self, runtime: &Runtime, db: &Db, cost: &[u32; 3], wish: &mut Option<Wish>) -> bool {
        let Some(id) = self.payer.clone() else { return true };
        let spend: Vec<Ingredient> = cost.iter().enumerate().filter(|(_, n)| **n > 0).map(|(slot, n)| Ingredient { need: Uses::Material(slot), quantity: *n }).collect();
        match runtime.block_on(db.craft(&id, &spend, &[])) {
            Ok(()) => {
                fallout_net::mark_changed(&id);
                *wish = Some(Wish::Reread);
                true
            }
            Err(e) => {
                self.say(false, format!("they can't pay for that: {e}"));
                false
            }
        }
    }

    fn give(&mut self, runtime: &Runtime, db: &Db, gifts: &[Gift], wish: &mut Option<Wish>) {
        let Some(id) = self.payer.clone().filter(|_| !gifts.is_empty()) else { return };
        match runtime.block_on(db.give(&id, gifts)) {
            Ok(()) => {
                fallout_net::mark_changed(&id);
                *wish = Some(Wish::Reread);
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn build_ui(&mut self, ui: &mut egui::Ui, c: &mut Camp, runtime: &Runtime, db: &Db, members: &[Member], wish: &mut Option<Wish>) {
        ui.label(header(ui, "PUTTING IT UP"));
        // a good place found on the open journey
        let eased = self.journey.as_ref().map(|(_, j, _)| j.good_site).unwrap_or(0);
        egui::Grid::new("camp_levels").num_columns(3).spacing([px(ui, 14.0), px(ui, 4.0)]).show(ui, |ui| {
            for h in ["level", "difficulty", "materials"] {
                ui.label(header(ui, h));
            }
            ui.end_row();
            for level in 1..=MATERIALS.len() {
                let it = Camp { plan: level, ..Camp::new("", c.style) };
                if ui.selectable_label(c.plan == level, format!("{level}: {}", plural(level as i64, "trait"))).clicked() {
                    c.plan = level;
                    self.rolled = None;
                }
                ui.label(it.difficulty(eased).to_string());
                ui.label(materials_text(&it.materials()));
                ui.end_row();
            }
        });
        let (test, fail) = c.test();
        ui.label(format!("An hour's work: {test}, difficulty {}; {fail}.", c.difficulty(eased)));
        if eased > 0 {
            ui.weak("easier for the good place they found on the way");
        }
        let (attribute, skill) = match c.style {
            Style::Mojave => (Attribute::Perception, Skill::Survival),
            Style::Winter => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("INT with");
                    for s in [Skill::Repair, Skill::Survival, Skill::Science] {
                        ui.selectable_value(&mut self.skill, s, s.name());
                    }
                });
                (Attribute::Intelligence, self.skill)
            }
        };
        let able = able(members, attribute, skill);
        let mut leader = self.journey.as_ref().and_then(|(_, j, _)| j.navigator.clone());
        // everyone helps with a group test
        let mut helpers: Vec<String> = able.iter().map(|(m, _)| m.record.id.clone()).collect();
        let key = egui::Id::new(("camp_crew", &self.party_id));
        if let Some((l, h)) = ui.data(|d| d.get_temp::<(Option<String>, Vec<String>)>(key)) {
            (leader, helpers) = (l, h);
        }
        let roll = Self::crew_ui(ui, &able, &mut leader, &mut helpers, &mut self.count);
        ui.data_mut(|d| d.insert_temp(key, (leader.clone(), helpers.clone())));
        if roll {
            self.throw(&able, &leader, &helpers, c.difficulty(eased), 20);
        }
        let result = self.rolled_ui(ui);
        let mut build = None;
        match result {
            Some(r) => {
                if ui.button(egui::RichText::new("use the materials and put it up").strong()).clicked() {
                    build = Some((r.passed, r.ap));
                }
            }
            None => {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("rolled at the table:");
                    for (passed, label) in [(true, "passed"), (false, "failed")] {
                        if ui.button(label).clicked() {
                            build = Some((passed, 0));
                        }
                    }
                });
            }
        }
        if let Some((passed, ap)) = build {
            if self.pay(runtime, db, &c.materials(), wish) {
                c.build(passed);
                self.rolled = None;
                if let Some((_, j, _)) = &mut self.journey {
                    j.good_site = 0;
                }
                let more = if ap >= 3 { format!("; {ap} AP over buys {}", plural(i64::from(ap / 3), "more trait")) } else { String::new() };
                let text = format!("a level {} camp{more}", c.level);
                c.log.push(text.clone());
                self.say(passed, text);
            }
        }
    }

    fn traits_ui(&mut self, ui: &mut egui::Ui, c: &mut Camp, runtime: &Runtime, db: &Db, members: &[Member], names: &ItemNames, wish: &mut Option<Wish>) {
        ui.label(header(ui, "TRAITS"));
        let (used, room) = c.room();
        ui.horizontal_wrapped(|ui| {
            let text = format!("{used} of {room} used");
            if used > room {
                ui.colored_label(WARN, text);
            } else {
                ui.strong(text);
            }
            ui.label("- more, for 3 AP each:");
            ui.add(egui::DragValue::new(&mut c.bought).range(0..=9));
        });
        let (mut gone, mut mend) = (None, None);
        for (i, t) in c.traits.iter_mut().enumerate() {
            let Some(what) = camp_trait(&t.key) else { continue };
            ui.push_id(("trait", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("x").clicked() {
                        gone = Some(i);
                    }
                    let name = egui::RichText::new(what.name).strong();
                    ui.label(if t.broken { name.strikethrough() } else { name });
                    ui.checkbox(&mut t.free, "free").on_hover_text("from gear, or the place has it already: it doesn't count");
                    if t.broken {
                        ui.colored_label(WARN, "damaged");
                        if ui.small_button("mend (2 common)").on_hover_text("INT + Repair or Survival, difficulty 1; failing means it's gone").clicked() {
                            mend = Some(i);
                        }
                    }
                });
                ui.weak(what.text);
            });
        }
        if let Some(i) = mend {
            if self.pay(runtime, db, &[2, 0, 0], wish) {
                c.traits[i].broken = false;
            }
        }
        if let Some(i) = gone {
            c.traits.remove(i);
        }
        let free = |t: &fallout_core::camp::Trait, c: &Camp| (t.again || c.traits.iter().all(|x| x.key != t.key)) && (!t.mojave || c.style == Style::Mojave);
        ui.horizontal_wrapped(|ui| {
            for t in TRAITS.iter().filter(|t| free(t, c)) {
                if ui.small_button(format!("+ {}", t.name.to_lowercase())).on_hover_text(t.text).clicked() {
                    c.traits.push(Has { key: t.key.into(), ..Default::default() });
                    return;
                }
            }
        });
        // gear that brings a trait
        let gear: Vec<(&str, &fallout_core::camp::Trait)> = members
            .iter()
            .flat_map(|m| m.record.gear.iter().map(move |(id, _)| (m, *id)))
            .filter_map(|(m, id)| {
                let name = names.gear.get(&id)?;
                Some((m.record.name.as_str(), TRAITS.iter().find(|t| t.item == name && free(t, c))?))
            })
            .collect();
        for (who, t) in gear {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{who} has a {}:", t.item));
                if ui.small_button(format!("+ {}, free", t.name.to_lowercase())).clicked() {
                    c.traits.push(Has { key: t.key.into(), free: true, broken: false });
                }
            });
        }
    }

    fn stay_ui(&mut self, ui: &mut egui::Ui, c: &mut Camp, runtime: &Runtime, db: &Db, names: &ItemNames, wish: &mut Option<Wish>) {
        ui.label(header(ui, "STAYING"));
        ui.horizontal_wrapped(|ui| {
            if c.cover() > 0 {
                ui.label(format!("{} CD of cover.", c.cover()));
            }
            if c.works("fire") > 0 && c.works("shelter") > 0 {
                ui.label("Warm enough to be rid of Fatigue from the cold.");
            }
            ui.label(if c.good_sleep() { "Eight hours' sleep: well rested." } else { "No bedding: sleeping rough risks a disease." });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("sleep for 8 hours").on_hover_text("to time and exposure").clicked() {
                self.fresh_hours(8, 0);
                self.hours.asleep = true;
                self.hours.safe = c.good_sleep();
                self.view = View::Time;
            }
            let dice = c.visitor_dice(8);
            if c.style == Style::Winter {
                if ui.button("does anyone come?").on_hover_text("rolls on the table; at a concealed site roll twice and take the lower").clicked() {
                    c.hours += 8;
                    *wish = Some(Wish::Table(c.visitors().into()));
                }
            } else if ui.button(format!("8 hours: does anyone come? ({dice} CD)")).clicked() {
                c.hours += 8;
                let effects = combat_total(&combat_dice(&mut self.rng, dice as u32)).1;
                if effects > 0 {
                    self.say(false, "an Effect: roll for visitors");
                    c.log.push(format!("after {} h: an Effect, see who came", c.hours));
                    *wish = Some(Wish::Table(c.visitors().into()));
                } else {
                    c.log.push(format!("after {} h: a quiet time", c.hours));
                    self.say(true, "no Effect: nobody comes");
                }
            }
        });
        for (key, item, what) in [("water", "Purified Water", "collect water"), ("traps", "Critter Meat", "check the traps")] {
            if c.works(key) > 0 && ui.button(what).on_hover_text("every eight hours; it goes to whoever is picked above").clicked() {
                let n = c.yields(key, &mut self.rng);
                // the core rulebook's, when several books have one
                let id = names.consumables.iter().filter(|(_, name)| *name == item).map(|(id, _)| *id).min();
                if let Some(id) = id {
                    self.give(runtime, db, &[Gift::Stack(StackKind::Consumable, id, n)], wish);
                }
                let to = if self.payer.is_some() { "" } else { " (nobody is picked to carry it)" };
                self.say(true, format!("{item}: {n}{to}"));
            }
        }
        ui.add_space(px(ui, 4.0));
        ui.label(header(ui, "LEAVING"));
        ui.horizontal_wrapped(|ui| {
            ui.label("leave it standing for");
            ui.add(egui::DragValue::new(&mut self.away).range(1..=720).suffix(" h"));
            let dice = self.away / 6;
            if ui.add_enabled(dice > 0, egui::Button::new(format!("see what's left ({dice} CD)"))).on_hover_text("each point damages a trait; an Effect means someone has moved in").clicked() {
                let left = c.alone(self.away, &mut self.rng);
                let mut text = if left.broken.is_empty() { "nothing is damaged".to_string() } else { format!("damaged: {}", left.broken.join(", ").to_lowercase()) };
                if left.taken_over {
                    text.push_str("; and someone has moved in");
                    *wish = Some(Wish::Table("rf_camp".into()));
                }
                c.log.push(format!("alone for {} h: {text}", self.away));
                self.say(!left.taken_over, text);
            }
        });
        let mut down = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("strike it").on_hover_text("5 minutes each, and nothing comes back but the gear").clicked() {
                down = Some([0; 3]);
            }
            let back = c.recovered(self.take_ap);
            let tip = match c.style {
                Style::Winter => "an hour's work",
                Style::Mojave => "15 minutes each; AGI + Survival, difficulty 1",
            };
            if ui.button(format!("take it apart: {}", materials_text(&back))).on_hover_text(tip).clicked() {
                down = Some(back);
            }
            if c.style == Style::Mojave {
                ui.label("AP");
                ui.add(egui::DragValue::new(&mut self.take_ap).range(0..=20)).on_hover_text("one more material for each");
            }
        });
        if let Some(back) = down {
            let gifts: Vec<Gift> = back.iter().enumerate().filter(|(_, n)| **n > 0).map(|(slot, n)| Gift::Junk(slot, *n)).collect();
            self.give(runtime, db, &gifts, wish);
            c.log.push(format!("taken down, {} back", materials_text(&back)));
            (c.level, c.bought, c.hours) = (0, 0, 0);
            c.traits.clear();
            c.spent = [0; 3];
            self.take_ap = 0;
            self.say(true, format!("the camp is down: {} back", materials_text(&back)));
        }
        if !c.log.is_empty() {
            ui.add_space(px(ui, 4.0));
            ui.label(header(ui, "SO FAR"));
            for line in c.log.iter().rev() {
                ui.label(line);
            }
        }
    }

    // ---------------------------------------------------------- to look up

    fn look_ui(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.find).id_salt("weather_find").hint_text("find").desired_width(px(ui, 200.0)));
        let find = self.find.trim().to_string();
        let shown: Vec<_> = WEATHER.iter().filter(|w| matches(&find, &[w.name, w.text, "weather"])).collect();
        if !shown.is_empty() {
            ui.add_space(px(ui, 4.0));
            ui.label(header(ui, "WEATHER"));
            for w in shown {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{}:", w.name));
                    ui.label(w.text);
                    page_link(ui, w.book, w.page);
                });
            }
        }
        let shown: Vec<_> = TERRAIN.iter().filter(|t| matches(&find, &[t.name, t.going, t.sight, t.combat, t.peril, "terrain"])).collect();
        if !shown.is_empty() {
            ui.add_space(px(ui, 6.0));
            ui.label(header(ui, "TERRAIN"));
            for t in shown {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(t.name);
                        page_link(ui, fallout_core::weather::TOOLKIT, t.page);
                    });
                    for (what, text) in [("travel", t.going), ("sight", t.sight), ("in a fight", t.combat), ("danger", t.peril)] {
                        if !text.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(format!("{what}:"));
                                ui.label(text);
                            });
                        }
                    }
                });
            }
        }
        ui.weak("the damage these do is on the traps and hazards page, to roll");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A journey, its hours and a camp on a copy of the database in
    /// FALLOUT_DB.
    #[test]
    #[ignore]
    fn there_and_a_night_out() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_travel_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let who = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| !c.party_id.is_empty() && c.party_id != fallout_db::NIL_ID).unwrap();
        let mut t = TravelTab::new(&who.party_id);
        t.load(&rt, &db);
        let walk = Travelers { mph: 3, hours: Some(8) };
        let mut j = Journey::new("the coast", Method::Toolkit);
        j.legs[0].miles = 40;
        j.weather = Some(("blizzard".into(), 5));
        let id = rt.block_on(db.create_travel(&who.party_id, &j)).unwrap();
        t.go(&mut j, true, None, walk, &rt, &db);
        assert_eq!((t.hours.hours, t.hours.climate, t.hours.exposure), (8, Climate::Cold, Exposure::Core));
        assert_eq!((j.weather.as_ref(), t.trouble, j.log.len()), (None, Some((1, None)), 1));
        t.journey = Some((id.clone(), j.clone(), Journey::default()));
        t.write(&rt, &db);
        assert_eq!(rt.block_on(db.travels::<Journey>(&who.party_id)).unwrap(), vec![(id.clone(), j)]);

        // it went on in a browser (8.18.0), and then it was deleted there; the
        // pages with vehicles and extended tests go along the same way
        let j = rt.block_on(db.travels::<Journey>(&who.party_id)).unwrap()[0].1.clone();
        rt.block_on(db.save_travel(&id, &Journey { done: j.done + 60, ..j.clone() })).unwrap();
        t.refresh(&rt, &db);
        assert_eq!(t.journey.as_ref().unwrap().1.done, j.done + 60);
        t.write(&rt, &db);
        rt.block_on(db.delete_travel(&id)).unwrap();
        t.refresh(&rt, &db);
        assert!(t.journey.is_none() && t.journeys.is_empty() && t.message.as_ref().unwrap().1.contains("deleted on the web"));

        // what's shown is what happens, however often it's asked
        let load = || {
            let record = rt.block_on(db.load_character(&who.id)).unwrap();
            Member { facts: None, plan: None, worn: Vec::new(), player: String::new(), record }
        };
        rt.block_on(db.set_parched(&who.party_id, true)).unwrap();
        rt.block_on(db.set_needs(&who.id, &Needs::default())).unwrap();
        let m = load();
        assert!(m.record.needs.parched);
        t.fresh_hours(12, 2);
        let (after, _) = t.live(&m);
        assert_eq!(after, t.live(&m).0);
        assert_eq!((after.state(Need::Thirst), after.exposure, after.symptoms.count_ones()), (3, 2, 2));
        rt.block_on(db.set_needs(&who.id, &after)).unwrap();
        assert_eq!(load().record.needs, after);

        // a camp takes materials and gives some back (specific junk would have
        // to be sorted first)
        rt.block_on(db.set_specific_junk(&who.party_id, false)).unwrap();
        rt.block_on(db.give(&who.id, &[Gift::Junk(0, 4), Gift::Junk(1, 2)])).unwrap();
        let before = load().record.junk;
        t.payer = Some(who.id.clone());
        let mut wish = None;
        assert!(t.pay(&rt, &db, &MATERIALS[2], &mut wish));
        assert!(matches!(wish, Some(Wish::Reread)));
        let after = load().record.junk;
        assert_eq!((before[0] - after[0], before[1] - after[1]), (4, 2));
        assert!(!t.pay(&rt, &db, &[9999, 0, 0], &mut wish));
        let _ = std::fs::remove_file(path);
    }
}
