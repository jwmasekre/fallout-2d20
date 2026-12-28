//! The party's vehicles (5.2.0), on the manage-campaign page: whose each is,
//! its condition, fuel and travel, repairs, mods and what's in the trunk.
//! A fight with one of them changes the same condition.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::store::{Goods, Stock};
use fallout_core::trade::sellables;
use fallout_core::vehicle::{Part, BOTTLES, SEAT};
use fallout_core::{effective_facts, Attribute, CharacterRecord, Rng, Skill};
use fallout_db::{with_repairs, Db, DbError, Deal, ItemDetails, PartyVehicle, StackKind, VehicleMod, VehicleRecord};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::hints::describe;
use crate::scale::px;
use crate::settlement_page::stock_rows;
use fallout_db::settle::stock_weight;
use crate::table_editor::search_menu;
use crate::vehicles_page::{block_ui, Doing};
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

/// What goes in a tank by the bottle (Royal Flush p. 31).
const LIQUOR: [&str; 7] = ["Bourbon", "Marklee Magic", "Marklee Magic Mash", "Moonshine", "Rum", "Vodka", "Whiskey"];
const REPAIR_KIT: &str = "Robot Repair Kit";
const FUSION_CORE: &str = "Fusion Core";

/// Changes that need the database, made once the frame is drawn.
enum Ask {
    With(String),
    Move { out: bool, key: String, n: u32 },
    /// Pour in one of these, from the trunk or from whoever is picked.
    Pour { trunk: bool, key: String },
    Core { trunk: bool, key: String },
    /// A repair kit: an injury to treat, or none for 4 HP.
    Kit(Option<String>),
}

pub struct GarageTab {
    party_id: String,
    loaded: bool,
    list: Vec<PartyVehicle>,
    open: Option<usize>,
    saved: Option<PartyVehicle>,
    message: Option<(bool, String)>,
    confirm_delete: Option<String>,
    catalog: Vec<VehicleRecord>,
    mods: Vec<VehicleMod>,
    find: String,
    goods: Goods,
    weights: ItemDetails,
    stock: Vec<Stock>,
    /// Whoever moves things, pours fuel and does repairs.
    with: Option<String>,
    bag: Option<CharacterRecord>,
    amounts: HashMap<String, u32>,
    miles: i64,
    rough: bool,
    dice: u32,
    rolled: Option<(Test, Vec<u32>)>,
    rng: Rng,
}

/// "3 h 20 min"
fn time_text(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl GarageTab {
    pub fn new(party_id: &str) -> GarageTab {
        GarageTab {
            party_id: party_id.into(),
            loaded: false,
            list: Vec::new(),
            open: None,
            saved: None,
            message: None,
            confirm_delete: None,
            catalog: Vec::new(),
            mods: Vec::new(),
            find: String::new(),
            goods: Goods::default(),
            weights: ItemDetails::default(),
            stock: Vec::new(),
            with: None,
            bag: None,
            amounts: HashMap::new(),
            miles: 50,
            rough: false,
            dice: 2,
            rolled: None,
            rng: Rng::from_time(),
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    /// Read again: a fight may have changed them, or the web. What isn't saved
    /// yet is kept.
    pub fn refresh(&mut self, runtime: &Runtime, db: &Db) {
        if let Some(i) = self.open.filter(|i| self.saved.as_ref() != Some(&self.list[*i])) {
            self.store(i, runtime, db);
        }
        let (name, rolled) = (self.open.map(|i| self.list[i].name.clone()), self.rolled.take());
        self.load(runtime, db);
        match (self.open, name) {
            (Some(_), _) => self.rolled = rolled,
            (None, Some(name)) => self.say(false, format!("{name} was deleted on the web")),
            _ => {}
        }
    }

    /// Saves one, with what was done to it on the web since it was read.
    fn store(&mut self, i: usize, runtime: &Runtime, db: &Db) {
        let v = self.list[i].clone();
        let was = self.saved.clone().filter(|w| w.id == v.id);
        let done = runtime.block_on(async {
            let there = db.party_vehicle(&v.id).await?.ok_or_else(|| DbError::NotFound("it's gone".into()))?;
            let now = match &was {
                Some(was) if *was != there => with_repairs(&v, was, &there),
                _ => v.clone(),
            };
            db.save_party_vehicle(&now).await?;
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
                self.say(false, format!("{} was deleted on the web", v.name));
            }
            Err(e) => self.say(false, format!("not saved: {e}")),
        }
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        let open = self.open.take().map(|i| self.list[i].id.clone());
        let read = runtime.block_on(async {
            Ok::<_, DbError>((db.party_vehicles(&self.party_id).await?, db.vehicles().await?, db.vehicle_mods().await?, db.load_goods().await?, db.load_item_details().await?))
        });
        match read {
            Ok((list, catalog, mods, goods, weights)) => {
                (self.list, self.catalog, self.mods, self.goods, self.weights) = (list, catalog, mods, goods, weights);
                if let Some(i) = open.and_then(|id| self.list.iter().position(|v| v.id == id)) {
                    self.open_one(i, runtime, db);
                }
            }
            Err(e) => self.say(false, format!("could not read the vehicles: {e}")),
        }
    }

    fn open_one(&mut self, i: usize, runtime: &Runtime, db: &Db) {
        self.open = Some(i);
        self.saved = Some(self.list[i].clone());
        self.rolled = None;
        self.read_trunk(runtime, db);
        if let Some(id) = self.with.clone() {
            self.bag = runtime.block_on(db.load_character(&id)).ok();
        }
    }

    fn read_trunk(&mut self, runtime: &Runtime, db: &Db) {
        let Some(i) = self.open else { return };
        match runtime.block_on(db.store(&self.list[i].id)) {
            Ok(s) => self.stock = s.stock.into_iter().filter(|s| s.quantity > 0).collect(),
            Err(e) => self.say(false, format!("the trunk can't be read: {e}")),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) {
        if !self.loaded {
            self.load(runtime, db);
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
        let mut v = self.list[i].clone();
        let mut ask = None;
        let close = self.one_ui(ui, &mut v, members, &mut ask);
        if let Some(ask) = ask {
            self.answer(ask, &mut v, runtime, db);
        }
        let changed = self.saved.as_ref() != Some(&v);
        self.list[i] = v;
        // not in the middle of a drag
        if changed && (close || !ui.input(|i| i.pointer.any_down())) {
            self.store(i, runtime, db);
        }
        if close {
            self.open = None;
            self.message = None;
        }
    }

    fn owner(v: &PartyVehicle, members: &[Member]) -> String {
        match &v.owner_id {
            None => "the party".into(),
            Some(id) => members.iter().find(|m| m.record.id == *id).map(|m| m.record.name.clone()).unwrap_or_else(|| "someone who left".into()),
        }
    }

    // --------------------------------------------------------------- list

    fn list_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) {
        ui.horizontal_wrapped(|ui| {
            let list: Vec<(String, usize)> = self.catalog.iter().enumerate().map(|(i, v)| (format!("{} ({})", v.vehicle.name, v.sourcebook), i)).collect();
            if let Some(i) = search_menu(ui, "add a vehicle", &mut self.find, &list) {
                let model = self.catalog[i].vehicle.clone();
                match runtime.block_on(db.create_party_vehicle(&self.party_id, &model.name.clone(), model)) {
                    Ok(v) => {
                        self.list.push(v);
                        self.open_one(self.list.len() - 1, runtime, db);
                        self.say(true, "it's the party's: change that, its name or its condition here");
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            ui.weak(if crate::platform::web() { "make your own vehicles and mods in the desktop app" } else { "make your own vehicles and mods under gm tools, vehicles" });
        });
        ui.separator();
        if self.list.is_empty() {
            ui.weak("no vehicles yet");
        }
        let (mut open, mut delete) = (None, None);
        egui::ScrollArea::vertical().id_salt("garage").auto_shrink([false, false]).show(ui, |ui| {
            for (i, v) in self.list.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("open").clicked() {
                        open = Some(i);
                    }
                    if self.confirm_delete.as_ref() == Some(&v.id) {
                        if ui.button("yes, delete it and what's in it").clicked() {
                            delete = Some(i);
                        }
                        if ui.button("keep").clicked() {
                            self.confirm_delete = None;
                        }
                    } else if ui.button("delete").clicked() {
                        self.confirm_delete = Some(v.id.clone());
                    }
                    ui.label(egui::RichText::new(&v.name).strong());
                    if v.name != v.state.vehicle.name {
                        ui.weak(&v.state.vehicle.name);
                    }
                    ui.label(Self::owner(v, members));
                    let built = v.state.built();
                    let hp = format!("HP {}/{}", v.state.health, built.health);
                    if v.state.health * 2 < built.health {
                        ui.colored_label(WARN, hp);
                    } else {
                        ui.weak(hp);
                    }
                    ui.weak(format!("fuel {}/{}", v.state.fuel, built.max_fuel));
                    if v.state.wrecked {
                        ui.colored_label(WARN, "destroyed");
                    } else if !v.state.injuries.is_empty() {
                        ui.colored_label(WARN, format!("{} injured", v.state.injuries.join(", ")));
                    }
                    if !v.visible {
                        ui.weak("hidden from players");
                    }
                });
            }
        });
        if let Some(i) = delete {
            self.confirm_delete = None;
            match runtime.block_on(db.delete_party_vehicle(&self.list[i].id)) {
                Ok(()) => {
                    self.list.remove(i);
                }
                Err(e) => self.say(false, e.to_string()),
            }
        } else if let Some(i) = open {
            self.message = None;
            self.open_one(i, runtime, db);
        }
    }

    // ---------------------------------------------------------------- one

    /// Whether to go back to the list.
    fn one_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle, members: &[Member], ask: &mut Option<Ask>) -> bool {
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            close = ui.add(crate::widgets::inverted(ui, "< vehicles")).clicked();
            ui.add(egui::TextEdit::singleline(&mut v.name).id_salt("garage_name").font(egui::TextStyle::Heading).desired_width(px(ui, 320.0)));
            ui.label("belongs to");
            if ui.available_size_before_wrap().x < px(ui, 200.0) {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("garage_owner").selected_text(Self::owner(v, members)).width(px(ui, 170.0)).show_ui(ui, |ui| {
                ui.selectable_value(&mut v.owner_id, None, "the party");
                for m in members {
                    ui.selectable_value(&mut v.owner_id, Some(m.record.id.clone()), m.record.name.as_str());
                }
            });
            ui.checkbox(&mut v.visible, "players see it").on_hover_text("in a hosted game and on the web: its stat block, condition, mods, trunk and what you write for them; not your notes");
        });
        ui.separator();
        let (full, height) = (ui.available_width(), ui.available_height());
        if full >= px(ui, 1000.0) {
            let w = (full - px(ui, 24.0)) / 2.0;
            ui.horizontal_top(|ui| {
                for side in 0..2 {
                    ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        ui.set_min_size(egui::vec2(w, height));
                        ui.set_max_width(w);
                        egui::ScrollArea::vertical().id_salt(("garage_side", side)).auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width(w - px(ui, 14.0));
                            if side == 0 {
                                self.condition_ui(ui, v);
                                self.stats_ui(ui, v);
                                Self::notes_ui(ui, v);
                            } else {
                                self.work_ui(ui, v, members, ask);
                            }
                        });
                    });
                    if side == 0 {
                        ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                    }
                }
            });
        } else {
            egui::ScrollArea::vertical().id_salt("garage_narrow").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(full - px(ui, 14.0));
                self.condition_ui(ui, v);
                self.work_ui(ui, v, members, ask);
                self.stats_ui(ui, v);
                Self::notes_ui(ui, v);
            });
        }
        close
    }

    fn condition_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle) {
        let built = v.state.built();
        ui.label(header(ui, "CONDITION"));
        ui.horizontal_wrapped(|ui| {
            for (label, value, max) in [("HP", &mut v.state.health, built.health), ("fuel", &mut v.state.fuel, built.max_fuel)] {
                ui.label(label);
                if ui.small_button("-").clicked() {
                    *value = (*value - 1).max(0);
                }
                ui.add(egui::DragValue::new(value).range(0..=max));
                ui.label(format!("/{max}"));
                if ui.small_button("+").clicked() {
                    *value = (*value + 1).min(max);
                }
            }
            ui.checkbox(&mut v.state.wrecked, "destroyed").on_hover_text("beyond repair: at 0 HP with more injuries than its Scale");
        });
        ui.horizontal_wrapped(|ui| {
            describe(ui.label("injuries"), &["v_injury"]);
            let mut gone = None;
            for (i, p) in v.state.injuries.iter().enumerate() {
                if ui.small_button(format!("{p} x")).on_hover_text(format!("{}\n(click once repaired)", Part::of(p).effect())).clicked() {
                    gone = Some(i);
                }
            }
            if let Some(i) = gone {
                v.state.injuries.remove(i);
            }
            let free: Vec<&str> = built.places.iter().map(|p| p.name.as_str()).filter(|p| !v.state.injuries.iter().any(|i| i == p)).collect();
            if !free.is_empty() {
                ui.menu_button("add", |ui| {
                    for p in free {
                        if ui.button(p).on_hover_text(Part::of(p).effect()).clicked() {
                            v.state.injuries.push(p.to_string());
                            ui.close_menu();
                        }
                    }
                });
            }
        });
        ui.add_space(px(ui, 6.0));
    }

    fn stats_ui(&self, ui: &mut egui::Ui, v: &PartyVehicle) {
        let d = v.state.driven();
        let page = self.catalog.iter().find(|c| c.vehicle.name == v.state.vehicle.name).and_then(|c| Some((c.sourcebook_id, c.page?)));
        block_ui(ui, &d.vehicle, "", page, Some(Doing { health: v.state.health, injuries: &v.state.injuries, driven: &d }));
    }

    fn notes_ui(ui: &mut egui::Ui, v: &mut PartyVehicle) {
        ui.label(header(ui, "NOTES"));
        let wide = ui.available_width();
        ui.add(egui::TextEdit::multiline(&mut v.state.about).id_salt("garage_about").hint_text("for everyone: what it looks like, where it is").desired_rows(2).desired_width(wide));
        ui.add(egui::TextEdit::multiline(&mut v.state.notes).id_salt("garage_notes").hint_text("yours").desired_rows(2).desired_width(wide));
        ui.add_space(px(ui, 8.0));
    }

    fn work_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle, members: &[Member], ask: &mut Option<Ask>) {
        if self.with.as_ref().is_some_and(|w| !members.iter().any(|m| m.record.id == *w)) {
            (self.with, self.bag) = (None, None);
        }
        ui.horizontal(|ui| {
            ui.label("who's working on it");
            let name = members.iter().find(|m| Some(&m.record.id) == self.with.as_ref()).map(|m| m.record.name.as_str()).unwrap_or("nobody");
            egui::ComboBox::from_id_salt("garage_with").selected_text(name).width(px(ui, 200.0)).show_ui(ui, |ui| {
                for m in members.iter().filter(|m| m.facts.is_some()) {
                    if ui.selectable_label(self.with.as_ref() == Some(&m.record.id), m.record.name.as_str()).clicked() {
                        *ask = Some(Ask::With(m.record.id.clone()));
                    }
                }
            });
        })
        .response
        .on_hover_text("their things fill the tank and the trunk, and they make the repairs");
        self.travel_ui(ui, v, ask);
        self.repair_ui(ui, v, members, ask);
        self.mods_ui(ui, v);
        self.trunk_ui(ui, v, ask);
    }

    /// Everything called one of these, in the trunk and on whoever is picked:
    /// (from the trunk, name, key, how many).
    fn supplies(&self, names: &[&str]) -> Vec<(bool, String, String, u32)> {
        let bag = self.bag.as_ref().map(|b| sellables(b, &self.goods)).unwrap_or_default();
        let of = |list: &[Stock], trunk: bool| {
            list.iter()
                .filter(|s| matches!(s.kind.as_str(), "consumables" | "ammo"))
                .map(|s| (trunk, self.goods.plain_name(s), s.key(), s.quantity))
                .filter(|(_, n, _, q)| *q > 0 && names.contains(&n.trim()))
                .collect::<Vec<_>>()
        };
        let mut out = of(&bag, false);
        out.extend(of(&self.stock, true));
        out
    }

    fn travel_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle, ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "TRAVEL AND FUEL"));
            books::page_link(ui, 7, 31);
        });
        let built = v.state.built();
        ui.horizontal_wrapped(|ui| {
            ui.label("drive");
            ui.add(egui::DragValue::new(&mut self.miles).range(1..=5000).suffix(" miles"));
            ui.checkbox(&mut self.rough, "difficult terrain").on_hover_text(if built.has("All-Terrain") { "it's All-Terrain: no extra fuel" } else { "a fifth fewer miles on each point of fuel" });
        });
        let t = v.state.trip(self.miles, self.rough);
        let reach = v.state.reach(self.rough);
        ui.horizontal_wrapped(|ui| {
            if reach == 0 {
                ui.colored_label(WARN, if v.state.fuel == 0 { "out of fuel" } else { "it can't move" });
                return;
            }
            if t.miles < self.miles {
                ui.colored_label(WARN, format!("only gets {} miles", t.miles));
            }
            ui.label(format!("{} fuel, {} at {} mph", t.fuel, time_text(t.minutes), built.mph));
            if ui.button("go").on_hover_text("uses the fuel").clicked() {
                v.state.drive(&t);
                self.message = Some((true, format!("{} drove {} miles in {}: {} fuel left", v.name, t.miles, time_text(t.minutes), v.state.fuel)));
            }
        });
        ui.weak(format!("{} miles on 1 fuel this way; it can go {reach} more", t.each));
        let room = built.max_fuel - v.state.fuel;
        if built.has("Nuclear Powered") {
            let cores = self.supplies(&[FUSION_CORE]);
            ui.horizontal_wrapped(|ui| {
                describe(ui.label("runs on Fusion Cores"), &["vq_nuclear"]);
                for (trunk, name, key, n) in cores {
                    if ui.small_button(format!("fit a new {name}")).on_hover_text(format!("{n} {}: a full charge, the old one's is lost", if trunk { "in the trunk" } else { "carried" })).clicked() {
                        *ask = Some(Ask::Core { trunk, key });
                    }
                }
                if ui.small_button("fully charged").clicked() {
                    v.state.fuel = built.max_fuel;
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            describe(ui.label("refuel"), &["v_fuel"]);
            for n in [1, 5].into_iter().filter(|n| *n <= room) {
                if ui.small_button(format!("+{n} gal.")).clicked() {
                    v.state.refuel(n);
                }
            }
            if ui.add_enabled(room > 0, egui::Button::new("fill it up").small()).clicked() {
                v.state.refuel(room);
            }
            if v.state.bottles > 0 {
                ui.weak(format!("{} of {BOTTLES} bottles towards the next", v.state.bottles));
            }
        });
        let bottles = self.supplies(&LIQUOR);
        if !bottles.is_empty() && room > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.weak("pour in");
                for (trunk, name, key, n) in bottles {
                    let whose = if trunk { "in the trunk" } else { "carried" };
                    if ui.small_button(format!("a {name} ({n} {whose})")).on_hover_text(format!("{BOTTLES} bottles of liquor are 1 fuel")).clicked() {
                        *ask = Some(Ask::Pour { trunk, key });
                    }
                }
            });
        }
    }

    fn repair_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle, members: &[Member], ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "REPAIRS"));
            books::page_link(ui, books::CORE, 34);
        });
        let max = v.state.built().health;
        if v.state.wrecked {
            ui.colored_label(WARN, "destroyed: good for parts and materials, and nothing else");
            return;
        }
        if v.state.health >= max && v.state.injuries.is_empty() {
            ui.weak("nothing to repair");
            return;
        }
        let Some(m) = members.iter().find(|m| Some(&m.record.id) == self.with.as_ref()) else {
            ui.weak("pick who's working on it");
            return;
        };
        let (Some(facts), Some(plan)) = (&m.facts, &m.plan) else { return };
        let rank = i64::from(plan.effective(Skill::Repair));
        let tn = i64::from(effective_facts(facts).special[Attribute::Intelligence]) + rank;
        ui.horizontal_wrapped(|ui| {
            if v.state.health < max {
                let work = 2 * rank;
                if ui.add_enabled(work > 0, egui::Button::new(format!("an hour's work: +{work} HP"))).on_hover_text("twice their Repair rank, out of combat").clicked() {
                    v.state.heal(work);
                }
            }
            let kits: u32 = self.supplies(&[REPAIR_KIT]).iter().filter(|(trunk, ..)| !trunk).map(|(_, _, _, n)| n).sum();
            if kits > 0 {
                ui.label(format!("repair kit ({kits}):"));
                if v.state.health < max && ui.small_button("+4 HP").clicked() {
                    *ask = Some(Ask::Kit(None));
                }
                for p in &v.state.injuries {
                    if ui.small_button(p.as_str()).on_hover_text("treat this injury").clicked() {
                        *ask = Some(Ask::Kit(Some(p.clone())));
                    }
                }
            }
        });
        let difficulty = v.state.repair_difficulty() as u32;
        ui.horizontal_wrapped(|ui| {
            describe(ui.label(format!("patch it up: INT + Repair, TN {tn}, difficulty {difficulty}")), &["robots"]);
            for n in 2..=5 {
                ui.selectable_value(&mut self.dice, n, format!("{n}d20"));
            }
            if ui.button("roll").clicked() {
                let critical = if plan.is_tagged(Skill::Repair) { rank.max(1) as u32 } else { 1 };
                let test = Test { target: tn.max(0) as u32, critical, complication: 20, difficulty };
                self.rolled = Some((test, d20s(&mut self.rng, self.dice)));
            }
        });
        let mut used = false;
        if let Some((test, dice)) = &mut self.rolled {
            if let Some(i) = test_dice(ui, test, dice) {
                dice[i] = d20s(&mut self.rng, 1)[0];
            }
            let r = test.result(dice);
            ui.horizontal_wrapped(|ui| {
                if !r.passed {
                    ui.colored_label(WARN, format!("{} of {}: no luck", r.successes, test.difficulty));
                    return;
                }
                let heal = rank + i64::from(r.ap);
                ui.colored_label(OK, "passed: pick one");
                if v.state.health < max && ui.button(format!("+{heal} HP")).on_hover_text(format!("{rank} for their Repair rank and 1 for each of the {} AP", r.ap)).clicked() {
                    v.state.heal(heal);
                    used = true;
                }
                let mut treated = None;
                for p in &v.state.injuries {
                    if ui.button(format!("treat the {p}")).clicked() {
                        treated = Some(p.clone());
                    }
                }
                if let Some(p) = treated {
                    v.state.injuries.retain(|x| *x != p);
                    used = true;
                }
            });
        }
        if used {
            self.rolled = None;
        }
    }

    fn mods_ui(&mut self, ui: &mut egui::Ui, v: &mut PartyVehicle) {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "MODS"));
        let mut gone = None;
        for (i, m) in v.state.mods.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("x").on_hover_text("take it off").clicked() {
                    gone = Some(i);
                }
                ui.label(egui::RichText::new(&m.name).strong()).on_hover_text(&m.about);
                ui.weak(m.text());
            });
        }
        if let Some(i) = gone {
            v.state.change_mods(|m| {
                m.remove(i);
            });
        }
        ui.horizontal_wrapped(|ui| {
            let list: Vec<(String, usize)> = self
                .mods
                .iter()
                .enumerate()
                .map(|(i, m)| (format!("{}: {}{}", m.data.name, m.data.text(), if m.data.cost > 0 { format!(" ({} caps)", m.data.cost) } else { String::new() }), i))
                .collect();
            if let Some(i) = search_menu(ui, "put one on", &mut self.find, &list) {
                let m = self.mods[i].data.clone();
                self.message = Some((true, format!("{} is on{}", m.name, if m.about.is_empty() { String::new() } else { format!(": {}", m.about) })));
                v.state.change_mods(|mods| mods.push(m));
            }
            ui.weak("have it done for caps, or in a workshop: INT + Repair, difficulty 2, 2 hours, 6 common, 3 uncommon and 1 rare material");
            books::page_link(ui, 7, 141);
        });
    }

    fn trunk_ui(&mut self, ui: &mut egui::Ui, v: &PartyVehicle, ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        let weight = stock_weight(&self.stock, &self.weights);
        let (cargo, seats) = v.state.load(weight);
        let spaces = v.state.built().passengers;
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "TRUNK"));
            let text = format!("{weight} of {cargo} lbs");
            let r = if weight > cargo { ui.colored_label(WARN, text) } else { ui.weak(text) };
            describe(r, &["v_cargo_space"]);
            if seats > spaces {
                ui.colored_label(WARN, format!("more than fits, even with all {spaces} passenger spaces"));
            } else if seats > 0 {
                ui.label(format!("takes up {seats} of {spaces} passenger spaces ({SEAT} lbs each)"));
            }
        });
        if self.stock.is_empty() {
            ui.weak("empty");
        }
        let mut moved = stock_rows(ui, &self.stock, true, &mut self.amounts, &self.goods, self.bag.is_some()).map(|m| (true, m));
        match &self.bag {
            Some(bag) => {
                let has = sellables(bag, &self.goods);
                egui::CollapsingHeader::new(format!("what {} has", bag.name)).id_salt("garage_bag").default_open(false).show(ui, |ui| {
                    if let Some(m) = stock_rows(ui, &has, false, &mut self.amounts, &self.goods, true) {
                        moved = Some((false, m));
                    }
                });
            }
            None => {
                ui.weak("pick who's working on it to move things");
            }
        }
        if let Some((out, (key, n))) = moved {
            *ask = Some(Ask::Move { out, key, n });
        }
        ui.add_space(px(ui, 8.0));
    }

    // ------------------------------------------------------------ changes

    /// Uses up one of something, from the trunk or from whoever is picked.
    fn use_one(&mut self, trunk: bool, key: &str, v: &PartyVehicle, runtime: &Runtime, db: &Db) -> Result<(), DbError> {
        let gone = || DbError::Invalid("there isn't one any more".into());
        if trunk {
            self.stock = runtime.block_on(async {
                let mut store = db.store(&v.id).await?;
                let line = store.stock.iter_mut().find(|s| s.key() == key && s.quantity > 0).ok_or_else(gone)?;
                line.quantity -= 1;
                store.stock.retain(|s| s.quantity > 0);
                db.save_store(&store).await?;
                Ok::<_, DbError>(store.stock)
            })?;
            return Ok(());
        }
        let who = self.with.clone().ok_or_else(gone)?;
        let bag = runtime.block_on(async {
            let bag = db.load_character(&who).await?;
            let has = sellables(&bag, &self.goods).into_iter().find(|s| s.key() == key && s.quantity > 0).ok_or_else(gone)?;
            let kind = if has.kind == "ammo" { StackKind::Ammo } else { StackKind::Consumable };
            db.set_stack(&who, kind, has.item.ok_or_else(gone)?, has.quantity - 1).await?;
            db.load_character(&who).await
        })?;
        // an open sheet and joined players read it again
        fallout_net::mark_changed(&who);
        self.bag = Some(bag);
        Ok(())
    }

    fn answer(&mut self, ask: Ask, v: &mut PartyVehicle, runtime: &Runtime, db: &Db) {
        let done = match ask {
            Ask::With(id) => {
                self.rolled = None;
                self.with = Some(id.clone());
                runtime.block_on(db.load_character(&id)).map(|r| self.bag = Some(r))
            }
            Ask::Move { out, key, n } => {
                let Some(who) = self.with.clone() else { return };
                let mut deal = Deal { store_id: v.id.clone(), character_id: who.clone(), ..Default::default() };
                if out { &mut deal.buy } else { &mut deal.sell }.push((key, n));
                let r = runtime.block_on(async {
                    db.trade(&deal, &self.goods).await?;
                    db.load_character(&who).await
                });
                r.map(|bag| {
                    fallout_net::mark_changed(&who);
                    self.bag = Some(bag);
                    self.read_trunk(runtime, db);
                })
            }
            Ask::Pour { trunk, key } => self.use_one(trunk, &key, v, runtime, db).map(|()| v.state.pour()),
            Ask::Core { trunk, key } => self.use_one(trunk, &key, v, runtime, db).map(|()| v.state.fuel = v.state.built().max_fuel),
            Ask::Kit(what) => {
                let key = self.supplies(&[REPAIR_KIT]).into_iter().find(|(trunk, ..)| !trunk).map(|(_, _, key, _)| key).unwrap_or_default();
                self.use_one(false, &key, v, runtime, db).map(|()| match what {
                    Some(p) => v.state.injuries.retain(|x| *x != p),
                    None => v.state.heal(4),
                })
            }
        };
        if let Err(e) = done {
            self.say(false, e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_read_well() {
        assert_eq!([45, 60, 200].map(super::time_text), ["45 min", "1 h", "3 h 20 min"]);
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// Needs FALLOUT_DB; works on a copy.
    #[test]
    #[ignore]
    fn the_open_one_takes_over_what_the_web_did() {
        let path = std::env::temp_dir().join(format!("fallout_garage_{}.db", fallout_db::new_id()));
        std::fs::copy(std::env::var("FALLOUT_DB").unwrap(), &path).unwrap();
        let rt = Runtime::new().unwrap();
        let db = rt.block_on(Db::open_and_migrate(&path)).unwrap();
        let party = rt.block_on(db.load_parties()).unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap().id;
        let model = rt.block_on(db.vehicles()).unwrap().remove(0).vehicle;
        let car = rt.block_on(db.create_party_vehicle(&party, "Betsy", model)).unwrap();
        let mut tab = GarageTab::new(&party);
        tab.load(&rt, &db);
        let i = tab.list.iter().position(|v| v.id == car.id).unwrap();
        tab.open_one(i, &rt, &db);
        // a name being typed here, a hit there
        tab.list[i].name = "Old Betsy".into();
        let mut there = car.clone();
        there.state.health -= 2;
        rt.block_on(db.save_party_vehicle(&there)).unwrap();
        tab.refresh(&rt, &db);
        let v = &tab.list[tab.open.unwrap()];
        assert_eq!((v.name.as_str(), v.state.health), ("Old Betsy", car.state.health - 2));
        assert_eq!(rt.block_on(db.party_vehicle(&car.id)).unwrap().as_ref(), Some(v));
        rt.block_on(db.delete_party_vehicle(&car.id)).unwrap();
        tab.refresh(&rt, &db);
        assert!(tab.open.is_none() && tab.message.as_ref().unwrap().1.contains("deleted on the web"));
        rt.block_on(db.pool().close());
        let _ = std::fs::remove_file(path);
    }
}
