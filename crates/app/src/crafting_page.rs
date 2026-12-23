//! The crafting guide (3.5.0): every recipe by workbench, what it takes, and
//! for a chosen character whether they can make it. Crafting uses the
//! materials up and adds the result to what they have.

use std::collections::{BTreeMap, HashMap, HashSet};

use eframe::egui;
use fallout_core::mining::{most, ORES};
use fallout_core::crafting::{
    ammo_made, difficulty, have, rarities, repair_needs, super_duper, Ingredient, Knows, Need, Recipe, Station, SUPER_DUPER,
};
use fallout_core::dice_pool::{d20s, Test};
use fallout_core::{Attribute, CharacterRecord, Perk, Rng, Skill};
use fallout_db::{CharacterSummary, Db, DbError, Gift, ItemDetails, ItemNames, ModKind, StackKind, TraitRow};
use tokio::runtime::Runtime;

use crate::dice_window::{list, test_dice, verdict};
use crate::hints::hint;
use crate::options_panel::{situation, Who};
use crate::scale::px;
use crate::widgets::header;

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);
const MATERIALS: [&str; 3] = ["common materials", "uncommon materials", "rare materials"];
const PLACEHOLDER: &str = "which materials is a placeholder, the books don't say";
const RARITY: [&str; 3] = ["common", "uncommon", "rare"];

/// The character crafting, with the numbers their tests use.
struct Crafter {
    record: CharacterRecord,
    intelligence: i32,
    /// (rank, tag skill) for the skills recipes use.
    skills: HashMap<Skill, (i32, bool)>,
}

impl Crafter {
    fn rank(&self, skill: Skill) -> i32 {
        self.skills.get(&skill).map(|s| s.0).unwrap_or(0)
    }

    fn test(&self, skill: Skill, difficulty: u32) -> Test {
        let (rank, tagged) = self.skills.get(&skill).copied().unwrap_or_default();
        Test {
            target: (self.intelligence + rank).max(0) as u32,
            critical: if tagged { rank.max(1) as u32 } else { 1 },
            complication: 20,
            difficulty,
        }
    }

    fn perk(&self, id: i64) -> u32 {
        self.record.perks.iter().find(|(p, _)| *p == id).map(|(_, r)| *r).unwrap_or(0)
    }
}

/// How a recipe stands for the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nobody chosen.
    Guide,
    Ready,
    /// Known, but short of something.
    Short,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Station(Station),
    Repairs,
    /// Ore into materials (6.4.0).
    Smelting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Known,
    Ready,
}

pub struct CraftingPage {
    loaded: bool,
    recipes: Vec<Recipe>,
    names: ItemNames,
    details: ItemDetails,
    perks: Vec<Perk>,
    traits: HashMap<i64, TraitRow>,
    /// The weapons or apparel each mod goes on, by name.
    weapon_fits: HashMap<i64, Vec<i64>>,
    apparel_fits: HashMap<i64, Vec<i64>>,
    /// Read again each time the page opens.
    characters: Option<Vec<CharacterSummary>>,
    who: Option<Crafter>,
    /// `fallout_net::generation()` when `who` was read.
    generation: u64,
    shown: Shown,
    filter: Filter,
    search: String,
    /// The guide shows specific junk (a character's party decides otherwise).
    specific: bool,
    /// The workbench repairs are at: with specific junk it says which materials.
    repair_at: Station,
    /// Make things without the perk or the recipe.
    anyway: bool,
    chosen: Option<i64>,
    /// The item a mod is made for.
    target: Option<i64>,
    /// How much of each ore to smelt.
    ore: HashMap<i64, u32>,
    /// Ingredients the app doesn't track that they say they have.
    waived: HashSet<String>,
    dice_count: u32,
    dice: Vec<u32>,
    rng: Rng,
    message: Option<(bool, String)>,
    log: Vec<String>,
    error: Option<String>,
}

impl Default for CraftingPage {
    fn default() -> Self {
        CraftingPage {
            loaded: false,
            recipes: Vec::new(),
            names: ItemNames::default(),
            details: ItemDetails::default(),
            perks: Vec::new(),
            traits: HashMap::new(),
            weapon_fits: HashMap::new(),
            apparel_fits: HashMap::new(),
            characters: None,
            who: None,
            generation: 0,
            shown: Shown::Station(Station::Armor),
            filter: Filter::All,
            search: String::new(),
            specific: false,
            repair_at: Station::Weapons,
            ore: HashMap::new(),
            anyway: false,
            chosen: None,
            target: None,
            waived: HashSet::new(),
            dice_count: 2,
            dice: Vec::new(),
            rng: Rng::from_time(),
            message: None,
            log: Vec::new(),
            error: None,
        }
    }
}

enum Ask {
    Who(Option<String>),
    Choose(i64),
    Found(i64, bool),
    Finish(bool),
    Repair(u32),
    /// The test passed with this many AP, or failed.
    Smelt(bool),
}

/// "1 h 30 min"
fn time(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Which items each mod fits, sorted by name.
pub(crate) fn fits(slots: &HashMap<i64, Vec<fallout_core::SlotOptions>>, names: &HashMap<i64, String>) -> HashMap<i64, Vec<i64>> {
    let mut out: HashMap<i64, BTreeMap<(String, i64), i64>> = HashMap::new();
    for (item, slots) in slots {
        for m in slots.iter().flat_map(|s| &s.mods) {
            let name = names.get(item).cloned().unwrap_or_default();
            out.entry(*m).or_default().insert((name, *item), *item);
        }
    }
    out.into_iter().map(|(m, items)| (m, items.into_values().collect())).collect()
}

impl CraftingPage {
    /// Another database: read it again.
    pub fn forget(&mut self) {
        *self = CraftingPage::default();
    }

    /// Opened from a character's sheet.
    pub fn open_for(&mut self, runtime: &Runtime, db: &Db, id: &str) {
        self.load(runtime, db);
        self.choose_character(runtime, db, Some(id));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let read = runtime.block_on(async {
            Ok::<_, DbError>((
                db.load_recipes().await?,
                db.load_item_names().await?,
                db.load_item_details().await?,
                db.load_perks().await?,
                db.load_traits().await?,
            ))
        });
        match read {
            Ok((recipes, names, details, perks, traits)) => {
                self.weapon_fits = fits(&details.weapon_mod_slots, &names.weapons);
                self.apparel_fits = fits(&details.apparel_mod_slots, &names.apparel);
                self.recipes = recipes;
                self.names = names;
                self.details = details;
                self.perks = perks;
                self.traits = traits.into_iter().map(|t| (t.id, t)).collect();
            }
            Err(e) => self.error = Some(format!("could not read the recipes: {e}")),
        }
    }

    fn choose_character(&mut self, runtime: &Runtime, db: &Db, id: Option<&str>) {
        self.dice.clear();
        self.message = None;
        self.waived.clear();
        self.who = None;
        if let Some(id) = id {
            self.read_character(runtime, db, id);
        }
        self.pick_target();
    }

    fn read_character(&mut self, runtime: &Runtime, db: &Db, id: &str) {
        self.generation = fallout_net::generation();
        self.who = match runtime.block_on(db.load_character(id)) {
            Ok(record) => self.crafter(record),
            Err(e) => {
                self.message = Some((false, e.to_string()));
                None
            }
        };
    }

    fn crafter(&self, record: CharacterRecord) -> Option<Crafter> {
        let facts = record.facts(|id| self.perks.iter().find(|p| p.id == id).map(|p| p.name.clone()))?;
        let plan = record.plan()?;
        let s = situation(&Who {
            record: &record,
            facts: &facts,
            plan: &plan,
            perks: &self.perks,
            traits: &self.traits,
            details: &self.details,
            names: &self.names,
            party_ap: None,
            dying: false,
            in_combat: false,
        });
        let skills = Skill::ALL.into_iter().map(|k| (k, (s.trained(k).rank, s.trained(k).tagged))).collect();
        Some(Crafter { intelligence: s.special[Attribute::Intelligence], skills, record })
    }

    fn recipe(&self) -> Option<&Recipe> {
        self.chosen.and_then(|id| self.recipes.iter().find(|r| r.id == id))
    }

    /// What a mod recipe can be made for, what they own first.
    fn targets(&self, r: &Recipe) -> (Vec<i64>, usize) {
        let (fits, owned): (_, Vec<i64>) = match r.kind.as_str() {
            "weapon_mods" => (&self.weapon_fits, self.who.iter().flat_map(|w| &w.record.weapons).map(|w| w.weapon_id).collect()),
            "apparel_mods" => (&self.apparel_fits, self.who.iter().flat_map(|w| &w.record.apparel).map(|a| a.apparel_id).collect()),
            _ => return (Vec::new(), 0),
        };
        let mut items = fits.get(&r.item).cloned().unwrap_or_default();
        items.retain(|i| r.fits.is_none_or(|only| only == *i));
        items.sort_by_key(|i| !owned.contains(i));
        let mine = items.iter().filter(|i| owned.contains(i)).count();
        (items, mine)
    }

    fn pick_target(&mut self) {
        let items = self.recipe().map(|r| self.targets(r).0).unwrap_or_default();
        if !self.target.is_some_and(|t| items.contains(&t)) || self.who.is_some() {
            self.target = items.first().copied();
        }
    }

    fn target_name(&self, r: &Recipe, id: i64) -> String {
        let names = if r.kind == "weapon_mods" { &self.names.weapons } else { &self.names.apparel };
        names.get(&id).cloned().unwrap_or_else(|| format!("item {id}"))
    }

    /// For a power armor chest piece or a robot's body.
    fn torso(&self, r: &Recipe) -> bool {
        match r.kind.as_str() {
            "apparel_mods" => self.target.and_then(|t| self.names.apparel.get(&t)).is_some_and(|n| n.ends_with("Torso")),
            "apparel" => r.name.ends_with("Body"),
            _ => false,
        }
    }

    fn need_name(&self, need: &Need) -> String {
        match need {
            Need::Material(slot) => MATERIALS[*slot].to_string(),
            Need::Specific(m) => m.name().to_string(),
            Need::Consumable(id) => self.names.consumables.get(id).cloned().unwrap_or_default(),
            Need::Ammo(id) => self.names.ammo.get(id).cloned().unwrap_or_default(),
            Need::Gear(id) => self.names.gear.get(id).cloned().unwrap_or_default(),
            Need::Named(name) => name.clone(),
        }
    }

    /// Materials by name rather than by rarity.
    fn by_name(&self) -> bool {
        self.who.as_ref().map(|w| w.record.specific_junk).unwrap_or(self.specific)
    }

    fn perk_name(&self, (id, rank): (i64, u32)) -> String {
        match self.perks.iter().find(|p| p.id == id) {
            Some(p) if p.ranks > 1 => format!("{} {rank}", p.name),
            Some(p) => p.name.clone(),
            None => format!("perk {id}"),
        }
    }

    /// What they're missing, leaving out what they say they have.
    fn short(&self, w: &Crafter, needs: &[Ingredient]) -> Vec<Ingredient> {
        needs
            .iter()
            .filter(|i| !matches!(&i.need, Need::Named(n) if self.waived.contains(n)))
            .filter_map(|i| {
                let has = have(&w.record, &i.need);
                (has < i.quantity).then(|| Ingredient { need: i.need.clone(), quantity: i.quantity - has })
            })
            .collect()
    }

    fn state(&self, r: &Recipe) -> State {
        let Some(w) = &self.who else { return State::Guide };
        if r.knows(&w.record) != Knows::Yes && !self.anyway {
            State::Unknown
        } else if self.short(w, &r.needs(self.chosen == Some(r.id) && self.torso(r), self.by_name())).is_empty() {
            State::Ready
        } else {
            State::Short
        }
    }

    fn matches(&self, r: &Recipe, search: &str) -> bool {
        let has = |s: &str| s.to_lowercase().contains(search);
        has(&r.name)
            || has(&r.category)
            || r.ingredients.iter().any(|i| !matches!(i.need, Need::Material(_)) && has(&self.need_name(&i.need)))
            || (self.by_name() && r.needs(false, true).iter().any(|i| matches!(i.need, Need::Specific(_)) && has(&self.need_name(&i.need))))
            || r.perks.iter().any(|p| has(&self.perk_name(*p)))
    }

    /// Returns false to go back. `back` is where that leads.
    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, back: &str) -> bool {
        self.load(runtime, db);
        if self.characters.is_none() {
            let mut list = runtime.block_on(db.list_characters()).unwrap_or_default();
            list.retain(|c| c.accepted);
            list.sort_by_key(|c| (c.party.to_lowercase(), c.name.to_lowercase()));
            self.characters = Some(list);
            // they may have changed on their sheet
            if let Some(id) = self.who.as_ref().map(|w| w.record.id.clone()) {
                self.read_character(runtime, db, &id);
            }
        }
        // or somewhere else in a hosted game
        if let Some(id) = self.who.as_ref().map(|w| w.record.id.clone()) {
            if fallout_net::changed_after(&id, self.generation) {
                self.read_character(runtime, db, &id);
            }
        }
        let mut stay = true;
        let mut ask: Option<Ask> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, format!("< {back}"))).clicked() {
                stay = false;
                self.characters = None;
            }
            ui.heading("crafting");
            ui.label("for");
            self.character_ui(ui, &mut ask);
            ui.label("find");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id_salt("craft_search")
                    .hint_text("a recipe, ingredient or perk")
                    .desired_width(px(ui, 240.0)),
            );
            if ui.add_enabled(!self.search.is_empty(), egui::Button::new("clear")).clicked() {
                self.search.clear();
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.horizontal_wrapped(|ui| {
            for s in Station::ALL {
                if ui.selectable_label(self.shown == Shown::Station(s), s.name()).clicked() {
                    // the dice of a smelting test aren't a recipe's
                    if self.shown == Shown::Smelting {
                        self.dice.clear();
                    }
                    self.shown = Shown::Station(s);
                    self.search.clear();
                }
            }
            if ui.selectable_label(self.shown == Shown::Repairs, "repairs").clicked() {
                self.shown = Shown::Repairs;
                self.search.clear();
            }
            if ui.selectable_label(self.shown == Shown::Smelting, "smelting").on_hover_text("ore into materials, at a chemistry station").clicked() {
                self.shown = Shown::Smelting;
                self.search.clear();
                self.dice.clear();
            }
        });
        if let Some(w) = &self.who {
            ui.horizontal_wrapped(|ui| {
                ui.weak("show");
                for (f, label) in [(Filter::All, "all"), (Filter::Known, "known"), (Filter::Ready, "can make now")] {
                    ui.selectable_value(&mut self.filter, f, label);
                }
                ui.checkbox(&mut self.anyway, "ignore perks and unfound recipes");
                ui.separator();
                let j = w.record.junk;
                let totals = ui.label(format!("materials: {} common, {} uncommon, {} rare", j[0], j[1], j[2]));
                if w.record.specific_junk && !w.record.materials.is_empty() {
                    totals.on_hover_text(fallout_core::junk::text(&w.record.materials));
                }
                if let Some(text) = crate::junk_ui::generic_text(&w.record).filter(|_| w.record.specific_junk) {
                    ui.colored_label(WARN, format!("({text} generic)")).on_hover_text("can't be used until it's said what it is, on their sheet or the campaign page");
                }
            });
        }
        if self.who.is_none() {
            ui.checkbox(&mut self.specific, "show specific junk").on_hover_text("materials by name, as a party with specific junk needs them");
        }
        ui.separator();
        let search = self.search.trim().to_lowercase();
        let height = ui.available_height();
        let full = ui.available_width();
        let side = px(ui, 460.0);
        if self.shown == Shown::Repairs && search.is_empty() {
            egui::ScrollArea::vertical().id_salt("craft_repairs").auto_shrink([false, false]).show(ui, |ui| self.repairs_ui(ui, &mut ask));
        } else if self.shown == Shown::Smelting && search.is_empty() {
            egui::ScrollArea::vertical().id_salt("craft_smelting").auto_shrink([false, false]).show(ui, |ui| self.smelting_ui(ui, &mut ask));
        } else if full - side >= px(ui, 420.0) {
            ui.horizontal_top(|ui| {
                let w = full - side - px(ui, 20.0);
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_size(egui::vec2(w, height));
                    ui.set_max_width(w);
                    self.list_ui(ui, &search, height, &mut ask);
                });
                ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(w, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_max_width(w);
                    egui::ScrollArea::vertical().id_salt("craft_detail").auto_shrink([false, false]).show(ui, |ui| self.detail_ui(ui, &mut ask));
                });
            });
        } else {
            // narrow: the chosen recipe above the list
            if self.chosen.is_some() {
                egui::ScrollArea::vertical()
                    .id_salt("craft_detail")
                    .max_height(height * 0.6)
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.detail_ui(ui, &mut ask));
                ui.separator();
            }
            let left = ui.available_height();
            self.list_ui(ui, &search, left, &mut ask);
        }
        if let Some(ask) = ask {
            self.answer(ask, runtime, db);
        }
        stay
    }

    fn character_ui(&self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        let label = |c: &CharacterSummary| if c.party.is_empty() { c.name.clone() } else { format!("{} ({})", c.name, c.party) };
        let all = self.characters.as_deref().unwrap_or_default();
        let id = self.who.as_ref().map(|w| w.record.id.as_str());
        let current = all.iter().find(|c| Some(c.id.as_str()) == id).map(label).unwrap_or_else(|| "nobody (guide only)".into());
        crate::widgets::wrap_combo(ui, 240.0);
        egui::ComboBox::from_id_salt("craft_who").selected_text(current).width(px(ui, 240.0)).show_ui(ui, |ui| {
            if ui.selectable_label(id.is_none(), "nobody (guide only)").clicked() {
                *ask = Some(Ask::Who(None));
            }
            for c in all {
                if ui.selectable_label(Some(c.id.as_str()) == id, label(c)).clicked() {
                    *ask = Some(Ask::Who(Some(c.id.clone())));
                }
            }
        });
    }

    fn list_ui(&self, ui: &mut egui::Ui, search: &str, height: f32, ask: &mut Option<Ask>) {
        // a search looks at every workbench
        let shown: Vec<(&Recipe, State)> = self
            .recipes
            .iter()
            .filter(|r| if search.is_empty() { self.shown == Shown::Station(r.station) } else { self.matches(r, search) })
            .map(|r| (r, self.state(r)))
            .filter(|(_, s)| match self.filter {
                Filter::All => true,
                _ if *s == State::Guide => true,
                Filter::Known => *s != State::Unknown,
                Filter::Ready => *s == State::Ready,
            })
            .collect();
        egui::ScrollArea::vertical().id_salt("craft_list").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            if shown.is_empty() {
                ui.label(if search.is_empty() { "nothing here for them yet" } else { "nothing matches that" });
            }
            // the books' tables are spread out: one heading for each group
            let mut groups: Vec<(Station, &str)> = Vec::new();
            for (r, _) in &shown {
                if !groups.contains(&(r.station, r.category.as_str())) {
                    groups.push((r.station, r.category.as_str()));
                }
            }
            for (station, group) in groups {
                ui.add_space(px(ui, 4.0));
                ui.horizontal(|ui| {
                    ui.label(header(ui, &group.to_uppercase()));
                    if !search.is_empty() {
                        ui.weak(station.name());
                    }
                });
                for (r, state) in shown.iter().filter(|(r, _)| r.station == station && r.category == group) {
                    self.row_ui(ui, r, *state, ask);
                }
            }
            let missing = matches!(self.shown, Shown::Station(Station::Weapons | Station::Armor)) && search.is_empty() && self.filter == Filter::All;
            if missing {
                ui.add_space(px(ui, 8.0));
                ui.weak("Some mods have no recipe in any book (most from Settler's Guide and Winter of Atom), so they aren't listed.");
            }
        });
    }

    fn row_ui(&self, ui: &mut egui::Ui, r: &Recipe, state: State, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            let v = ui.visuals();
            let color = match state {
                State::Ready => OK,
                State::Unknown => v.weak_text_color(),
                _ => v.text_color(),
            };
            let on = self.chosen == Some(r.id);
            let mut text = egui::RichText::new(&r.name);
            if !on {
                text = text.color(color);
            }
            if ui.selectable_label(on, text).clicked() {
                *ask = Some(Ask::Choose(r.id));
            }
            let mut about: Vec<String> = Vec::new();
            match &self.who {
                None => {
                    about.push(format!("complexity {}", r.complexity));
                    if r.rarity == 2 && !r.taught {
                        about.push("rare".into());
                    }
                    about.extend(r.perks.iter().map(|p| self.perk_name(*p)));
                }
                Some(w) => match r.knows(&w.record) {
                    Knows::NotFound if !self.anyway => about.push("rare: not found yet".into()),
                    Knows::Perks(p) if !self.anyway => {
                        about.push(format!("needs {}", p.iter().map(|p| self.perk_name(*p)).collect::<Vec<_>>().join(", ")))
                    }
                    _ => {
                        about.push(format!("difficulty {}", difficulty(r.complexity, w.rank(r.skill))));
                        if state == State::Short {
                            let short = self.short(w, &r.needs(false, self.by_name()));
                            about.push(format!("short {}", self.list_needs(&short)));
                        }
                    }
                },
            }
            ui.weak(about.join(", "));
            if state == State::Ready {
                ui.colored_label(OK, "can make now");
            }
        });
    }

    fn list_needs(&self, needs: &[Ingredient]) -> String {
        needs
            .iter()
            .map(|i| match i.need {
                Need::Material(slot) => format!("{} {}", i.quantity, RARITY[slot]),
                _ => format!("{} {}", i.quantity, self.need_name(&i.need)),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn detail_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        let Some(r) = self.recipe().cloned() else {
            ui.weak("choose a recipe");
            return;
        };
        let torso = self.torso(&r);
        let needs = r.needs(torso, self.by_name());
        ui.horizontal_wrapped(|ui| {
            ui.heading(&r.name);
            if let Some((book, page)) = r.source {
                crate::books::page_link(ui, book, page);
            }
        });
        ui.label(format!("{}, complexity {}, INT + {}", r.station.name(), r.complexity, r.skill.name()));
        ui.horizontal_wrapped(|ui| {
            hint(ui.label(format!("{} recipe", RARITY[r.rarity.min(2) as usize])), &["recipes"]);
            for p in &r.perks {
                let has = self.who.as_ref().map(|w| w.perk(p.0) >= p.1);
                let color = match has {
                    Some(true) => OK,
                    Some(false) => WARN,
                    None => ui.visuals().text_color(),
                };
                ui.colored_label(color, self.perk_name(*p));
            }
        });
        let does = match r.kind.as_str() {
            "weapon_mods" => crate::mods_window::weapon_mod_summary(&self.details, r.item),
            "apparel_mods" => self.details.apparel_mods.get(&r.item).map(crate::mods_window::apparel_mod_summary).unwrap_or_default(),
            _ => String::new(),
        };
        if !does.is_empty() {
            ui.weak(does);
        }
        if !r.note.is_empty() {
            ui.weak(&r.note);
        }
        if r.is_ammosmith() {
            ui.weak("Makes one round. Rank 3 rolls (6 less the rarity) CD: +1 for each hit, doubled for each Effect.");
        }
        if let Some(w) = &self.who {
            if r.rarity == 2 && !r.taught {
                let mut found = w.record.recipes.contains(&r.id);
                if ui.checkbox(&mut found, format!("{} has found or been taught this recipe", w.record.name)).changed() {
                    *ask = Some(Ask::Found(r.id, found));
                }
            }
        }
        // which weapon or piece of apparel
        let (items, owned) = self.targets(&r);
        if !items.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("made for");
                let current = self.target.map(|t| self.target_name(&r, t)).unwrap_or_default();
                crate::widgets::wrap_combo(ui, 240.0);
                egui::ComboBox::from_id_salt("craft_target").selected_text(current).width(px(ui, 240.0)).show_ui(ui, |ui| {
                    for (i, item) in items.iter().enumerate() {
                        if i == owned && owned > 0 {
                            ui.separator();
                        }
                        let on = self.target == Some(*item);
                        if ui.selectable_label(on, self.target_name(&r, *item)).clicked() && !on {
                            self.target = Some(*item);
                            self.dice.clear();
                        }
                    }
                });
                if self.who.is_some() && owned == 0 {
                    ui.weak("they have nothing it fits");
                }
            });
        }
        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, "TAKES"));
        for i in &needs {
            ui.horizontal_wrapped(|ui| {
                let name = self.need_name(&i.need);
                let Some(w) = &self.who else {
                    ui.label(format!("{} {name}", i.quantity));
                    return;
                };
                let has = have(&w.record, &i.need);
                let enough = has >= i.quantity || self.waived.contains(&name);
                ui.colored_label(if enough { OK } else { WARN }, format!("{} {name}", i.quantity));
                ui.weak(format!("has {has}"));
                if matches!(i.need, Need::Named(_)) && has < i.quantity {
                    let mut got = self.waived.contains(&name);
                    if ui.checkbox(&mut got, "they have it").on_hover_text("the app has no such item: it looks for the name in misc").changed() {
                        if got {
                            self.waived.insert(name);
                        } else {
                            self.waived.remove(&name);
                        }
                    }
                }
            });
        }
        if self.by_name() {
            // what the book asks for, to compare
            let book: Vec<String> = rarities(&r.needs(torso, false)).iter().zip(RARITY).filter(|(n, _)| **n > 0).map(|(n, r)| format!("{n} {r}")).collect();
            if !book.is_empty() {
                let note = if r.specific.is_empty() { format!(": {PLACEHOLDER}") } else { String::new() };
                ui.weak(format!("in the book {}{note}", book.join(", ")));
            }
        }
        if torso && r.ingredients.is_empty() && matches!(r.station, Station::PowerArmor | Station::Robot) {
            ui.weak("one more uncommon for the chest or main body");
        }
        ui.add_space(px(ui, 6.0));
        let (minutes, extra) = r.station.minutes();
        match &self.who {
            None => {
                hint(ui.label(format!("test: INT + {}, difficulty {} less the skill's rank", r.skill.name(), r.complexity)), &["crafting"]);
                ui.label(format!("takes {}", time(minutes)));
            }
            Some(w) => {
                let d = difficulty(r.complexity, w.rank(r.skill));
                let test = w.test(r.skill, d);
                let state = self.state(&r);
                hint(
                    ui.label(format!("test: INT + {}, TN {}, critical up to {}, difficulty {d}", r.skill.name(), test.target, test.critical)),
                    &["crafting"],
                );
                ui.weak(format!("takes {}; 2 AP halves it, each complication adds {}", time(minutes), time(extra)));
                match state {
                    State::Unknown => {
                        let why = match r.knows(&w.record) {
                            Knows::Perks(p) => format!("needs {}", p.iter().map(|p| self.perk_name(*p)).collect::<Vec<_>>().join(", ")),
                            _ => "they haven't found this recipe".to_string(),
                        };
                        ui.colored_label(WARN, why);
                    }
                    State::Short => {
                        ui.colored_label(WARN, format!("short {}", self.list_needs(&self.short(w, &needs))));
                    }
                    _ => {}
                }
                ui.add_space(px(ui, 4.0));
                self.test_ui(ui, &r, test, state == State::Ready, ask);
            }
        }
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text);
        }
        if matches!(r.kind.as_str(), "weapon_mods" | "apparel_mods") {
            hint(ui.weak("Fitting a mod is a test of its own: put it on with M on the sheet."), &["install_mod"]);
        }
        if !self.log.is_empty() {
            ui.add_space(px(ui, 8.0));
            ui.label(header(ui, "MADE"));
            for line in &self.log {
                ui.weak(line);
            }
        }
    }

    fn test_ui(&mut self, ui: &mut egui::Ui, r: &Recipe, test: Test, ready: bool, ask: &mut Option<Ask>) {
        let failed = if r.station.wastes_on_failure() { "failed: ingredients lost" } else { "failed: nothing used" };
        if test.difficulty == 0 {
            if ui.add_enabled(ready, egui::Button::new("make it")).on_hover_text("difficulty 0: no roll needed").clicked() {
                *ask = Some(Ask::Finish(true));
            }
            ui.weak("difficulty 0: no roll needed, unless they want the AP");
        }
        ui.horizontal_wrapped(|ui| {
            for n in 1..=5 {
                if ui.selectable_label(self.dice_count == n, format!("{n}d20")).clicked() {
                    self.dice_count = n;
                }
            }
            if ui.add_enabled(ready, egui::Button::new("roll")).clicked() {
                self.dice = d20s(&mut self.rng, self.dice_count);
                self.message = None;
            }
        });
        if !self.dice.is_empty() {
            if let Some(i) = test_dice(ui, &test, &self.dice) {
                self.dice[i] = d20s(&mut self.rng, 1)[0];
            }
            ui.strong(verdict(&test, &self.dice));
            let passed = test.result(&self.dice).passed;
            if ui.add_enabled(ready, egui::Button::new(if passed { "make it" } else { failed })).clicked() {
                *ask = Some(Ask::Finish(passed));
            }
        } else if test.difficulty > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label("or rolled at the table:");
                if ui.add_enabled(ready, egui::Button::new("passed")).clicked() {
                    *ask = Some(Ask::Finish(true));
                }
                if ui.add_enabled(ready, egui::Button::new(failed)).clicked() {
                    *ask = Some(Ask::Finish(false));
                }
            });
        }
    }

    /// What making this adds to the character, and how it reads.
    fn result(&self, r: &Recipe, amount: u32) -> Option<(Vec<Gift>, String)> {
        let for_item = self.target;
        let mut name = r.name.clone();
        let gifts = match r.kind.as_str() {
            "weapon_mods" | "apparel_mods" => {
                let kind = if r.kind == "weapon_mods" { ModKind::Weapon } else { ModKind::Apparel };
                name = format!("{name} (for {})", self.target_name(r, for_item?));
                vec![Gift::Mod { kind, id: r.item, for_item: for_item? }]
            }
            "consumables" => vec![Gift::Stack(StackKind::Consumable, r.item, amount)],
            "ammo" => vec![Gift::Stack(StackKind::Ammo, r.item, amount)],
            "weapons" => crate::loot_page::weapon_gifts(&self.details, &self.names, r.item, amount, &[]),
            "apparel" => vec![Gift::Apparel(r.item)],
            "robot_modules" => vec![Gift::Module(r.item)],
            _ => vec![Gift::Misc(r.name.clone())],
        };
        if amount != 1 {
            name = format!("{amount} {name}");
        }
        Some((gifts, name))
    }

    fn finish(&mut self, passed: bool, runtime: &Runtime, db: &Db) {
        let Some(r) = self.recipe().cloned() else { return };
        let Some(w) = &self.who else { return };
        let (id, who) = (w.record.id.clone(), w.record.name.clone());
        let needs = r.needs(self.torso(&r), self.by_name());
        let result = w.test(r.skill, difficulty(r.complexity, w.rank(r.skill))).result(&self.dice);
        let (smith, duper) = (w.perk(fallout_core::crafting::AMMOSMITH), w.perk(SUPER_DUPER));
        // what they only said they have isn't taken
        let mut spend: Vec<Ingredient> =
            needs.iter().filter(|i| !matches!(&i.need, Need::Named(n) if self.waived.contains(n))).cloned().collect();
        let mut text;
        let mut gifts = Vec::new();
        if passed {
            let amount = if r.is_ammosmith() { ammo_made(&mut self.rng, smith, r.complexity) } else { 1 };
            let Some((made, name)) = self.result(&r, amount) else {
                self.message = Some((false, "choose what it is for first".into()));
                return;
            };
            gifts = made;
            text = format!("{who} made {name}");
            let back = super_duper(&mut self.rng, duper, &needs);
            if !back.is_empty() {
                gifts.extend(back.iter().filter_map(|i| match i.need {
                    Need::Material(slot) => Some(Gift::Junk(slot, i.quantity)),
                    Need::Specific(m) => Some(Gift::Material(m, i.quantity)),
                    _ => None,
                }));
                text.push_str(&format!("; Super Duper gives back {}", self.list_needs(&back)));
            }
        } else if r.station.wastes_on_failure() {
            text = format!("{who} failed to make {}: the ingredients are gone", r.name);
        } else {
            spend.clear();
            text = format!("{who} failed to make {}: nothing used", r.name);
        }
        let (minutes, extra) = r.station.minutes();
        text.push_str(&format!(" ({})", time(minutes + extra * if self.dice.is_empty() { 0 } else { result.complications })));
        if !self.dice.is_empty() {
            text.push_str(&format!(" [{}]", list(&self.dice)));
        }
        if self.spend(&id, &spend, &gifts, runtime, db) {
            self.message = Some((passed, text.clone()));
            self.log.insert(0, text);
            self.log.truncate(30);
            self.dice.clear();
            self.waived.clear();
        }
    }

    fn spend(&mut self, id: &str, spend: &[Ingredient], gifts: &[Gift], runtime: &Runtime, db: &Db) -> bool {
        if !spend.is_empty() || !gifts.is_empty() {
            if let Err(e) = runtime.block_on(db.craft(id, spend, gifts)) {
                self.message = Some((false, format!("nothing was changed: {e}")));
                return false;
            }
            // an open sheet or campaign page reads them again
            fallout_net::mark_changed(id);
            self.read_character(runtime, db, id);
        }
        true
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db) {
        match ask {
            Ask::Who(id) => self.choose_character(runtime, db, id.as_deref()),
            Ask::Choose(id) => {
                self.chosen = Some(id);
                self.dice.clear();
                self.message = None;
                self.waived.clear();
                self.pick_target();
            }
            Ask::Found(recipe, found) => {
                let Some(id) = self.who.as_ref().map(|w| w.record.id.clone()) else { return };
                match runtime.block_on(db.set_recipe_found(&id, recipe, found)) {
                    Ok(()) => {
                        fallout_net::mark_changed(&id);
                        self.read_character(runtime, db, &id);
                    }
                    Err(e) => self.message = Some((false, e.to_string())),
                }
            }
            Ask::Finish(passed) => self.finish(passed, runtime, db),
            Ask::Smelt(passed) => self.smelt(passed, runtime, db),
            Ask::Repair(rarity) => {
                let Some(id) = self.who.as_ref().map(|w| w.record.id.clone()) else { return };
                if self.spend(&id, &repair_needs(self.repair_at, rarity, self.by_name()), &[], runtime, db) {
                    self.message = Some((true, format!("materials used for a rarity {rarity} repair")));
                }
            }
        }
    }

    /// The acid it takes: known to be acid with specific junk; otherwise an
    /// uncommon material, as the book has it here.
    fn acid(&self, units: u32) -> Ingredient {
        let need = match fallout_core::junk::Material::named("Acid").filter(|_| self.by_name()) {
            Some(acid) => Need::Specific(acid),
            None => Need::Material(1),
        };
        Ingredient { need, quantity: units }
    }

    fn smelting_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("smelting");
            crate::books::page_link(ui, 4, 94);
        });
        ui.label("At a chemistry station: INT + Science, difficulty 1. One test smelts as much ore as their Science rank, and 1 more for each AP. Each unit takes 1 acid.");
        ui.weak("Aluminum, copper, crystal, gold and silver ore give 1 of the material, iron ore 2 CD iron, uranium ore 1 nuclear material. The ore loot table says what a mine has.");
        let Some(w) = &self.who else {
            ui.label("choose a character to see their ore");
            return;
        };
        let test = w.test(Skill::Science, 1);
        let science = i64::from(w.rank(Skill::Science));
        let have: Vec<(i64, String, u32)> = w
            .record
            .gear
            .iter()
            .filter_map(|(id, n)| Some((*id, self.names.gear.get(id)?.clone(), *n)))
            .filter(|(_, name, n)| *n > 0 && ORES.iter().any(|(o, ..)| o == name))
            .collect();
        if have.is_empty() {
            ui.label(format!("{} has no ore", w.record.name));
            return;
        }
        let acid = self.acid(1);
        let acids = fallout_core::crafting::have(&w.record, &acid.need);
        ui.add_space(px(ui, 6.0));
        self.ore.retain(|id, _| have.iter().any(|(x, ..)| x == id));
        egui::Grid::new("craft_ore").striped(true).spacing([px(ui, 16.0), px(ui, 4.0)]).show(ui, |ui| {
            for (id, name, n) in &have {
                ui.label(name);
                ui.add(egui::DragValue::new(self.ore.entry(*id).or_insert(0)).range(0..=*n).suffix(format!(" of {n}")));
                ui.end_row();
            }
        });
        let units: u32 = self.ore.values().sum();
        let passed = (!self.dice.is_empty()).then(|| test.result(&self.dice));
        let most = most(science, passed.map(|r| r.ap).unwrap_or(0));
        ui.label(format!("TN {}. {units} of {most} units, {acids} {} at hand", test.target, self.need_name(&acid.need).to_lowercase()));
        let ready = units > 0 && units <= acids;
        if units > acids {
            ui.colored_label(WARN, "not enough acid");
        }
        ui.horizontal_wrapped(|ui| {
            for n in 1..=5 {
                ui.selectable_value(&mut self.dice_count, n, format!("{n}d20"));
            }
            if ui.button("roll").clicked() {
                self.dice = d20s(&mut self.rng, self.dice_count);
                self.message = None;
            }
        });
        if !self.dice.is_empty() {
            if let Some(i) = test_dice(ui, &test, &self.dice) {
                self.dice[i] = d20s(&mut self.rng, 1)[0];
            }
            ui.strong(verdict(&test, &self.dice));
            let ok = passed.is_some_and(|r| r.passed);
            if units > most && ok {
                ui.colored_label(WARN, format!("that's more than the {most} this test can do"));
            }
            if ui.add_enabled(!ok || (ready && units <= most), egui::Button::new(if ok { "smelt it" } else { "failed: nothing used" })).clicked() {
                *ask = Some(Ask::Smelt(ok));
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("or rolled at the table:");
                if ui.add_enabled(ready, egui::Button::new("passed")).on_hover_text("as much as is picked above").clicked() {
                    *ask = Some(Ask::Smelt(true));
                }
            });
        }
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text);
        }
    }

    fn smelt(&mut self, passed: bool, runtime: &Runtime, db: &Db) {
        let Some((id, who)) = self.who.as_ref().map(|w| (w.record.id.clone(), w.record.name.clone())) else { return };
        if !passed {
            self.dice.clear();
            self.message = Some((false, format!("{who} smelts nothing this time")));
            return;
        }
        let ore: Vec<(i64, u32)> = self.ore.iter().filter(|(_, n)| **n > 0).map(|(id, n)| (*id, *n)).collect();
        let mut spend: Vec<Ingredient> = ore.iter().map(|(id, n)| Ingredient { need: Need::Gear(*id), quantity: *n }).collect();
        spend.push(self.acid(ore.iter().map(|(_, n)| n).sum()));
        let made: Vec<_> = ore.iter().filter_map(|(id, n)| fallout_core::mining::smelt(self.names.gear.get(id)?, *n, &mut self.rng)).collect();
        let gifts: Vec<Gift> = made.iter().filter(|(_, n)| *n > 0).map(|(m, n)| Gift::Material(*m, *n)).collect();
        if self.spend(&id, &spend, &gifts, runtime, db) {
            let text = made.iter().map(|(m, n)| format!("{n} {}", m.name().to_lowercase())).collect::<Vec<_>>().join(", ");
            let text = format!("{who} smelted {text}");
            self.message = Some((true, text.clone()));
            self.log.insert(0, text);
            self.log.truncate(30);
            self.dice.clear();
            self.ore.clear();
        }
    }

    fn repairs_ui(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("repairs");
            crate::books::page_link(ui, 1, 210);
        });
        hint(ui.label("At the right workbench: INT + Repair, difficulty the item's rarity, 30 minutes (2 AP halves it)."), &["repair_item"]);
        ui.weak("Scrapping another of the same item gives the materials and lowers the difficulty by 1. Each mod on it widens the complication range by 1.");
        if let Some(w) = &self.who {
            let t = w.test(Skill::Repair, 0);
            ui.label(format!("{}: TN {}, critical up to {}", w.record.name, t.target, t.critical));
        }
        if self.by_name() {
            ui.horizontal_wrapped(|ui| {
                ui.label("at the");
                for s in [Station::Weapons, Station::Armor, Station::PowerArmor, Station::Robot] {
                    ui.selectable_value(&mut self.repair_at, s, s.name());
                }
            });
            ui.weak(PLACEHOLDER);
        }
        ui.add_space(px(ui, 6.0));
        egui::Grid::new("craft_repair_table").striped(true).spacing([px(ui, 16.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label(header(ui, "rarity"));
            ui.label(header(ui, "materials"));
            ui.end_row();
            for rarity in 0..=5 {
                let needs = repair_needs(self.repair_at, rarity, self.by_name());
                ui.label(if rarity == 5 { "5+".to_string() } else { rarity.to_string() });
                ui.label(self.list_needs(&needs));
                if let Some(w) = &self.who {
                    let ready = self.short(w, &needs).is_empty();
                    if ui.add_enabled(ready, egui::Button::new("use them").small()).on_disabled_hover_text("not enough materials").clicked() {
                        *ask = Some(Ask::Repair(rarity));
                    }
                }
                ui.end_row();
            }
        });
        if let Some((ok, text)) = &self.message {
            ui.colored_label(if *ok { OK } else { WARN }, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_core::SlotOptions;

    fn recipe(kind: &str, item: i64) -> Recipe {
        Recipe {
            id: 1,
            name: "Hardened".into(),
            station: Station::Weapons,
            category: "Receivers".into(),
            kind: kind.into(),
            item,
            complexity: 2,
            skill: Skill::Repair,
            rarity: 0,
            taught: false,
            fits: None,
            perks: Vec::new(),
            ingredients: Vec::new(),
            specific: Default::default(),
            source: None,
            note: String::new(),
        }
    }

    fn page() -> CraftingPage {
        let mut p = CraftingPage::default();
        p.names.weapons = [(5, "Pipe Gun".to_string()), (6, "10mm Pistol".to_string())].into();
        let slots = HashMap::from([(5, vec![SlotOptions { slot_id: 1, mods: vec![9] }]), (6, vec![SlotOptions { slot_id: 1, mods: vec![9] }])]);
        p.weapon_fits = fits(&slots, &p.names.weapons);
        let mut record = CharacterRecord::new("a".into(), "p".into(), "g".into(), 1);
        record.weapons = vec![fallout_core::WeaponItem { weapon_id: 5, ..Default::default() }];
        record.junk = [3, 0, 0];
        p.who = Some(Crafter { record, intelligence: 6, skills: HashMap::from([(Skill::Repair, (2, true))]) });
        p.recipes = vec![recipe("weapon_mods", 9)];
        p
    }

    #[test]
    fn owned_items_come_first_and_get_the_mod() {
        let mut p = page();
        let r = p.recipes[0].clone();
        assert_eq!(p.targets(&r), (vec![5, 6], 1));
        p.chosen = Some(1);
        p.pick_target();
        let (gifts, name) = p.result(&r, 1).unwrap();
        assert_eq!(gifts, [Gift::Mod { kind: ModKind::Weapon, id: 9, for_item: 5 }]);
        assert_eq!(name, "Hardened (for Pipe Gun)");
        assert_eq!(p.targets(&Recipe { fits: Some(6), ..r }), (vec![6], 0));
    }

    #[test]
    fn states_follow_materials_and_recipes() {
        let mut p = page();
        let r = p.recipes[0].clone();
        assert_eq!(p.state(&r), State::Ready);
        let rare = Recipe { rarity: 2, ..r.clone() };
        assert_eq!(p.state(&rare), State::Unknown);
        p.anyway = true;
        assert_eq!(p.state(&rare), State::Ready);
        p.who.as_mut().unwrap().record.junk = [2, 0, 0];
        assert_eq!(p.state(&r), State::Short);
        p.who = None;
        assert_eq!(p.state(&r), State::Guide);
    }

    #[test]
    fn untracked_ingredients_can_be_waived() {
        let mut p = page();
        let r = Recipe { ingredients: vec![Ingredient { need: Need::Named("Hubflower".into()), quantity: 2 }], ..recipe("consumables", 1) };
        assert_eq!(p.state(&r), State::Short);
        p.waived.insert("Hubflower".into());
        assert_eq!(p.state(&r), State::Ready);
    }

    #[test]
    fn times_read_well() {
        assert_eq!((time(20), time(60), time(90)), ("20 min".into(), "1 h".into(), "1 h 30 min".into()));
    }
}
