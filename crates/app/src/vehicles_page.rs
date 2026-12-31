//! Vehicles (5.1.0), under gm tools: the books' and the player's own, with
//! a stat block laid out like the book's, and a builder for new ones.

use eframe::egui;
use fallout_core::combat::RangeBand;
use fallout_core::rules::about_vehicle_quality;
use fallout_core::vehicle::{miles_per_fuel, Change, Driven, Mod, Mounted, Part, Place, Vehicle, NUMBERS, QUALITIES};
use fallout_db::{damage_type_name, Db, OwnModel, VehicleMod, VehicleRecord};
use fallout_net::web::ModelEdit;
use tokio::runtime::Runtime;

use crate::books;
use crate::hints::{hint, trait_list};
use crate::npc_page::stat_table;
use crate::scale::px;
use crate::widgets::{cell, header, pad_center, text_width};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// The skills a mounted weapon can use.
const SKILLS: [&str; 4] = ["Big Guns", "Small Guns", "Energy Weapons", "Explosives"];

/// How one is doing in a fight, for its stat block.
pub(crate) struct Doing<'a> {
    pub health: i64,
    pub injuries: &'a [String],
    pub driven: &'a Driven,
}

pub(crate) fn block_ui(ui: &mut egui::Ui, v: &Vehicle, book: &str, page: Option<(i64, i64)>, doing: Option<Doing>) {
    ui.label(egui::RichText::new(v.name.to_uppercase()).heading().strong());
    match page {
        Some((book, page)) => books::page_link(ui, book, page),
        None if book.is_empty() => {}
        None => {
            ui.weak(book);
        }
    }
    if !v.about.trim().is_empty() {
        ui.add_space(px(ui, 4.0));
        ui.label(v.about.as_str());
    }
    ui.add_space(px(ui, 8.0));
    let (hp, speed, fuel) = match &doing {
        Some(d) => (
            format!("{}/{}", d.health, v.health),
            format!("{} of {}", d.driven.speed(d.health, d.injuries), v.speed),
            format!("{}/{}", d.driven.fuel, v.max_fuel),
        ),
        None => (v.health.to_string(), v.speed.to_string(), v.max_fuel.to_string()),
    };
    stat_table(ui, "veh_main", &["SCALE", "HP", "COVER", "IMPACT"], &[v.scale.to_string(), hp, v.cover_text(), format!("{} CD", v.impact)]);
    stat_table(ui, "veh_move", &["SPEED", "OVERLAND", "PASSENGERS", "FUEL"], &[speed, format!("{} mph", v.mph), v.passengers.to_string(), fuel]);
    if !v.passengers_note.trim().is_empty() {
        ui.label(egui::RichText::new(format!("passengers: {}", v.passengers_note.trim())).italics());
    }
    let miles = miles_per_fuel(v.scale);
    let miles = if v.has("High-Quality Engine") { miles.1 } else { miles.0 };
    let r = ui.weak(format!("{miles} miles on 1 fuel; injured by {} or more damage from a hit", v.critical_at()));
    hint(r, &["v_fuel", "v_injury"]);
    ui.add_space(px(ui, 6.0));

    let rows = v.rows();
    let name_w = text_width(rows.iter().map(|(_, _, p)| p.name.as_str()).chain(["LOCATION"]));
    egui::Grid::new("veh_places").num_columns(5).striped(true).spacing([px(ui, 6.0), px(ui, 2.0)]).show(ui, |ui| {
        // damage resistance, as the book calls it
        for h in ["D20", "LOCATION", "PHYS.", "ENERGY"] {
            let h = if h == "LOCATION" { format!("{h:<name_w$}") } else { h.to_string() };
            let r = ui.label(header(ui, &h));
            if h == "PHYS." || h == "ENERGY" {
                r.on_hover_text("damage resistance");
            }
        }
        ui.end_row();
        for (low, high, p) in rows {
            let hurt = doing.as_ref().is_some_and(|d| d.injuries.contains(&p.name));
            let d20 = if low == high { low.to_string() } else { format!("{low}-{high}") };
            ui.label(cell(&pad_center(&d20, 3)));
            let name = ui.label(if hurt { egui::RichText::new(cell(&format!("{} (injured)", p.name))).color(WARN) } else { egui::RichText::new(cell(&p.name)) });
            name.on_hover_text(format!("injured: {}", Part::of(&p.name).effect()));
            ui.label(cell(&pad_center(&p.physical.to_string(), 5)));
            ui.label(cell(&pad_center(&p.energy.to_string(), 6)));
            ui.end_row();
        }
    });
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "QUALITIES"));
    if v.qualities.is_empty() {
        ui.label("None");
    }
    for q in &v.qualities {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let r = ui.label(egui::RichText::new(q.as_str()).strong());
            // one a mod gave it can be a weapon's (Unreliable)
            let base = fallout_core::rules::base_name(q);
            let rule = about_vehicle_quality(q).or_else(|| fallout_core::rules::RULES.iter().find(|r| r.key.starts_with("q_") && r.title.to_lowercase() == base));
            if let Some(rule) = rule {
                hint(r, &[rule.key]);
                ui.label(format!(": {}", rule.short.replace("attack with it", "use it")));
            }
        });
    }
    if !v.weapons.is_empty() {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "WEAPONS"));
        for (i, w) in v.weapons.iter().enumerate() {
            let out = doing.as_ref().is_some_and(|d| d.driven.weapon_out(i, d.injuries));
            weapon_ui(ui, w, out);
        }
    }
    ui.add_space(px(ui, 12.0));
}

/// A mounted weapon in a few lines.
pub(crate) fn weapon_ui(ui: &mut egui::Ui, w: &Mounted, out: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(w.name.to_uppercase()).strong());
        if out {
            ui.colored_label(WARN, "out: injured");
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} CD {} damage, fire rate {}, range {}, {}", w.damage, damage_type_name(&w.dtype), w.rate, RangeBand::parse(&w.range).map(|b| b.name()).unwrap_or("-"), w.skill));
    });
    for (what, list, effect) in [("effects:", &w.effects, true), ("qualities:", &w.qualities, false)] {
        if !list.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(what);
                trait_list(ui, &list.join(", "), effect, false, &[]);
            });
        }
    }
    ui.add_space(px(ui, 3.0));
}

fn new_gun() -> Mounted {
    Mounted { damage: 5, dtype: "Ph".into(), range: "M".into(), skill: "Big Guns".into(), ..Mounted::default() }
}

/// Editing a mounted weapon; true to take it off. `text` is its effects and
/// qualities as typed.
fn gun_ui(ui: &mut egui::Ui, i: usize, w: &mut Mounted, text: &mut [String; 2], places: &[String]) -> bool {
    let mut remove = false;
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut w.name).id_salt(("veh_w", i)).hint_text("name").desired_width(px(ui, 260.0)));
            remove = ui.small_button("remove").clicked();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("damage");
            ui.add(egui::DragValue::new(&mut w.damage).range(1..=40).suffix(" CD"));
            ui.label("fire rate");
            ui.add(egui::DragValue::new(&mut w.rate).range(0..=20));
        });
        ui.horizontal_wrapped(|ui| {
            let combo = |ui: &mut egui::Ui, id: &str, now: &mut String, list: &[(&str, &str)], width: f32| {
                let shown = list.iter().find(|(k, _)| k == now).map(|(_, n)| n.to_string()).unwrap_or_else(|| now.clone());
                egui::ComboBox::from_id_salt((id, i)).selected_text(shown).width(px(ui, width)).show_ui(ui, |ui| {
                    for (k, n) in list {
                        ui.selectable_value(now, k.to_string(), *n);
                    }
                });
            };
            combo(ui, "veh_type", &mut w.dtype, &[("Ph", "Physical"), ("En", "Energy"), ("Ph/En", "Physical and Energy")], 90.0);
            combo(ui, "veh_range", &mut w.range, &[("C", "Close"), ("M", "Medium"), ("L", "Long"), ("X", "Extreme")], 80.0);
            combo(ui, "veh_skill", &mut w.skill, &SKILLS.map(|s| (s, s)), 110.0);
        });
        for (k, (label, eg)) in [("effects", "Burst, Piercing 1"), ("qualities", "Gatling, Inaccurate")].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(*label);
                ui.add(egui::TextEdit::singleline(&mut text[k]).id_salt(("veh_wt", i, k)).hint_text(format!("such as: {eg}")).desired_width(px(ui, 300.0)));
            });
        }
        w.effects = split(&text[0]);
        w.qualities = split(&text[1]);
        if !places.is_empty() {
            ui.horizontal(|ui| {
                ui.label("knocked out by an injury to");
                egui::ComboBox::from_id_salt(("veh_wplace", i)).selected_text(w.place.clone().unwrap_or_else(|| "nothing".into())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut w.place, None, "nothing");
                    for p in places {
                        ui.selectable_value(&mut w.place, Some(p.clone()), p.as_str());
                    }
                });
            });
        }
    });
    remove
}

/// One being built, with its lists as text so commas can be typed.
struct Editor {
    record: VehicleRecord,
    title: String,
    cargo: i64,
    /// effects / qualities of each weapon
    text: Vec<[String; 2]>,
    saved: Vehicle,
    /// Not saved yet.
    new: bool,
    sure: bool,
}

fn split(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect()
}

impl Editor {
    fn new(record: VehicleRecord, title: String, new: bool) -> Editor {
        Editor {
            cargo: record.vehicle.cargo(),
            text: record.vehicle.weapons.iter().map(|w| [w.effects.join(", "), w.qualities.join(", ")]).collect(),
            saved: record.vehicle.clone(),
            new,
            sure: false,
            record,
            title,
        }
    }

    fn form_ui(&mut self, ui: &mut egui::Ui) {
        let v = &mut self.record.vehicle;
        ui.label(header(ui, "BASICS"));
        egui::Grid::new("veh_basics").num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut v.name).id_salt("veh_name").desired_width(px(ui, 280.0)));
            ui.end_row();
            ui.label("about");
            ui.add(egui::TextEdit::multiline(&mut v.about).id_salt("veh_about").desired_rows(2).desired_width(px(ui, 380.0)));
            ui.end_row();
            let mut number = |ui: &mut egui::Ui, label: &str, value: &mut i64, max: i64, after: &str, tip: &str| {
                ui.label(label).on_hover_text(tip);
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(value).range(0..=max));
                    ui.weak(after);
                });
                ui.end_row();
            };
            number(ui, "scale", &mut v.scale, 10, "0 is about a person's size; each more doubles it", "bigger is harder to injure, and harder to steer where size matters");
            number(ui, "HP", &mut v.health, 999, "", "health points");
            number(ui, "speed", &mut v.speed, 20, "zones a turn", "how far it goes at full speed in a fight");
            number(ui, "overland", &mut v.mph, 999, "mph", "average speed on a journey");
            number(ui, "passengers", &mut v.passengers, 999, "with the crew", "spaces for people; each can hold 200 lbs. of things instead");
            number(ui, "cover", &mut v.cover, 20, "CD, for exposed passengers", "combat dice of cover");
            number(ui, "impact", &mut v.impact, 30, "CD", "damage when it rams something");
            number(ui, "fuel", &mut v.max_fuel, 99, "at most", "the books give 7 or 8, and 10 for aircraft");
            ui.label("passengers note");
            ui.add(egui::TextEdit::singleline(&mut v.passengers_note).id_salt("veh_pnote").hint_text("such as: +2 in power armor").desired_width(px(ui, 280.0)));
            ui.end_row();
        });

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "QUALITIES"));
        ui.horizontal_wrapped(|ui| {
            for q in QUALITIES {
                let mut on = v.has(q);
                let rule = about_vehicle_quality(q);
                let r = ui.checkbox(&mut on, q);
                let changed = r.changed();
                if let Some(rule) = rule {
                    r.on_hover_text(format!("{}\n{}", rule.short, rule.text).trim().to_string());
                }
                if q == "Cargo" && on {
                    ui.add(egui::DragValue::new(&mut self.cargo).range(0..=99999).suffix(" lbs."));
                }
                if changed || (q == "Cargo" && on) {
                    v.qualities.retain(|x| fallout_core::rules::base_name(x) != q.to_lowercase());
                    if on {
                        v.qualities.push(if q == "Cargo" { format!("Cargo {}", self.cargo) } else { q.to_string() });
                    }
                    v.qualities.sort();
                }
            }
        });

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "HIT LOCATIONS"));
        ui.weak("each goes from after the one before to its d20 number; the last is 20. The name says what an injury does: engine, weapon or gun, wheel, track, wing or rudder; anything else counts as the chassis");
        let mut remove = None;
        let mut low = 1;
        let count = v.places.len();
        egui::Grid::new("veh_edit_places").num_columns(5).spacing([px(ui, 8.0), px(ui, 3.0)]).show(ui, |ui| {
            for h in ["LOCATION", "D20", "PHYS.", "ENERGY", ""] {
                if h.is_empty() {
                    ui.label("");
                } else {
                    ui.label(header(ui, h));
                }
            }
            ui.end_row();
            for (i, p) in v.places.iter_mut().enumerate() {
                ui.add_sized([px(ui, 200.0), ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.name).id_salt(("veh_place", i))).on_hover_text(Part::of(&p.name).effect());
                ui.horizontal(|ui| {
                    ui.label(if p.to < low { egui::RichText::new("none, to").color(WARN) } else { egui::RichText::new(format!("{low} to")) });
                    ui.add(egui::DragValue::new(&mut p.to).range(1..=20));
                });
                low = p.to + 1;
                ui.add(egui::DragValue::new(&mut p.physical).range(0..=99));
                ui.add(egui::DragValue::new(&mut p.energy).range(0..=99));
                if ui.add_enabled(count > 1, egui::Button::new("remove").small()).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            let gone = v.places.remove(i);
            if let Some(last) = v.places.last_mut() {
                last.to = 20;
            }
            for w in v.weapons.iter_mut().filter(|w| w.place.as_ref() == Some(&gone.name)) {
                w.place = None;
            }
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(v.places.len() < 20, egui::Button::new("add a location")).clicked() {
                let (physical, energy) = v.places.last().map(|p| (p.physical, p.energy)).unwrap_or((1, 1));
                v.places.push(Place { name: String::new(), to: 20, physical, energy });
            }
            if ui.button("spread evenly").on_hover_text("share the d20 out over the locations").clicked() {
                let n = v.places.len() as u32;
                for (i, p) in v.places.iter_mut().enumerate() {
                    p.to = (i as u32 + 1) * 20 / n;
                }
            }
        });

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "WEAPONS"));
        let places: Vec<String> = v.places.iter().map(|p| p.name.clone()).filter(|n| !n.trim().is_empty()).collect();
        let mut remove = None;
        for (i, w) in v.weapons.iter_mut().enumerate() {
            if gun_ui(ui, i, w, &mut self.text[i], &places) {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            v.weapons.remove(i);
            self.text.remove(i);
        }
        if ui.button("add a weapon").clicked() {
            v.weapons.push(new_gun());
            self.text.push(Default::default());
        }
    }
}

/// A mod being written, with its effects as text.
struct ModEditor {
    record: VehicleMod,
    /// As it was when it was opened; none for a new one.
    was: Option<Mod>,
    effects: String,
    gun: [String; 2],
    /// What the row of pickers would add.
    number: usize,
    amount: i64,
    quality: usize,
}

impl ModEditor {
    fn new(record: VehicleMod, new: bool) -> ModEditor {
        ModEditor {
            was: (!new).then(|| record.data.clone()),
            effects: record.data.effects.join("\n"),
            gun: record.data.weapon.as_ref().map(|w| [w.effects.join(", "), w.qualities.join(", ")]).unwrap_or_default(),
            record,
            number: 0,
            amount: 1,
            quality: 0,
        }
    }

    fn add(&mut self, line: String) {
        if !self.effects.is_empty() && !self.effects.ends_with('\n') {
            self.effects.push('\n');
        }
        self.effects.push_str(&line);
    }

    fn form_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(header(ui, "MOD"));
        egui::Grid::new("mod_basics").num_columns(2).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            let m = &mut self.record.data;
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut m.name).id_salt("mod_name").desired_width(px(ui, 280.0)));
            ui.end_row();
            ui.label("about");
            ui.add(egui::TextEdit::multiline(&mut m.about).id_salt("mod_about").hint_text("what it is, and what it fits").desired_rows(2).desired_width(px(ui, 420.0)));
            ui.end_row();
            ui.label("cost");
            ui.add(egui::DragValue::new(&mut m.cost).range(0..=99999).suffix(" caps"));
            ui.end_row();
        });
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "WHAT IT DOES"));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut self.amount).range(-999..=999));
            egui::ComboBox::from_id_salt("mod_number").selected_text(NUMBERS[self.number]).show_ui(ui, |ui| {
                for (i, n) in NUMBERS.iter().enumerate() {
                    ui.selectable_value(&mut self.number, i, *n);
                }
            });
            if ui.button("add").clicked() {
                self.add(format!("{:+} {}", self.amount, NUMBERS[self.number]));
            }
        });
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("mod_quality").selected_text(QUALITIES[self.quality]).show_ui(ui, |ui| {
                for (i, q) in QUALITIES.iter().enumerate().filter(|(_, q)| **q != "Cargo") {
                    ui.selectable_value(&mut self.quality, i, *q);
                }
            });
            for word in ["Gain", "Lose"] {
                if ui.button(word.to_lowercase()).clicked() {
                    self.add(format!("{word} {}", QUALITIES[self.quality]));
                }
            }
        });
        ui.add(egui::TextEdit::multiline(&mut self.effects).id_salt("mod_effects").hint_text("one to a line").desired_rows(4).desired_width(px(ui, 420.0)))
            .on_hover_text("+1 Speed adds, 3 Speed sets, Gain and Lose are for qualities; anything else is kept as a note");
        self.record.data.effects = self.effects.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        for e in &self.record.data.effects {
            if let Change::Note(n) = Change::parse(e) {
                ui.weak(format!("a note, not counted: {n}"));
            }
        }
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "A GUN"));
        match self.record.data.weapon.as_mut() {
            None => {
                if ui.button("it adds a gun").clicked() {
                    self.record.data.weapon = Some(new_gun());
                    self.gun = Default::default();
                }
            }
            Some(w) => {
                if gun_ui(ui, 0, w, &mut self.gun, &[]) {
                    self.record.data.weapon = None;
                }
            }
        }
    }
}

/// In a browser (8.22.0): what the server has to do.
pub enum ModelWish {
    Save(Box<ModelEdit>),
    Delete(OwnModel),
}

/// What it was asked to do, until it's known how that went.
enum Sent {
    /// And whether to close the editor then.
    Save(OwnModel, bool),
    Delete,
}

#[derive(Default)]
pub struct VehiclesPage {
    pub(crate) web: bool,
    wish: Option<ModelWish>,
    sent: Option<Sent>,
    /// `fallout_net::generation()` when they were read.
    generation: u64,
    loaded: bool,
    list: Vec<VehicleRecord>,
    search: String,
    selected: Option<String>,
    editor: Option<Editor>,
    show_mods: bool,
    mods: Vec<VehicleMod>,
    mod_editor: Option<ModEditor>,
    confirm_delete: bool,
    message: Option<(bool, String)>,
}

impl VehiclesPage {
    pub fn on_the_web() -> VehiclesPage {
        VehiclesPage { web: true, ..Default::default() }
    }

    pub fn wish(&mut self) -> Option<ModelWish> {
        self.wish.take()
    }

    /// How the last wish went. The model itself comes with the next news.
    pub fn done(&mut self, how: Result<String, String>) {
        let Some(sent) = self.sent.take() else { return };
        self.message = Some(match how {
            Ok(says) => {
                if let Sent::Save(m, close) = sent {
                    self.kept(m, close);
                }
                (true, says)
            }
            Err(why) => (false, why),
        });
    }

    /// It's saved.
    fn kept(&mut self, m: OwnModel, close: bool) {
        match m {
            OwnModel::Vehicle { id, vehicle } => {
                if let Some(e) = &mut self.editor {
                    (e.saved, e.new) = (vehicle, false);
                }
                if close {
                    self.editor = None;
                }
                self.selected = Some(id);
            }
            OwnModel::Mod { .. } => self.mod_editor = None,
        }
    }

    fn save(&mut self, runtime: &Runtime, db: &Db, m: OwnModel, was: Option<OwnModel>, close: bool) {
        self.sent = Some(Sent::Save(m.clone(), close));
        self.message = None;
        if self.web {
            self.wish = Some(ModelWish::Save(Box::new(ModelEdit { model: m, was })));
            return;
        }
        let done = runtime.block_on(db.save_model_over(&m, was.as_ref()));
        self.here(runtime, db, done.map(|_| format!("saved {}", m.name())).map_err(|e| e.to_string()));
    }

    fn delete(&mut self, runtime: &Runtime, db: &Db, m: OwnModel) {
        self.sent = Some(Sent::Delete);
        self.message = None;
        if self.web {
            self.wish = Some(ModelWish::Delete(m));
            return;
        }
        let done = runtime.block_on(db.delete_model(&m));
        self.here(runtime, db, done.map(|_| format!("deleted {}", m.name())).map_err(|e| e.to_string()));
    }

    /// Done at the desktop, where nobody has to be waited for.
    fn here(&mut self, runtime: &Runtime, db: &Db, how: Result<String, String>) {
        if how.is_ok() {
            // (the parties' pages choose from them)
            fallout_net::mark_changed(fallout_net::MODELS);
        }
        self.done(how);
        self.load(runtime, db);
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        self.generation = fallout_net::generation();
        match runtime.block_on(db.vehicles()) {
            Ok(list) => self.list = list,
            Err(e) => self.message = Some((false, e.to_string())),
        }
        match runtime.block_on(db.vehicle_mods()) {
            Ok(list) => self.mods = list,
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    /// False to go back.
    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> bool {
        let open = self.editor.is_some() || self.mod_editor.is_some();
        if !self.loaded || (!open && fallout_net::changed_after(fallout_net::MODELS, self.generation)) {
            self.load(runtime, db);
        }
        if self.editor.is_some() {
            self.editor_ui(ui, runtime, db);
            return true;
        }
        ui.horizontal(|ui| {
            for (mods, label) in [(false, "vehicles"), (true, "vehicle mods")] {
                if ui.selectable_label(self.show_mods == mods, egui::RichText::new(label).heading()).clicked() && self.show_mods != mods {
                    self.show_mods = mods;
                    self.message = None;
                }
            }
        });
        ui.add_space(px(ui, 4.0));
        if self.show_mods {
            return self.mods_ui(ui, runtime, db);
        }
        let picked = self.selected.as_ref().and_then(|id| self.list.iter().find(|v| &v.id == id)).cloned();
        ui.horizontal_wrapped(|ui| {
            ui.label("search");
            ui.add(egui::TextEdit::singleline(&mut self.search).id_salt("veh_search").hint_text("name or quality").desired_width(px(ui, 200.0)));
            if ui.button("new vehicle").clicked() {
                self.edit(VehicleRecord::custom(Vehicle::blank()), "new vehicle".into(), true);
            }
            let Some(v) = &picked else { return };
            if ui.button("copy and edit").on_hover_text("one of your own, starting from this").clicked() {
                let mut mine = VehicleRecord::custom(v.vehicle.clone());
                if v.is_custom() {
                    mine.vehicle.name.push_str(" (copy)");
                }
                self.edit(mine, format!("copy of {}", v.vehicle.name), true);
            }
            if v.is_custom() {
                if ui.button("edit").clicked() {
                    self.edit(v.clone(), format!("editing {}", v.vehicle.name), false);
                }
                if !self.confirm_delete {
                    self.confirm_delete = ui.add_enabled(self.sent.is_none(), egui::Button::new("delete")).clicked();
                } else {
                    ui.colored_label(WARN, format!("delete {}?", v.vehicle.name));
                    if ui.button("yes, delete").clicked() {
                        self.confirm_delete = false;
                        self.selected = None;
                        self.delete(runtime, db, OwnModel::Vehicle { id: v.id.clone(), vehicle: v.vehicle.clone() });
                    }
                    if ui.button("keep").clicked() {
                        self.confirm_delete = false;
                    }
                }
            }
        });
        // always one line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text.as_str()),
            None if self.sent.is_some() => ui.weak("sending..."),
            None => ui.weak("put them in a fight from an encounter: manage campaign, encounters"),
        };
        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 160.0));
        let list_w = px(ui, 330.0).min(ui.available_width() * 0.4);
        let mut clicked = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(list_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(list_w, height));
                egui::ScrollArea::vertical().id_salt("veh_list").auto_shrink([false, false]).show(ui, |ui| {
                    let want = self.search.trim().to_lowercase();
                    let shown: Vec<&VehicleRecord> = self
                        .list
                        .iter()
                        .filter(|v| want.is_empty() || v.vehicle.name.to_lowercase().contains(&want) || v.vehicle.qualities.iter().any(|q| q.to_lowercase().contains(&want)))
                        .collect();
                    if shown.is_empty() {
                        ui.weak("nothing matches");
                    }
                    let mut book = "";
                    for v in shown {
                        if v.sourcebook != book {
                            ui.add_space(px(ui, 4.0));
                            ui.label(header(ui, &v.sourcebook));
                            book = &v.sourcebook;
                        }
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        if ui.selectable_label(self.selected.as_ref() == Some(&v.id), v.vehicle.name.as_str()).clicked() {
                            clicked = Some(v.id.clone());
                        }
                    }
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            let w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::both().id_salt("veh_block").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((w - px(ui, 16.0)).max(px(ui, 120.0)));
                    match &picked {
                        Some(v) => block_ui(ui, &v.vehicle, &v.sourcebook, v.page.map(|p| (v.sourcebook_id, p)), None),
                        None => {
                            ui.weak("select a vehicle to see its stat block");
                        }
                    }
                });
            });
        });
        if clicked.is_some() {
            self.selected = clicked;
            self.confirm_delete = false;
            self.message = None;
        }
        ui.add_space(px(ui, 6.0));
        !(ui.add(crate::widgets::inverted(ui, "back")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    }

    /// The mods, and making your own. False to go back.
    fn mods_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> bool {
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text.as_str()),
            None if self.sent.is_some() => ui.weak("sending..."),
            None => ui.weak("put them on a party's vehicle: manage campaign, vehicles"),
        };
        if let Some(e) = self.mod_editor.as_mut() {
            let (mut close, mut save) = (false, None);
            let free = self.sent.is_none();
            egui::ScrollArea::vertical().id_salt("mod_editor").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_enabled_ui(free, |ui| e.form_ui(ui));
                ui.add_space(px(ui, 8.0));
                ui.horizontal(|ui| {
                    if ui.add_enabled(free && !e.record.data.name.trim().is_empty(), egui::Button::new("save")).clicked() {
                        let of = |data: &Mod| OwnModel::Mod { id: e.record.id.clone(), data: data.clone() };
                        save = Some((of(&e.record.data), e.was.as_ref().map(of)));
                    }
                    close |= ui.add_enabled(free, crate::widgets::inverted(ui, "cancel")).clicked();
                });
            });
            if close {
                self.mod_editor = None;
                self.message = None;
            }
            if let Some((m, was)) = save {
                self.save(runtime, db, m, was, true);
            }
            return true;
        }
        if ui.button("new mod").clicked() {
            self.mod_editor = Some(ModEditor::new(VehicleMod::custom(Mod::default()), true));
            self.message = None;
        }
        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 160.0));
        let (mut edit, mut delete) = (None, None);
        egui::ScrollArea::vertical().id_salt("mod_list").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            for m in &self.mods {
                ui.push_id(&m.id, |ui| {
                    ui.add_space(px(ui, 4.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(&m.data.name).strong());
                        match m.page {
                            Some(p) => books::page_link(ui, m.sourcebook_id, p),
                            None => {
                                ui.weak(&m.sourcebook);
                            }
                        }
                        if ui.small_button("copy and edit").clicked() {
                            edit = Some((VehicleMod::custom(m.data.clone()), true));
                        }
                        if m.is_custom() {
                            if ui.small_button("edit").clicked() {
                                edit = Some((m.clone(), false));
                            }
                            if ui.add_enabled(self.sent.is_none(), egui::Button::new("delete").small()).on_hover_text("vehicles that have it keep it").clicked() {
                                delete = Some(OwnModel::Mod { id: m.id.clone(), data: m.data.clone() });
                            }
                        }
                    });
                    let cost = if m.data.cost > 0 { format!(" ({} caps)", m.data.cost) } else { String::new() };
                    ui.label(format!("{}{cost}", m.data.text()));
                    if !m.data.about.is_empty() {
                        ui.weak(&m.data.about);
                    }
                });
            }
        });
        if let Some((m, new)) = edit {
            self.mod_editor = Some(ModEditor::new(m, new));
            self.message = None;
        }
        if let Some(m) = delete {
            self.delete(runtime, db, m);
        }
        ui.add_space(px(ui, 6.0));
        !(ui.add(crate::widgets::inverted(ui, "back")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    }

    fn edit(&mut self, record: VehicleRecord, title: String, new: bool) {
        self.editor = Some(Editor::new(record, title, new));
        self.confirm_delete = false;
        self.message = None;
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        let Some(e) = self.editor.as_mut() else { return };
        ui.heading(e.title.as_str());
        let problem = e.record.vehicle.problem();
        let free = self.sent.is_none();
        match (&problem, &self.message) {
            (Some(p), _) => ui.colored_label(WARN, p.as_str()),
            (None, Some((ok, text))) => ui.colored_label(if *ok { OK } else { WARN }, text.as_str()),
            (None, None) => ui.weak(if free { "ready to save" } else { "sending..." }),
        };
        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 160.0));
        let left = (ui.available_width() * 0.55).max(px(ui, 400.0)).min(ui.available_width() - px(ui, 200.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(left, height));
                ui.set_max_width(left);
                egui::ScrollArea::both().id_salt("veh_form").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((left - px(ui, 16.0)).max(px(ui, 120.0)));
                    ui.add_enabled_ui(free, |ui| e.form_ui(ui));
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            let w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::both().id_salt("veh_preview").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width((w - px(ui, 16.0)).max(px(ui, 120.0)));
                    block_ui(ui, &e.record.vehicle, "Custom", None, None);
                });
            });
        });
        ui.add_space(px(ui, 6.0));
        let (mut close, mut save) = (false, None);
        ui.horizontal_wrapped(|ui| {
            for (label, done) in [("save", false), ("save and close", true)] {
                if ui.add_enabled(free && problem.is_none(), egui::Button::new(label)).clicked() {
                    let of = |vehicle: &Vehicle| OwnModel::Vehicle { id: e.record.id.clone(), vehicle: vehicle.clone() };
                    save = Some((of(&e.record.vehicle), (!e.new).then(|| of(&e.saved)), done));
                }
            }
            if e.sure {
                ui.colored_label(WARN, "close without saving?");
                close |= ui.add(crate::widgets::inverted(ui, "yes, close")).clicked();
                if ui.button("keep editing").clicked() {
                    e.sure = false;
                }
            } else if ui.add_enabled(free, crate::widgets::inverted(ui, "close")).clicked() {
                if e.saved == e.record.vehicle {
                    close = true;
                } else {
                    e.sure = true;
                }
            }
        });
        if close {
            self.editor = None;
        }
        if let Some((m, was, done)) = save {
            self.save(runtime, db, m, was, done);
        }
    }
}
