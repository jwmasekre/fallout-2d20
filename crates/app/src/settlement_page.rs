//! Settlements (4.3.0), on the manage-campaign page: who does what today,
//! what's being built, trade, the stockpile, and the end of the day. The GM
//! runs it; players in a hosted game see how it's doing and what their
//! characters could do.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::loot::LootTables;
use fallout_core::settlement::{
    missing, object, DayEnd, Group, Object, Project, Resident, Settlement, Today, Trip, ACTIONS, COMMUNITY_ORGANIZER, CONTRACTOR, OBJECTS, REPUTATION,
    RUINS, SPECIALTIES, TASKS,
};
use fallout_core::store::{add_stock, Goods, Stock, StoreKind, StoreSize};
use fallout_core::trade::sellables;
use fallout_core::{effective_facts, roll_quantity, Attribute, CharacterRecord, Perk, Rng, Skill};
use fallout_db::{Db, DbError, Deal, Gift, ItemDetails, NpcSummary, SettlementRecord, Store};
use tokio::runtime::Runtime;

use crate::books;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::encounter_tables_page::Fight;
use crate::scale::px;
use crate::widgets::header;

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

const FERTILIZER: &str = "Fertilizer";

pub struct SettlementTab {
    party_id: String,
    loaded: bool,
    list: Vec<SettlementRecord>,
    open: Option<SettlementRecord>,
    /// As it was last saved.
    saved: Option<SettlementRecord>,
    stock: Vec<Stock>,
    goods: Goods,
    weights: ItemDetails,
    loot: LootTables,
    npcs: Vec<NpcSummary>,
    irradiated: HashSet<i64>,
    rng: Rng,
    message: Option<(bool, String)>,
    confirm_delete: Option<String>,
    new_name: String,
    /// 0: from scratch, then `RUINS`.
    start: usize,
    // building
    pick: &'static str,
    label: String,
    count: i32,
    half: bool,
    // trade: food and water to sell, Income for food and water, days away
    trade: [i32; 5],
    away: bool,
    // the stockpile
    with: Option<String>,
    bag: Option<CharacterRecord>,
    amounts: HashMap<String, u32>,
    last: Option<DayEnd>,
    // reputation and cashing out
    good: u32,
    bad: u32,
    standing: Option<Vec<u32>>,
    dice: u32,
    cash: Option<(Test, Vec<u32>)>,
    ap: i64,
}

enum Ask {
    Open(String),
    Close,
    Create,
    Delete(String),
    EndDay,
    Build,
    Drop(usize),
    Remove(usize),
    Eat,
    Drink,
    Fertilize,
    Trade,
    With(String),
    Move { out: bool, key: String, n: u32 },
    Standing,
    Rank(i32),
    CashTest,
    CashOut,
    Attack,
    Storefront(usize),
}

fn plural(n: i32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// Pounds in a stockpile or a trunk.
pub(crate) fn stock_weight(stock: &[Stock], weights: &fallout_db::ItemDetails) -> i64 {
    let of = |map: &HashMap<i64, i64>, id: i64| map.get(&id).copied().unwrap_or(0);
    let known: i64 = stock.iter().filter_map(|s| Some(s.material()?.tenths() * i64::from(s.quantity))).sum();
    let rest: i64 = stock
        .iter()
        .filter(|s| s.material().is_none())
        .map(|s| {
            let id = s.item.unwrap_or(-1);
            let each = match s.kind.as_str() {
                "weapons" => weights.weapons.get(&id).map(|w| w.weight).unwrap_or(0) + s.mods.iter().filter_map(|m| weights.mods.get(m)).map(|m| m.weight).sum::<i64>(),
                "apparel" => of(&weights.apparel_weight, id),
                "consumables" => of(&weights.consumable_weight, id),
                "gear" => of(&weights.gear_weight, id),
                "ammo" => of(&weights.ammo_weight, id),
                "robot_modules" => of(&weights.module_weight, id),
                "materials" => i64::from(fallout_core::JUNK_WEIGHT),
                _ => 0,
            };
            each * i64::from(s.quantity)
        })
        .sum();
    rest + (known + 9) / 10
}

/// What's in a stockpile or a trunk (`out`), or what a character could put in
/// it: the key and how many to move, when asked.
pub(crate) fn stock_rows(ui: &mut egui::Ui, list: &[Stock], out: bool, amounts: &mut HashMap<String, u32>, goods: &Goods, can: bool) -> Option<(String, u32)> {
    let mut moved = None;
    let mut sorted: Vec<&Stock> = list.iter().collect();
    sorted.sort_by_key(|s| (s.kind != "materials", goods.stock_name(s).to_lowercase()));
    for s in sorted {
        ui.push_id((out, s.key()), |ui| {
            ui.horizontal_wrapped(|ui| {
                if can {
                    let n = amounts.entry(format!("{out}{}", s.key())).or_insert(1);
                    *n = (*n).clamp(1, s.quantity.max(1));
                    if ui.small_button(if out { "take" } else { "put in" }).clicked() {
                        moved = Some((s.key(), *n));
                    }
                    ui.add(egui::DragValue::new(n).range(1..=s.quantity.max(1)));
                }
                ui.label(format!("{} x{}", goods.stock_name(s), s.quantity));
            });
        });
    }
    moved
}

fn special(m: &Member, a: Attribute) -> i64 {
    m.facts.as_ref().map(|f| i64::from(effective_facts(f).special[a])).unwrap_or(0)
}

fn perk_rank(members: &[Member], perk: i64) -> i32 {
    members.iter().flat_map(|m| &m.record.perks).filter(|(p, _)| *p == perk).map(|(_, r)| *r as i32).max().unwrap_or(0)
}

fn specialty(key: &str) -> &'static str {
    StoreKind::from_key(key).map(StoreKind::name).unwrap_or("general goods")
}

impl SettlementTab {
    pub fn new(party_id: &str) -> SettlementTab {
        SettlementTab {
            party_id: party_id.to_string(),
            loaded: false,
            list: Vec::new(),
            open: None,
            saved: None,
            stock: Vec::new(),
            goods: Goods::default(),
            weights: ItemDetails::default(),
            loot: LootTables::default(),
            npcs: Vec::new(),
            irradiated: HashSet::new(),
            rng: Rng::from_time(),
            message: None,
            confirm_delete: None,
            new_name: String::new(),
            start: 0,
            pick: "small_shack",
            label: String::new(),
            count: 1,
            half: false,
            trade: [0, 0, 0, 0, 3],
            away: false,
            with: None,
            bag: None,
            amounts: HashMap::new(),
            last: None,
            good: 1,
            bad: 0,
            standing: None,
            dice: 2,
            cash: None,
            ap: 0,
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
        let read = runtime.block_on(async {
            Ok::<_, DbError>((
                db.settlements(&self.party_id).await?,
                db.load_goods().await?,
                db.load_item_details().await?,
                db.load_loot_tables().await?,
                db.list_npcs().await?,
                db.irradiated().await?,
            ))
        });
        match read {
            Ok((list, goods, weights, loot, npcs, irradiated)) => {
                self.list = list;
                self.goods = goods;
                self.weights = weights;
                self.loot = loot;
                self.npcs = npcs;
                self.irradiated = irradiated;
            }
            Err(e) => self.say(false, format!("could not read the settlements: {e}")),
        }
    }

    fn store(&mut self, s: &SettlementRecord, runtime: &Runtime, db: &Db) {
        match runtime.block_on(db.save_settlement(s)) {
            Ok(()) => {
                if let Some(old) = self.list.iter_mut().find(|x| x.id == s.id) {
                    *old = s.clone();
                }
            }
            Err(e) => self.say(false, format!("not saved: {e}")),
        }
    }

    /// Changes the stockpile, from what it is now.
    fn restock(&mut self, runtime: &Runtime, db: &Db, change: impl FnOnce(&mut Vec<Stock>)) {
        let Some(id) = self.open.as_ref().map(|s| s.id.clone()) else { return };
        let done = runtime.block_on(async {
            let mut store: Store = db.store(&id).await?;
            change(&mut store.stock);
            store.stock.retain(|s| s.quantity > 0);
            db.save_store(&store).await?;
            Ok::<_, DbError>(store.stock)
        });
        match done {
            Ok(stock) => self.stock = stock,
            Err(e) => self.say(false, format!("the stockpile wasn't saved: {e}")),
        }
    }

    fn material(&self, slot: i64) -> u32 {
        self.stock.iter().filter(|s| s.kind == "materials" && s.item == Some(slot)).map(|s| s.quantity).sum()
    }

    fn fertilizer(&self) -> u32 {
        self.stock.iter().filter(|s| s.label == FERTILIZER).map(|s| s.quantity).sum()
    }

    /// Food (2) or drink (3) in the stockpile, the cheapest first and what's
    /// irradiated last: (key, how many, irradiated).
    fn edible(&self, class: i64) -> Vec<(String, u32, bool)> {
        let mut list: Vec<(bool, i64, String, u32)> = self
            .stock
            .iter()
            .filter_map(|s| {
                let g = self.goods.of(s).filter(|g| g.kind == "consumables" && g.class == class)?;
                Some((class == 3 && self.irradiated.contains(&g.id), g.cost, s.key(), s.quantity))
            })
            .collect();
        list.sort();
        list.into_iter().map(|(rads, _, key, n)| (key, n, rads)).collect()
    }

    fn weight(&self) -> i64 {
        stock_weight(&self.stock, &self.weights)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member], perks: &[Perk]) -> Option<Fight> {
        if !self.loaded {
            self.load(runtime, db);
        }
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.add(egui::Label::new(egui::RichText::new(text).color(if *ok { OK } else { WARN })).truncate()),
            None => ui.label(" "),
        };
        let mut ask = None;
        match self.open.take() {
            Some(mut s) => {
                self.one_ui(ui, &mut s, members, perks, &mut ask);
                self.open = Some(s);
            }
            None => self.list_ui(ui, &mut ask),
        }
        let fight = ask.and_then(|a| self.answer(a, runtime, db, members));
        // not in the middle of a drag
        if let Some(s) = self.open.clone() {
            if self.saved.as_ref() != Some(&s) && !ui.input(|i| i.pointer.any_down()) {
                self.store(&s, runtime, db);
                self.saved = Some(s);
            }
        }
        fight
    }

    fn list_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            let name = |i: usize| if i == 0 { "from scratch" } else { RUINS[i - 1].name };
            egui::ComboBox::from_id_salt("settle_start").selected_text(name(self.start)).width(px(ui, 230.0)).show_ui(ui, |ui| {
                for i in 0..=RUINS.len() {
                    ui.selectable_value(&mut self.start, i, name(i));
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.new_name).id_salt("settle_name").hint_text("name").desired_width(px(ui, 200.0)));
            if ui.button(egui::RichText::new("new settlement").strong()).clicked() {
                *ask = Some(Ask::Create);
            }
            let page = if self.start == 0 { 34 } else { RUINS[self.start - 1].page };
            books::page_link(ui, 3, page);
        });
        ui.separator();
        if self.list.is_empty() {
            ui.weak("no settlements yet");
        }
        egui::ScrollArea::vertical().id_salt("settlements").auto_shrink([false, false]).show(ui, |ui| {
            for s in &self.list {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("open").clicked() {
                        *ask = Some(Ask::Open(s.id.clone()));
                    }
                    if self.confirm_delete.as_ref() == Some(&s.id) {
                        if ui.button("yes, delete it and its stockpile").clicked() {
                            *ask = Some(Ask::Delete(s.id.clone()));
                        }
                        if ui.button("keep").clicked() {
                            self.confirm_delete = None;
                        }
                    } else if ui.button("delete").clicked() {
                        self.confirm_delete = Some(s.id.clone());
                    }
                    ui.label(egui::RichText::new(&s.name).strong());
                    let rank = REPUTATION[s.state.reputation.clamp(0, 5) as usize];
                    ui.weak(format!("day {}, {}, happiness {}, {rank}", s.state.day, plural(s.state.people, "settler"), s.state.happiness));
                    if let Some(days) = s.state.attack_in {
                        ui.colored_label(WARN, format!("- an attack in {}", plural(days, "day")));
                    }
                });
            }
        });
    }

    fn one_ui(&mut self, ui: &mut egui::Ui, s: &mut SettlementRecord, members: &[Member], perks: &[Perk], ask: &mut Option<Ask>) {
        let organizer = perk_rank(members, COMMUNITY_ORGANIZER);
        let today = s.state.today(organizer);
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< settlements")).clicked() {
                *ask = Some(Ask::Close);
            }
            ui.add(egui::TextEdit::singleline(&mut s.name).id_salt("settle_title").font(egui::TextStyle::Heading).desired_width(px(ui, 260.0)));
            ui.label(egui::RichText::new(format!("day {}", s.state.day)).heading());
            if ui.button(egui::RichText::new("end the day").strong()).on_hover_text("needs, work, trade, trouble, and on to the next day").clicked() {
                *ask = Some(Ask::EndDay);
            }
            ui.checkbox(&mut s.visible, "players see it").on_hover_text("in a hosted game and on the web: how it's doing and what their characters could do here; not your notes, the log or attacks");
        });
        self.numbers_ui(ui, &s.state, &today);
        ui.separator();
        let (full, height) = (ui.available_width(), ui.available_height());
        if full >= px(ui, 1000.0) {
            let w = (full - px(ui, 24.0)) / 2.0;
            ui.horizontal_top(|ui| {
                for side in 0..2 {
                    ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        ui.set_min_size(egui::vec2(w, height));
                        ui.set_max_width(w);
                        egui::ScrollArea::vertical().id_salt(("settle_side", side)).auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width(w - px(ui, 14.0));
                            if side == 0 {
                                self.work_ui(ui, &mut s.state, &today, members, perks, ask);
                            } else {
                                self.place_ui(ui, &mut s.state, &today, members, ask);
                            }
                        });
                    });
                    if side == 0 {
                        ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                    }
                }
            });
        } else {
            egui::ScrollArea::vertical().id_salt("settle_narrow").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(full - px(ui, 14.0));
                self.work_ui(ui, &mut s.state, &today, members, perks, ask);
                self.place_ui(ui, &mut s.state, &today, members, ask);
            });
        }
    }

    fn numbers_ui(&self, ui: &mut egui::Ui, s: &Settlement, t: &Today) {
        ui.horizontal_wrapped(|ui| {
            let mut number = |name: &str, value: String, short: bool, tip: &str| {
                let text = egui::RichText::new(format!("{name} {value}")).strong();
                ui.label(if short { text.color(WARN) } else { text }).on_hover_text(tip);
                ui.add_space(px(ui, 8.0));
            };
            let guests = if s.guests > 0 { format!(" + {}", plural(s.guests, "guest")) } else { String::new() };
            number("People", format!("{} of {}{guests}", s.people, t.max_people), s.people > t.max_people, "the most is 10 and the leader's CHA; guests eat, drink and sleep here too");
            let bought = |n: i32| if n > 0 { format!(" ({n} bought)") } else { String::new() };
            number("Food", format!("{}{}", t.food, bought(t.food_bought)), t.food < t.people, "below People: happiness -1 at the end of the day; above: foraged items, and maybe attention");
            number("Water", format!("{}{}", t.water, bought(t.water_bought)), t.water < t.people, "below People: happiness -1; every 2 above make a purified water. Crops drink 1 for every 3");
            number("Defense", t.defense.to_string(), t.defense < t.people, "below People: happiness -1");
            number("Beds", t.beds.to_string(), t.beds < t.people, "below People: happiness -1");
            number("Power", format!("{} of {}", t.power_used, t.power), !t.dark.is_empty(), "used, of what there is; what stands first gets it first");
            number("Happiness", s.happiness.to_string(), s.happiness < s.people, "below the number of settlers, one leaves each day");
            number("Income", s.income.to_string(), false, "the settlement's own: trade with it, or cash some out");
        });
        if let Some(days) = s.attack_in {
            ui.colored_label(WARN, format!("an attack is coming in {} (players don't see this)", plural(days, "day")));
        }
    }

    // --------------------------------------------------------------- work

    fn work_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, t: &Today, members: &[Member], perks: &[Perk], ask: &mut Option<Ask>) {
        if let Some(end) = &self.last {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(format!("day {} is over", s.day - 1)).strong());
                if end.lines.is_empty() {
                    ui.weak("nothing worth telling");
                }
                for l in &end.lines {
                    ui.label(l);
                }
                if end.attacked && ui.button(egui::RichText::new("set up the fight").strong()).on_hover_text("an encounter with the party and the settlement's turrets; add whoever attacks").clicked() {
                    *ask = Some(Ask::Attack);
                }
            });
        }
        if s.trader_today() {
            ui.colored_label(OK, "a trader from the caravan post is here today");
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHAT THE SETTLERS DO"));
            let free = t.hands - t.busy;
            let text = if free >= 0 { format!("{free} of {} free", t.hands) } else { format!("{} more than there are", -free) };
            if free < 0 {
                ui.colored_label(WARN, text);
            } else {
                ui.weak(text);
            }
            books::page_link(ui, 3, 38);
        });
        let steps = |ui: &mut egui::Ui, n: &mut i32| {
            if ui.add_enabled(*n > 0, egui::Button::new("-").small()).clicked() {
                *n -= 1;
            }
            ui.add(egui::DragValue::new(n).range(0..=99));
            if ui.small_button("+").clicked() {
                *n += 1;
            }
        };
        for a in ACTIONS.iter().filter(|a| !matches!(a.key, "build" | "caravan")) {
            if !s.offers(a.key) && s.job(a.key).is_none_or(|j| j.people == 0 && j.who.is_empty()) {
                continue;
            }
            ui.push_id(a.key, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut n = s.job(a.key).map(|j| j.people).unwrap_or(0);
                    let had = n;
                    steps(ui, &mut n);
                    if n != had {
                        s.job_mut(a.key).people = n;
                    }
                    ui.label(egui::RichText::new(a.name).strong());
                    ui.weak(a.what);
                });
            });
        }

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "WHAT THE CHARACTERS DO"));
        ui.weak("one action each a day, if they're here and willing");
        for m in members.iter().filter(|m| m.facts.is_some()) {
            ui.push_id(("who", &m.record.id), |ui| {
                ui.horizontal(|ui| self.character_ui(ui, s, &m.record.id, &m.record.name));
            });
        }
        if s.reputation >= 3 {
            egui::CollapsingHeader::new("odd jobs for friends of the settlement").id_salt("settle_tasks").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("one a day; you pick the skill, the difficulty and what it earns");
                    books::page_link(ui, 5, 40);
                });
                for (name, attribute, what) in TASKS {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{name} ({attribute})"));
                        ui.weak(what);
                    });
                }
            });
        }

        self.building_ui(ui, s, members, perks, ask);
        self.trade_ui(ui, s, t, ask);

        egui::CollapsingHeader::new("the last days").id_salt("settle_log").show(ui, |ui| {
            for l in &s.log {
                ui.label(egui::RichText::new(format!("day {}", l.day)).strong());
                ui.weak(if l.lines.is_empty() { "nothing worth telling".to_string() } else { l.lines.join("; ") });
            }
        });
    }

    /// What one character does today.
    fn character_ui(&self, ui: &mut egui::Ui, s: &mut Settlement, id: &str, name: &str) {
        let has = |who: &[String]| who.iter().any(|w| w == id);
        let project = |p: &Project| format!("build: {}", object(&p.object).map(|o| o.name.to_lowercase()).unwrap_or_default());
        let now = s
            .jobs
            .iter()
            .find(|j| has(&j.who))
            .and_then(|j| ACTIONS.iter().find(|a| a.key == j.action))
            .map(|a| a.name.to_lowercase())
            .or_else(|| s.projects.iter().find(|p| has(&p.who)).map(project));
        // None: nothing; an action; a project
        let mut to: Option<(Option<&'static str>, Option<usize>)> = None;
        egui::ComboBox::from_id_salt("does").selected_text(now.clone().unwrap_or_else(|| "-".into())).width(px(ui, 200.0)).show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), "nothing here").clicked() {
                to = Some((None, None));
            }
            for a in ACTIONS.iter().filter(|a| !matches!(a.key, "build" | "caravan") && s.offers(a.key)) {
                if ui.selectable_label(false, a.name.to_lowercase()).on_hover_text(a.what).clicked() {
                    to = Some((Some(a.key), None));
                }
            }
            for (i, p) in s.projects.iter().enumerate() {
                if ui.selectable_label(false, project(p)).clicked() {
                    to = Some((None, Some(i)));
                }
            }
        });
        ui.label(name);
        if let Some((action, project)) = to {
            for j in &mut s.jobs {
                j.who.retain(|w| w != id);
            }
            for p in &mut s.projects {
                p.who.retain(|w| w != id);
            }
            if let Some(a) = action {
                s.job_mut(a).who.push(id.to_string());
            }
            if let Some(p) = project.and_then(|i| s.projects.get_mut(i)) {
                p.who.push(id.to_string());
            }
        }
    }

    /// What this costs: materials for each kind.
    fn cost(&self, o: &Object) -> [u32; 3] {
        o.materials.map(|m| {
            let m = m * self.count.max(1) as u32;
            if self.half && m > 0 {
                (m / 2).max(1)
            } else {
                m
            }
        })
    }

    fn building_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, members: &[Member], perks: &[Perk], ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "BUILDING"));
        for (i, p) in s.projects.iter_mut().enumerate() {
            let Some(o) = object(&p.object) else { continue };
            ui.push_id(("project", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("x").on_hover_text("give it up; the materials stay used").clicked() {
                        *ask = Some(Ask::Drop(i));
                    }
                    ui.add(egui::DragValue::new(&mut p.people).range(0..=99));
                    ui.label("on");
                    let many = if p.count > 1 { format!(" x{}", p.count) } else { String::new() };
                    ui.label(egui::RichText::new(format!("{}{many}", o.name)).strong());
                    let work = p.people + p.who.len() as i32;
                    ui.weak(format!("{} of {}{}", p.done, plural(p.days, "day"), if work > 0 { format!(", {} to go", plural((p.days - p.done + work - 1) / work, "day")) } else { String::new() }));
                });
            });
        }
        // the picker doesn't wrap, so it starts the row
        let o = object(self.pick).unwrap_or(&OBJECTS[0]);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("settle_pick").selected_text(o.name).width(px(ui, 220.0)).height(px(ui, 420.0)).show_ui(ui, |ui| {
                for g in Group::ALL {
                    ui.weak(g.name());
                    for x in OBJECTS.iter().filter(|x| x.group == g) {
                        if ui.selectable_label(x.key == self.pick, x.name).clicked() {
                            self.pick = x.key;
                            self.label.clear();
                        }
                    }
                }
            });
            ui.add(egui::DragValue::new(&mut self.count).range(1..=50).prefix("x"));
            if o.key.starts_with("trading") {
                if !SPECIALTIES.contains(&self.label.as_str()) {
                    self.label = "general".into();
                }
                egui::ComboBox::from_id_salt("settle_kind").selected_text(specialty(&self.label)).show_ui(ui, |ui| {
                    for k in SPECIALTIES {
                        ui.selectable_value(&mut self.label, k.to_string(), specialty(k));
                    }
                });
            } else {
                ui.add(egui::TextEdit::singleline(&mut self.label).id_salt("settle_label").hint_text("which, where").desired_width(px(ui, 130.0)));
            }
            books::page_link(ui, 3, o.page);
        });
        let cost = self.cost(o);
        let mut needs: Vec<String> = Vec::new();
        let mut short = false;
        for (slot, name) in ["common", "uncommon", "rare"].iter().enumerate() {
            if cost[slot] > 0 {
                let have = self.material(slot as i64);
                short |= have < cost[slot];
                needs.push(format!("{} {name} (has {have})", cost[slot]));
            }
        }
        if !o.also.is_empty() {
            needs.push(o.also.to_string());
        }
        if o.caps > 0 {
            needs.push(format!("{} caps", o.caps));
        }
        ui.weak(format!("{}; {} of work", needs.join(", "), plural(Self::days(o, self.count), "day")));
        let effect = Self::effect(o);
        if !effect.is_empty() {
            ui.weak(effect);
        }
        let people: Vec<(Vec<(i64, i32)>, &fallout_core::SkillSet)> = members
            .iter()
            .filter_map(|m| Some((m.record.perks.iter().map(|(p, r)| (*p, *r as i32)).collect(), m.record.skill_ranks.as_ref()?)))
            .collect();
        let refs: Vec<(&[(i64, i32)], &fallout_core::SkillSet)> = people.iter().map(|(p, s)| (p.as_slice(), *s)).collect();
        let lacks = missing(o, &refs, |id| perks.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default());
        if !lacks.is_empty() {
            ui.colored_label(WARN, format!("nobody in the party has {}; a settler might", lacks.join(", ")));
        }
        ui.horizontal_wrapped(|ui| {
            if perk_rank(members, CONTRACTOR) > 0 {
                ui.checkbox(&mut self.half, "half the materials").on_hover_text("Contractor: happiness -2, unless it takes twice as long (set the days yourself)");
            } else {
                self.half = false;
            }
            let label = if short { "start building anyway" } else { "start building" };
            if ui.button(egui::RichText::new(label).strong()).on_hover_text("takes the materials from the stockpile, as far as they go").clicked() {
                *ask = Some(Ask::Build);
            }
        });
    }

    /// Crops go in on one day, however many.
    fn days(o: &Object, count: i32) -> i32 {
        if o.key == "crop" {
            1
        } else {
            o.days as i32 * count.max(1)
        }
    }

    /// "+4 beds, happiness -1; ..."
    fn effect(o: &Object) -> String {
        let mut out = Vec::new();
        for (n, name) in [(o.gives_rooms, "room"), (o.beds, "bed")] {
            if n > 0 {
                out.push(format!("+{}", plural(n, name)));
            }
        }
        for (n, name) in [(o.power, "Power"), (o.water, "Water"), (o.defense, "Defense")] {
            if n > 0 {
                out.push(format!("+{n} {name}"));
            }
        }
        if o.happiness != 0 {
            out.push(format!("happiness {:+}", o.happiness));
        }
        if o.income > 0 {
            out.push(format!("Income {} for every 5 people when minded", o.income));
        }
        if o.storage > 0 {
            out.push(format!("holds {} lbs", o.storage));
        }
        if o.uses_power > 0 {
            out.push(format!("uses {} Power", o.uses_power));
        }
        if o.takes_rooms > 0 {
            out.push("takes up a room".into());
        }
        if !o.note.is_empty() {
            out.push(o.note.into());
        }
        out.join(", ")
    }

    fn trade_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, t: &Today, ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "TRADE"));
            if s.food_store + s.water_store > 0 {
                ui.weak(format!("kept from trading: {} Food, {} Water", s.food_store, s.water_store));
            }
            books::page_link(ui, 3, 54);
        });
        for trip in &s.trips {
            ui.weak(format!("someone is out trading: back in {}", plural(trip.days, "day")));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("sell");
            let spare = |have: i32| (have - t.people).max(0);
            ui.add(egui::DragValue::new(&mut self.trade[0]).range(0..=t.food.max(0)).suffix(" Food")).on_hover_text(format!("{} more than they need", spare(t.food)));
            ui.add(egui::DragValue::new(&mut self.trade[1]).range(0..=t.water.max(0)).suffix(" Water")).on_hover_text(format!("{} more than they need", spare(t.water)));
            ui.label("and spend");
            ui.add(egui::DragValue::new(&mut self.trade[2]).range(0..=s.income.max(0)).suffix(" Income"));
            ui.label("on Food,");
            ui.add(egui::DragValue::new(&mut self.trade[3]).range(0..=s.income.max(0)).suffix(" Income"));
            ui.label("on Water");
        });
        ui.horizontal_wrapped(|ui| {
            if s.offers("caravan") {
                ui.checkbox(&mut self.away, "send someone out").on_hover_text("a trade caravan to a friendly settlement: they come back with 2 CD Income more");
                if self.away {
                    ui.add(egui::DragValue::new(&mut self.trade[4]).range(1..=60).suffix(" days"));
                }
            } else {
                self.away = false;
            }
            let any = self.trade[..4].iter().any(|n| *n > 0) || self.away;
            let afford = self.trade[2] + self.trade[3] <= s.income;
            if ui.add_enabled(any && afford, egui::Button::new(if self.away { "off they go" } else { "trade" })).on_hover_text("with a trader who's here").clicked() {
                *ask = Some(Ask::Trade);
            }
            if !afford {
                ui.colored_label(WARN, "not enough Income");
            }
        });
    }

    // -------------------------------------------------------------- place

    fn place_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, t: &Today, members: &[Member], ask: &mut Option<Ask>) {
        ui.add(egui::TextEdit::multiline(&mut s.about).id_salt("settle_about").hint_text("what it's like; players see this").desired_rows(2).desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut s.notes).id_salt("settle_notes").hint_text("your notes; players don't see these").desired_rows(2).desired_width(f32::INFINITY));

        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHAT'S THERE"));
            let rooms = format!("{} of {} used", t.rooms_used, plural(t.rooms, "room"));
            if t.rooms_used > t.rooms {
                ui.colored_label(WARN, rooms);
            } else {
                ui.weak(rooms);
            }
        });
        for g in Group::ALL {
            let mut first = true;
            for (i, b) in s.built.iter_mut().enumerate() {
                let Some(o) = object(&b.object).filter(|o| o.group == g) else { continue };
                if std::mem::take(&mut first) {
                    ui.weak(g.name());
                }
                ui.push_id(("built", i), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("x").on_hover_text("take one down, with the happiness it brought").clicked() {
                            *ask = Some(Ask::Remove(i));
                        }
                        let mut on = !b.off;
                        if ui.checkbox(&mut on, "").on_hover_text("working").changed() {
                            b.off = !on;
                        }
                        let many = if b.count > 1 { format!(" x{}", b.count) } else { String::new() };
                        let label = match b.label.as_str() {
                            "" => String::new(),
                            l if g == Group::Store => format!(" ({})", specialty(l)),
                            l => format!(" ({l})"),
                        };
                        ui.label(format!("{}{label}{many}", o.name)).on_hover_text(Self::effect(o));
                        if t.dark.contains(&i) {
                            ui.colored_label(WARN, "not enough power");
                        }
                        if g == Group::Store {
                            ui.checkbox(&mut b.office, "own office").on_hover_text("Income 1 higher; it needs an office built for it");
                            if ui.small_button("open its storefront").on_hover_text("adds a store of this kind and size to storefronts, to stock and trade with").clicked() {
                                *ask = Some(Ask::Storefront(i));
                            }
                        }
                    });
                });
            }
        }
        if s.built.is_empty() {
            ui.weak("nothing yet");
        }
        egui::CollapsingHeader::new("people, and what the place itself gives").id_salt("settle_more").show(ui, |ui| self.more_ui(ui, s, members));

        self.stockpile_ui(ui, t, members, ask);

        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "WHO LIVES THERE"));
            if ui.button("+ someone").clicked() {
                s.residents.push(Resident::default());
            }
        });
        let mut gone = None;
        for (i, r) in s.residents.iter_mut().enumerate() {
            ui.push_id(("resident", i), |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button("x").clicked() {
                        gone = Some(i);
                    }
                    ui.add(egui::TextEdit::singleline(&mut r.name).id_salt("name").hint_text("name").desired_width(px(ui, 130.0)));
                    let rest = ui.available_width();
                    ui.add(egui::TextEdit::singleline(&mut r.about).id_salt("about").hint_text("what players know of them").desired_width(rest));
                });
            });
        }
        if let Some(i) = gone {
            s.residents.remove(i);
        }
        self.standing_ui(ui, s, members, ask);
    }

    fn more_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, members: &[Member]) {
        ui.horizontal_wrapped(|ui| {
            ui.label("led by");
            ui.add(egui::TextEdit::singleline(&mut s.leader).id_salt("settle_leader").hint_text("name").desired_width(px(ui, 130.0)));
            ui.label("with CHA");
            ui.add(egui::DragValue::new(&mut s.leader_cha).range(1..=15));
            egui::ComboBox::from_id_salt("settle_lead").selected_text("a character").width(px(ui, 110.0)).show_ui(ui, |ui| {
                for m in members.iter().filter(|m| m.facts.is_some()) {
                    if ui.selectable_label(false, m.record.name.as_str()).clicked() {
                        s.leader = m.record.name.clone();
                        s.leader_cha = special(m, Attribute::Charisma) as i32;
                    }
                }
            });
        });
        let field = |ui: &mut egui::Ui, name: &str, n: &mut i32, low: i32, tip: &str| {
            ui.label(name).on_hover_text(tip);
            ui.add(egui::DragValue::new(n).range(low..=999)).on_hover_text(tip);
        };
        ui.horizontal_wrapped(|ui| {
            field(ui, "settlers", &mut s.people, 0, "robots don't count");
            field(ui, "guests", &mut s.guests, 0, "characters and companions staying here, without robots");
            if ui.small_button("the party's here").clicked() {
                s.guests = members.iter().filter(|m| m.facts.is_some()).count() as i32;
            }
            field(ui, "brahmin", &mut s.brahmin, 0, "each counts as a crop, and gives milk and fertilizer");
            field(ui, "happiness", &mut s.happiness, 1, "1 to 20");
            field(ui, "Income", &mut s.income, 0, "");
            field(ui, "more people", &mut s.more_people, 0, "on top of 10 and the leader's CHA");
        });
        s.happiness = s.happiness.clamp(1, 20);
        ui.horizontal_wrapped(|ui| {
            let e = &mut s.extra;
            for (name, n) in [("Food", &mut e.food), ("Water", &mut e.water), ("Power", &mut e.power), ("Defense", &mut e.defense), ("beds", &mut e.beds), ("rooms", &mut e.rooms), ("lbs", &mut e.storage)] {
                field(ui, name, n, -99, "from the place itself, or anything else not built here");
            }
        });
        ui.horizontal_wrapped(|ui| {
            field(ui, "crops with fertilizer", &mut s.fertilized, 0, "1 fertilizer for up to 6 crops doubles their Food");
            ui.checkbox(&mut s.mayors_office, "mayor's office").on_hover_text("one person gets two actions a day; it needs an office");
            ui.checkbox(&mut s.trade_office, "trade office").on_hover_text("re-roll up to 3 CD of a trade; it needs an office");
            ui.checkbox(&mut s.good_tools, "good tools").on_hover_text("one person tends 12 crops");
            ui.checkbox(&mut s.coveted, "coveted").on_hover_text("always roll for an attack");
        });
    }

    fn stockpile_ui(&mut self, ui: &mut egui::Ui, t: &Today, members: &[Member], ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "STOCKPILE"));
            let weight = self.weight();
            let text = format!("{weight} of {} lbs", t.storage);
            if weight > i64::from(t.storage) {
                ui.colored_label(WARN, text);
            } else {
                ui.weak(text);
            }
            let sum = |list: Vec<(String, u32, bool)>| list.iter().map(|x| x.1).sum::<u32>();
            if ui.add_enabled(sum(self.edible(2)) >= 2, egui::Button::new("eat 2: +1 Food")).on_hover_text("the cheapest first").clicked() {
                *ask = Some(Ask::Eat);
            }
            if self.fertilizer() > 0 && ui.button("fertilize 6 crops").on_hover_text("1 fertilizer: they give twice the Food").clicked() {
                *ask = Some(Ask::Fertilize);
            }
            if ui.add_enabled(sum(self.edible(3)) >= 2, egui::Button::new("drink 2: +1 Water")).on_hover_text("clean and cheap first; anything irradiated costs 1 happiness").clicked() {
                *ask = Some(Ask::Drink);
            }
        });
        ui.horizontal(|ui| {
            let name = self.with.as_ref().and_then(|id| members.iter().find(|m| m.record.id == *id)).map(|m| m.record.name.clone());
            egui::ComboBox::from_id_salt("settle_with").selected_text(name.unwrap_or_else(|| "move things with...".into())).width(px(ui, 200.0)).show_ui(ui, |ui| {
                for m in members.iter().filter(|m| m.facts.is_some()) {
                    if ui.selectable_label(self.with.as_ref() == Some(&m.record.id), m.record.name.as_str()).clicked() {
                        *ask = Some(Ask::With(m.record.id.clone()));
                    }
                }
            });
        });
        if self.stock.is_empty() {
            ui.weak("empty");
        }
        let mut moved = stock_rows(ui, &self.stock, true, &mut self.amounts, &self.goods, self.bag.is_some()).map(|m| (true, m));
        if let Some(bag) = &self.bag {
            let has = sellables(bag, &self.goods);
            egui::CollapsingHeader::new(format!("what {} has", bag.name)).id_salt("settle_bag").default_open(true).show(ui, |ui| {
                if let Some(m) = stock_rows(ui, &has, false, &mut self.amounts, &self.goods, true) {
                    moved = Some((false, m));
                }
            });
        }
        if let Some((out, (key, n))) = moved {
            *ask = Some(Ask::Move { out, key, n });
        }
        // anything the GM wants in it
        ui.horizontal_wrapped(|ui| {
            ui.weak("materials found elsewhere:");
            for (slot, name) in ["common", "uncommon", "rare"].iter().enumerate() {
                if ui.small_button(format!("+10 {name}")).clicked() {
                    *ask = Some(Ask::Move { out: false, key: format!("+{slot}"), n: 10 });
                }
            }
        });
    }

    fn standing_ui(&mut self, ui: &mut egui::Ui, s: &mut Settlement, members: &[Member], ask: &mut Option<Ask>) {
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "REPUTATION AND CAPS"));
        let rank = s.reputation.clamp(0, 5);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("settle_rank").selected_text(format!("{rank} {}", REPUTATION[rank as usize])).show_ui(ui, |ui| {
                for (i, r) in REPUTATION.iter().enumerate() {
                    ui.selectable_value(&mut s.reputation, i as i32, format!("{i} {r}"));
                }
            });
            books::page_link(ui, 3, 53);
            ui.label("influences: good");
            ui.add(egui::DragValue::new(&mut self.good).range(0..=9));
            ui.label("bad");
            ui.add(egui::DragValue::new(&mut self.bad).range(0..=9));
            if ui.button("reputation test").on_hover_text("at the end of a quest or a milestone: CHA + rank, 2d20 and one for each good influence, difficulty 1 and one more for each bad").clicked() {
                *ask = Some(Ask::Standing);
            }
        });
        if let Some(dice) = &self.standing {
            let cha = members.iter().map(|m| special(m, Attribute::Charisma)).max().unwrap_or(5);
            let successes = Settlement::reputation_successes(dice, (cha + i64::from(rank)) as u32, rank as u32);
            let change = Settlement::reputation_change(successes, self.good, self.bad);
            ui.horizontal_wrapped(|ui| {
                let list: Vec<String> = dice.iter().map(|d| d.to_string()).collect();
                ui.label(format!("{}: {} against difficulty {}", list.join(", "), format!("{successes} success{}", if successes == 1 { "" } else { "es" }), 1 + self.bad));
                match change {
                    0 => {
                        ui.weak("no change");
                    }
                    n => {
                        let to = (rank + n).clamp(0, 5);
                        if ui.button(format!("make it {to} {}", REPUTATION[to as usize])).clicked() {
                            *ask = Some(Ask::Rank(to));
                        }
                    }
                }
            });
        }
        if rank == 0 || s.income == 0 {
            return;
        }
        let who = self.with.as_ref().and_then(|id| members.iter().find(|m| m.record.id == *id));
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("cash out: CHA + Barter, difficulty {}", 6 - rank));
            books::page_link(ui, 3, 55);
            let Some(m) = who else {
                ui.weak("pick a character above");
                return;
            };
            for n in 2..=5 {
                ui.selectable_value(&mut self.dice, n, format!("{n}d20"));
            }
            if ui.button(format!("{} asks", m.record.name)).clicked() {
                *ask = Some(Ask::CashTest);
            }
        });
        let mut again = None;
        if let Some((test, dice)) = &self.cash {
            again = test_dice(ui, test, dice);
            let r = test.result(dice);
            if r.successes >= test.difficulty {
                ui.horizontal_wrapped(|ui| {
                    ui.label("AP to spend on more");
                    ui.add(egui::DragValue::new(&mut self.ap).range(0..=i64::from(s.income - 1).max(0)));
                    if ui.button(format!("cash out {} Income", 1 + self.ap)).on_hover_text(format!("1d20 caps each, {rank} at least")).clicked() {
                        *ask = Some(Ask::CashOut);
                    }
                });
            } else {
                ui.weak("they'd rather keep it");
            }
        }
        if let (Some(i), Some((_, dice))) = (again, &mut self.cash) {
            dice[i] = d20s(&mut self.rng, 1)[0];
        }
    }

    // ------------------------------------------------------------ answers

    fn open_one(&mut self, id: &str, runtime: &Runtime, db: &Db) {
        self.open = self.list.iter().find(|s| s.id == id).cloned();
        self.saved = self.open.clone();
        self.last = None;
        self.standing = None;
        self.cash = None;
        self.with = None;
        self.bag = None;
        self.trade = [0, 0, 0, 0, 3];
        match runtime.block_on(db.store(id)) {
            Ok(store) => self.stock = store.stock,
            Err(e) => self.say(false, format!("the stockpile can't be read: {e}")),
        }
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db, members: &[Member]) -> Option<Fight> {
        self.message = None;
        match ask {
            Ask::Open(id) => self.open_one(&id, runtime, db),
            Ask::Close => {
                if let Some(s) = self.open.take() {
                    self.store(&s, runtime, db);
                }
                self.saved = None;
            }
            Ask::Create => {
                let state = if self.start == 0 { Settlement::default() } else { (RUINS[self.start - 1].make)() };
                let name = match self.new_name.trim() {
                    "" if self.start > 0 => RUINS[self.start - 1].name,
                    "" => "new settlement",
                    n => n,
                };
                match runtime.block_on(db.create_settlement(&self.party_id, name, &state)) {
                    Ok(s) => {
                        let id = s.id.clone();
                        self.list.push(s);
                        self.new_name.clear();
                        self.open_one(&id, runtime, db);
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            Ask::Delete(id) => {
                self.confirm_delete = None;
                match runtime.block_on(db.delete_settlement(&id)) {
                    Ok(()) => self.list.retain(|s| s.id != id),
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            Ask::EndDay => {
                let organizer = perk_rank(members, COMMUNITY_ORGANIZER);
                let mut rng = self.rng.clone();
                let s = self.open.as_mut()?;
                let end = s.state.end_day(organizer, &mut rng);
                let mut new: Vec<Stock> = Vec::new();
                for (slot, n) in [(0, end.common), (1, end.uncommon)] {
                    new.push(Stock { kind: "materials".into(), item: Some(slot), quantity: n, ..Default::default() });
                }
                for _ in 0..end.forage {
                    for d in self.loot.outcome("core_foraging", &mut rng).drops {
                        new.push(Stock { kind: d.row.kind.clone(), item: d.row.item, label: d.row.label.clone(), quantity: d.quantity.max(1), ..Default::default() });
                    }
                }
                for (name, n) in [("Purified Water", end.purified_water), ("Brahmin Milk", end.milk)] {
                    if let Some(g) = self.goods.list.iter().find(|g| g.kind == "consumables" && g.name == name) {
                        new.push(Stock::of(g, n));
                    }
                }
                new.push(Stock { kind: "text".into(), label: FERTILIZER.into(), quantity: end.fertilizer, ..Default::default() });
                self.rng = rng;
                self.last = Some(end);
                self.restock(runtime, db, |stock| new.into_iter().filter(|n| n.quantity > 0).for_each(|n| add_stock(stock, n)));
            }
            Ask::Build => {
                let o = object(self.pick)?;
                let cost = self.cost(o);
                let s = self.open.as_mut()?;
                if self.half {
                    s.state.happiness = (s.state.happiness - 2).max(1);
                }
                s.state.projects.push(Project {
                    object: o.key.into(),
                    label: self.label.trim().to_string(),
                    count: self.count,
                    days: Self::days(o, self.count),
                    ..Default::default()
                });
                let fertilizer = if o.key == "garden_plot" { self.count as u32 } else { 0 };
                let mut crop = (o.key == "crop").then(|| (self.label.trim().to_lowercase(), self.count as u32));
                let goods = self.goods.clone();
                self.restock(runtime, db, |stock| {
                    for x in stock.iter_mut() {
                        if x.kind == "materials" {
                            let want = cost.get(x.item.unwrap_or(9) as usize).copied().unwrap_or(0);
                            x.quantity = x.quantity.saturating_sub(want);
                        } else if x.label == FERTILIZER {
                            x.quantity = x.quantity.saturating_sub(fertilizer);
                        } else if let Some((name, n)) = &mut crop {
                            if goods.stock_name(x).to_lowercase() == *name {
                                let used = x.quantity.min(*n);
                                x.quantity -= used;
                                *n -= used;
                            }
                        }
                    }
                });
                if o.caps > 0 {
                    self.say(true, format!("don't forget the {} caps it costs: someone has to pay them", o.caps * self.count as u32));
                }
                self.count = 1;
            }
            Ask::Drop(i) => {
                self.open.as_mut()?.state.projects.remove(i);
            }
            Ask::Remove(i) => self.open.as_mut()?.state.remove_built(i),
            Ask::Fertilize => {
                let s = &mut self.open.as_mut()?.state;
                s.fertilized = (s.fertilized + 6).min(s.count("crop").max(0));
                self.restock(runtime, db, |stock| {
                    if let Some(x) = stock.iter_mut().find(|x| x.label == FERTILIZER) {
                        x.quantity = x.quantity.saturating_sub(1);
                    }
                });
            }
            Ask::Eat | Ask::Drink => {
                let drink = matches!(ask, Ask::Drink);
                let mut left = 2;
                let mut take: HashMap<String, u32> = HashMap::new();
                let mut rads = false;
                for (key, n, bad) in self.edible(if drink { 3 } else { 2 }) {
                    let used = n.min(left);
                    if used > 0 {
                        left -= used;
                        rads |= bad;
                        take.insert(key, used);
                    }
                }
                if left > 0 {
                    return None;
                }
                let s = self.open.as_mut()?;
                if drink {
                    s.state.water_today += 1;
                    if rads {
                        s.state.happiness = (s.state.happiness - 1).max(1);
                    }
                } else {
                    s.state.food_today += 1;
                }
                self.restock(runtime, db, |stock| {
                    for x in stock.iter_mut() {
                        x.quantity -= take.get(&x.key()).copied().unwrap_or(0).min(x.quantity);
                    }
                });
                if rads {
                    self.say(false, "the water was irradiated: happiness -1");
                }
            }
            Ask::Trade => {
                let [food, water, for_food, for_water, days] = self.trade;
                let mut rng = self.rng.clone();
                let s = &mut self.open.as_mut()?.state;
                let text = if self.away {
                    // what goes along is gone from today
                    s.food_today -= food;
                    s.water_today -= water;
                    s.income -= for_food + for_water;
                    s.trips.push(Trip { days, food, water, for_food, for_water, who: String::new() });
                    format!("someone sets off, back in {}", plural(days, "day"))
                } else {
                    let got = s.sell(food, water, &mut rng);
                    let (f, w) = s.buy(for_food, for_water, &mut rng);
                    let mut parts = Vec::new();
                    if food + water > 0 {
                        parts.push(format!("{got} Income"));
                    }
                    if for_food > 0 {
                        parts.push(format!("{f} Food"));
                    }
                    if for_water > 0 {
                        parts.push(format!("{w} Water"));
                    }
                    format!("traded for {}", parts.join(", "))
                };
                self.rng = rng;
                self.trade = [0, 0, 0, 0, days];
                self.away = false;
                self.say(true, text);
            }
            Ask::With(id) => {
                self.bag = runtime.block_on(db.load_character(&id)).ok();
                self.with = Some(id);
                self.cash = None;
            }
            Ask::Move { out, key, n } => {
                if let Some(slot) = key.strip_prefix('+').and_then(|s| s.parse::<i64>().ok()) {
                    self.restock(runtime, db, |stock| add_stock(stock, Stock { kind: "materials".into(), item: Some(slot), quantity: n, ..Default::default() }));
                    return None;
                }
                let (id, who) = (self.open.as_ref()?.id.clone(), self.with.clone()?);
                let mut deal = Deal { store_id: id.clone(), character_id: who.clone(), ..Default::default() };
                if out { &mut deal.buy } else { &mut deal.sell }.push((key, n));
                match runtime.block_on(async {
                    db.trade(&deal, &self.goods).await?;
                    Ok::<_, DbError>((db.store(&id).await?, db.load_character(&who).await?))
                }) {
                    Ok((store, bag)) => {
                        // an open sheet and joined players read it again
                        fallout_net::mark_changed(&who);
                        self.stock = store.stock.into_iter().filter(|s| s.quantity > 0).collect();
                        self.bag = Some(bag);
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            Ask::Standing => self.standing = Some(d20s(&mut self.rng, 2 + self.good)),
            Ask::Rank(to) => {
                self.open.as_mut()?.state.reputation = to;
                self.standing = None;
                self.good = 0;
                self.bad = 0;
            }
            Ask::CashTest => {
                let m = self.with.as_ref().and_then(|id| members.iter().find(|m| m.record.id == *id))?;
                let ranks = m.record.skill_ranks.as_ref().map(|s| i64::from(s[Skill::Barter])).unwrap_or(0);
                let tagged = m.record.tags.iter().any(|(s, _)| *s == Skill::Barter);
                let test = Test {
                    target: (special(m, Attribute::Charisma) + ranks).max(0) as u32,
                    critical: if tagged { ranks.max(1) as u32 } else { 1 },
                    complication: 20,
                    difficulty: (6 - self.open.as_ref()?.state.reputation).max(1) as u32,
                };
                self.cash = Some((test, d20s(&mut self.rng, self.dice)));
                self.ap = 0;
            }
            Ask::CashOut => {
                let who = self.with.clone()?;
                let s = &mut self.open.as_mut()?.state;
                let n = (1 + self.ap as i32).min(s.income);
                let caps: i64 = d20s(&mut self.rng, n.max(0) as u32).iter().map(|d| i64::from((*d).max(s.reputation as u32))).sum();
                match runtime.block_on(db.give(&who, &[Gift::Caps(caps.max(0) as u32)])) {
                    Ok(()) => {
                        s.income -= n;
                        fallout_net::mark_changed(&who);
                        self.cash = None;
                        self.say(true, format!("{n} Income comes to {caps} caps"));
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            Ask::Attack => {
                let s = self.open.as_ref()?;
                let organizer = perk_rank(members, COMMUNITY_ORGANIZER);
                let turrets = [
                    ("mg_turret", "Machine Gun Turret Mk I"),
                    ("heavy_mg_turret", "Machine Gun Turret Mk V"),
                    ("laser_turret", "Laser Turret (Wall Mount)"),
                    ("heavy_laser_turret", "Machine Gun Turret Mk V"),
                    ("shotgun_turret", "Shotgun Turret"),
                ];
                let npcs = turrets
                    .iter()
                    .filter_map(|(key, name)| {
                        let n = s.state.count(key);
                        let npc = self.npcs.iter().find(|x| x.name == *name)?;
                        (n > 0).then(|| (npc.kind, npc.id.clone(), object(key).map(|o| o.name).unwrap_or(name).to_string(), i64::from(n)))
                    })
                    .collect();
                let t = s.state.today(organizer);
                return Some(Fight {
                    name: format!("attack on {}", s.name),
                    notes: format!("{} is under attack: Defense {}, {}, {}. The turrets are the settlement's (don't count their XP); add whoever attacks.", s.name, t.defense, plural(s.state.people, "settler"), plural(t.posts, "guard post")),
                    npcs,
                    into: None,
                    with_party: true,
                });
            }
            Ask::Storefront(i) => {
                let s = self.open.as_ref()?;
                let b = s.state.built.get(i)?;
                let size = match b.object.chars().last() {
                    Some('1') => StoreSize::Stand,
                    Some('2') => StoreSize::Shop,
                    _ => StoreSize::Emporium,
                };
                let kind = if b.object.starts_with("medical") { StoreKind::Medical } else { StoreKind::from_key(&b.label).unwrap_or(StoreKind::General) };
                let mut store = Store::new(&self.party_id, &format!("{}, {}", size.name(kind), s.name), kind, size);
                store.office = b.office;
                let (base, dice) = size.caps_dice(b.office);
                store.caps = i64::from(base) + i64::from(roll_quantity(&mut self.rng, &format!("{dice}d20")));
                match runtime.block_on(db.save_store(&store)) {
                    Ok(_) => self.say(true, format!("\"{}\" is in storefronts now, ready to stock", store.name)),
                    Err(e) => self.say(false, e.to_string()),
                }
            }
        }
        None
    }
}
