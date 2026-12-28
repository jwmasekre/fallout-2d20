//! Custom items (8.16.0), under gm tools: the GM's own weapons, apparel,
//! consumables and so on, and mods, from scratch or from any other item.
//!
//! Players have it too (8.17.0), in a joined game and in a browser: what they
//! make goes to the GM, who answers it here.

use eframe::egui;
use fallout_core::combat::RangeBand;
use fallout_core::{parse_mod_effect, ModEffect, Skill};
use fallout_db::{damage_type_name, ApparelDraft, AskState, Db, ItemAsk, ItemDraft, ItemRequest, ItemKind, ItemLine, ItemParts, ModDraft, ModPart, Shots, WeaponDraft, What};
use tokio::runtime::Runtime;

use crate::books;
use crate::scale::px;
use crate::table_editor::search_menu;
use crate::widgets::{header, inverted, wrap_combo};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

const DAMAGE: [(&str, &str); 7] =
    [("Ph", "Physical"), ("En", "Energy"), ("Ph/En", "Physical and Energy"), ("Rad", "Radiation"), ("En/Rad", "Energy and Radiation"), ("Poi", "Poison"), ("All", "All")];
const RANGES: [(&str, &str); 5] = [("R", "Reach"), ("C", "Close"), ("M", "Medium"), ("L", "Long"), ("X", "Extreme")];
const DURATIONS: [&str; 4] = ["0", "I", "B", "L"];

/// What the effects of mods and ammunition can say and be counted.
const WORDS: &str = "+1CD Dam adds a combat die, 5CD Dam sets the damage\n+1 Rate, 2 Rate, +1 Range\nGain Vicious, Gain Piercing 1, Lose Inaccurate\nDam Type = Energy\nAmmo = .38\nWeapon type becomes Big Guns\nAllows Muzzle mods\nAnything else is shown as it's written";

type Names = [(i64, String)];

fn name_of(list: &Names, id: i64) -> String {
    list.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).unwrap_or_else(|| "?".into())
}

fn names(list: &Names, ids: &[i64]) -> String {
    ids.iter().map(|i| name_of(list, *i)).collect::<Vec<_>>().join(", ")
}

/// "Piercing X" with its number: "Piercing 2".
fn with_value(name: &str, value: Option<i64>) -> String {
    let base = plain(name);
    value.map_or_else(|| base.to_string(), |v| format!("{base} {v}"))
}

/// Without the X that stands for a number.
fn plain(name: &str) -> &str {
    name.trim_end_matches("(X)").trim_end_matches(" X").trim()
}

fn takes_number(name: &str) -> bool {
    plain(name) != name.trim()
}

/// Whose page it is.
#[derive(Clone, Copy)]
pub enum Desk<'a> {
    /// What players ask for. `web`: in a browser (8.19.0), where the server
    /// saves and deletes, and the page hears of it afterwards.
    Gm { requests: &'a [ItemRequest], web: bool },
    /// Where they can ask, as (id, name), and what they asked for.
    Player { parties: &'a [(String, String)], requests: &'a [ItemRequest] },
}

impl Desk<'_> {
    fn player(&self) -> bool {
        matches!(self, Desk::Player { .. })
    }
}

/// What the page can't do by itself. `WorkshopPage::done` hears how it went.
pub enum Wish {
    None,
    Back,
    /// On the web: the item, and as it was when it was opened.
    Save(Box<ItemDraft>, Option<Box<ItemDraft>>),
    Delete(ItemKind, i64),
    /// To the GM of this party.
    Send(String, ItemAsk),
    /// Take back a request, or put away the answer.
    Drop(String),
    /// The GM's answer: the item as it's approved, which is saved already
    /// (except on the web), or None to decline.
    Answer(String, Option<ItemDraft>, String),
}

/// What to say after an answer.
pub fn answered(q: &ItemRequest, item: Option<&ItemDraft>) -> String {
    match item {
        Some(d) => format!("approved {} for {}", d.name.trim(), q.player),
        None => format!("declined {}: {} hears of it", q.draft.name.trim(), q.player),
    }
}

/// Every item's name, for choosing from.
#[derive(Default)]
struct Lists {
    parties: Vec<(String, String)>,
    weapons: Vec<(i64, String)>,
    apparel: Vec<(i64, String)>,
    ammo: Vec<(i64, String)>,
}

impl Lists {
    fn of(lines: Vec<ItemLine>) -> Vec<(i64, String)> {
        lines.into_iter().map(|l| (l.id, l.name)).collect()
    }
}

struct Editor {
    draft: ItemDraft,
    saved: ItemDraft,
    title: String,
    /// What it does, one to a line.
    text: String,
    /// Leaving with changes was asked for.
    sure: bool,
    find: String,
    find_mod: String,
    /// Also the mods that go on nothing like it.
    every_mod: bool,
    // what the pickers for a mod's effects would add
    amount: i64,
    number: usize,
    trait_: usize,
    /// A player's: the party it's for, the request's id and a word to the GM.
    ask: Option<(String, String, String)>,
    /// A player's that the GM is answering, and the answer's words.
    answers: Option<(ItemRequest, String)>,
}

impl Editor {
    fn new(draft: ItemDraft, title: String) -> Editor {
        Editor {
            ask: None,
            answers: None,
            text: draft.text.join("\n"),
            saved: draft.clone(),
            draft,
            title,
            sure: false,
            find: String::new(),
            find_mod: String::new(),
            every_mod: false,
            amount: 1,
            number: 0,
            trait_: 0,
        }
    }

    fn changed(&self) -> bool {
        self.draft != self.saved
    }
}

#[derive(Default)]
pub struct WorkshopPage {
    loaded: bool,
    kind: Option<ItemKind>,
    lines: Vec<ItemLine>,
    lists: Lists,
    parts: ItemParts,
    find: String,
    own_only: bool,
    /// The one shown.
    shown: Option<ItemDraft>,
    editor: Option<Editor>,
    confirm_delete: bool,
    /// `fallout_net::generation()` when it was read.
    generation: u64,
    message: Option<(bool, String)>,
    /// What was sent, until it's known how that went.
    waits: bool,
    /// One that the server was told to delete, and that it has deleted.
    wiping: Option<(ItemKind, i64)>,
    wiped: Option<(ItemKind, i64)>,
}

/// The campaign an item is in.
fn campaign(parties: &[(String, String)], id: Option<&str>) -> String {
    match id {
        None => "every campaign".into(),
        Some(id) => parties.iter().find(|(p, _)| p == id).map(|(_, n)| n.clone()).unwrap_or_else(|| "a campaign that's gone".into()),
    }
}

fn combo(ui: &mut egui::Ui, id: &str, now: &mut String, list: &[(&str, &str)], width: f32) {
    wrap_combo(ui, width);
    let shown = list.iter().find(|(k, _)| k == now).map(|(_, n)| n.to_string()).unwrap_or_else(|| now.clone());
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(px(ui, width)).show_ui(ui, |ui| {
        for (k, n) in list {
            ui.selectable_value(now, k.to_string(), *n);
        }
    });
}

fn pick(ui: &mut egui::Ui, id: &str, now: &mut i64, list: &Names, width: f32) {
    wrap_combo(ui, width);
    egui::ComboBox::from_id_salt(id).selected_text(name_of(list, *now)).width(px(ui, width)).show_ui(ui, |ui| {
        for (i, n) in list {
            ui.selectable_value(now, *i, n.as_str());
        }
    });
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut i64, range: std::ops::RangeInclusive<i64>, after: &str) {
    ui.label(label);
    ui.add(egui::DragValue::new(value).range(range).suffix(after));
}

/// Things with a box each.
fn ticks(ui: &mut egui::Ui, list: &Names, on: &mut Vec<i64>) {
    ui.horizontal_wrapped(|ui| {
        for (id, name) in list {
            let mut is = on.contains(id);
            if ui.checkbox(&mut is, name.as_str()).changed() {
                on.retain(|x| x != id);
                if is {
                    on.push(*id);
                    on.sort_unstable();
                }
            }
        }
    });
}

/// Damage effects or qualities, with their numbers.
fn traits(ui: &mut egui::Ui, list: &Names, on: &mut Vec<(i64, Option<i64>)>, key: &str) {
    ui.horizontal_wrapped(|ui| {
        for (id, name) in list {
            let at = on.iter().position(|(x, _)| x == id);
            let mut is = at.is_some();
            let r = ui.checkbox(&mut is, plain(name));
            let changed = r.changed();
            let base = fallout_core::rules::base_name(name);
            if let Some(rule) = fallout_core::rules::RULES.iter().find(|r| r.key.starts_with(key) && fallout_core::rules::base_name(r.title) == base) {
                r.on_hover_text(format!("{}\n{}", rule.short, rule.text).trim().to_string());
            }
            if let Some((_, value)) = at.and_then(|i| on.get_mut(i)) {
                if takes_number(name) || value.is_some() {
                    ui.add(egui::DragValue::new(value.get_or_insert(1)).range(1..=20));
                }
            }
            if changed {
                match at {
                    Some(i) => {
                        on.remove(i);
                    }
                    None => on.push((*id, takes_number(name).then_some(1))),
                }
            }
        }
    });
}

/// Perks and ranks.
fn perks_ui(ui: &mut egui::Ui, list: &Names, on: &mut Vec<(i64, i64)>, find: &mut String) {
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        for (i, (perk, rank)) in on.iter_mut().enumerate() {
            ui.label(name_of(list, *perk));
            ui.add(egui::DragValue::new(rank).range(1..=10).prefix("rank "));
            if ui.small_button("x").on_hover_text("not this one").clicked() {
                gone = Some(i);
            }
        }
        let rows: Vec<(String, i64)> = list.iter().map(|(i, n)| (n.clone(), *i)).collect();
        if let Some(p) = search_menu(ui, "add a perk", find, &rows) {
            if !on.iter().any(|(x, _)| *x == p) {
                on.push((p, 1));
            }
        }
    });
    if let Some(i) = gone {
        on.remove(i);
    }
}

/// Which slots it has, and which mods go in each. `class`: its skill or type.
#[allow(clippy::too_many_arguments)]
fn slots_ui(ui: &mut egui::Ui, slot_names: &Names, mods: &[ModPart], class: i64, slots: &mut Vec<i64>, on: &mut Vec<i64>, find: &mut String, every: &mut bool) {
    ui.label(header(ui, "MOD SLOTS"));
    ticks(ui, slot_names, slots);
    if slots.is_empty() {
        ui.weak("no slots: it can't be modded");
        return;
    }
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "MODS THAT FIT"));
    ui.horizontal_wrapped(|ui| {
        ui.label("find");
        ui.add(egui::TextEdit::singleline(find).id_salt("ws_find_mod").desired_width(px(ui, 200.0)));
        ui.checkbox(every, "every mod").on_hover_text("also those that go on nothing of this type");
    });
    let want = find.trim().to_lowercase();
    for slot in slots.clone() {
        let here: Vec<&ModPart> = mods.iter().filter(|m| m.slot == slot).collect();
        let chosen = here.iter().filter(|m| on.contains(&m.id)).count();
        let shown: Vec<&&ModPart> = here
            .iter()
            .filter(|m| *every || on.contains(&m.id) || m.goes_on.is_empty() || m.goes_on.contains(&class))
            .filter(|m| want.is_empty() || m.name.to_lowercase().contains(&want) || m.text.to_lowercase().contains(&want))
            .collect();
        let title = format!("{}: {chosen} chosen", name_of(slot_names, slot));
        egui::CollapsingHeader::new(title).id_salt(("ws_slot", slot)).default_open(false).open((!want.is_empty()).then_some(true)).show(ui, |ui| {
            if shown.is_empty() {
                ui.weak(if here.is_empty() { "no mods for this slot" } else { "none like that" });
                return;
            }
            ui.horizontal(|ui| {
                if ui.small_button("all of these").clicked() {
                    for m in &shown {
                        if !on.contains(&m.id) {
                            on.push(m.id);
                        }
                    }
                }
                if ui.small_button("none of these").clicked() {
                    on.retain(|x| !shown.iter().any(|m| m.id == *x));
                }
            });
            for m in &shown {
                ui.horizontal_wrapped(|ui| {
                    let mut is = on.contains(&m.id);
                    if ui.checkbox(&mut is, m.name.as_str()).changed() {
                        on.retain(|x| *x != m.id);
                        if is {
                            on.push(m.id);
                        }
                    }
                    ui.weak(m.text.as_str());
                });
            }
        });
    }
}

/// The items a mod goes on.
fn fits_ui(ui: &mut egui::Ui, list: &Names, on: &mut Vec<i64>, find: &mut String) {
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        for (i, id) in on.iter().enumerate() {
            if ui.button(format!("{}  x", name_of(list, *id))).on_hover_text("not this one").clicked() {
                gone = Some(i);
            }
        }
        let rows: Vec<(String, i64)> = list.iter().filter(|(i, _)| !on.contains(i)).map(|(i, n)| (n.clone(), *i)).collect();
        if let Some(id) = search_menu(ui, "add one", find, &rows) {
            on.push(id);
        }
    });
    if let Some(i) = gone {
        on.remove(i);
    }
}

impl Editor {
    fn add_line(&mut self, line: String) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(&line);
    }

    fn form_ui(&mut self, ui: &mut egui::Ui, parts: &ItemParts, lists: &Lists) {
        let kind = self.draft.kind();
        let a_mod = kind.is_mod();
        ui.label(header(ui, "BASICS"));
        ui.horizontal_wrapped(|ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut self.draft.name).id_salt("ws_name").desired_width(px(ui, 280.0)));
        });
        ui.horizontal_wrapped(|ui| {
            let low = if a_mod { -999 } else { 0 };
            number(ui, "weight", &mut self.draft.weight, -999..=999, " lbs.");
            number(ui, "cost", &mut self.draft.cost, low..=99999, " caps");
            if !a_mod {
                number(ui, "rarity", &mut self.draft.rarity, 0..=9, "");
            }
            if !a_mod && self.ask.is_none() {
                ui.checkbox(&mut self.draft.secret, "only I hand it out")
                    .on_hover_text("it isn't in the lists players add things from, and no store gets it by a roll.\nOff: players can add it, and it's rolled for stores of a party with the Custom book");
            }
        });
        if self.ask.is_none() {
            ui.horizontal_wrapped(|ui| {
                ui.label("in").on_hover_text("only that campaign's characters can choose it.\nIn every campaign, it's also rolled for stores of a party with the Custom book");
                wrap_combo(ui, 220.0);
                let shown = campaign(&lists.parties, self.draft.party.as_deref());
                egui::ComboBox::from_id_salt("ws_party").selected_text(shown).width(px(ui, 220.0)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.draft.party, None, campaign(&[], None));
                    for (id, name) in &lists.parties {
                        ui.selectable_value(&mut self.draft.party, Some(id.clone()), name.as_str());
                    }
                });
            });
        }
        ui.add_space(px(ui, 6.0));
        match &mut self.draft.what {
            What::Weapon(w) => {
                weapon_ui(ui, w, parts, lists, &mut self.find);
                ui.add_space(px(ui, 6.0));
                slots_ui(ui, &parts.weapon_slots, &parts.weapon_mods, w.skill, &mut w.slots, &mut w.mods, &mut self.find_mod, &mut self.every_mod);
            }
            What::Apparel(a) => {
                apparel_ui(ui, a, parts);
                ui.add_space(px(ui, 6.0));
                slots_ui(ui, &parts.apparel_slots, &parts.apparel_mods, a.class, &mut a.slots, &mut a.mods, &mut self.find_mod, &mut self.every_mod);
            }
            What::Consumable(c) => {
                ui.label(header(ui, "CONSUMABLE"));
                ui.horizontal_wrapped(|ui| {
                    ui.label("type");
                    pick(ui, "ws_class", &mut c.class, &parts.consumable_types, 130.0);
                    number(ui, "heals", &mut c.heals, 0..=99, " HP");
                    number(ui, "radiation", &mut c.rads, 0..=40, " CD");
                    ui.label("lasts");
                    wrap_combo(ui, 130.0);
                    egui::ComboBox::from_id_salt("ws_lasts").selected_text(fallout_core::duration_label(&c.duration)).width(px(ui, 130.0)).show_ui(ui, |ui| {
                        for d in DURATIONS {
                            ui.selectable_value(&mut c.duration, d.to_string(), fallout_core::duration_label(d));
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    number(ui, "addiction rating", &mut c.addiction, 0..=20, "");
                    if c.addiction > 0 {
                        maybe(ui, "ws_addiction", &mut c.addiction_type, &parts.addictions, "no addiction written");
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("teaches the perk").on_hover_text("for a publication");
                    maybe(ui, "ws_teaches", &mut c.teaches, &parts.perks, "none");
                });
            }
            What::Ammo(a) => {
                ui.label(header(ui, "AMMUNITION"));
                ui.horizontal_wrapped(|ui| {
                    ui.label("how much is found");
                    ui.add(egui::TextEdit::singleline(&mut a.found).id_salt("ws_found").hint_text("6+3CD").desired_width(px(ui, 100.0)));
                });
                ui.label("it can be loaded instead of:");
                fits_ui(ui, &lists.ammo, &mut a.instead_of, &mut self.find);
            }
            What::Gear => {}
            What::Module(perks) => {
                ui.label(header(ui, "PERKS IT NEEDS"));
                perks_ui(ui, &parts.perks, perks, &mut self.find);
            }
            What::WeaponMod(m) => mod_ui(ui, m, true, parts, lists, &mut self.find, &mut self.find_mod),
            What::ApparelMod(m) => mod_ui(ui, m, false, parts, lists, &mut self.find, &mut self.find_mod),
        }
        ui.add_space(px(ui, 6.0));
        self.text_ui(ui, parts);
    }

    fn text_ui(&mut self, ui: &mut egui::Ui, parts: &ItemParts) {
        let kind = self.draft.kind();
        let counted = matches!(kind, ItemKind::WeaponMod | ItemKind::Ammo);
        ui.label(header(ui, if kind == ItemKind::Weapon { "SPECIAL RULES" } else { "WHAT IT DOES" }));
        if counted {
            const NUMBERS: [&str; 3] = ["CD Dam", " Rate", " Range"];
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::DragValue::new(&mut self.amount).range(-20..=20));
                wrap_combo(ui, 110.0);
                egui::ComboBox::from_id_salt("ws_number").selected_text(["damage", "fire rate", "range"][self.number]).width(px(ui, 110.0)).show_ui(ui, |ui| {
                    for (i, n) in ["damage", "fire rate", "range"].iter().enumerate() {
                        ui.selectable_value(&mut self.number, i, *n);
                    }
                });
                if ui.button("add").clicked() {
                    self.add_line(format!("{:+}{}", self.amount, NUMBERS[self.number]));
                }
                let all: Vec<&(i64, String)> = parts.effects.iter().chain(&parts.qualities).collect();
                wrap_combo(ui, 160.0);
                let now = all.get(self.trait_).map(|(_, n)| plain(n).to_string()).unwrap_or_default();
                egui::ComboBox::from_id_salt("ws_trait").selected_text(now.as_str()).width(px(ui, 160.0)).show_ui(ui, |ui| {
                    for (i, (_, n)) in all.iter().enumerate() {
                        ui.selectable_value(&mut self.trait_, i, plain(n));
                    }
                });
                let numbered = all.get(self.trait_).is_some_and(|(_, n)| takes_number(n));
                for word in ["Gain", "Lose"] {
                    if ui.button(word.to_lowercase()).clicked() {
                        let after = if numbered { format!(" {}", self.amount.max(1)) } else { String::new() };
                        self.add_line(format!("{word} {now}{after}"));
                    }
                }
            });
        }
        let r = ui.add(egui::TextEdit::multiline(&mut self.text).id_salt("ws_text").hint_text("one to a line").desired_rows(4).desired_width(px(ui, 520.0)));
        if counted {
            r.on_hover_text(WORDS);
        } else {
            ui.weak("shown on the character as it's written");
        }
        self.draft.text = self.text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        if counted {
            for e in &self.draft.text {
                if let ModEffect::Note(n) = parse_mod_effect(e) {
                    ui.weak(format!("a note, not counted: {n}"));
                }
            }
        }
    }
}

fn maybe(ui: &mut egui::Ui, id: &str, now: &mut Option<i64>, list: &Names, none: &str) {
    wrap_combo(ui, 220.0);
    let shown = now.map_or_else(|| none.to_string(), |i| name_of(list, i));
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(px(ui, 220.0)).show_ui(ui, |ui| {
        ui.selectable_value(now, None, none);
        for (i, n) in list {
            ui.selectable_value(now, Some(*i), n.as_str());
        }
    });
}

fn weapon_ui(ui: &mut egui::Ui, w: &mut WeaponDraft, parts: &ItemParts, lists: &Lists, find: &mut String) {
    ui.label(header(ui, "WEAPON"));
    ui.horizontal_wrapped(|ui| {
        ui.label("skill");
        // the ones weapons use, then the rest
        let usual = [Skill::SmallGuns, Skill::BigGuns, Skill::EnergyWeapons, Skill::Explosives, Skill::MeleeWeapons, Skill::Unarmed, Skill::Throwing];
        let rest = Skill::ALL.into_iter().filter(|s| !usual.contains(s));
        let skills: Vec<(i64, String)> = usual.into_iter().chain(rest).map(|s| (s.id(), s.name().to_string())).collect();
        pick(ui, "ws_skill", &mut w.skill, &skills, 150.0);
        number(ui, "damage", &mut w.damage, 0..=40, " CD");
        combo(ui, "ws_dtype", &mut w.damage_type, &DAMAGE, 160.0);
    });
    ui.horizontal_wrapped(|ui| {
        number(ui, "fire rate", &mut w.rate, 0..=20, "");
        ui.label("range");
        combo(ui, "ws_range", &mut w.range, &RANGES, 100.0);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("ammunition:");
        if ui.selectable_label(w.shots == Shots::Nothing, "none").clicked() {
            w.shots = Shots::Nothing;
        }
        if ui.selectable_label(w.shots == Shots::Itself, "itself").on_hover_text("it's thrown, or goes off: each one is used up").clicked() {
            w.shots = Shots::Itself;
        }
        if let Shots::Ammo(a) = w.shots {
            let _ = ui.selectable_label(true, name_of(&lists.ammo, a));
        }
        let rows: Vec<(String, i64)> = lists.ammo.iter().map(|(i, n)| (n.clone(), *i)).collect();
        if let Some(a) = search_menu(ui, "choose", find, &rows) {
            w.shots = Shots::Ammo(a);
        }
    });
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "DAMAGE EFFECTS"));
    traits(ui, &parts.effects, &mut w.effects, "e_");
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "QUALITIES"));
    traits(ui, &parts.qualities, &mut w.qualities, "q_");
}

fn apparel_ui(ui: &mut egui::Ui, a: &mut ApparelDraft, parts: &ItemParts) {
    ui.label(header(ui, "APPAREL"));
    ui.horizontal_wrapped(|ui| {
        ui.label("type");
        pick(ui, "ws_class", &mut a.class, &parts.apparel_types, 140.0);
        ui.checkbox(&mut a.dog, "for a dog");
        if a.class == 5 {
            ui.checkbox(&mut a.frame, "a frame").on_hover_text("the power armor frame, which the pieces go on");
            number(ui, "health", &mut a.health, 0..=99, " HP");
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("damage resistance:");
        number(ui, "physical", &mut a.physical, 0..=99, "");
        number(ui, "energy", &mut a.energy, 0..=99, "");
        number(ui, "radiation", &mut a.radiation, 0..=99, "");
    });
    ui.label("covers:");
    ticks(ui, &parts.locations, &mut a.covers);
}

fn mod_ui(ui: &mut egui::Ui, m: &mut ModDraft, weapon: bool, parts: &ItemParts, lists: &Lists, find: &mut String, find_item: &mut String) {
    ui.label(header(ui, "MOD"));
    ui.horizontal_wrapped(|ui| {
        ui.label("slot");
        pick(ui, "ws_slot", &mut m.slot, if weapon { &parts.weapon_slots } else { &parts.apparel_slots }, 140.0);
        if weapon {
            ui.label("before the weapon's name");
            ui.add(egui::TextEdit::singleline(&mut m.prefix).id_salt("ws_prefix").hint_text("such as: Hardened").desired_width(px(ui, 180.0)));
        }
    });
    if !weapon {
        ui.horizontal_wrapped(|ui| {
            ui.label("adds, damage resistance:");
            number(ui, "physical", &mut m.physical, -20..=99, "");
            number(ui, "energy", &mut m.energy, -20..=99, "");
            number(ui, "radiation", &mut m.radiation, -20..=99, "");
            number(ui, "health", &mut m.health, -20..=99, " HP");
        });
    }
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "IT GOES ON"));
    fits_ui(ui, if weapon { &lists.weapons } else { &lists.apparel }, &mut m.fits, find_item);
    if m.fits.is_empty() {
        ui.weak("nothing yet");
    }
    ui.add_space(px(ui, 6.0));
    ui.label(header(ui, "PERKS IT NEEDS"));
    perks_ui(ui, &parts.perks, &mut m.perks, find);
}

impl WorkshopPage {
    fn kind(&self) -> ItemKind {
        self.kind.unwrap_or(ItemKind::Weapon)
    }

    fn load(&mut self, runtime: &Runtime, db: &Db, desk: Desk) {
        self.loaded = true;
        self.generation = fallout_net::generation();
        let kind = self.kind();
        if let Some((kind, id)) = self.wiped.take() {
            // (here too, without waiting for the news)
            let _ = runtime.block_on(db.delete_item(kind, id));
        }
        if let Some(id) = self.shown.as_ref().and_then(|d| d.id) {
            self.shown = runtime.block_on(db.item_draft(kind, id)).ok();
        }
        let read = runtime.block_on(async {
            let lists = Lists {
                weapons: Lists::of(db.item_lines(ItemKind::Weapon).await?),
                apparel: Lists::of(db.item_lines(ItemKind::Apparel).await?),
                ammo: Lists::of(db.item_lines(ItemKind::Ammo).await?),
                parties: db.load_parties().await?.into_iter().filter(|p| p.id != fallout_db::NIL_ID).map(|p| (p.id, p.name)).collect(),
            };
            let hidden = (db.secret_items().await?, db.items_of_one_party().await?);
            Ok::<_, fallout_db::DbError>((db.item_lines(kind).await?, lists, db.item_parts().await?, hidden))
        });
        match read {
            Ok((mut lines, mut lists, mut parts, (secret, only_in))) => {
                if let (Desk::Player { parties, .. }, true) = (desk, crate::platform::player_only()) {
                    // not the GM's surprises, nor what's in others' campaigns
                    // (in a joined game that's only what the GM sent)
                    let web = crate::platform::web();
                    let sees = |kind: ItemKind, id: i64| {
                        let key = (kind.table().to_string(), id);
                        !secret.contains(&key) && (!web || only_in.get(&key).is_none_or(|p| parties.iter().any(|(id, _)| id == p)))
                    };
                    lines.retain(|l| sees(kind, l.id));
                    lists.weapons.retain(|(id, _)| sees(ItemKind::Weapon, *id));
                    lists.apparel.retain(|(id, _)| sees(ItemKind::Apparel, *id));
                    lists.ammo.retain(|(id, _)| sees(ItemKind::Ammo, *id));
                    parts.weapon_mods.retain(|m| sees(ItemKind::WeaponMod, m.id));
                    parts.apparel_mods.retain(|m| sees(ItemKind::ApparelMod, m.id));
                }
                (self.lines, self.lists, self.parts) = (lines, lists, parts);
            }
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    fn select(&mut self, runtime: &Runtime, db: &Db, id: i64) {
        self.confirm_delete = false;
        match runtime.block_on(db.item_draft(self.kind(), id)) {
            Ok(d) => self.shown = Some(d),
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    /// What an item is, in lines.
    fn about(&self, d: &ItemDraft) -> Vec<(&'static str, String)> {
        let p = &self.parts;
        let mut out: Vec<(&'static str, String)> = Vec::new();
        let with = |list: &Names, on: &[(i64, Option<i64>)]| on.iter().map(|(i, v)| with_value(&name_of(list, *i), *v)).collect::<Vec<_>>().join(", ");
        let ranks = |on: &[(i64, i64)]| on.iter().map(|(i, r)| format!("{} {r}", name_of(&p.perks, *i))).collect::<Vec<_>>().join(", ");
        // the mods, by slot
        let modded = |slot_names: &Names, mods: &[ModPart], slots: &[i64], on: &[i64]| {
            slots
                .iter()
                .map(|s| {
                    let here: Vec<&str> = mods.iter().filter(|m| m.slot == *s && on.contains(&m.id)).map(|m| m.name.as_str()).collect();
                    format!("{}: {}", name_of(slot_names, *s), if here.is_empty() { "no mods".to_string() } else { here.join(", ") })
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        match &d.what {
            What::Weapon(w) => {
                out.push(("skill", Skill::from_id(w.skill).map(|s| s.name().to_string()).unwrap_or_default()));
                out.push(("damage", format!("{} CD {}", w.damage, damage_type_name(&w.damage_type))));
                out.push(("effects", with(&p.effects, &w.effects)));
                out.push(("fire rate", w.rate.to_string()));
                let range = if w.range == "R" { "Reach" } else { RangeBand::parse(&w.range).map(|b| b.name()).unwrap_or("-") };
                out.push(("range", range.into()));
                out.push(("qualities", with(&p.qualities, &w.qualities)));
                let ammo = match w.shots {
                    Shots::Nothing => String::new(),
                    Shots::Itself => "itself".into(),
                    Shots::Ammo(a) => name_of(&self.lists.ammo, a),
                };
                out.push(("ammunition", ammo));
                out.push(("mod slots", modded(&p.weapon_slots, &p.weapon_mods, &w.slots, &w.mods)));
            }
            What::Apparel(a) => {
                out.push(("type", format!("{}{}", name_of(&p.apparel_types, a.class), if a.dog { ", for a dog" } else { "" })));
                out.push(("resistance", format!("physical {}, energy {}, radiation {}", a.physical, a.energy, a.radiation)));
                if a.health > 0 {
                    out.push(("health", a.health.to_string()));
                }
                out.push(("covers", names(&p.locations, &a.covers)));
                out.push(("mod slots", modded(&p.apparel_slots, &p.apparel_mods, &a.slots, &a.mods)));
            }
            What::Consumable(c) => {
                out.push(("type", name_of(&p.consumable_types, c.class)));
                if c.heals > 0 {
                    out.push(("heals", format!("{} HP", c.heals)));
                }
                if c.rads > 0 {
                    out.push(("radiation", format!("{} CD", c.rads)));
                }
                out.push(("lasts", fallout_core::duration_label(&c.duration).to_string()));
                if c.addiction > 0 {
                    out.push(("addictive", format!("{}{}", c.addiction, c.addiction_type.map(|t| format!(", {}", name_of(&p.addictions, t))).unwrap_or_default())));
                }
                out.push(("teaches", c.teaches.map(|t| name_of(&p.perks, t)).unwrap_or_default()));
            }
            What::Ammo(a) => {
                out.push(("found", a.found.clone()));
                out.push(("instead of", names(&self.lists.ammo, &a.instead_of)));
            }
            What::Gear => {}
            What::Module(perks) => out.push(("perks", ranks(perks))),
            What::WeaponMod(m) => {
                out.push(("slot", name_of(&p.weapon_slots, m.slot)));
                out.push(("name before", m.prefix.clone()));
                out.push(("goes on", names(&self.lists.weapons, &m.fits)));
                out.push(("perks", ranks(&m.perks)));
            }
            What::ApparelMod(m) => {
                out.push(("slot", name_of(&p.apparel_slots, m.slot)));
                out.push(("resistance", format!("physical {:+}, energy {:+}, radiation {:+}", m.physical, m.energy, m.radiation)));
                if m.health != 0 {
                    out.push(("health", format!("{:+}", m.health)));
                }
                out.push(("goes on", names(&self.lists.apparel, &m.fits)));
                out.push(("perks", ranks(&m.perks)));
            }
        }
        out.push((if d.kind() == ItemKind::Weapon { "special" } else { "does" }, d.text.join("\n")));
        out.push(("weight", format!("{} lbs.", d.weight)));
        out.push(("cost", format!("{} caps", d.cost)));
        if !d.kind().is_mod() {
            out.push(("rarity", d.rarity.to_string()));
        }
        out.retain(|(_, v)| !v.is_empty());
        out
    }

    fn about_ui(&self, ui: &mut egui::Ui, d: &ItemDraft) {
        let name = if d.name.trim().is_empty() { "NO NAME YET".to_string() } else { d.name.to_uppercase() };
        ui.label(egui::RichText::new(name).heading().strong());
        for (label, value) in self.about(d) {
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("{label}:"));
                if value.contains('\n') {
                    ui.end_row();
                }
                ui.label(value);
            });
        }
    }

    /// How the last wish went.
    pub fn done(&mut self, how: Result<String, String>) {
        // (while something else was sent, they may have begun another one)
        let sent = std::mem::take(&mut self.waits);
        let wiping = self.wiping.take();
        match how {
            Ok(says) => {
                self.wiped = wiping;
                if sent {
                    self.editor = None;
                }
                self.loaded = false;
                self.message = Some((true, says));
            }
            Err(why) => self.message = Some((false, why)),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, desk: Desk) -> Wish {
        // (what the GM sent meanwhile)
        if !self.loaded || (self.editor.is_none() && fallout_net::changed_after(fallout_net::ITEMS, self.generation)) {
            self.load(runtime, db, desk);
        }
        if self.editor.is_some() {
            return self.editor_ui(ui, runtime, db, desk);
        }
        let mut wish = Wish::None;
        ui.horizontal(|ui| {
            if ui.add(inverted(ui, if matches!(desk, Desk::Gm { web: false, .. }) { "< gm tools" } else { "< back" })).clicked() {
                wish = Wish::Back;
            }
            ui.heading(if desk.player() { "your own items" } else { "custom items" });
        });
        match desk {
            Desk::Gm { requests, .. } => self.asked_ui(ui, runtime, db, requests),
            Desk::Player { parties, requests } => {
                ui.weak("make a weapon, some armor or anything else, and send it to your GM. Once it's approved, that campaign's characters can have it.");
                if parties.is_empty() {
                    ui.colored_label(WARN, "you aren't in a campaign yet: ask your GM");
                }
                if let Some(id) = self.mine_ui(ui, requests) {
                    wish = Wish::Drop(id);
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            for kind in ItemKind::ALL {
                if ui.selectable_label(self.kind() == kind, kind.many()).clicked() && self.kind() != kind {
                    self.kind = Some(kind);
                    self.shown = None;
                    self.message = None;
                    self.confirm_delete = false;
                    self.load(runtime, db, desk);
                }
            }
        });
        ui.separator();
        let own = self.shown.as_ref().is_some_and(|d| self.lines.iter().any(|l| Some(l.id) == d.id && l.own));
        ui.horizontal_wrapped(|ui| {
            ui.label("search");
            ui.add(egui::TextEdit::singleline(&mut self.find).id_salt("ws_search").desired_width(px(ui, 200.0)));
            ui.checkbox(&mut self.own_only, "custom only");
            if ui.button("new, from scratch").clicked() {
                let kind = self.kind();
                self.edit(ItemDraft::blank(kind), "from scratch".into(), desk);
            }
            let Some(d) = self.shown.clone() else { return };
            if ui.button("new, from this one").on_hover_text(format!("starts as {} is", d.name)).clicked() {
                let title = format!("from {}", d.name);
                self.edit(d.clone().copy(), title, desk);
            }
            if own && desk.player() && !crate::platform::player_only() {
                // (with its own id, so what already has it knows it again)
                if ui.button("send it to the GM").on_hover_text("this one of yours, as it is").clicked() {
                    self.edit(d.clone(), "yours, as it is".into(), desk);
                }
            }
            if own && !desk.player() {
                if ui.button("edit").clicked() {
                    let title = format!("changing {}", d.name);
                    self.edit(d.clone(), title, desk);
                }
                if !self.confirm_delete {
                    self.confirm_delete = ui.add_enabled(self.wiping.is_none(), egui::Button::new("delete")).clicked();
                } else {
                    ui.colored_label(WARN, format!("delete {}?", d.name));
                    let sure = ui.button("yes, delete").clicked();
                    if let (true, Desk::Gm { web: true, .. }, Some(id)) = (sure, desk, d.id) {
                        self.confirm_delete = false;
                        self.message = None;
                        self.wiping = Some((d.kind(), id));
                        wish = Wish::Delete(d.kind(), id);
                    } else if sure {
                        self.confirm_delete = false;
                        self.message = Some(match runtime.block_on(db.delete_item(d.kind(), d.id.unwrap_or(0))) {
                            Ok(()) => {
                                self.shown = None;
                                (true, format!("deleted {}", d.name))
                            }
                            Err(e) => (false, e.to_string()),
                        });
                        self.load(runtime, db, desk);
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
            None => ui.weak("pick one to see it or to start from it; the books' own stay as they are"),
        };
        let height = ui.available_height().max(px(ui, 160.0));
        // on a phone: the list, or the one that's picked
        let narrow = ui.available_width() < px(ui, 560.0);
        if narrow && self.shown.is_some() {
            if ui.add(inverted(ui, "< the list")).clicked() {
                self.shown = None;
                return wish;
            }
            egui::ScrollArea::vertical().id_salt("ws_about").auto_shrink([false, false]).show(ui, |ui| self.shown_ui(ui, desk));
            return wish;
        }
        let list_w = if narrow { ui.available_width() } else { px(ui, 330.0).min(ui.available_width() * 0.4) };
        let mut clicked = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(list_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(list_w, height));
                let want = self.find.trim().to_lowercase();
                let rows: Vec<&ItemLine> =
                    self.lines.iter().filter(|l| (!self.own_only || l.own) && (want.is_empty() || l.name.to_lowercase().contains(&want))).collect();
                if rows.is_empty() {
                    ui.weak(if self.own_only { "none of your own yet" } else { "nothing like that" });
                }
                let line = ui.spacing().interact_size.y;
                egui::ScrollArea::vertical().id_salt(("ws_list", self.kind().table())).auto_shrink([false, false]).show_rows(ui, line, rows.len(), |ui, range| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    for l in &rows[range] {
                        let on = self.shown.as_ref().is_some_and(|d| d.id == Some(l.id));
                        let text = if l.own { format!("{}  (custom)", l.name) } else { l.name.clone() };
                        if ui.selectable_label(on, text).clicked() {
                            clicked = Some(l.id);
                        }
                    }
                });
            });
            if narrow {
                return;
            }
            ui.separator();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("ws_about").auto_shrink([false, false]).show(ui, |ui| self.shown_ui(ui, desk));
            });
        });
        if let Some(id) = clicked {
            self.message = None;
            self.select(runtime, db, id);
        }
        wish
    }

    fn shown_ui(&self, ui: &mut egui::Ui, desk: Desk) {
        let Some(d) = &self.shown else { return };
        self.about_ui(ui, d);
        if let Some(id) = d.id {
            books::line(ui, d.kind().table(), id);
        }
        if desk.player() {
            return;
        }
        if d.secret {
            ui.weak("only you hand it out");
        }
        if d.party.is_some() {
            ui.weak(format!("only in {}", campaign(&self.lists.parties, d.party.as_deref())));
        }
    }

    /// What players ask for, to look at and to answer.
    fn asked_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, requests: &[ItemRequest]) {
        if requests.is_empty() {
            return;
        }
        let mut look = None;
        ui.label(header(ui, "PLAYERS ASK FOR"));
        egui::ScrollArea::vertical().id_salt("ws_asked").max_height(px(ui, 150.0)).auto_shrink([false, true]).show(ui, |ui| {
            for q in requests {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("look at it").clicked() {
                        look = Some(q.clone());
                    }
                    ui.strong(q.draft.name.as_str());
                    ui.label(format!("({}), {} in {}", q.draft.kind().many(), q.player, q.party));
                    if !q.note.is_empty() {
                        ui.weak(format!("\"{}\"", q.note));
                    }
                });
            }
        });
        ui.separator();
        let Some(q) = look else { return };
        self.kind = Some(q.draft.kind());
        self.shown = None;
        let mut draft = q.draft.clone();
        draft.party = Some(q.party_id.clone());
        // (what it was made from may be gone since)
        if let Err(e) = runtime.block_on(db.trim_item(&mut draft)) {
            self.message = Some((false, e.to_string()));
        }
        self.confirm_delete = false;
        self.loaded = false;
        let mut e = Editor::new(draft, format!("{} asks for this in {}", q.player, q.party));
        e.answers = Some((q, String::new()));
        self.editor = Some(e);
    }

    /// What they asked for. One to take back or to put away.
    fn mine_ui(&mut self, ui: &mut egui::Ui, requests: &[ItemRequest]) -> Option<String> {
        if requests.is_empty() {
            return None;
        }
        let (mut drop, mut change) = (None, None);
        ui.label(header(ui, "YOU ASKED FOR"));
        egui::ScrollArea::vertical().id_salt("ws_mine").max_height(px(ui, 170.0)).auto_shrink([false, true]).show(ui, |ui| {
            for q in requests {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(q.draft.name.as_str());
                    ui.label(format!("in {}:", q.party));
                    match q.state {
                        AskState::Waiting => ui.label("waits for the GM"),
                        AskState::Approved => ui.colored_label(OK, "approved: you can add it to a character now"),
                        AskState::Declined => ui.colored_label(WARN, "declined"),
                    };
                    if !q.answer.is_empty() {
                        ui.label(format!("\"{}\"", q.answer));
                    }
                    if q.state != AskState::Approved && ui.button("change it").clicked() {
                        change = Some(q.clone());
                    }
                    if ui.button(if q.state == AskState::Waiting { "take it back" } else { "put away" }).clicked() {
                        drop = Some(q.id.clone());
                    }
                });
            }
        });
        ui.separator();
        if let Some(q) = change {
            self.kind = Some(q.draft.kind());
            (self.shown, self.message, self.loaded) = (None, None, false);
            let mut e = Editor::new(q.draft, "changing what you asked for".into());
            e.ask = Some((q.party_id, q.id, q.note));
            self.editor = Some(e);
        }
        drop
    }

    fn edit(&mut self, mut draft: ItemDraft, title: String, desk: Desk) {
        self.message = None;
        self.confirm_delete = false;
        let mut ask = None;
        if let Desk::Player { parties, .. } = desk {
            (draft.secret, draft.party) = (false, None);
            ask = Some((parties.first().map(|(id, _)| id.clone()).unwrap_or_default(), fallout_db::new_id(), String::new()));
        }
        let mut e = Editor::new(draft, title);
        e.ask = ask;
        self.editor = Some(e);
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, desk: Desk) -> Wish {
        let Some(mut e) = self.editor.take() else { return Wish::None };
        ui.heading(format!("{}: {}", self.kind().many(), e.title));
        let mut problem = e.draft.problem();
        let (mut save, mut leave, mut decline) = (false, false, false);
        if let Some((q, words)) = &mut e.answers {
            if !q.note.is_empty() {
                ui.label(format!("\"{}\"", q.note));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("a word to the player");
                ui.add(egui::TextEdit::singleline(words).id_salt("ws_words").char_limit(500).desired_width(px(ui, 320.0)));
            });
        }
        if let (Some((party, _, note)), Desk::Player { parties, .. }) = (&mut e.ask, desk) {
            if !parties.iter().any(|(id, _)| id == party) {
                problem = problem.or(Some("choose the campaign it's for".into()));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("for");
                wrap_combo(ui, 200.0);
                let shown = parties.iter().find(|(id, _)| id == party).map(|(_, n)| n.as_str()).unwrap_or("choose one");
                egui::ComboBox::from_id_salt("ws_for").selected_text(shown).width(px(ui, 200.0)).show_ui(ui, |ui| {
                    for (id, name) in parties {
                        ui.selectable_value(party, id.clone(), name.as_str());
                    }
                });
                ui.label("a word to the GM");
                ui.add(egui::TextEdit::singleline(note).id_salt("ws_words").char_limit(500).desired_width(px(ui, 280.0)));
            });
        }
        let does = match (&e.ask, &e.answers) {
            (Some(_), _) => "send to the GM",
            (_, Some(_)) => "approve",
            _ => "save",
        };
        ui.horizontal_wrapped(|ui| {
            save = ui.add_enabled(problem.is_none() && !self.waits, egui::Button::new(egui::RichText::new(does).strong())).clicked();
            if e.answers.is_some() {
                decline = ui.add_enabled(!self.waits, egui::Button::new("decline")).clicked();
            }
            if e.sure && e.changed() {
                ui.colored_label(WARN, "leave without saving?");
                leave = ui.button("yes, leave").clicked();
                if ui.button("stay").clicked() {
                    e.sure = false;
                }
            } else if ui.add(inverted(ui, "cancel")).clicked() {
                leave = !e.changed();
                e.sure = !leave;
            }
        });
        // always one line, so the page doesn't jump
        match (&self.message, &problem) {
            (Some((ok, text)), _) => ui.colored_label(if *ok { OK } else { WARN }, text.as_str()),
            (None, Some(why)) => ui.weak(why.as_str()),
            _ if self.waits => ui.weak("sending..."),
            (None, None) if e.answers.is_some() => ui.weak("you can change anything first; approved, it's in your custom items"),
            (None, None) => ui.weak(if e.ask.is_some() { "ready to send" } else { "ready to save" }),
        };
        ui.separator();
        let before = e.draft.clone();
        let height = ui.available_height().max(px(ui, 160.0));
        let wide = ui.available_width() > px(ui, 900.0);
        let form_w = if wide { ui.available_width() * 0.62 } else { ui.available_width() };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(form_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("ws_form").auto_shrink([false, false]).show(ui, |ui| {
                    e.form_ui(ui, &self.parts, &self.lists);
                    if !wide {
                        ui.separator();
                        self.about_ui(ui, &e.draft);
                    }
                });
            });
            if wide {
                ui.separator();
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("ws_preview").auto_shrink([false, false]).show(ui, |ui| self.about_ui(ui, &e.draft));
                });
            }
        });
        if before != e.draft {
            self.message = None;
        }
        if leave {
            self.message = None;
            return Wish::None;
        }
        let mut wish = Wish::None;
        if let (true, Some((party, id, note))) = (save, &e.ask) {
            self.waits = true;
            wish = Wish::Send(party.clone(), ItemAsk { id: id.clone(), draft: e.draft.clone(), note: note.clone() });
        } else if let (true, Some((q, words))) = (decline, &e.answers) {
            self.waits = true;
            wish = Wish::Answer(q.id.clone(), None, words.clone());
        } else if let (true, Desk::Gm { web: true, .. }) = (save, desk) {
            // (its id stays, should it be sent again)
            e.draft = e.draft.clone().with_id();
            self.waits = true;
            wish = match &e.answers {
                Some((q, words)) => Wish::Answer(q.id.clone(), Some(e.draft.clone()), words.clone()),
                None => Wish::Save(Box::new(e.draft.clone()), e.saved.id.is_some().then(|| Box::new(e.saved.clone()))),
            };
        } else if save {
            match runtime.block_on(db.save_item_over(&e.draft, e.answers.is_none().then_some(&e.saved))) {
                Ok(id) => {
                    fallout_net::mark_changed(fallout_net::ITEMS);
                    self.load(runtime, db, desk);
                    self.select(runtime, db, id);
                    if let Some((q, words)) = &e.answers {
                        // (once more after trouble on the way, it's the same item)
                        self.waits = true;
                        wish = Wish::Answer(q.id.clone(), Some(e.draft.clone()), words.clone());
                    } else {
                        self.message = Some((true, format!("saved {}", e.draft.name.trim())));
                        return Wish::None;
                    }
                }
                Err(why) => self.message = Some((false, why.to_string())),
            }
        }
        self.editor = Some(e);
        wish
    }
}
