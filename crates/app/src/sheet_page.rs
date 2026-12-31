//! The character sheet (read-only in 0.2.x; the buttons that change things
//! arrive with 0.3.x and 0.4.x).

use std::collections::HashMap;

use eframe::egui;

use crate::hints::{describe, hint, hint_with, hints_on};
use crate::scale::px;
use fallout_core::derived::{xp_for_level, xp_to_next_level, IMMUNE};
use fallout_core::{
    defenses, derive, effective_facts, junk_weight, adrenaline_active, nerd_rage_active, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, Limb, Loadout, Perk, Skill,
    SkillPlan,
};
use fallout_db::{BackgroundRow, ItemDetails, ItemNames, OriginRow, SpecialRow, TraitRow};

use crate::review_page::weapons_table;
pub use fallout_db::rows::record_inventory;
use crate::widgets::{centered_row, expander, fixed_cell, header, inv_widths};
use fallout_core::equipment::ApparelKind;

pub struct SheetView<'a> {
    pub record: &'a CharacterRecord,
    pub player: &'a str,
    pub party: &'a str,
    /// The party's action points; `None` without a party.
    pub party_ap: Option<i64>,
    pub origin: Option<&'a OriginRow>,
    pub background: Option<&'a BackgroundRow>,
    pub facts: &'a CharacterFacts,
    pub plan: &'a SkillPlan,
    pub perks: &'a [Perk],
    pub traits: &'a HashMap<i64, TraitRow>,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
    /// Worn apparel, and what it adds up to.
    pub worn: &'a [ApparelPiece],
    pub loadout: &'a Loadout,
    pub attributes: &'a [SpecialRow],
    /// A message from the last thing the player tried (a refused equip).
    pub note: Option<&'a str>,
    pub junk_note: Option<&'a str>,
    pub stores: bool,
    /// Why the last equip was refused; shown under the apparel.
    pub equip_note: Option<&'a str>,
    /// Consumable effects that last until ended.
    pub effects: &'a [fallout_db::ActiveEffect],
    pub consumables: &'a HashMap<i64, fallout_core::ConsumableInfo>,
    /// Addiction kinds, to count addictions.
    pub conditions: &'a fallout_db::Conditions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetAction {
    None,
    Close,
    Export,
    Notes,
    /// The character's companion and allies.
    Allies,
    Xp,
    Caps,
    /// A few more or less.
    CapsBy(i64),
    ToggleApparel(usize),
    ToggleModule(usize),
    /// +1 or -1
    Luck(i64),
    Health(i64),
    Rads(i64),
    /// Open the crafting page for them.
    Craft,
    /// Open the stores window.
    Stores,
    /// Junk slot (0 common, 1 uncommon, 2 rare) and +1 or -1.
    Junk(usize, i64),
    /// Specific junk (5.3.0): one more or less, what the generic is, and
    /// breaking down a junk item (which of misc, which way).
    Material(fallout_core::junk::Material, i64),
    SortJunk,
    BreakDown(usize, usize),
    /// Injury slot and +1 or -1.
    Injury(usize, i64),
    /// This much more or less of the ammunition loaded in a weapon.
    WeaponAmmo(usize, i64),
    /// Load a weapon (index) with a kind of ammunition.
    LoadAmmo(usize, i64),
    /// Use one of this consumable.
    UseConsumable(i64),
    /// End an active effect (its id).
    EndEffect(i64),
    LevelUp,
    DeLevel,
    EditWeapons,
    EditItems,
    OpenFatigue,
    OpenAddictions,
    OpenDiseases,
    /// The publications they've read.
    OpenReading,
    /// Open the mods window for this weapon (index into the record's weapons).
    EditWeaponMods(usize),
    /// Open the mods window for this piece of apparel (index into the record's apparel).
    EditApparelMods(usize),
    /// Open the frame window for this power armor frame.
    EditFrame(usize),
    WeaponLegendary(usize),
    ApparelLegendary(usize),
    /// Damage taken by a power armor piece (apparel index), from the DR block.
    PieceDamage { index: usize, lost: i64 },
    /// Ask for an amount of health to add or remove.
    HealthBox,
    /// The same for a power armor piece (apparel index).
    PieceHealthBox(usize),
}

/// Why the maximum HP is lower than it was.
pub(crate) const RADS_HOLD: &str = "each rad takes 1 off their maximum HP until it's cured";

/// [-] 3/5 [+]
pub(crate) fn stepper(ui: &mut egui::Ui, current: i64, max: Option<i64>, delta: &mut Option<i64>) {
    if ui.small_button("-").clicked() {
        *delta = Some(-1);
    }
    match max {
        Some(max) => ui.label(format!("{current}/{max}")),
        None => ui.label(current.to_string()),
    };
    if ui.small_button("+").clicked() {
        *delta = Some(1);
    }
}

/// [-] 3/5 [+] where clicking the number asks for an amount to add or
/// remove. Returns `true` when the number was clicked.
fn health_stepper(ui: &mut egui::Ui, current: i64, max: i64, full: i64, delta: &mut Option<i64>) -> bool {
    if ui.add_enabled(current > 0, egui::Button::new("-").small()).clicked() {
        *delta = Some(-1);
    }
    let number = ui
        .add(egui::Label::new(format!("{current}/{max}")).sense(egui::Sense::click()))
        .on_hover_ui(|ui| {
            ui.label("click to add or remove an amount");
            if full > max {
                ui.label(format!("{full} without rads: {RADS_HOLD}"));
            }
        });
    if ui.add_enabled(current < max, egui::Button::new("+").small()).clicked() {
        *delta = Some(1);
    }
    number.clicked()
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE {
        "imm".to_string()
    } else {
        value.to_string()
    }
}

/// One damage resistance block, three lines: the limb, its resistances, and
/// what is worn on it. In power armor the third line is the frame's piece
/// with its health and damage / repair steppers. `line`: a phone's full-width
/// block, with the name and resistances on one line.
fn limb_block(ui: &mut egui::Ui, v: &SheetView, limb: Limb, line: bool) -> Option<SheetAction> {
    let mut action = None;
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        let layout = if line { egui::Layout::top_down(egui::Align::LEFT) } else { egui::Layout::top_down(egui::Align::Center) };
        // on a phone, rows start at the left
        let row = |ui: &mut egui::Ui, id: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            if line {
                ui.horizontal_wrapped(|ui| add(ui));
            } else {
                centered_row(ui, id, |ui| add(ui));
            }
        };
        ui.with_layout(layout, |ui| {
            let slot = crate::options_panel::INJURY_SLOT_NAMES.iter().position(|n| *n == limb.name());
            let r = defenses(v.facts, v.worn).limbs.get(&limb).copied().unwrap_or_default();
            let resists = |ui: &mut egui::Ui| {
                hint(
                    ui.label(format!("P: {}  E: {}  R: {}", r.physical, r.energy, resistance(r.radiation))),
                    &["dr", "radiation", "critical_hit"],
                );
            };
            row(ui, "limb_name", &mut |ui| {
                hint(ui.label(egui::RichText::new(limb.name()).strong()), &["hit_location", "called_shot"]);
                if let Some(slot) = slot {
                    if ui.small_button("+").on_hover_text("add an injury here").clicked() {
                        action = Some(SheetAction::Injury(slot, 1));
                    }
                }
                if line {
                    resists(ui);
                }
            });
            if !line {
                resists(ui);
            }
            // injuries (also set from encounters)
            if let Some(slot) = slot {
                let n = v.record.injuries[slot];
                if n > 0 {
                    let text = if n > 1 { format!("injured x{n}") } else { "injured".to_string() };
                    let kind = fallout_core::combat::InjuryKind::of(limb.name());
                    row(ui, "limb_injury", &mut |ui| {
                        let label = ui.colored_label(egui::Color32::from_rgb(255, 150, 110), text.as_str());
                        if hints_on(ui.ctx()) {
                            hint(label, &[fallout_core::rules::about_injury(kind), "first_aid", "injury_recovery"]);
                        } else {
                            label.on_hover_text(kind.effect());
                        }
                        if ui.small_button("-").on_hover_text("take one away, once treated").clicked() {
                            action = Some(SheetAction::Injury(slot, -1));
                        }
                    });
                }
            }
            let d = v.details;
            let rec = v.record;
            if let Some(frame) = d.frame_worn(&rec.apparel) {
                let piece = rec.apparel.iter().enumerate().find(|(_, a)| {
                    a.on_frame == Some(frame) && d.apparel.get(&a.apparel_id).is_some_and(|p| p.covers.contains(&limb))
                });
                match piece {
                    Some((i, a)) => {
                        let name = v.names.apparel.get(&a.apparel_id).cloned().unwrap_or_default();
                        let (now, max) = (d.piece_current_health(a), d.piece_health(a));
                        row(ui, &format!("pa_health_{i}"), &mut |ui| {
                            if d.piece_broken(a) {
                                ui.colored_label(egui::Color32::from_rgb(255, 150, 110), format!("{name} (broken)"));
                            } else {
                                ui.label(name.as_str());
                            }
                            let mut delta = None;
                            if health_stepper(ui, now, max, max, &mut delta) {
                                action = Some(SheetAction::PieceHealthBox(i));
                            }
                            if let Some(d) = delta {
                                action = Some(SheetAction::PieceDamage { index: i, lost: (a.health_lost - d).max(0) });
                            }
                        });
                    }
                    None => {
                        ui.label(egui::RichText::new("no piece").weak());
                    }
                }
                return;
            }
            let worn: Vec<&str> = v.worn.iter().filter(|p| p.covers.contains(&limb)).map(|p| p.name.as_str()).collect();
            if worn.is_empty() {
                ui.label(egui::RichText::new("-").weak());
            } else {
                ui.label(worn.join(", "));
            }
        });
    });
    action
}

/// Which of three columns a row of `count` blocks uses: one block in the
/// middle, two at the ends, three across.
fn block_columns(count: usize) -> &'static [usize] {
    match count {
        0 => &[],
        1 => &[1],
        2 => &[0, 2],
        _ => &[0, 1, 2],
    }
}

/// The limbs on a 3 by 4 grid.
fn limb_grid(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let mut action = None;
    let active = Limb::active_for(v.facts.kind());
    let rows: [&[Limb]; 4] = [
        &[Limb::Head, Limb::Optics],
        &[Limb::LeftArm, Limb::Arm1, Limb::Arm2, Limb::Arm3, Limb::RightArm],
        &[Limb::Torso, Limb::Body],
        &[Limb::LeftLeg, Limb::Thruster, Limb::Wheel, Limb::RightLeg],
    ];
    for row in rows {
        let shown: Vec<Limb> = row.iter().copied().filter(|l| active.contains(l)).take(3).collect();
        if shown.is_empty() {
            continue;
        }
        let places = block_columns(shown.len());
        // no room for three: one under the other
        if crate::layout::narrow(ui) {
            for limb in shown {
                action = limb_block(ui, v, limb, true).or(action);
            }
            continue;
        }
        ui.columns(3, |cols| {
            for (limb, column) in shown.iter().zip(places.iter()) {
                if let Some(a) = limb_block(&mut cols[*column], v, *limb, false) {
                    action = Some(a);
                }
            }
        });
    }
    action
}

/// A table whose last column is an equip toggle. Returns the row clicked.
/// Characters a skill line is padded to: the tag mark, the name and its
/// dots, and a two-character rank.
const SKILL_NAME_WIDTH: usize = 17;

/// "* Small Guns........3": tag mark, a space, the name padded with dots, the rank.
fn skill_line(tagged: bool, name: &str, rank: i32) -> String {
    let mark = if tagged { '*' } else { ' ' };
    format!("{mark} {name:.<SKILL_NAME_WIDTH$}{rank:.>2}")
}

/// The header over `skill_line`, with "Rank" ending where the ranks do.
fn skill_header_line() -> String {
    format!("T {:<width$}", "Skill", width = SKILL_NAME_WIDTH + 2 - 4) + "Rank"
}

/// One row of an equipment table.
struct EquipRow {
    /// Its table and id, for its page in the books.
    from: (&'static str, i64),
    name: String,
    weight: String,
    equipped: bool,
    /// A button in place of the [x] toggle ("get in" for a frame), or text
    /// when it can't be toggled ("on frame").
    toggle: Toggle,
    /// Extra buttons after the row, each in its own column so they line up
    /// from table to table: ["mods" or "pieces", "legendary"].
    buttons: [Option<&'static str>; 2],
    /// Hover text on the name (attached mods, legendary effect), if any.
    hover: String,
}

enum Toggle {
    Check,
    Button(&'static str),
    Locked(&'static str),
}

/// What was clicked in an equipment table.
enum EquipClick {
    Toggle(usize),
    Button(usize, &'static str),
}

fn equip_table(ui: &mut egui::Ui, id: &str, title: &str, rows: &[EquipRow]) -> Option<EquipClick> {
    if rows.is_empty() {
        return None;
    }
    let [name_w, weight_w, last_w] = inv_widths(ui);
    let ww = crate::widgets::text_width(rows.iter().map(|r| r.weight.as_str()).chain(["wgt"]));
    let any_buttons = rows.iter().any(|r| r.buttons.iter().any(Option::is_some));
    // short names where there's no room, as in the weapons table
    let narrow = crate::layout::narrow(ui);
    let short = |label: &'static str| match label {
        "mods" => "M",
        "pieces" => "P",
        "legendary" => "L",
        other => other,
    };
    let slot_w = if narrow { [crate::widgets::button_width(ui, 1); 2] } else { [crate::widgets::button_width(ui, 6), crate::widgets::button_width(ui, 9)] };
    let mut clicked = None;
    ui.add_space(px(ui, 4.0));
    egui::Grid::new(("sheet_equip", id)).num_columns(if any_buttons { 5 } else { 3 }).min_col_width(if narrow { 0.0 } else { ui.spacing().interact_size.x }).striped(true).show(ui, |ui| {
        fixed_cell(ui, name_w, |ui| {
            ui.label(header(ui, title));
        });
        fixed_cell(ui, weight_w, |ui| {
            ui.label(header(ui, &crate::widgets::pad_right("wgt", ww)));
        });
        fixed_cell(ui, last_w, |ui| {
            ui.label(header(ui, "eq?"));
        });
        if any_buttons {
            fixed_cell(ui, slot_w[0], |_| {});
            fixed_cell(ui, slot_w[1], |_| {});
        }
        ui.end_row();
        use crate::widgets::cell;
        for (i, row) in rows.iter().enumerate() {
            fixed_cell(ui, name_w, |ui| {
                let label = if row.hover.is_empty() {
                    ui.label(cell(&row.name))
                } else {
                    ui.label(cell(&format!("{} *", row.name))).on_hover_text(&row.hover)
                };
                crate::books::source(label, row.from.0, row.from.1);
            });
            fixed_cell(ui, weight_w, |ui| {
                ui.label(cell(&crate::widgets::pad_right(&row.weight, ww)));
            });
            fixed_cell(ui, last_w, |ui| match row.toggle {
                Toggle::Check => {
                    crate::widgets::button_offset(ui);
                    if ui.selectable_label(row.equipped, if row.equipped { "[x]" } else { "[ ]" }).clicked() {
                        clicked = Some(EquipClick::Toggle(i));
                    }
                }
                Toggle::Button(label) => {
                    crate::widgets::button_offset(ui);
                    if ui.small_button(label).clicked() {
                        clicked = Some(EquipClick::Toggle(i));
                    }
                }
                Toggle::Locked(why) => {
                    crate::widgets::button_offset(ui);
                    // a grayed-out box, ticked while the frame it sits on is worn
                    let _ = ui
                        .add_enabled(false, egui::SelectableLabel::new(row.equipped, if row.equipped { "[x]" } else { "[ ]" }))
                        .on_disabled_hover_text(why);
                }
            });
            if any_buttons {
                for (slot, width) in row.buttons.iter().zip(slot_w) {
                    fixed_cell(ui, width, |ui| {
                        if let Some(label) = slot {
                            if ui.small_button(if narrow { short(*label) } else { *label }).on_hover_text(*label).clicked() {
                                clicked = Some(EquipClick::Button(i, label));
                            }
                        }
                    });
                }
            }
            ui.end_row();
        }
    });
    clicked
}

/// The sheet action for a click in an apparel table (`indexes` maps rows
/// to the record's apparel).
fn apparel_click(click: Option<EquipClick>, indexes: &[usize]) -> Option<SheetAction> {
    match click? {
        EquipClick::Toggle(i) => Some(SheetAction::ToggleApparel(indexes[i])),
        EquipClick::Button(i, "mods") => Some(SheetAction::EditApparelMods(indexes[i])),
        EquipClick::Button(i, "pieces") => Some(SheetAction::EditFrame(indexes[i])),
        EquipClick::Button(i, "legendary") => Some(SheetAction::ApparelLegendary(indexes[i])),
        EquipClick::Button(..) => None,
    }
}

fn shown_name(r: &CharacterRecord) -> &str {
    match r.name.trim() {
        "" => "(unnamed)",
        name => name,
    }
}

/// A part of the sheet that closes, like "what can I do?" (7.3.1). Open
/// until they close it.
fn fold(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).heading())
        .id_salt(("sheet_fold", title))
        .default_open(true)
        .show_unindented(ui, add_contents);
}

/// Where the bottom of the SPECIAL line is on the screen, for `pinned`.
fn special_id() -> egui::Id {
    egui::Id::new("sheet_special_bottom")
}

/// The name and SPECIAL, kept at the top of the page once they've scrolled
/// away (7.3.1). `area` is what's visible of the page; call after it.
pub fn pinned(ui: &mut egui::Ui, v: &SheetView, area: egui::Rect) {
    let Some(special): Option<f32> = ui.data(|d| d.get_temp(special_id())) else { return };
    let gap = ui.spacing().item_spacing;
    let line = ui.text_style_height(&egui::TextStyle::Body).max(ui.text_style_height(&egui::TextStyle::Monospace));
    let height = line * 2.0 + gap.y * 3.0;
    // the lower line takes over where the real one passes it
    if special >= area.top() + height - gap.y {
        return;
    }
    let bar = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), height));
    // what's under it isn't for tapping
    ui.interact(bar, egui::Id::new("sheet_pinned"), egui::Sense::click());
    // (the page shows a little above its area, too)
    let above = egui::vec2(0.0, ui.visuals().clip_rect_margin + 1.0);
    ui.painter().rect_filled(egui::Rect::from_min_max(bar.min - above, bar.max), 0.0, ui.visuals().panel_fill);
    ui.painter().hline(bar.x_range(), bar.bottom(), ui.visuals().widgets.noninteractive.bg_stroke);
    let mut top = ui.new_child(egui::UiBuilder::new().id_salt("sheet_pinned").max_rect(bar).layout(egui::Layout::top_down(egui::Align::LEFT)));
    let ui = &mut top;
    // rows as tall as their text
    ui.spacing_mut().interact_size.y = 0.0;
    ui.add_space(gap.y);
    ui.set_clip_rect(bar.intersect(ui.clip_rect()));
    let r = v.record;
    let eff = effective_facts(v.facts);
    ui.horizontal(|ui| {
        let level = format!("level {}", r.level);
        let room = ui.available_width() - crate::widgets::char_width(ui) * (level.len() + 2) as f32;
        ui.scope(|ui| {
            ui.set_max_width(room.max(0.0));
            ui.add(egui::Label::new(egui::RichText::new(shown_name(r)).strong()).truncate());
        });
        ui.label(egui::RichText::new(level).weak());
    });
    ui.horizontal(|ui| {
        // closer together where the sheet's own line would wrap
        let space = px(ui, if crate::layout::narrow(ui) { 4.0 } else { 12.0 });
        let fits = |chars: f32, space: f32| crate::widgets::char_width(ui) * chars * 7.0 + (space + gap.x) * 7.0 < ui.available_width();
        let (roomy, close) = (fits(7.2, space), fits(5.3, 0.0));
        for a in Attribute::ALL {
            let mark = if eff.special[a] != v.facts.special[a] { "*" } else { "" };
            let (name, value) = (a.abbreviation(), eff.special[a]);
            let text = match (roomy, close) {
                (true, _) => format!("{name}: {value:>2}{mark}"),
                (_, true) => format!("{name} {value}{mark}"),
                _ => format!("{name}{value}{mark}"),
            };
            let label = ui.add(egui::Label::new(egui::RichText::new(text).strong().monospace()).extend());
            hint(label, fallout_core::rules::about_attribute(a));
            if roomy {
                ui.add_space(space);
            }
        }
    });
}

pub fn show(ui: &mut egui::Ui, v: &SheetView) -> SheetAction {
    let mut action = SheetAction::None;
    let r = v.record;
    // what the character is right now: Adrenaline Rush changes STR
    let eff = effective_facts(v.facts);
    let stats = derive(&eff);
    let max_lp = stats.max_luck_points;
    let max_hp = stats.max_health;

    // ---- identity: name on the left, xp in the middle, buttons on the right
    let to_next = xp_to_next_level(r.level, r.xp);
    let close_w = px(ui, 28.0);
    let narrow = crate::layout::narrow(ui);
    if narrow {
        ui.horizontal(|ui| {
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() {
                action = SheetAction::Close;
            }
            if ui.button("export").clicked() {
                action = SheetAction::Export;
            }
            ui.label(egui::RichText::new(format!("level {}  |  xp {}", r.level, r.xp)).strong());
        });
    } else {
        ui.columns(3, |cols| {
            cols[0].horizontal_wrapped(|ui| {
                let name = if r.name.trim().is_empty() { "(unnamed)" } else { r.name.trim() };
                ui.label(egui::RichText::new(format!("{name} - {}", v.player)).heading());
            });
            centered_row(&mut cols[1], "xp_level", |ui| {
                ui.label(egui::RichText::new(format!("xp {}  |  level {}", r.xp, r.level)).strong());
            });
            // a horizontal row first, so the right-to-left layout is one row
            // tall instead of the whole remaining window
            cols[2].horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized([close_w, ui.spacing().interact_size.y], crate::widgets::inverted(ui, "x"))
                        .on_hover_text("close the sheet")
                        .clicked()
                    {
                        action = SheetAction::Close;
                    }
                    if ui.button("export").on_hover_text("save as a JSON file").clicked() {
                        action = SheetAction::Export;
                    }
                });
            });
        });
    }
    let mut xp_ui = |ui: &mut egui::Ui| {
        if to_next <= 0 {
            if ui.button("level up").clicked() {
                action = SheetAction::LevelUp;
            }
        } else {
            ui.label(format!("{to_next} xp to next level"));
        }
        if ui.button("add / remove xp").clicked() {
            action = SheetAction::Xp;
        }
        if r.level > 1 && r.xp < xp_for_level(r.level) && ui.button("de-level").clicked() {
            action = SheetAction::DeLevel;
        }
    };
    let mut notes_clicked = false;
    let mut allies_clicked = false;
    let mut notes_button = |ui: &mut egui::Ui| {
        notes_clicked |= ui.button("notes").on_hover_text("add or change notes").clicked();
    };
    // (companions aren't on the web yet)
    let mut allies_button = |ui: &mut egui::Ui| {
        allies_clicked |= !crate::platform::web() && ui.button("companion / allies").on_hover_text("this character's companion and allies").clicked();
    };
    // three columns only when the buttons in them fit side by side
    // (the middle one is wider with de-level)
    let can_lose = r.level > 1 && r.xp < xp_for_level(r.level);
    let each = if can_lose { 480.0 } else { 380.0 };
    if narrow {
        // who they are on the left, the buttons in a column on the right
        let labels = [("add / remove xp", SheetAction::Xp), ("companion / allies", SheetAction::Allies), ("notes", SheetAction::Notes)];
        let chars = labels.iter().map(|(l, _)| l.len()).max().unwrap_or(0);
        let right = crate::widgets::button_width(ui, chars) + 2.0;
        let left = (ui.available_width() - right - ui.spacing().item_spacing.x).max(px(ui, 80.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(left);
                ui.label(egui::RichText::new(shown_name(r)).heading());
                for line in [v.player, v.party] {
                    if !line.is_empty() {
                        ui.label(line);
                    }
                }
                if to_next > 0 {
                    ui.label(format!("{to_next} xp to next level"));
                } else if ui.button("level up").clicked() {
                    action = SheetAction::LevelUp;
                }
                if can_lose && ui.button("de-level").clicked() {
                    action = SheetAction::DeLevel;
                }
            });
            ui.allocate_ui_with_layout(egui::vec2(right, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                for (label, open) in labels.into_iter().filter(|(_, a)| !(crate::platform::web() && matches!(a, SheetAction::Allies))) {
                    if ui.add_sized([right, ui.spacing().interact_size.y], egui::Button::new(label)).clicked() {
                        action = open;
                    }
                }
            });
        });
    } else if crate::layout::columns_that_fit(ui, each, 3) == 3 {
        ui.columns(3, |cols| {
            cols[0].label(v.party);
            centered_row(&mut cols[1], "xp_next", |ui| xp_ui(ui));
            cols[2].horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // the width of the close button above, so notes lines up with export
                    ui.add_space(close_w + ui.spacing().item_spacing.x);
                    notes_button(ui);
                    allies_button(ui);
                });
            });
        });
    } else {
        ui.label(v.party);
        ui.horizontal_wrapped(|ui| {
            xp_ui(ui);
            allies_button(ui);
            notes_button(ui);
        });
    }
    if notes_clicked {
        action = SheetAction::Notes;
    }
    if allies_clicked {
        action = SheetAction::Allies;
    }
    if let Some(note) = v.note {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 80), note);
    }
    ui.add_space(px(ui, 4.0));
    // origin on the left, background in the middle, the notes on the right
    if narrow {
        expander(
            ui,
            &format!("origin: {}", v.origin.map(|o| o.name.as_str()).unwrap_or("?")),
            v.origin.map(|o| o.description.as_str()).unwrap_or(""),
            v.origin.map(|o| ("origins", o.id)),
        );
        expander(
            ui,
            &format!("background: {}", v.background.map(|b| b.name.as_str()).unwrap_or("?")),
            v.background.map(|b| b.description.as_str()).unwrap_or(""),
            v.background.map(|b| ("backgrounds", b.id)),
        );
        if !r.notes.trim().is_empty() {
            expander(ui, "notes", &r.notes, None);
        }
    } else {
        ui.columns(3, |cols| {
            expander(
                &mut cols[0],
                &format!("origin: {}", v.origin.map(|o| o.name.as_str()).unwrap_or("?")),
                v.origin.map(|o| o.description.as_str()).unwrap_or(""),
                v.origin.map(|o| ("origins", o.id)),
            );
            cols[1].vertical_centered(|ui| {
                expander(
                    ui,
                    &format!("background: {}", v.background.map(|b| b.name.as_str()).unwrap_or("?")),
                    v.background.map(|b| b.description.as_str()).unwrap_or(""),
                    v.background.map(|b| ("backgrounds", b.id)),
                );
            });
            // the notes open here, under the notes button above
            if !r.notes.trim().is_empty() {
                cols[2].with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    expander(ui, "notes", &r.notes, None);
                });
            }
        });
    }

    // ---- special
    ui.separator();
    let special_top = ui.cursor().top();
    let mut special_bottom = special_top;
    ui.horizontal_wrapped(|ui| {
        for a in Attribute::ALL {
            let changed = eff.special[a] != v.facts.special[a];
            // "AGI:" and its number stay together
            if ui.available_size_before_wrap().x < crate::widgets::char_width(ui) * if changed { 8.0 } else { 7.0 } {
                ui.end_row();
            }
            let r = ui.label(
                egui::RichText::new(format!("{}: {:>2}{}", a.abbreviation(), eff.special[a], if changed { "*" } else { "" }))
                    .strong()
                    .monospace(),
            );
            special_bottom = r.rect.bottom();
            hint(r, fallout_core::rules::about_attribute(a));
            ui.add_space(px(ui, if narrow { 4.0 } else { 12.0 }));
        }
        // luck points follow LCK, in one piece
        let luck_width = crate::widgets::button_width(ui, 1) * 2.0 + crate::widgets::char_width(ui) * 17.0 + ui.spacing().item_spacing.x * 4.0;
        if ui.available_size_before_wrap().x < luck_width {
            ui.end_row();
        }
        let mut delta = None;
        ui.horizontal(|ui| {
            stepper(ui, r.luck_points, Some(max_lp as i64), &mut delta);
            hint(
                ui.label("luck points"),
                &["luck_points", "luck_draw", "luck_deck", "luck_timing", "luck_reroll", "luck_junk", "luck_trinket"],
            );
        });
        if let Some(d) = delta {
            action = SheetAction::Luck(d);
        }
        // addictions, diseases and fatigue: on the right, or wrapped onto the
        // next line when there is no room (a right-to-left layout would push
        // the whole page wider than its window)
        let fatigue = r.needs.total_fatigue() + v.facts.conditions.fatigue;
        let addictions = fallout_db::addictions_by_type(v.conditions, &r.addictions).len();
        let buttons = [
            (format!("Fatigue: {fatigue}"), "hunger, thirst, sleep and exposure", SheetAction::OpenFatigue),
            (format!("Diseases: {}", r.diseases.len()), "", SheetAction::OpenDiseases),
            (format!("Addictions: {addictions}"), "", SheetAction::OpenAddictions),
        ];
        let needed: f32 =
            buttons.iter().map(|(t, ..)| crate::widgets::button_width(ui, t.len() + 1) + ui.spacing().item_spacing.x).sum();
        let mut condition_button = |ui: &mut egui::Ui, (text, hover, open): (String, &str, SheetAction)| {
            let mut button = ui.button(text);
            if !hover.is_empty() {
                button = describe(button.on_hover_text(hover), &["fatigue"]);
            }
            if button.clicked() {
                action = open;
            }
        };
        if ui.available_size_before_wrap().x >= needed {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                buttons.into_iter().for_each(|b| condition_button(ui, b));
            });
        } else {
            ui.end_row();
            buttons.into_iter().rev().for_each(|b| condition_button(ui, b));
        }
    });
    ui.data_mut(|d| d.insert_temp(special_id(), special_bottom));
    if adrenaline_active(v.facts) {
        ui.label(egui::RichText::new("* adrenaline rush: strength counts as 10 while hurt").weak());
    }
    if nerd_rage_active(v.facts) {
        ui.label(egui::RichText::new("nerd rage: bonus dr and damage dice while under a quarter health").weak());
    }
    if v.facts.perk_rank(fallout_core::ids::perk::INSPIRATIONAL) > 0 {
        ui.label(egui::RichText::new("inspirational: the party's maximum ap is +1").weak());
    }
    if v.facts.perk_rank(fallout_core::ids::perk::BEWARE_THE_MAN_HANDLER) > 0 {
        ui.label(egui::RichText::new("beware the man handler: the party's maximum ap is +1").weak());
    }
    // ---- perks that only count against some, or at some moments (8.26.0)
    let sometimes = fallout_core::situational(v.facts);
    if !sometimes.is_empty() {
        egui::CollapsingHeader::new(format!("perks that count sometimes ({})", sometimes.len())).id_salt("sheet_sometimes").show(ui, |ui| {
            for (perk, what) in &sometimes {
                ui.horizontal_wrapped(|ui| {
                    ui.label(*perk);
                    ui.weak(what);
                });
            }
        });
    }
    // ---- active effects, each with a button to end it
    if !v.effects.is_empty() {
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("active effects").strong());
        for effect in v.effects {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("end").on_hover_text("this effect has run out").clicked() {
                    action = SheetAction::EndEffect(effect.id);
                }
                ui.label(egui::RichText::new(effect.name.as_str()).strong());
                ui.label(egui::RichText::new(format!("({})", fallout_core::duration_label(&effect.duration))).weak());
                ui.label(effect.effects.join(", "));
            });
        }
    }
    ui.separator();

    // ---- skills and combat
    // skills are narrow, so they get a fixed slice and combat gets the rest;
    // stacked when the window is narrow
    let side_by_side = crate::layout::columns_that_fit(ui, 460.0, 2) >= 2;
    let skills_ui = |ui: &mut egui::Ui, some: &[Skill]| {
        ui.label(egui::RichText::new(skill_header_line()).monospace().strong().color(ui.visuals().panel_fill).background_color(ui.visuals().strong_text_color()));
        for &skill in some {
            let line = skill_line(v.plan.is_tagged(skill), skill.name(), v.plan.effective(skill));
            let (rank, a) = (v.plan.effective(skill), skill.attribute());
            // a tagged skill's critical range is its rank
            let crit = if v.plan.is_tagged(skill) { rank.max(1) } else { 1 };
            let lead = format!(
                "usually {} + {}: target number {}, critical on {}",
                a.abbreviation(),
                skill.name(),
                eff.special[a] + rank,
                if crit > 1 { format!("{crit} or less") } else { "1".to_string() }
            );
            hint_with(
                ui.label(egui::RichText::new(line).monospace()),
                &lead,
                fallout_core::rules::about_skill(skill),
            );
        }
    };
    let mut combat_ui = |ui: &mut egui::Ui| {
        let poison = resistance(defenses(v.facts, v.worn).poison);
        // the same three columns as the damage resistance blocks below,
        // each value centered over its column
        let cell = |ui: &mut egui::Ui, label: &str, value: String, about: &[&str]| {
            ui.vertical_centered(|ui| {
                hint(ui.label(egui::RichText::new(label).weak()), about);
                hint(ui.label(egui::RichText::new(value).strong()), about);
            });
        };
        ui.columns(3, |cols| {
            cell(&mut cols[0], "defense", stats.defense.to_string(), &["defense", "defend"]);
            cell(&mut cols[1], "initiative", stats.initiative.to_string(), &["initiative", "turn_order", "turn"]);
            cell(&mut cols[2], "melee modifier", format!("+{} CD", stats.melee_damage.base), &["melee_bonus", "combat_dice"]);
        });
        ui.add_space(px(ui, 4.0));
        ui.columns(3, |cols| {
            cell(&mut cols[0], "poison dr", poison, &["dr"]);
            cols[1].vertical_centered(|ui| {
                hint(ui.label(egui::RichText::new("health").weak()), &["health", "rest", "stimpak", "dying"]);
            });
            centered_row(&mut cols[1], "health", |ui| {
                let mut delta = None;
                if health_stepper(ui, r.current_health, max_hp as i64, fallout_core::derived::full_health(&eff) as i64, &mut delta) {
                    action = SheetAction::HealthBox;
                }
                if let Some(d) = delta {
                    action = SheetAction::Health(d);
                }
            });
            cols[2].vertical_centered(|ui| {
                hint(ui.label(egui::RichText::new("radiation").weak()), &["radiation"]);
            });
            centered_row(&mut cols[2], "radiation", |ui| {
                let mut delta = None;
                stepper(ui, r.rad_points, None, &mut delta);
                if let Some(d) = delta {
                    action = SheetAction::Rads(d);
                }
            });
        });
        ui.add_space(px(ui, 6.0));
        if let Some(a) = limb_grid(ui, v) {
            action = a;
        }
    };
    if side_by_side {
        let skills_width = px(ui, 260.0).min(ui.available_width() * 0.4);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(skills_width, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_width(skills_width);
                    skills_ui(ui, &Skill::ALL);
                },
            );
            let rest = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(rest, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(rest);
                combat_ui(ui);
            });
        });
    } else {
        // side by side in two halves where a line fits twice (most phones)
        let line = crate::widgets::char_width(ui) * (SKILL_NAME_WIDTH + 5) as f32;
        if ui.available_width() >= line * 2.0 {
            let (left, right) = Skill::ALL.split_at(Skill::ALL.len().div_ceil(2));
            ui.columns(2, |cols| {
                // (columns justify their text otherwise)
                for (ui, some) in cols.iter_mut().zip([left, right]) {
                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| skills_ui(ui, some));
                }
            });
        } else {
            skills_ui(ui, &Skill::ALL);
        }
        ui.add_space(px(ui, 8.0));
        combat_ui(ui);
    }

    // ---- actions, AP and luck (3.1.2)
    ui.separator();
    crate::options_panel::show(
        ui,
        &crate::options_panel::Who {
            record: r,
            facts: v.facts,
            plan: v.plan,
            perks: v.perks,
            traits: v.traits,
            details: v.details,
            names: v.names,
            party_ap: v.party_ap,
            dying: false,
            in_combat: false,
        },
    );

    // ---- weapons
    ui.separator();
    fold(ui, "weapons", |ui| {
        if r.weapons.is_empty() {
            ui.label("no weapons");
        } else {
            let mut clicked = None;
            weapons_table(ui, "sheet", &r.weapons, v.facts, v.plan, v.details, v.names, &r.ammo, Some(&mut clicked));
            match clicked {
                Some((i, crate::review_page::WeaponButton::Mods)) => action = SheetAction::EditWeaponMods(i),
                Some((i, crate::review_page::WeaponButton::Legendary)) => action = SheetAction::WeaponLegendary(i),
                Some((i, crate::review_page::WeaponButton::Ammo(d))) => action = SheetAction::WeaponAmmo(i, d),
                Some((i, crate::review_page::WeaponButton::Load(ammo))) => action = SheetAction::LoadAmmo(i, ammo),
                None => {}
            }
        }
        if ui.button("add / remove weapons").clicked() {
            action = SheetAction::EditWeapons;
        }
    });

    // ---- inventory
    ui.separator();
    fold(ui, "inventory", |ui| {
        let (split, on_top) = (kept(ui, SPLIT, true), kept(ui, TOOLS_ON_TOP, false));
        let mut found = if on_top { inventory_tools(ui, v, stats.max_carry_weight) } else { None };
        // two columns (everything else | apparel) or one, as ticked; too
        // narrow for the buttons beside the apparel: one column all the same
        if split && ui.available_width() >= px(ui, 1040.0) {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                let left = [junk_row(ui, v), ammo_items(ui, v), other_items(ui, v)];
                let ui = &mut cols[1];
                let right = [caps_row(ui, v), apparel_items(ui, v)];
                found = found.take().or(left.into_iter().chain(right).flatten().next());
            });
        } else {
            let all = [caps_row(ui, v), junk_row(ui, v), ammo_items(ui, v), apparel_items(ui, v), other_items(ui, v)];
            found = found.or(all.into_iter().flatten().next());
        }
        if !on_top {
            ui.add_space(px(ui, 6.0));
            found = inventory_tools(ui, v, stats.max_carry_weight).or(found);
        }
        if let Some(a) = found {
            action = a;
        }
    });

    // ---- traits and perks
    ui.separator();
    ui.label(egui::RichText::new("traits").heading());
    ui.horizontal_wrapped(|ui| {
        for id in &r.trait_ids {
            match v.traits.get(id) {
                Some(t) => expander(ui, &t.name, &t.description, Some(("traits", *id))),
                None => {
                    ui.label(format!("trait {id}"));
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("perks").heading());
        let read = ui.button(format!("publications read: {}", r.reading.len()));
        if read.on_hover_text("books and magazines, and the perks they teach").clicked() {
            action = SheetAction::OpenReading;
        }
    });
    if r.perks.is_empty() {
        ui.label("no perks");
    }
    let perk_cols = crate::layout::columns_that_fit(ui, 420.0, 3);
    ui.columns(perk_cols, |cols| {
        for (i, (id, rank)) in r.perks.iter().enumerate() {
            let ui = &mut cols[i % perk_cols];
            match v.perks.iter().find(|p| p.id == *id) {
                Some(p) => {
                    let title = if p.ranks > 1 {
                        format!("{} (rank {rank})", p.name)
                    } else {
                        p.name.clone()
                    };
                    expander(ui, &title, &fallout_core::render_description(&p.description, *rank as u32), Some(("perks", *id)));
                }
                None => {
                    ui.label(format!("perk {id}"));
                }
            }
        }
    });

    // ---- nothing below this
    ui.add_space(px(ui, 24.0));
    crate::widgets::thick_line(ui);
    ui.vertical_centered(|ui| ui.weak("end of the sheet"));
    ui.add_space(px(ui, 60.0));
    action
}

// ---------------------------------------------------------------- inventory

/// Choices about the inventory that are remembered.
const SPLIT: &str = "sheet_split_inventory";
const TOOLS_ON_TOP: &str = "sheet_inventory_tools_on_top";

fn kept(ui: &egui::Ui, key: &'static str, usually: bool) -> bool {
    ui.data_mut(|d| *d.get_persisted_mut_or(egui::Id::new(key), usually))
}

/// The weight, "add / remove items" and how the inventory is laid out: under
/// it, or over it when they'd rather.
fn inventory_tools(ui: &mut egui::Ui, v: &SheetView, most: i32) -> Option<SheetAction> {
    let mut action = None;
    let junk = junk_weight(v.facts) as i64;
    let weight = crate::options_panel::total_weight(v.record, v.facts, v.details);
    let narrow = crate::layout::narrow(ui);
    ui.horizontal_wrapped(|ui| {
        hint(ui.label(format!("weight {weight} / {most} (junk {junk})")), &["carry_weight", "overencumbered"]);
        if ui.button("add / remove items").clicked() {
            action = Some(SheetAction::EditItems);
        }
        for (key, usually, shown, label, tip) in [
            (SPLIT, true, !narrow, "two columns", "apparel in its own column, when there's room"),
            (TOOLS_ON_TOP, false, true, "this row on top", "the weight and \"add / remove items\" over the inventory instead of under it"),
        ] {
            let mut on = kept(ui, key, usually);
            if shown && ui.checkbox(&mut on, label).on_hover_text(tip).changed() {
                ui.data_mut(|d| d.insert_persisted(egui::Id::new(key), on));
            }
        }
    });
    action
}

fn caps_row(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("caps:");
        let step = if ui.input(|i| i.modifiers.shift) { 10 } else { 1 };
        let caps = v.record.caps;
        if ui.add_enabled(caps > 0, egui::Button::new("-").small()).on_hover_text("shift: 10").clicked() {
            action = Some(SheetAction::CapsBy(-step));
        }
        ui.label(caps.to_string());
        if ui.small_button("+").on_hover_text("shift: 10").clicked() {
            action = Some(SheetAction::CapsBy(step));
        }
        if ui.button("add / remove caps").clicked() {
            action = Some(SheetAction::Caps);
        }
        if v.stores && ui.button("stores").on_hover_text("the stores the GM has opened in the game you joined").clicked() {
            action = Some(SheetAction::Stores);
        }
    });
    action
}

fn junk_row(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let r = v.record;
    if r.specific_junk {
        return crate::junk_ui::section(ui, r, v.junk_note);
    }
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        hint(ui.label("junk:"), &["junk_find", "salvage", "luck_junk"]);
        for (slot, label) in ["common", "uncommon", "rare"].iter().enumerate() {
            if slot > 0 {
                ui.label("|");
            }
            let mut delta = None;
            stepper(ui, r.junk[slot], None, &mut delta);
            hint(ui.label(*label), &[["mat_common", "mat_uncommon", "mat_rare"][slot]]);
            if let Some(d) = delta {
                action = Some(SheetAction::Junk(slot, d));
            }
        }
        if ui.button("craft").on_hover_text("what they can make with these").clicked() {
            action = Some(SheetAction::Craft);
        }
    });
    action
}

fn name_of(map: &HashMap<i64, String>, id: i64, what: &str) -> String {
    map.get(&id).cloned().unwrap_or_else(|| format!("{what} {id}"))
}

fn ids(items: &[(i64, u32)]) -> Vec<i64> {
    items.iter().map(|(id, _)| *id).collect()
}

fn stack_rows(items: &[(i64, u32)], names: &HashMap<i64, String>, weights: &HashMap<i64, i64>, what: &str) -> Vec<(String, String, String)> {
    items
        .iter()
        .map(|(id, qty)| (name_of(names, *id, what), weights.get(id).copied().unwrap_or(0).to_string(), qty.to_string()))
        .collect()
}

fn inv_table(ui: &mut egui::Ui, id: &str, title: &str, rows: Vec<(String, String, String)>, third: &str, from: (&str, &[i64])) {
    crate::widgets::inv_table(ui, id, title, rows, third, from)
}

/// `None` for "nothing clicked".
fn clicked(action: SheetAction) -> Option<SheetAction> {
    if matches!(action, SheetAction::None) {
        None
    } else {
        Some(action)
    }
}

fn ammo_items(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let r = v.record;
    inv_table(ui, "ammo", "ammo", stack_rows(&r.ammo, &v.names.ammo, &v.details.ammo_weight, "ammo"), "qty", ("ammo", &ids(&r.ammo)));
    None
}

/// Apparel, grouped by type, and the equip note.
fn apparel_items(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let r = v.record;
    let mut action = SheetAction::None;
    // apparel grouped by type, each group its own table
    for kind in [
        ApparelKind::Armor,
        ApparelKind::PowerArmor,
        ApparelKind::RobotArmor,
        ApparelKind::Headgear,
        ApparelKind::Outfit,
        ApparelKind::Clothing,
    ] {
        let mut indexes: Vec<usize> = Vec::new();
        let mut rows: Vec<EquipRow> = Vec::new();
        for (i, a) in r.apparel.iter().enumerate() {
            let this_kind = v.details.apparel.get(&a.apparel_id).map(|p| p.kind);
            if this_kind != Some(kind) {
                continue;
            }
            indexes.push(i);
            rows.push(apparel_row(v, a));
        }
        if let Some(a) = apparel_click(equip_table(ui, kind.label(), kind.label(), &rows), &indexes) {
            action = a;
        }
    }
    // anything whose type is not known is still listed
    let unknown: Vec<usize> = (0..r.apparel.len())
        .filter(|i| !v.details.apparel.contains_key(&r.apparel[*i].apparel_id))
        .collect();
    let unknown_rows: Vec<EquipRow> = unknown.iter().map(|i| apparel_row(v, &r.apparel[*i])).collect();
    if let Some(a) = apparel_click(equip_table(ui, "other", "apparel", &unknown_rows), &unknown) {
        action = a;
    }
    if let Some(note) = v.equip_note {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 80), note);
    }
    clicked(action)
}

/// Consumables, robot modules, gear, carried mods and misc.
fn other_items(ui: &mut egui::Ui, v: &SheetView) -> Option<SheetAction> {
    let r = v.record;
    let mut action = SheetAction::None;
    // consumables, each with a use button
    if !r.consumables.is_empty() {
        let [name_w, weight_w, last_w] = inv_widths(ui);
        ui.add_space(px(ui, 4.0));
        egui::Grid::new("sheet_consumables").num_columns(4).striped(true).show(ui, |ui| {
            fixed_cell(ui, name_w, |ui| {
                hint(ui.label(header(ui, "consumable")), &["take_chem", "food_drink", "stimpak"]);
            });
            let ww = crate::widgets::text_width(
                r.consumables
                    .iter()
                    .map(|(id, _)| v.details.consumable_weight.get(id).copied().unwrap_or(0).to_string())
                    .collect::<Vec<_>>()
                    .iter()
                    .map(String::as_str)
                    .chain(["wgt"]),
            );
            let qw = crate::widgets::text_width(
                r.consumables.iter().map(|(_, q)| q.to_string()).collect::<Vec<_>>().iter().map(String::as_str).chain(["qty"]),
            );
            fixed_cell(ui, weight_w, |ui| {
                ui.label(header(ui, &crate::widgets::pad_right("wgt", ww)));
            });
            fixed_cell(ui, last_w, |ui| {
                ui.label(header(ui, &crate::widgets::pad_right("qty", qw)));
            });
            ui.label("");
            ui.end_row();
            for (id, qty) in &r.consumables {
                let info = v.consumables.get(id);
                fixed_cell(ui, name_w, |ui| {
                    let mut label = ui.label(crate::widgets::cell(&name_of(&v.names.consumables, *id, "consumable")));
                    if let Some(info) = info {
                        let mut what: Vec<String> = Vec::new();
                        if info.heals > 0 {
                            what.push(format!("heals {}", info.heals));
                        }
                        if info.rads > 0 {
                            what.push(format!("{} rads", info.rads));
                        }
                        what.extend(info.effects.iter().cloned());
                        if !what.is_empty() {
                            label = label.on_hover_text(format!("{} ({})", what.join(", "), fallout_core::duration_label(&info.duration)));
                        }
                    }
                    crate::books::source(label, "consumables", *id);
                });
                fixed_cell(ui, weight_w, |ui| {
                    ui.label(crate::widgets::cell(&crate::widgets::pad_right(
                        &v.details.consumable_weight.get(id).copied().unwrap_or(0).to_string(),
                        ww,
                    )));
                });
                fixed_cell(ui, last_w, |ui| {
                    ui.label(crate::widgets::cell(&crate::widgets::pad_right(&qty.to_string(), qw)));
                });
                if ui.add_enabled(*qty > 0 && info.is_some(), egui::Button::new("use")).clicked() {
                    action = SheetAction::UseConsumable(*id);
                }
                ui.end_row();
            }
        });
    }
    let module_rows: Vec<EquipRow> = r
        .modules
        .iter()
        .map(|m| EquipRow {
            from: ("robot_modules", m.module_id),
            name: name_of(&v.names.robot_modules, m.module_id, "module"),
            weight: v.details.module_weight.get(&m.module_id).copied().unwrap_or(0).to_string(),
            equipped: m.equipped,
            toggle: Toggle::Check,
            buttons: [None, None],
            hover: String::new(),
        })
        .collect();
    if let Some(EquipClick::Toggle(i)) = equip_table(ui, "modules", "module", &module_rows) {
        action = SheetAction::ToggleModule(i);
    }
    inv_table(ui, "gear", "gear", stack_rows(&r.gear, &v.names.gear, &v.details.gear_weight, "gear"), "qty", ("gear", &ids(&r.gear)));
    inv_table(ui, "mods", "mods", crate::mods_window::carried_rows(r, v.details, v.names), "qty", ("", &[]));
    if !r.misc.is_empty() {
        ui.add_space(px(ui, 4.0));
        ui.label(egui::RichText::new("misc").strong());
        for item in &r.misc {
            ui.label(item.as_str());
        }
    }
    clicked(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_lines_pad_with_dots_and_line_up() {
        assert_eq!(skill_line(true, "Small Guns", 3), "* Small Guns........3");
        assert_eq!(skill_line(false, "Energy Weapons", 12), "  Energy Weapons...12");
        assert_eq!(skill_header_line(), "T Skill          Rank");
        assert_eq!(skill_line(false, "Speech", 0).len(), skill_header_line().len());
    }

    #[test]
    fn rows_of_blocks_use_the_middle_or_the_ends() {
        assert_eq!(block_columns(1), &[1]);
        assert_eq!(block_columns(2), &[0, 2]);
        assert_eq!(block_columns(3), &[0, 1, 2]);
    }
}

/// A piece of apparel as an equipment row: weight with its mods, its
/// buttons (mods, legendary; a frame's pieces and get in / out), and its
/// mods and legendary effect on hover.
fn apparel_row(v: &SheetView, a: &fallout_core::OwnedApparel) -> EquipRow {
    let d = v.details;
    let own = d.apparel_weight.get(&a.apparel_id).copied().unwrap_or(0);
    let mods: i64 = a.mod_ids.iter().map(|m| d.apparel_mods.get(m).map(|x| x.weight).unwrap_or(0)).sum();
    let legendary = a.legendary_id.and_then(|l| d.armor_legendary.iter().find(|x| x.id == l));
    let base = v.names.apparel.get(&a.apparel_id).cloned().unwrap_or_else(|| format!("apparel {}", a.apparel_id));
    let name = match legendary {
        Some(l) => format!("{} {base}", l.name),
        None => base,
    };
    let mut hover = crate::mods_window::apparel_mods_tooltip(d, &a.mod_ids);
    if let Some(l) = legendary {
        if !hover.is_empty() {
            hover.push('\n');
        }
        hover.push_str(&format!("legendary: {}: {}", l.name, l.effect));
    }
    let frame = d.frames.contains(&a.apparel_id);
    let buttons = if frame {
        [Some("pieces"), None]
    } else {
        [d.apparel_mod_slots.contains_key(&a.apparel_id).then_some("mods"), Some("legendary")]
    };
    // a piece on a frame shows as worn while the frame is
    let equipped = match a.on_frame {
        Some(f) => v.record.apparel.get(f).is_some_and(|x| x.equipped),
        None => a.equipped,
    };
    EquipRow {
        from: ("apparel", a.apparel_id),
        name,
        weight: (own + mods).to_string(),
        equipped,
        toggle: if frame {
            Toggle::Button(if a.equipped { "get out" } else { "get in" })
        } else if a.on_frame.is_some() {
            Toggle::Locked("on a power armor frame")
        } else {
            Toggle::Check
        },
        buttons,
        hover,
    }
}
