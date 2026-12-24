//! The dice roller (3.4.0): skill tests, combat dice, hit locations and any
//! other dice, in a window over any page (F2 or the top bar). An open
//! character sheet, or a character's turn in an encounter, lends it their
//! numbers.

use std::sync::Arc;

use eframe::egui;
use fallout_core::combat::HitTable;
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Face, Test};
use fallout_core::options::Situation;
use fallout_core::{Attribute, Rng, Skill};

use crate::scale::{px, px_ctx};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

/// The numbers a character lends the roller.
#[derive(Debug, Clone, PartialEq)]
pub struct Lent {
    pub name: String,
    pub of: Situation,
}

fn lent_id() -> egui::Id {
    egui::Id::new("dice_lent")
}

fn open_id() -> egui::Id {
    egui::Id::new("dice_open")
}

/// Offer a character's numbers. `of` is only worked out while the window
/// is open.
pub fn lend(ctx: &egui::Context, name: &str, of: impl FnOnce() -> Situation) {
    if ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false) {
        let lent = Arc::new(Lent { name: name.to_string(), of: of() });
        ctx.data_mut(|d| d.insert_temp(lent_id(), lent));
    }
}

pub struct DiceWindow {
    rng: Rng,
    test: Test,
    count: u32,
    dice: Vec<u32>,
    /// Whose numbers the test uses, for the log.
    label: String,
    /// Whose numbers were put in last.
    lent: String,
    skill: Skill,
    attribute: Attribute,
    combat_count: u32,
    faces: Vec<u32>,
    table: HitTable,
    any: (u32, u32),
    log: Vec<String>,
}

impl Default for DiceWindow {
    fn default() -> Self {
        DiceWindow {
            rng: Rng::from_time(),
            test: Test { target: 10, critical: 1, complication: 20, difficulty: 1 },
            count: 2,
            dice: Vec::new(),
            label: String::new(),
            lent: String::new(),
            skill: Skill::ALL[0],
            attribute: Skill::ALL[0].attribute(),
            combat_count: 3,
            faces: Vec::new(),
            table: HitTable::Human,
            any: (1, 6),
            log: Vec::new(),
        }
    }
}

fn plural(n: u32, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// What a test came to, in a line.
pub(crate) fn verdict(test: &Test, dice: &[u32]) -> String {
    let r = test.result(dice);
    let mut out = format!("{}: ", plural(r.successes, "success", "successes"));
    out.push_str(if r.passed { "passed" } else { "failed" });
    if r.ap > 0 {
        out.push_str(&format!(", {} AP", r.ap));
    }
    if r.complications > 0 {
        out.push_str(&format!(", {}", plural(r.complications, "complication", "complications")));
    }
    out
}

fn combat_verdict(faces: &[u32]) -> String {
    let (damage, effects) = combat_total(faces);
    format!("{damage} damage, {}", plural(effects, "Effect", "Effects"))
}

pub(crate) fn list(dice: &[u32]) -> String {
    dice.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
}

/// A row of dice as buttons. Returns the one clicked.
fn dice_row(ui: &mut egui::Ui, dice: impl Iterator<Item = (String, egui::Color32, bool)>) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (i, (text, color, filled)) in dice.enumerate() {
            let size = [px(ui, 40.0), px(ui, 34.0)];
            let text = egui::RichText::new(text).strong();
            let button = if filled {
                egui::Button::new(text.color(ui.visuals().panel_fill)).fill(color)
            } else {
                egui::Button::new(text.color(color)).stroke(egui::Stroke::new(1.0_f32, color))
            };
            if ui.add_sized(size, button).on_hover_text("roll this one again").clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// A test's dice: misses dim, criticals filled, complications orange. Returns
/// the one clicked, to roll again.
pub(crate) fn test_dice(ui: &mut egui::Ui, test: &Test, dice: &[u32]) -> Option<usize> {
    let (good, weak) = (ui.visuals().strong_text_color(), ui.visuals().weak_text_color());
    let faces: Vec<_> = dice
        .iter()
        .map(|d| {
            let color = match test.face(*d) {
                _ if test.complicates(*d) => WARN,
                Face::Miss => weak,
                _ => good,
            };
            (d.to_string(), color, test.face(*d) == Face::Critical)
        })
        .collect();
    dice_row(ui, faces.into_iter())
}

/// Combat dice, Effects filled. Returns the one clicked, to roll again.
pub(crate) fn combat_dice_row(ui: &mut egui::Ui, faces: &[u32]) -> Option<usize> {
    let (good, weak) = (ui.visuals().strong_text_color(), ui.visuals().weak_text_color());
    let faces: Vec<_> = faces
        .iter()
        .map(|f| match f {
            1 | 2 => (f.to_string(), good, false),
            3 | 4 => ("-".to_string(), weak, false),
            _ => ("1 E".to_string(), good, true),
        })
        .collect();
    dice_row(ui, faces.into_iter())
}

impl DiceWindow {
    /// Another database: whoever lent their numbers may not be in it.
    pub fn forget(&mut self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Arc<Lent>>(lent_id()));
    }

    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            *open = !*open;
        }
        ctx.data_mut(|d| d.insert_temp(open_id(), *open));
        if !*open {
            return;
        }
        let screen = ctx.available_rect();
        let width = px_ctx(ctx, 420.0);
        let shown = egui::Window::new("dice")
            .open(open)
            .default_width(width)
            .default_height(px_ctx(ctx, 540.0).min(screen.height() - 60.0))
            .default_pos(egui::pos2((screen.right() - width - 40.0).max(screen.left()), screen.top() + 40.0))
            .vscroll(true)
            .show(ctx, |ui| self.contents(ui));
        crate::widgets::invert_close(ctx, shown.as_ref());
    }

    fn note(&mut self, text: String) {
        self.log.insert(0, text);
        self.log.truncate(12);
    }

    fn contents(&mut self, ui: &mut egui::Ui) {
        let lent: Option<Arc<Lent>> = ui.data(|d| d.get_temp(lent_id()));
        self.test_ui(ui, lent.as_deref());
        ui.separator();
        self.combat_ui(ui);
        ui.separator();
        self.other_ui(ui);
        if !self.log.is_empty() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("earlier rolls");
                if ui.small_button("clear").clicked() {
                    self.log.clear();
                }
            });
            for line in &self.log {
                ui.weak(line);
            }
        }
    }

    fn use_skill(&mut self, lent: &Lent) {
        let t = lent.of.trained(self.skill);
        self.test.target = (lent.of.special[self.attribute] + t.rank).max(0) as u32;
        self.test.critical = if t.tagged { t.rank.max(1) as u32 } else { 1 };
        self.label = format!("{}, {} + {}", lent.name, self.attribute.abbreviation(), self.skill.name());
    }

    fn test_ui(&mut self, ui: &mut egui::Ui, lent: Option<&Lent>) {
        ui.strong("skill test");
        if let Some(lent) = lent {
            // someone else's sheet or turn: their numbers
            if self.lent != lent.name {
                self.lent = lent.name.clone();
                self.use_skill(lent);
                self.dice.clear();
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}:", lent.name));
                let mut changed = false;
                egui::ComboBox::from_id_salt("dice_skill").selected_text(self.skill.name()).show_ui(ui, |ui| {
                    for s in Skill::ALL {
                        if ui.selectable_label(self.skill == s, s.name()).clicked() {
                            self.skill = s;
                            self.attribute = s.attribute();
                            changed = true;
                        }
                    }
                });
                ui.label("+");
                egui::ComboBox::from_id_salt("dice_attribute")
                    .selected_text(self.attribute.abbreviation())
                    .width(px(ui, 60.0))
                    .show_ui(ui, |ui| {
                        for a in Attribute::ALL {
                            if ui.selectable_label(self.attribute == a, a.abbreviation()).clicked() {
                                self.attribute = a;
                                changed = true;
                            }
                        }
                    });
                changed |= ui.small_button("use").on_hover_text("put their numbers in the test below").clicked();
                if changed {
                    self.use_skill(lent);
                }
                if !lent.of.weapons.is_empty() {
                    egui::ComboBox::from_id_salt("dice_weapon").selected_text("or a weapon").show_ui(ui, |ui| {
                        for w in &lent.of.weapons {
                            let Some(skill) = w.skill else { continue };
                            if ui.selectable_label(false, &w.name).clicked() {
                                self.skill = skill;
                                self.attribute = skill.attribute();
                                self.use_skill(lent);
                                self.test.target = w.target.unwrap_or(self.test.target);
                                self.label = format!("{}, {}", lent.name, w.name);
                                if let Some(n) = w.damage.split_whitespace().next().and_then(|n| n.parse().ok()) {
                                    self.combat_count = n;
                                }
                            }
                        }
                    });
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("target number");
            if ui.add(egui::DragValue::new(&mut self.test.target).range(0..=30)).changed() {
                self.label.clear();
            }
            ui.label("critical up to");
            if ui.add(egui::DragValue::new(&mut self.test.critical).range(1..=20)).on_hover_text("a tag skill's rank, otherwise 1").changed() {
                self.label.clear();
            }
            ui.label("difficulty");
            ui.add(egui::DragValue::new(&mut self.test.difficulty).range(0..=10));
            ui.label("complication from");
            ui.add(egui::DragValue::new(&mut self.test.complication).range(1..=20)).on_hover_text("20, or lower when it's risky");
        });
        ui.horizontal_wrapped(|ui| {
            for n in 1..=5 {
                let r = ui.selectable_label(self.count == n, format!("{n}d20"));
                let r = match n {
                    1 => r.on_hover_text("when you assist"),
                    2 => r,
                    n => r.on_hover_text(format!("{} AP", [1, 3, 6][n as usize - 3])),
                };
                if r.clicked() {
                    self.count = n;
                }
            }
            if ui.button("roll").clicked() {
                self.dice = d20s(&mut self.rng, self.count);
                self.log_test("");
            }
        });
        if self.dice.is_empty() {
            return;
        }
        let test = self.test;
        if let Some(i) = test_dice(ui, &test, &self.dice) {
            self.dice[i] = d20s(&mut self.rng, 1)[0];
            self.log_test("re-rolled: ");
        }
        ui.strong(verdict(&test, &self.dice));
        ui.weak("filled: critical, two successes. Click a die to roll it again.");
    }

    fn log_test(&mut self, how: &str) {
        let who = if self.label.is_empty() { format!("TN {}", self.test.target) } else { format!("{} (TN {})", self.label, self.test.target) };
        self.note(format!("{how}{who}: {} - {}", list(&self.dice), verdict(&self.test, &self.dice)));
    }

    fn combat_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("combat dice");
            ui.add(egui::DragValue::new(&mut self.combat_count).range(1..=40).suffix(" CD"));
            if ui.button("roll").clicked() {
                self.faces = combat_dice(&mut self.rng, self.combat_count);
                self.log_combat("");
            }
            if !self.faces.is_empty() && ui.button("add one").on_hover_text("one more die on this roll").clicked() {
                self.faces.extend(combat_dice(&mut self.rng, 1));
                self.log_combat("one more: ");
            }
        });
        if self.faces.is_empty() {
            return;
        }
        if let Some(i) = combat_dice_row(ui, &self.faces) {
            self.faces[i] = combat_dice(&mut self.rng, 1)[0];
            self.log_combat("re-rolled: ");
        }
        ui.strong(combat_verdict(&self.faces));
    }

    fn log_combat(&mut self, how: &str) {
        self.note(format!("{how}{} CD: {}", self.faces.len(), combat_verdict(&self.faces)));
    }

    fn other_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("hit location");
            egui::ComboBox::from_id_salt("dice_hit").selected_text(self.table.name()).show_ui(ui, |ui| {
                for t in HitTable::ALL {
                    ui.selectable_value(&mut self.table, t, t.name());
                }
            });
            if ui.button("roll").clicked() {
                let roll = self.rng.below(20) + 1;
                self.note(format!("hit location {roll}: {}", self.table.location(roll)));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.strong("any dice");
            ui.add(egui::DragValue::new(&mut self.any.0).range(1..=20));
            ui.label("d");
            ui.add(egui::DragValue::new(&mut self.any.1).range(2..=100));
            if ui.button("roll").clicked() {
                let (n, sides) = self.any;
                let dice: Vec<u32> = (0..n).map(|_| self.rng.below(sides) + 1).collect();
                let total: u32 = dice.iter().sum();
                let each = if n > 1 { format!(" ({})", list(&dice)) } else { String::new() };
                self.note(format!("{n}d{sides}: {total}{each}"));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_read_as_a_line() {
        let t = Test { target: 11, critical: 3, complication: 20, difficulty: 1 };
        assert_eq!(verdict(&t, &[3, 20]), "2 successes: passed, 1 AP, 1 complication");
        assert_eq!(verdict(&t, &[11, 12]), "1 success: passed");
        assert_eq!(verdict(&t, &[12, 13]), "0 successes: failed");
        assert_eq!(combat_verdict(&[2, 5, 6, 3]), "4 damage, 2 Effects");
    }
}
