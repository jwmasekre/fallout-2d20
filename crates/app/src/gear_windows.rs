//! The power armor frame window (pieces from the inventory onto the frame,
//! getting in and out) and the legendary effect window (one effect on a
//! weapon or piece of apparel). They only say what the player asked for;
//! the caller writes it.

use eframe::egui;

use crate::scale::px;
use crate::widgets::header;
use fallout_core::{ApparelKind, CharacterRecord, Limb};
use fallout_db::{ItemDetails, ItemNames, ModKind};

/// Where pieces go on a frame.
pub const FRAME_LIMBS: [Limb; 6] = [Limb::Head, Limb::Torso, Limb::LeftArm, Limb::RightArm, Limb::LeftLeg, Limb::RightLeg];

pub struct GearView<'a> {
    pub record: &'a CharacterRecord,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
}

fn apparel_name(view: &GearView, index: usize) -> String {
    let id = view.record.apparel[index].apparel_id;
    view.names.apparel.get(&id).cloned().unwrap_or_else(|| format!("apparel {id}"))
}

/// The apparel index of the piece on `frame` at `limb`, if any.
pub fn piece_at(view: &GearView, frame: usize, limb: Limb) -> Option<usize> {
    view.record
        .apparel
        .iter()
        .enumerate()
        .find(|(_, a)| a.on_frame == Some(frame) && view.details.apparel.get(&a.apparel_id).is_some_and(|p| p.covers.contains(&limb)))
        .map(|(i, _)| i)
}

// ---------------------------------------------------------------- frame

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAction {
    /// Put the piece on the frame, taking off what was there.
    Attach { piece: usize, replacing: Option<usize> },
    Detach(usize),
    /// Get in (true) or out.
    SetIn(bool),
    /// Damage taken by a piece (0 = full health).
    SetDamage { piece: usize, lost: i64 },
    /// Every piece on the frame back to full health.
    RepairAll,
    /// Ask for an amount of health to add to or remove from a piece.
    HealthBox(usize),
}

/// Returns `false` once closed.
pub fn frame_window(
    ctx: &egui::Context,
    view: &GearView,
    frame: usize,
    note: Option<&str>,
    action: &mut Option<FrameAction>,
) -> bool {
    let Some(owned) = view.record.apparel.get(frame) else {
        return false;
    };
    let d = view.details;
    let screen = ctx.screen_rect().height();
    let mut open = true;
    egui::Window::new(format!("power armor: {}", apparel_name(view, frame)))
        .id(egui::Id::new("frame_window"))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::layout::window_width(ctx, 760.0))
        .max_height(screen * 0.8)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let inside = owned.equipped;
                ui.label(if inside { "you are in this power armor" } else { "you are not in this power armor" });
                if ui.button(if inside { "get out" } else { "get in" }).clicked() {
                    *action = Some(FrameAction::SetIn(!inside));
                }
            });
            if let Some(note) = note {
                ui.colored_label(egui::Color32::from_rgb(255, 150, 110), note);
            }
            ui.label(
                egui::RichText::new("while in power armor its pieces replace the damage resistance of the apparel you wear").weak(),
            );
            ui.add_space(px(ui, 6.0));
            egui::ScrollArea::vertical()
                .max_height((screen * 0.55).min(crate::scale::px_ctx(ctx, 460.0)))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("frame_grid").num_columns(5).striped(true).show(ui, |ui| {
                        for h in ["location", "piece", "DR (phys / en / rad)", "health (now / max)", ""] {
                            ui.label(header(ui, h));
                        }
                        ui.end_row();
                        for limb in FRAME_LIMBS {
                            ui.label(limb.name());
                            match piece_at(view, frame, limb) {
                                Some(i) => {
                                    let piece = &view.record.apparel[i];
                                    let worn = d.worn_piece(piece);
                                    let mods = if piece.mod_ids.is_empty() { String::new() } else { " *".to_string() };
                                    let label = ui.label(format!("{}{mods}", apparel_name(view, i)));
                                    if !piece.mod_ids.is_empty() {
                                        let _ = label.on_hover_text(crate::mods_window::apparel_mods_tooltip(d, &piece.mod_ids));
                                    }
                                    let broken = d.piece_broken(piece);
                                    let dr = worn.map(|p| format!("{} / {} / {}", p.physical, p.energy, p.radiation)).unwrap_or_default();
                                    if broken {
                                        ui.colored_label(egui::Color32::from_rgb(255, 150, 110), format!("broken ({dr})"));
                                    } else {
                                        ui.label(dr);
                                    }
                                    ui.horizontal(|ui| {
                                        let max = d.piece_health(piece);
                                        let now = d.piece_current_health(piece);
                                        if ui.add_enabled(now > 0, egui::Button::new("-").small()).on_hover_text("damage").clicked() {
                                            *action = Some(FrameAction::SetDamage { piece: i, lost: piece.health_lost + 1 });
                                        }
                                        if ui
                                            .add(egui::Label::new(format!("{now:>2} / {max}")).sense(egui::Sense::click()))
                                            .on_hover_text("click to add or remove an amount")
                                            .clicked()
                                        {
                                            *action = Some(FrameAction::HealthBox(i));
                                        }
                                        if ui.add_enabled(now < max, egui::Button::new("+").small()).on_hover_text("repair").clicked() {
                                            *action = Some(FrameAction::SetDamage { piece: i, lost: (piece.health_lost - 1).max(0) });
                                        }
                                    });
                                    if ui.small_button("take off").clicked() {
                                        *action = Some(FrameAction::Detach(i));
                                    }
                                }
                                None => {
                                    ui.label(egui::RichText::new("-").weak());
                                    ui.label("");
                                    ui.label("");
                                    ui.label("");
                                }
                            }
                            ui.end_row();
                        }
                    });
                    let damaged = view.record.apparel.iter().any(|a| a.on_frame == Some(frame) && a.health_lost > 0);
                    if ui.add_enabled(damaged, egui::Button::new("repair all")).clicked() {
                        *action = Some(FrameAction::RepairAll);
                    }
                    ui.label(egui::RichText::new("a piece at 0 health is broken and gives no damage resistance until repaired").weak());
                    // pieces in the inventory, by location
                    ui.add_space(px(ui, 8.0));
                    ui.label(egui::RichText::new("power armor pieces in the inventory").strong());
                    let mut any = false;
                    for limb in FRAME_LIMBS {
                        let free: Vec<usize> = view
                            .record
                            .apparel
                            .iter()
                            .enumerate()
                            .filter(|(_, a)| a.on_frame.is_none() && !d.frames.contains(&a.apparel_id))
                            .filter(|(_, a)| {
                                d.apparel
                                    .get(&a.apparel_id)
                                    .is_some_and(|p| p.kind == ApparelKind::PowerArmor && p.covers.contains(&limb))
                            })
                            .map(|(i, _)| i)
                            .collect();
                        if free.is_empty() {
                            continue;
                        }
                        any = true;
                        let current = piece_at(view, frame, limb);
                        for i in free {
                            ui.horizontal(|ui| {
                                let verb = if current.is_some() { "swap in" } else { "put on" };
                                if ui.small_button(verb).clicked() {
                                    *action = Some(FrameAction::Attach { piece: i, replacing: current });
                                }
                                let piece = &view.record.apparel[i];
                                let dr = d
                                    .worn_piece(piece)
                                    .map(|p| format!("{} / {} / {}", p.physical, p.energy, p.radiation))
                                    .unwrap_or_default();
                                ui.label(format!("{}: {}", limb.name(), apparel_name(view, i)));
                                ui.label(
                                    egui::RichText::new(format!(
                                        "DR {dr}, health {} / {}",
                                        d.piece_current_health(piece),
                                        d.piece_health(piece)
                                    ))
                                    .weak(),
                                );
                            });
                        }
                    }
                    if !any {
                        ui.label(egui::RichText::new("none; add power armor pieces from add / remove items, apparel").weak());
                    }
                });
            ui.add_space(px(ui, 6.0));
            if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                open = false;
            }
        });
    open
}

// ---------------------------------------------------------------- legendary

pub struct LegendaryWindow {
    pub kind: ModKind,
    pub index: usize,
    filter: String,
    /// The last roll: (number rolled, out of, effect id).
    rolled: Option<(usize, usize, i64)>,
}

impl LegendaryWindow {
    pub fn new(kind: ModKind, index: usize) -> LegendaryWindow {
        LegendaryWindow { kind, index, filter: String::new(), rolled: None }
    }
}

/// `Some(effect)` to set, `None` to clear; the outer `Option` is whether
/// anything was clicked.
pub type LegendaryAction = Option<Option<i64>>;

/// The item's name and current effect, for the window.
fn legendary_target(view: &GearView, w: &LegendaryWindow) -> Option<(String, i64, Option<i64>)> {
    match w.kind {
        ModKind::Weapon => {
            let item = view.record.weapons.get(w.index)?;
            let name = view.names.weapons.get(&item.weapon_id).cloned().unwrap_or_else(|| format!("weapon {}", item.weapon_id));
            Some((name, item.weapon_id, item.legendary_id))
        }
        ModKind::Apparel => {
            let item = view.record.apparel.get(w.index)?;
            Some((apparel_name(view, w.index), item.apparel_id, item.legendary_id))
        }
    }
}

/// Returns `false` once closed.
pub fn legendary_window(ctx: &egui::Context, view: &GearView, w: &mut LegendaryWindow, action: &mut LegendaryAction) -> bool {
    let Some((name, item_id, current)) = legendary_target(view, w) else {
        return false;
    };
    let d = view.details;
    let weapon = w.kind == ModKind::Weapon;
    let list = if weapon { &d.weapon_legendary } else { &d.armor_legendary };
    let screen = ctx.screen_rect().height();
    let mut open = true;
    let legendary_kind = if weapon { "weapon_legendary" } else { "armor_legendary" };
    egui::Window::new(format!("legendary: {name}"))
        .id(egui::Id::new("legendary_window"))
        .collapsible(false)
        .resizable(true)
        .default_width(crate::layout::window_width(ctx, 680.0))
        .max_height(screen * 0.8)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            match current.and_then(|c| list.iter().find(|l| l.id == c)) {
                Some(l) => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&l.name).strong());
                        if ui.small_button("remove").clicked() {
                            *action = Some(None);
                        }
                    });
                    ui.label(l.effect.as_str());
                    crate::books::line(ui, legendary_kind, l.id);
                }
                None => {
                    ui.label("no legendary effect");
                }
            }
            ui.separator();
            // a flat roll: every effect that fits is equally likely
            let options = d.legendary_options(weapon, item_id);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!options.is_empty(), egui::Button::new(format!("roll (1 in {})", options.len())))
                    .clicked()
                {
                    let n = fallout_core::Rng::from_time().below(options.len() as u32) as usize;
                    w.rolled = Some((n + 1, options.len(), options[n].id));
                }
                if let Some((n, of, rolled)) = w.rolled {
                    if let Some(l) = list.iter().find(|l| l.id == rolled) {
                        ui.label(format!("rolled {n} of {of}: {}", l.name));
                        if ui.add_enabled(current != Some(rolled), egui::Button::new("set")).clicked() {
                            *action = Some(Some(rolled));
                            w.rolled = None;
                        }
                    }
                }
            });
            if let Some(l) = w.rolled.and_then(|(_, _, r)| list.iter().find(|l| l.id == r)) {
                ui.label(egui::RichText::new(l.effect.as_str()).weak());
            }
            ui.separator();
            ui.label(egui::RichText::new("effects for this item (only one at a time)").strong());
            ui.horizontal(|ui| {
                ui.label("search");
                ui.add(egui::TextEdit::singleline(&mut w.filter).desired_width(px(ui, 220.0)));
            });
            let needle = w.filter.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height((screen * 0.5).min(crate::scale::px_ctx(ctx, 420.0)))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for l in options.iter().copied() {
                        if !needle.is_empty() && !l.name.to_lowercase().contains(&needle) && !l.effect.to_lowercase().contains(&needle) {
                            continue;
                        }
                        ui.horizontal_wrapped(|ui| {
                            let verb = if current.is_some() { "swap" } else { "set" };
                            if ui.add_enabled(current != Some(l.id), egui::Button::new(verb).small()).clicked() {
                                *action = Some(Some(l.id));
                            }
                            crate::books::source(ui.label(egui::RichText::new(&l.name).strong()), legendary_kind, l.id);
                            ui.label(egui::RichText::new(&l.effect).weak());
                        });
                    }
                });
            ui.add_space(px(ui, 6.0));
            if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                open = false;
            }
        });
    open
}

#[cfg(not(target_os = "android"))]
#[path = "tui/page_gear.rs"]
pub(crate) mod tui;
