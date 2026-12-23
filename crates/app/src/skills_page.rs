//! The skill assignment page: tag skills first (trait slots before the
//! rest), then spend the point pool. All rules live in `fallout_core`.

use std::collections::HashMap;

use eframe::egui;

use crate::scale::px;
use fallout_core::{Skill, SkillPlan, SkillSet, SkilledChoice, Special, TagSource};
use fallout_db::{SkillRow, SkillStep, SpecialRow, TraitRow};

/// What was saved, to tell later whether the page changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillSnapshot(SkillPlan);

pub struct SkillsPage {
    plan: SkillPlan,
    notice: Option<String>,
}

impl SkillsPage {
    pub fn new(level: u32, trait_ids: &[i64], intelligence: i32) -> SkillsPage {
        SkillsPage {
            plan: SkillPlan::new(level, trait_ids, intelligence),
            notice: None,
        }
    }

    /// Rebuilds a saved page from the stored ranks, tags and selections.
    pub fn restored(
        level: u32,
        trait_ids: &[i64],
        intelligence: i32,
        ranks: &SkillSet,
        tags: &[(Skill, TagSource)],
        skilled: &[SkilledChoice],
    ) -> SkillsPage {
        let mut plan = SkillPlan::new(level, trait_ids, intelligence);
        plan.restore(ranks, tags, skilled);
        SkillsPage { plan, notice: None }
    }

    /// Built for this level and these traits? If not it must be rebuilt
    /// (they change the slots and maximums).
    pub fn matches(&self, level: u32, trait_ids: &[i64]) -> bool {
        self.plan.matches(level, trait_ids)
    }

    /// Intelligence changed (going back to SPECIAL, Intense Training).
    pub fn set_intelligence(&mut self, intelligence: i32) {
        self.plan.set_intelligence(intelligence);
    }

    pub fn plan(&self) -> &SkillPlan {
        &self.plan
    }

    /// The perk page changes the plan directly (Tag!, Skilled).
    pub fn plan_mut(&mut self) -> &mut SkillPlan {
        &mut self.plan
    }

    pub fn is_complete(&self) -> bool {
        self.plan.is_complete()
    }

    pub fn snapshot(&self) -> SkillSnapshot {
        SkillSnapshot(self.plan.clone())
    }

    pub fn step(&self, character_id: String) -> SkillStep {
        SkillStep {
            character_id,
            ranks: *self.plan.ranks(),
            tags: self.plan.tagged(),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        skills: &[SkillRow],
        attributes: &[SpecialRow],
        traits: &HashMap<i64, TraitRow>,
        special: &Special,
    ) {
        ui.heading("skill assignment");
        ui.add_space(px(ui, 8.0));

        // ---- tag skills
        ui.label(egui::RichText::new("tag skills (+2 to the final value)").strong());
        for i in 0..self.plan.slots().len() {
            self.tag_row(ui, i, traits);
        }
        ui.add_space(px(ui, 8.0));
        ui.separator();

        // ---- points
        ui.label(
            egui::RichText::new(format!(
                "Points remaining: {} of {}",
                self.plan.points_remaining(),
                self.plan.points_total()
            ))
            .strong(),
        );
        ui.add_space(px(ui, 4.0));
        for skill in Skill::ALL {
            let info = skills.iter().find(|r| r.id == skill.id());
            self.skill_row(ui, skill, info, attributes, special);
        }

        ui.separator();
        if let Some(notice) = &self.notice {
            ui.label(notice.as_str());
        }
        if self.plan.is_complete() {
            ui.label("all tags chosen and all points spent");
        } else if self.plan.points_remaining() < 0 {
            ui.label(format!(
                "{} more rank(s) are spent than you have points for: take some back",
                -self.plan.points_remaining()
            ));
        } else if self.plan.tagged().len() < self.plan.slots().len() {
            ui.label("choose every tag skill, trait tags first, to continue");
        } else {
            ui.label("spend every skill point to continue");
        }
    }

    fn tag_row(&mut self, ui: &mut egui::Ui, slot: usize, traits: &HashMap<i64, TraitRow>) {
        let source = self.plan.slots()[slot].source;
        let label = match source {
            TagSource::Trait(id) => match traits.get(&id) {
                Some(t) => format!("trait: {}", t.name),
                None => "trait tag".to_string(),
            },
            TagSource::Base => "tag skill".to_string(),
            TagSource::Perk(_) => "tag perk".to_string(),
        };
        let current = self.plan.tag(slot);
        let locked = self.plan.slot_locked(slot);
        let fixed = self.plan.slot_is_fixed(slot);
        let options = self.plan.slot_options(slot);
        let mut choice: Option<Option<Skill>> = None;

        ui.horizontal(|ui| {
            let narrow = crate::layout::narrow(ui);
            ui.add_sized([px(ui, if narrow { 170.0 } else { 220.0 }), px(ui, 22.0)], egui::Label::new(label).truncate());
            ui.add_enabled_ui(!locked && !fixed, |ui| {
                let text = current.map(|s| s.name()).unwrap_or("select a skill");
                egui::ComboBox::from_id_salt(("tag_slot", slot))
                    .selected_text(text)
                    .width(px(ui, 180.0))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_none(), "-").clicked() {
                            choice = Some(None);
                        }
                        for skill in &options {
                            if ui.selectable_label(current == Some(*skill), skill.name()).clicked() {
                                choice = Some(Some(*skill));
                            }
                        }
                    });
            });
            if narrow {
                return;
            }
            if fixed {
                ui.label(egui::RichText::new("given by the trait").weak());
            } else if locked {
                ui.label(egui::RichText::new("fill the trait tags first").weak());
            }
        });

        if let Some(skill) = choice {
            match self.plan.set_tag(slot, skill) {
                Ok(0) => self.notice = None,
                Ok(returned) => {
                    let name = skill.map(|s| s.name()).unwrap_or("that skill");
                    self.notice = Some(format!(
                        "tagging {name} would put it over its maximum, so {returned} rank(s) went back to your pool"
                    ));
                }
                Err(e) => self.notice = Some(format!("cannot do that: {e:?}")),
            }
        }
    }

    fn skill_row(
        &mut self,
        ui: &mut egui::Ui,
        skill: Skill,
        info: Option<&SkillRow>,
        attributes: &[SpecialRow],
        special: &Special,
    ) {
        let attribute = skill.attribute();
        let attribute_name = attributes
            .iter()
            .find(|a| a.id == attribute.id())
            .map(|a| a.name.as_str())
            .unwrap_or(attribute.name());
        let name = info.map(|r| r.name.as_str()).unwrap_or(skill.name());
        let tooltip = match info {
            Some(r) => format!("{name} ({attribute_name})\nExamples: {}\n\n{}", r.examples, r.description),
            None => format!("{name} ({attribute_name})"),
        };

        // a phone has room for the name, the buttons and what it comes to
        let narrow = crate::layout::narrow(ui);
        ui.horizontal(|ui| {
            ui.add_sized(
                [if narrow { px(ui, 140.0) } else { 150.0 }, 22.0],
                egui::Label::new(egui::RichText::new(name).strong()).sense(egui::Sense::hover()),
            )
            .on_hover_text(tooltip);
            if !narrow {
                ui.label(egui::RichText::new(attribute.abbreviation()).weak());
            }

            if ui
                .add_enabled(self.plan.can_decrease(skill), egui::Button::new("-"))
                .clicked()
            {
                self.plan.decrease(skill);
                self.notice = None;
            }
            ui.label(egui::RichText::new(format!("{:>2}", self.plan.base(skill))).monospace());
            if ui
                .add_enabled(self.plan.can_increase(skill), egui::Button::new("+"))
                .clicked()
            {
                self.plan.increase(skill);
                self.notice = None;
            }

            let tagged = self.plan.is_tagged(skill);
            if narrow {
                let effective = self.plan.effective(skill);
                ui.label(egui::RichText::new(format!("-> {effective}")).monospace());
                ui.label(egui::RichText::new(format!("{} TN {}{}", attribute.abbreviation(), special[attribute] + effective, if tagged { " tag" } else { "" })).weak());
                return;
            }
            let skilled = self.plan.skilled_bonus(skill);
            let mut notes = String::new();
            if tagged {
                notes.push_str(" tagged +2");
            }
            if skilled > 0 {
                notes.push_str(&format!(" skilled +{skilled}"));
            }
            let notes = if notes.is_empty() { notes } else { format!(" ({})", notes.trim()) };
            ui.label(
                egui::RichText::new(format!("-> {}{}", self.plan.effective(skill), notes)).monospace(),
            );
            ui.label(egui::RichText::new(format!("max {}", self.plan.max_for(skill))).weak());
            ui.label(
                egui::RichText::new(format!("TN {}", special[attribute] + self.plan.effective(skill))).weak(),
            );
        });
    }
}

#[cfg(not(target_os = "android"))]
#[path = "tui/page_skills.rs"]
pub(crate) mod tui;
