//! The review page: everything about the character before it is accepted.
//! Read-only; the values come from `fallout_core` and the earlier pages.

use std::collections::{BTreeMap, HashMap};

use eframe::egui;

use crate::hints::{hint, trait_list};
use crate::scale::px;
use crate::widgets::{expander, inv_table, pairs_grid, special_strip};
use fallout_core::derived::IMMUNE;
use fallout_core::{
    derive, ApparelPiece, Attribute, CharacterFacts, Inventory, Loadout, OriginKind, Perk, Skill, SkillPlan, WeaponItem,
};
pub(crate) use fallout_db::rows::{carried_weight, weapon_rows, WeaponRow};
use fallout_db::{ItemDetails, ItemNames, SkillRow, SpecialRow, TraitRow};

pub struct ReviewView<'a> {
    pub name: &'a str,
    pub level: u32,
    pub xp: u64,
    pub origin: &'a str,
    pub background: &'a str,
    pub kind: OriginKind,
    pub facts: &'a CharacterFacts,
    pub plan: &'a SkillPlan,
    pub perks: &'a [Perk],
    pub ranks: &'a BTreeMap<i64, u32>,
    pub choices: &'a BTreeMap<i64, String>,
    pub traits: &'a HashMap<i64, TraitRow>,
    pub inventory: &'a Inventory,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
    pub pieces: &'a [ApparelPiece],
    pub loadout: &'a Loadout,
    pub skills: &'a [SkillRow],
    pub attributes: &'a [SpecialRow],
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(px(ui, 10.0));
    ui.label(egui::RichText::new(title).heading());
    ui.separator();
}

fn kv(ui: &mut egui::Ui, key: &str, value: impl Into<String>) {
    ui.label(key);
    ui.label(egui::RichText::new(value.into()).strong());
    ui.end_row();
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE {
        "immune".to_string()
    } else {
        value.to_string()
    }
}

use fallout_db::rows::range_name;

/// Widest line of a weapon's name in the table (prefixes from mods make
/// names like "Hair Trigger Long High Capacity 25mm Grenade APW").
const NAME_LINE: usize = 24;

/// Packs words onto lines of at most `width` characters (a word longer
/// than that gets a line of its own).
fn wrap_words(text: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.is_empty() {
            line = word.to_string();
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}

/// The rules behind a column of the weapons table.
fn weapon_rules(column: &str) -> &'static [&'static str] {
    match column {
        "skill" | "TN" => &["attack_steps", "test"],
        "T" => &["critical"],
        "damage" => &["combat_dice", "ap_damage", "extra_ammo", "critical_hit"],
        "effects" => &["combat_dice"],
        "type" => &["dr", "radiation"],
        "rate" | "ammo" => &["extra_ammo"],
        "range" => &["range", "within_reach"],
        "wgt" => &["carry_weight"],
        _ => &[],
    }
}

/// How to attack with this weapon.
fn attack_rules(row: &WeaponRow) -> &'static [&'static str] {
    row.skill_kind.map(fallout_core::rules::about_skill).unwrap_or(&[])
}

/// A number that isn't the weapon's own (8.26.0): underlined, and hovering
/// tells where it comes from.
fn explained(ui: &mut egui::Ui, text: String, changed: bool, why: &[String]) -> egui::Response {
    // only the text, not the spaces that line it up
    let (start, inner) = (text.len() - text.trim_start().len(), text.trim());
    let color = ui.visuals().text_color();
    let format = egui::TextFormat { font_id: egui::TextStyle::Body.resolve(ui.style()), color, ..Default::default() };
    let marked = egui::TextFormat { underline: egui::Stroke::new(px(ui, 1.0), color), ..format.clone() };
    let mut job = egui::text::LayoutJob::default();
    job.append(&text[..start], 0.0, format.clone());
    job.append(inner, 0.0, if changed { marked } else { format.clone() });
    job.append(&text[start + inner.len()..], 0.0, format);
    let r = ui.label(job);
    if why.is_empty() { r } else { r.on_hover_text(why.join("\n")) }
}

/// Layout pixels the full table needs before it is cut off.
const WEAPON_TABLE_WIDTH: f32 = 1150.0;
/// Extra room for the M (mods) and L (legendary) buttons.
const MOD_BUTTON_WIDTH: f32 = 60.0;

/// The weapons table, shared by the review page and the character sheet.
/// Wide enough: one row per weapon. Narrower: one card per weapon, so
/// nothing is hidden behind a scroll bar.
/// A button beside a weapon on the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponButton {
    Mods,
    Legendary,
    /// This much more or less of the ammunition it has loaded.
    Ammo(i64),
    /// Load it with this kind.
    Load(i64),
}

/// "10mm" to swap it for another kind, and how much of it is carried.
fn ammo_ui(ui: &mut egui::Ui, w: &WeaponItem, carried: &[(i64, u32)], details: &ItemDetails) -> Option<WeaponButton> {
    let a = details.weapon_ammo(w)?;
    let have = |id: i64| carried.iter().filter(|(i, _)| *i == id).map(|(_, q)| *q).sum::<u32>();
    let name = |id: i64| details.ammo.get(&id).map(|k| k.name.clone()).unwrap_or_else(|| format!("ammo {id}"));
    let mut out = None;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    let shown = wrap_words(&name(a.loaded), 14);
    if a.fits.len() > 1 {
        let button = ui.menu_button(shown, |ui| {
            egui::ScrollArea::vertical().max_height(px(ui, 420.0)).show(ui, |ui| {
                // what they carry first, then what else would fit
                for carried in [true, false] {
                    let list: Vec<i64> = a.fits.iter().copied().filter(|id| (have(*id) > 0) == carried).collect();
                    if !carried && !list.is_empty() {
                        ui.weak("none carried");
                    }
                    for id in list {
                        let text = if carried { format!("{} ({})", name(id), have(id)) } else { name(id) };
                        let r = ui.selectable_label(id == a.loaded, text);
                        let what = details.ammo_effects(a.usual, id).join("\n");
                        let r = if what.is_empty() { r } else { r.on_hover_text(what) };
                        if r.clicked() {
                            out = Some(WeaponButton::Load(id));
                            ui.close_menu();
                        }
                    }
                }
            });
        });
        button.response.on_hover_text("load another kind");
    } else {
        ui.label(crate::widgets::cell(&shown));
    }
    ui.horizontal(|ui| {
        let step = if ui.input(|i| i.modifiers.shift) { 10 } else { 1 };
        let n = have(a.loaded);
        if ui.add_enabled(n > 0, egui::Button::new("-").small()).on_hover_text("shift: 10").clicked() {
            out = Some(WeaponButton::Ammo(-step));
        }
        let text = egui::RichText::new(n.to_string());
        ui.label(if n == 0 { text.color(egui::Color32::from_rgb(255, 150, 90)) } else { text });
        if ui.small_button("+").on_hover_text("shift: 10").clicked() {
            out = Some(WeaponButton::Ammo(step));
        }
    });
    out
}

///
/// With `mod_clicked`, each weapon gets a "legendary" button and, if it takes
/// mods, a "mods" button; the index and button clicked are written there.
pub fn weapons_table(
    ui: &mut egui::Ui,
    id: &str,
    weapons: &[WeaponItem],
    facts: &CharacterFacts,
    plan: &SkillPlan,
    details: &ItemDetails,
    names: &ItemNames,
    carried: &[(i64, u32)],
    mut mod_clicked: Option<&mut Option<(usize, WeaponButton)>>,
) {
    let rows = weapon_rows(weapons, facts, plan, details, names);
    let moddable = |i: usize| weapons.get(i).is_some_and(|w| details.weapon_mod_slots.contains_key(&w.weapon_id));
    let buttons = mod_clicked.is_some();
    let needed = WEAPON_TABLE_WIDTH + if buttons { MOD_BUTTON_WIDTH } else { 0.0 };
    if ui.available_width() >= px(ui, needed) {
        let columns = if buttons { 13 } else { 12 };
        egui::Grid::new((id, "weapons_grid")).num_columns(columns).striped(true).show(ui, |ui| {
            if buttons {
                ui.label("");
            }
            // right-aligned: TN, damage, rate, range, weight; centered:
            // skill, T, type (the font is monospaced, so by padding)
            use crate::widgets::{cell, pad_center, pad_right, text_width};
            let width = |head: &'static str, cells: Vec<&str>| text_width(cells.into_iter().chain([head]));
            let w_skill = width("skill", rows.iter().map(|r| r.skill.as_str()).collect());
            let w_tn = width("TN", rows.iter().map(|r| r.tn.as_str()).collect());
            // with one marked, the others keep a space so the numbers line up
            let marked = rows.iter().any(WeaponRow::damage_star);
            let damages: Vec<String> = rows.iter().map(|r| if marked && !r.damage_star() { format!("{} ", r.damage) } else { r.damage_marked() }).collect();
            let w_damage = damages.iter().map(|d| d.chars().count()).chain(["damage".len()]).max().unwrap_or(0);
            let types: Vec<String> = rows.iter().map(WeaponRow::type_marked).collect();
            let w_type = width("type", types.iter().map(String::as_str).collect());
            let w_rate = width("rate", rows.iter().map(|r| r.rate.as_str()).collect());
            let w_range = width("range", rows.iter().map(|r| r.range.as_str()).collect());
            let w_weight = width("wgt", rows.iter().map(|r| r.weight.as_str()).collect());
            for head in [
                "weapon".to_string(),
                pad_center("skill", w_skill),
                pad_right("TN", w_tn),
                "T".to_string(),
                pad_right("damage", w_damage),
                "effects".to_string(),
                pad_center("type", w_type),
                pad_right("rate", w_rate),
                pad_right("range", w_range),
                "qualities".to_string(),
                "ammo".to_string(),
                pad_right("wgt", w_weight),
            ] {
                let r = ui.label(crate::widgets::header(ui, &head));
                hint(r, weapon_rules(head.trim()));
            }
            ui.end_row();
            for (i, row) in rows.iter().enumerate() {
                if let Some(out) = mod_clicked.as_deref_mut() {
                    ui.horizontal(|ui| {
                        // M keeps its place when a weapon takes no mods, so L lines up
                        if moddable(i) {
                            if ui.small_button("M").on_hover_text("mods").clicked() {
                                *out = Some((i, WeaponButton::Mods));
                            }
                        } else {
                            ui.add_space(crate::widgets::button_width(ui, 1));
                        }
                        if ui.small_button("L").on_hover_text("legendary effect").clicked() {
                            *out = Some((i, WeaponButton::Legendary));
                        }
                    });
                }
                let name = if row.mods.is_empty() {
                    ui.label(cell(&wrap_words(&row.name, NAME_LINE)))
                } else {
                    // a marker that hovering shows more
                    ui.label(cell(&wrap_words(&format!("{} *", row.name), NAME_LINE)))
                };
                let name = if row.mods.is_empty() { name } else { name.on_hover_text(&row.mods) };
                crate::books::source(name, "weapons", weapons[i].weapon_id);
                hint(ui.label(cell(&pad_center(&row.skill, w_skill))), attack_rules(row));
                hint(explained(ui, cell(&pad_right(&row.tn, w_tn)), row.why.tn_changed, &row.why.tn), attack_rules(row));
                ui.label(cell(if row.tagged { "*" } else { " " }));
                let damage = explained(ui, cell(&pad_right(&damages[i], w_damage)), !row.why.damage.is_empty(), &row.why.damage);
                let damage = match row.against_text().filter(|_| row.damage_star()) {
                    Some(text) => damage.on_hover_text(text),
                    None => damage,
                };
                hint(damage, weapon_rules("damage"));
                trait_list(ui, &row.effects, true, true, &row.why.effects);
                let kind = explained(ui, cell(&pad_center(&types[i], w_type)), !row.why.damage_type.is_empty(), &row.why.damage_type);
                if let Some(text) = row.against_text().filter(|_| row.type_star()) {
                    kind.on_hover_text(text);
                }
                hint(explained(ui, cell(&pad_right(&row.rate, w_rate)), !row.why.rate.is_empty(), &row.why.rate), weapon_rules("rate"));
                hint(explained(ui, cell(&pad_right(&row.range, w_range)), !row.why.range.is_empty(), &row.why.range), weapon_rules("range"));
                trait_list(ui, &row.qualities, false, true, &row.why.qualities);
                match mod_clicked.as_deref_mut() {
                    Some(out) if details.weapon_ammo(&weapons[i]).is_some() => {
                        ui.vertical(|ui| {
                            if let Some(b) = ammo_ui(ui, &weapons[i], carried, details) {
                                *out = Some((i, b));
                            }
                        });
                    }
                    _ => {
                        explained(ui, cell(&row.ammo), !row.why.ammo.is_empty(), &row.why.ammo);
                    }
                }
                explained(ui, cell(&pad_right(&row.weight, w_weight)), !row.why.weight.is_empty(), &row.why.weight);
                ui.end_row();
            }
        });
        if rows.iter().any(|r| !r.why.lines().is_empty()) {
            ui.weak("underlined: changed by a mod, a perk or the like; hold the pointer over it for what");
        }
        return;
    }
    for (i, row) in rows.iter().enumerate() {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                crate::books::source(ui.label(egui::RichText::new(&row.name).strong()), "weapons", weapons[i].weapon_id);
                if let Some(out) = mod_clicked.as_deref_mut() {
                    if moddable(i) && ui.small_button("M").on_hover_text("mods").clicked() {
                        *out = Some((i, WeaponButton::Mods));
                    }
                    if ui.small_button("L").on_hover_text("legendary effect").clicked() {
                        *out = Some((i, WeaponButton::Legendary));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                // each part stays in one piece, with a line before it unless
                // it starts a row
                let part = |ui: &mut egui::Ui, text: String| {
                    let gap = ui.spacing().item_spacing.x;
                    let needed = crate::widgets::char_width(ui) * text.chars().count() as f32 + gap * 2.0 + 8.0;
                    if ui.available_size_before_wrap().x < needed {
                        ui.end_row();
                    } else {
                        ui.separator();
                    }
                    ui.add(egui::Label::new(text).extend())
                };
                let tagged = if row.tagged { " (tagged)" } else { "" };
                hint(ui.label(format!("{}: TN {}{tagged}", row.skill, row.tn)), attack_rules(row));
                let damage = part(ui, format!("damage {} {}", row.damage_marked(), row.type_marked()));
                let damage = match row.against_text() {
                    Some(text) => damage.on_hover_text(text),
                    None => damage,
                };
                hint(damage, weapon_rules("damage"));
                hint(part(ui, format!("rate {}", row.rate)), weapon_rules("rate"));
                hint(part(ui, format!("range {}", range_name(&row.range))), weapon_rules("range"));
                part(ui, format!("weight {}", row.weight));
            });
            if !row.effects.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("effects:");
                    trait_list(ui, &row.effects, true, false, &row.why.effects);
                });
            }
            if !row.qualities.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("qualities:");
                    trait_list(ui, &row.qualities, false, false, &row.why.qualities);
                });
            }
            match mod_clicked.as_deref_mut() {
                Some(out) if details.weapon_ammo(&weapons[i]).is_some() => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("ammo:");
                        if let Some(b) = ammo_ui(ui, &weapons[i], carried, details) {
                            *out = Some((i, b));
                        }
                    });
                }
                _ => {
                    ui.label(format!("ammo: {}", row.ammo));
                }
            }
            if !row.mods.is_empty() {
                ui.label(egui::RichText::new(row.mods.replace('\n', "; ")).weak());
            }
            // (nothing to hover with on a phone: it's all there to read)
            for line in row.why.lines() {
                ui.weak(line);
            }
        });
    }
}

pub fn show(ui: &mut egui::Ui, v: &ReviewView) {
    let stats = derive(v.facts);

    ui.heading("character review");
    ui.label("check everything below, then accept the character");

    // ---- identity, in two or more columns
    section(ui, "identity");
    let m = stats.melee_damage;
    let mut melee = format!("+{} CD", m.base);
    if m.unarmed_extra > 0 {
        melee.push_str(&format!(", unarmed +{} CD", m.unarmed_extra));
    }
    if m.sneak_attack_extra > 0 {
        melee.push_str(&format!(", sneak attacks +{} CD", m.sneak_attack_extra));
    }
    let pairs: Vec<(String, String)> = vec![
        ("name".to_string(), if v.name.is_empty() { "(unnamed)".to_string() } else { v.name.to_string() }),
        ("level".to_string(), v.level.to_string()),
        ("xp".to_string(), v.xp.to_string()),
        ("origin".to_string(), v.origin.to_string()),
        ("background".to_string(), v.background.to_string()),
        ("poison damage resistance".to_string(), resistance(stats.damage_resistance.poison)),
        ("defense".to_string(), stats.defense.to_string()),
        ("initiative".to_string(), stats.initiative.to_string()),
        ("health".to_string(), stats.max_health.to_string()),
        ("melee modifier".to_string(), melee),
    ];
    pairs_grid(ui, "review_identity", &pairs);

    // ---- special, one line like the sheet
    section(ui, "special");
    let values: Vec<(Attribute, i32)> = Attribute::ALL.iter().map(|a| (*a, v.facts.special[*a])).collect();
    special_strip(ui, &values);
    ui.label(format!("luck points: {}", stats.max_luck_points));

    // ---- skills
    section(ui, "skills");
    let mut any = false;
    egui::Grid::new("review_skills").num_columns(4).striped(true).show(ui, |ui| {
        for skill in Skill::ALL {
            let value = v.plan.effective(skill);
            if value == 0 && !v.plan.is_tagged(skill) {
                continue;
            }
            any = true;
            let name = v
                .skills
                .iter()
                .find(|r| r.id == skill.id())
                .map(|r| r.name.as_str())
                .unwrap_or(skill.name());
            ui.label(name);
            ui.label(egui::RichText::new(value.to_string()).strong());
            ui.label(egui::RichText::new(skill.attribute().abbreviation()).weak());
            ui.label(if v.plan.is_tagged(skill) { "tagged" } else { "" });
            ui.end_row();
        }
    });
    if !any {
        ui.label("no skills have points");
    }

    // ---- damage resistance and equipment
    section(ui, "damage resistance");
    ui.label("the best equipment is worn: physical first, then energy, then radiation");
    if v.kind.is_robot() {
        ui.label("robots wear robot armor only");
    }
    ui.add_space(px(ui, 4.0));
    // no room for what's worn on a phone; the list below says what covers what
    let narrow = crate::layout::narrow(ui);
    egui::Grid::new("review_limbs").num_columns(if narrow { 4 } else { 5 }).striped(true).show(ui, |ui| {
        ui.label(egui::RichText::new("location").strong());
        ui.label(egui::RichText::new("physical").strong());
        ui.label(egui::RichText::new("energy").strong());
        ui.label(egui::RichText::new("radiation").strong());
        if !narrow {
            ui.label(egui::RichText::new("worn").strong());
        }
        ui.end_row();
        for (limb, dr) in &v.loadout.limbs {
            ui.label(limb.name());
            ui.label(dr.physical.to_string());
            ui.label(dr.energy.to_string());
            ui.label(dr.radiation.to_string());
            let worn: Vec<&str> = v
                .loadout
                .equipped
                .iter()
                .filter_map(|i| v.pieces.get(*i))
                .filter(|p| p.covers.contains(limb))
                .map(|p| p.name.as_str())
                .collect();
            if !narrow {
                ui.label(if worn.is_empty() { "-".to_string() } else { worn.join(", ") });
            }
            ui.end_row();
        }
    });
    ui.add_space(px(ui, 6.0));
    if v.pieces.is_empty() {
        ui.label("no apparel");
    }
    for (i, piece) in v.pieces.iter().enumerate() {
        let worn = v.loadout.equipped.contains(&i);
        let covers: Vec<&str> = piece.covers.iter().map(|l| l.name()).collect();
        ui.label(format!(
            "{} {} ({}): covers {}; DR {}/{}/{}",
            if worn { "[worn]" } else { "[not worn]" },
            piece.name,
            piece.kind.label(),
            if covers.is_empty() { "nothing".to_string() } else { covers.join(", ") },
            piece.physical,
            piece.energy,
            piece.radiation
        ));
    }

    // ---- weapons
    section(ui, "weapons");
    if v.inventory.weapons.is_empty() {
        ui.label("no weapons");
    } else {
        weapons_table(ui, "review", &v.inventory.weapons, v.facts, v.plan, v.details, v.names, &[], None);
        ui.label(
            egui::RichText::new("melee and unarmed weapons include your melee modifier; mod effects are listed, not yet applied to the numbers")
                .weak(),
        );
    }

    // ---- inventory, organized like the sheet
    section(ui, "inventory");
    ui.label(format!("caps {}", v.inventory.caps));
    let name_of = |map: &HashMap<i64, String>, id: i64, what: &str| {
        map.get(&id).cloned().unwrap_or_else(|| format!("{what} {id}"))
    };
    let ids = |items: &BTreeMap<i64, u32>| items.keys().copied().collect::<Vec<i64>>();
    let stack_rows = |items: &BTreeMap<i64, u32>, names: &HashMap<i64, String>, weights: &HashMap<i64, i64>, what: &str| {
        items
            .iter()
            .map(|(id, qty)| {
                (
                    name_of(names, *id, what),
                    weights.get(id).copied().unwrap_or(0).to_string(),
                    qty.to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    inv_table(ui, "ammo", "ammo", stack_rows(&v.inventory.ammo, &v.names.ammo, &v.details.ammo_weight, "ammo"), "qty", ("ammo", &ids(&v.inventory.ammo)));
    let worn_ids: Vec<i64> = v
        .loadout
        .equipped
        .iter()
        .filter_map(|i| v.pieces.get(*i))
        .map(|p| p.id)
        .collect();
    let apparel_rows: Vec<(String, String, String)> = v
        .inventory
        .apparel
        .iter()
        .map(|id| {
            (
                name_of(&v.names.apparel, *id, "apparel"),
                v.details.apparel_weight.get(id).copied().unwrap_or(0).to_string(),
                if worn_ids.contains(id) { "[x]".to_string() } else { "[ ]".to_string() },
            )
        })
        .collect();
    inv_table(ui, "apparel", "apparel", apparel_rows, "eq?", ("apparel", &v.inventory.apparel));
    inv_table(
        ui,
        "consumables",
        "consumable",
        stack_rows(&v.inventory.consumables, &v.names.consumables, &v.details.consumable_weight, "consumable"),
        "qty",
        ("consumables", &ids(&v.inventory.consumables)),
    );
    let module_rows: Vec<(String, String, String)> = v
        .inventory
        .robot_modules
        .iter()
        .map(|id| {
            (
                name_of(&v.names.robot_modules, *id, "module"),
                v.details.module_weight.get(id).copied().unwrap_or(0).to_string(),
                "1".to_string(),
            )
        })
        .collect();
    inv_table(ui, "modules", "module", module_rows, "qty", ("robot_modules", &v.inventory.robot_modules));
    inv_table(ui, "gear", "gear", stack_rows(&v.inventory.gear, &v.names.gear, &v.details.gear_weight, "gear"), "qty", ("gear", &ids(&v.inventory.gear)));
    if !v.inventory.misc.is_empty() {
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("misc").strong());
        for text in &v.inventory.misc {
            ui.label(text.as_str());
        }
    }
    if v.inventory.junk > 0 {
        ui.label(format!("junk: {}", v.inventory.junk));
    }
    ui.add_space(px(ui, 6.0));
    ui.label(
        egui::RichText::new(format!(
            "weight {} / {}",
            carried_weight(v.inventory, v.details),
            stats.max_carry_weight
        ))
        .strong(),
    );

    // ---- traits and perks, like the sheet
    section(ui, "traits");
    ui.label(format!("{} ({})", v.kind.label(), v.origin));
    ui.horizontal_wrapped(|ui| {
        for id in &v.facts.trait_ids {
            match v.traits.get(id) {
                Some(t) => expander(ui, &t.name, &t.description, Some(("traits", *id))),
                None => {
                    ui.label(format!("trait {id}"));
                }
            }
        }
    });
    section(ui, "perks");
    let mut taken: Vec<(&Perk, u32)> = v
        .perks
        .iter()
        .filter_map(|p| v.ranks.get(&p.id).map(|r| (p, *r)))
        .filter(|(_, r)| *r > 0)
        .collect();
    taken.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    if taken.is_empty() {
        ui.label("no perks");
    }
    let perk_cols = crate::layout::columns_that_fit(ui, 420.0, 3);
    ui.columns(perk_cols, |cols| {
        for (i, (perk, rank)) in taken.iter().enumerate() {
            let ui = &mut cols[i % perk_cols];
            let title = if perk.ranks > 1 {
                format!("{} (rank {}/{})", perk.name, rank, perk.ranks)
            } else {
                perk.name.clone()
            };
            let mut text = fallout_core::render_description(&perk.description, *rank);
            if let Some(choice) = v.choices.get(&perk.id) {
                text.push_str(&format!("\nyour choice: {choice}"));
            }
            expander(ui, &title, &text, Some(("perks", perk.id)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_weapon_names_wrap_between_words() {
        assert_eq!(
            wrap_words("Hair Trigger Long High Capacity 25mm Grenade APW *", NAME_LINE),
            "Hair Trigger Long High\nCapacity 25mm Grenade\nAPW *"
        );
        assert_eq!(wrap_words("Combat Knife", NAME_LINE), "Combat Knife");
    }
}
