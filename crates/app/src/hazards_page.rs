//! Traps and hazards (6.2.0): the books' lists with their damage to roll,
//! as a GM tool of its own and inside the encounter tracker.

use eframe::egui;
use fallout_core::hazards::{Hazard, Sort, Strike, HARDER_TO_SPOT, HAZARDS};
use fallout_core::rules::matches;
use fallout_core::Rng;

use crate::books::page_link;
use crate::scale::px;
use crate::widgets::header;

pub struct HazardList {
    search: String,
    sort: Option<Sort>,
    rng: Rng,
    /// The latest roll, for the one it was for.
    last: Option<(&'static str, Strike)>,
}

impl Default for HazardList {
    fn default() -> Self {
        HazardList { search: String::new(), sort: None, rng: Rng::from_time(), last: None }
    }
}

/// "7 damage, 2 Effects: 2 DR ignored"
pub fn strike_text(h: &Hazard, s: &Strike) -> String {
    let mut text = format!("{} {} damage", s.damage, h.type_name());
    if !h.effects.is_empty() && s.effects > 0 {
        let what: Vec<String> = h
            .effects
            .split(", ")
            .map(|e| match e {
                "Piercing" => format!("ignores {} DR", s.piercing),
                "Vicious" => "counted in".to_string(),
                "Persistent" => format!("again for {} round{}", s.effects, if s.effects == 1 { "" } else { "s" }),
                "Blast" => "everyone in the zone".to_string(),
                other => other.to_string(),
            })
            .collect();
        let what = what.join(", ");
        text.push_str(&format!(", {} Effect{}: {what}", s.effects, if s.effects == 1 { "" } else { "s" }));
    }
    text
}

impl HazardList {
    /// The list; returns what was rolled.
    pub fn show(&mut self, ui: &mut egui::Ui, height: f32) -> Option<(&'static Hazard, Strike)> {
        let mut rolled = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("search");
            ui.add(egui::TextEdit::singleline(&mut self.search).id_salt("hazard_search").hint_text("name, damage or trigger").desired_width(px(ui, 180.0)));
            ui.selectable_value(&mut self.sort, None, "all");
            for s in Sort::ALL {
                ui.selectable_value(&mut self.sort, Some(s), s.label());
            }
        });
        egui::ScrollArea::vertical().id_salt("hazards").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            let mut any = false;
            for sort in Sort::ALL.into_iter().filter(|s| self.sort.is_none_or(|x| x == *s)) {
                let list: Vec<&'static Hazard> =
                    HAZARDS.iter().filter(|h| h.sort == sort && matches(&self.search, &[h.name, h.trigger, h.test, h.effects, h.type_name(), h.note, sort.label()])).collect();
                let Some(&first) = list.first() else { continue };
                any = true;
                ui.add_space(px(ui, 4.0));
                ui.horizontal_wrapped(|ui| {
                    ui.label(header(ui, &sort.label().to_uppercase()));
                    page_link(ui, first.book, first.page);
                });
                if sort == Sort::Trap {
                    ui.weak(HARDER_TO_SPOT);
                    ui.weak("With the Home Defense perk a character can build these: INT + Repair, complexity 2. Failing sets it off on whoever is building it.");
                }
                for h in list {
                    ui.horizontal_wrapped(|ui| {
                        if h.dice > 0 {
                            if ui.button(format!("roll {} CD", h.dice)).clicked() {
                                let s = h.roll(&mut self.rng, h.dice);
                                self.last = Some((h.name, s));
                                rolled = Some((h, s));
                            }
                        }
                        ui.strong(format!("{}:", h.name));
                        ui.label(h.summary());
                        // the odd one from another page than its heading
                        if (h.book, h.page) != (first.book, first.page) {
                            page_link(ui, h.book, h.page);
                        }
                        if let Some((_, s)) = self.last.as_ref().filter(|(n, _)| *n == h.name) {
                            ui.label(egui::RichText::new(strike_text(h, s)).strong().color(ui.visuals().hyperlink_color));
                        }
                    });
                }
            }
            if !any {
                ui.label("nothing matches that");
            }
        });
        rolled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_read_well() {
        let h = |n: &str| HAZARDS.iter().find(|h| h.name == n).unwrap();
        let s = Strike { damage: 5, effects: 2, piercing: 0 };
        assert_eq!(strike_text(h("Raging fire"), &s), "5 Energy damage, 2 Effects: again for 2 rounds");
        assert_eq!(strike_text(h("Spike trap"), &s), "5 Physical damage");
        assert_eq!(strike_text(h("Icicles"), &Strike { piercing: 1, effects: 1, ..s }), "5 Physical damage, 1 Effect: ignores 1 DR");
    }
}
