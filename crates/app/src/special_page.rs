//! The SPECIAL assignment page: pick an array (or custom points), assign
//! values, choose the Gifted attributes. All rules live in `fallout_core`.

use eframe::egui;

use crate::scale::px;
use fallout_core::special::{ASSIGN_MIN, GIFTED_PICKS};
use fallout_core::{
    final_special, final_value, Attribute, AttributeLimits, OriginKind, Special, SpecialAssignment,
    SpecialMode, SpecialModifiers,
};
use fallout_db::SpecialRow;

/// What was saved, to tell later whether the page changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    assignment: SpecialAssignment,
    gifted: Vec<Attribute>,
}

#[derive(Clone)]
pub struct SpecialPage {
    assignment: SpecialAssignment,
    gifted: Vec<Attribute>,
    /// Intense Training boosts, one per rank. The perk page manages these.
    trained: Vec<Attribute>,
    kind: OriginKind,
    has_gifted: bool,
}

fn mode_label(mode: SpecialMode) -> String {
    match mode.preset() {
        Some(values) => {
            let list: Vec<String> = values.iter().map(|v| v.to_string()).collect();
            format!("{} ({})", mode.label(), list.join(","))
        }
        None => mode.label().to_string(),
    }
}

impl SpecialPage {
    pub fn new(kind: OriginKind, has_gifted: bool) -> SpecialPage {
        SpecialPage {
            assignment: SpecialAssignment::new(SpecialMode::Balanced, AttributeLimits::for_origin(kind)),
            gifted: Vec::new(),
            trained: Vec::new(),
            kind,
            has_gifted,
        }
    }

    /// Rebuilds a saved page. The array the values came from is not stored,
    /// so the assignment comes back as custom values (every valid assignment
    /// is a valid custom one). `None` when the saved numbers cannot be
    /// explained (for example a boost that was skipped at a maximum).
    pub fn restored(
        kind: OriginKind,
        has_gifted: bool,
        final_special: &Special,
        gifted: &[Attribute],
        trained: &[Attribute],
    ) -> Option<SpecialPage> {
        let mut page = SpecialPage::new(kind, has_gifted);
        let limits = page.limits();
        let mut values = [0i32; 7];
        for a in Attribute::ALL {
            let boosts = gifted.iter().chain(trained.iter()).filter(|x| **x == a).count() as i32;
            values[a.index()] = final_special[a] - limits.bonus(a) - boosts;
        }
        page.assignment.set_custom_values(values).ok()?;
        page.gifted = gifted.to_vec();
        page.trained = trained.to_vec();
        Some(page)
    }

    /// The same assignment under another origin's limits, as near as they
    /// allow. Training belongs to the perks.
    pub fn carried(kind: OriginKind, has_gifted: bool, from: &SpecialPage) -> SpecialPage {
        let mut page = SpecialPage::new(kind, has_gifted);
        if let Some(base) = from.assignment.base_special() {
            let mut wanted = base;
            for a in Attribute::ALL {
                wanted[a] += page.limits().bonus(a);
            }
            page.suggest(&wanted);
        }
        if has_gifted {
            page.gifted = from.gifted.clone();
        }
        page
    }

    /// Starts from someone else's SPECIAL, as near as the rules allow.
    pub fn suggest(&mut self, wanted: &Special) {
        self.assignment.suggest(wanted);
    }

    /// The page was built for this origin kind and trait set. A different
    /// origin means different limits, so it starts over.
    pub fn matches(&self, kind: OriginKind, has_gifted: bool) -> bool {
        self.kind == kind && self.has_gifted == has_gifted
    }

    fn limits(&self) -> AttributeLimits {
        *self.assignment.limits()
    }

    fn mods(&self) -> SpecialModifiers {
        SpecialModifiers {
            gifted: self.gifted.clone(),
            trained: self.trained.clone(),
        }
    }

    /// Everything assigned, and the gifted picks made when the trait is there.
    pub fn is_complete(&self) -> bool {
        self.assignment.is_complete() && (!self.has_gifted || self.gifted.len() == GIFTED_PICKS)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            assignment: self.assignment.clone(),
            gifted: self.gifted.clone(),
        }
    }

    pub fn gifted(&self) -> &[Attribute] {
        &self.gifted
    }

    /// One entry per rank of Intense Training.
    pub fn trained(&self) -> &[Attribute] {
        &self.trained
    }

    /// Can one more Intense Training rank go into this attribute?
    pub fn can_train(&self, a: Attribute) -> bool {
        match self.final_special() {
            Some(current) => current[a] < self.limits().final_max(a),
            None => false,
        }
    }

    pub fn add_training(&mut self, a: Attribute) -> bool {
        if self.can_train(a) {
            self.trained.push(a);
            true
        } else {
            false
        }
    }

    /// Takes back one rank of Intense Training from this attribute.
    pub fn remove_training(&mut self, a: Attribute) -> bool {
        match self.trained.iter().position(|x| *x == a) {
            Some(pos) => {
                self.trained.remove(pos);
                true
            }
            None => false,
        }
    }

    pub fn clear_training(&mut self) {
        self.trained.clear();
    }

    /// The final SPECIAL, once complete.
    pub fn final_special(&self) -> Option<Special> {
        if !self.is_complete() {
            return None;
        }
        let base = self.assignment.base_special()?;
        Some(final_special(&base, &self.limits(), &self.mods()))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, info: &[SpecialRow]) {
        ui.heading("special assignment");
        ui.add_space(px(ui, 8.0));

        ui.horizontal_wrapped(|ui| {
            for mode in SpecialMode::ALL {
                let selected = self.assignment.mode() == mode;
                if ui.radio(selected, mode_label(mode)).clicked() && !selected {
                    self.assignment.set_mode(mode);
                }
            }
        });
        ui.add_space(px(ui, 6.0));

        if self.assignment.mode() == SpecialMode::Custom {
            ui.label(format!("Points remaining: {}", self.assignment.points_remaining()));
        } else {
            let values: Vec<String> = self
                .assignment
                .remaining_values()
                .iter()
                .map(|v| format!("[{v}]"))
                .collect();
            ui.label(format!("Available: {}", values.join(" ")));
        }
        ui.add_space(px(ui, 6.0));

        for a in Attribute::ALL {
            let row = info.iter().find(|r| r.id == a.id());
            self.attribute_row(ui, a, row);
        }

        if self.has_gifted {
            ui.separator();
            ui.label(egui::RichText::new("gifted: choose two attributes to raise by 1").strong());
            ui.horizontal_wrapped(|ui| {
                for a in Attribute::ALL {
                    let mut on = self.gifted.contains(&a);
                    let enabled = on || self.gifted.len() < GIFTED_PICKS;
                    ui.add_enabled_ui(enabled, |ui| {
                        if ui.checkbox(&mut on, a.name()).changed() {
                            if on {
                                self.gifted.push(a);
                            } else {
                                self.gifted.retain(|x| *x != a);
                            }
                        }
                    });
                }
            });
            ui.label(format!("{} of {} chosen", self.gifted.len(), GIFTED_PICKS));
        }

        ui.separator();
        if self.is_complete() {
            ui.label("all values assigned");
        } else if !self.assignment.is_complete() {
            ui.label("assign every attribute to continue");
        } else {
            ui.label("choose both gifted attributes to continue");
        }
    }

    fn attribute_row(&mut self, ui: &mut egui::Ui, a: Attribute, row: Option<&SpecialRow>) {
        let limits = self.limits();
        let mods = self.mods();
        let name = row.map(|r| r.name.as_str()).unwrap_or(a.name());
        let description = row.map(|r| r.description.as_str()).unwrap_or("");

        ui.horizontal(|ui| {
            let label = ui.add_sized(
                [130.0, 22.0],
                egui::Label::new(egui::RichText::new(name).strong()).sense(egui::Sense::hover()),
            );
            if !description.is_empty() {
                label.on_hover_text(description);
            }

            let current = self.assignment.value(a);
            if self.assignment.mode() == SpecialMode::Custom {
                let value = current.unwrap_or(0);
                let can_decrease = value > ASSIGN_MIN;
                let can_increase = value < limits.assign_max(a) && self.assignment.points_remaining() > 0;
                if ui.add_enabled(can_decrease, egui::Button::new("-")).clicked() {
                    self.assignment.decrease(a);
                }
                ui.label(egui::RichText::new(format!("{value:>2}")).monospace());
                if ui.add_enabled(can_increase, egui::Button::new("+")).clicked() {
                    self.assignment.increase(a);
                }
            } else {
                let options = self.assignment.assignable_options(a);
                let mut picked: Option<i32> = None;
                let mut cleared = false;
                let text = current.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
                egui::ComboBox::from_id_salt(("special_combo", a.index()))
                    .selected_text(text)
                    .width(px(ui, 56.0))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_none(), "-").clicked() {
                            cleared = true;
                        }
                        for v in &options {
                            if ui.selectable_label(current == Some(*v), v.to_string()).clicked() {
                                picked = Some(*v);
                            }
                        }
                    });
                if cleared {
                    self.assignment.clear(a);
                }
                if let Some(v) = picked {
                    let _ = self.assignment.assign(a, v);
                }
            }

            let result = match self.assignment.value(a) {
                Some(v) => {
                    let value = final_value(v, a, &limits, &mods);
                    format!("-> {} ({:+})", value, value - v)
                }
                None => "-> -".to_string(),
            };
            ui.label(egui::RichText::new(result).monospace());
            ui.label(egui::RichText::new(format!("max {}", limits.final_max(a))).weak());
        });
    }
}

#[cfg(computer)]
#[path = "tui/page_special.rs"]
pub(crate) mod tui;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_special_page_comes_back_with_the_same_numbers() {
        let mut page = SpecialPage::new(OriginKind::Human, true);
        page.assignment.set_custom_values([9, 8, 5, 5, 5, 4, 4]).unwrap();
        page.gifted = vec![Attribute::Luck, Attribute::Agility];
        page.trained = vec![Attribute::Strength];
        let saved = page.final_special().unwrap();

        let restored = SpecialPage::restored(
            OriginKind::Human,
            true,
            &saved,
            page.gifted(),
            page.trained(),
        )
        .unwrap();
        assert!(restored.is_complete());
        assert_eq!(restored.final_special(), Some(saved));
    }

    #[test]
    fn super_mutant_bonuses_are_taken_out_before_restoring() {
        let mut page = SpecialPage::new(OriginKind::SuperMutant, false);
        page.assignment.set_custom_values([6, 6, 6, 5, 5, 6, 6]).unwrap();
        let saved = page.final_special().unwrap();
        let restored = SpecialPage::restored(OriginKind::SuperMutant, false, &saved, &[], &[]).unwrap();
        assert_eq!(restored.final_special(), Some(saved));
    }

    #[test]
    fn numbers_that_cannot_be_explained_are_not_restored() {
        let bad = Special::new([1, 1, 1, 1, 1, 1, 1]);
        assert!(SpecialPage::restored(OriginKind::Human, false, &bad, &[], &[]).is_none());
    }
}
