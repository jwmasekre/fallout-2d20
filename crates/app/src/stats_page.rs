//! The stat calculation page: a read-only summary of the character as it
//! stands (derived stats, SPECIAL, skills, perks). Nothing to decide here.

use std::collections::BTreeMap;

use eframe::egui;

use crate::layout::columns_that_fit;
use crate::scale::px;
use crate::widgets::{pairs_grid, special_strip};
use fallout_core::derived::IMMUNE;
use fallout_core::{derive, Attribute, CharacterFacts, Perk, Skill, SkillPlan, TagSource};
use fallout_core::render_description;
use fallout_db::{SkillRow, SpecialRow};

pub struct StatsView<'a> {
    pub facts: &'a CharacterFacts,
    pub plan: &'a SkillPlan,
    pub perks: &'a [Perk],
    pub ranks: &'a BTreeMap<i64, u32>,
    pub choices: &'a BTreeMap<i64, String>,
    pub trained: &'a [Attribute],
    pub attributes: &'a [SpecialRow],
    pub skills: &'a [SkillRow],
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE {
        "imm".to_string()
    } else {
        value.to_string()
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(px(ui, 10.0));
    ui.label(egui::RichText::new(title).heading());
    ui.separator();
}

fn melee_text(stats: &fallout_core::DerivedStats) -> String {
    let melee = stats.melee_damage;
    let mut text = format!("+{} CD", melee.base);
    if melee.unarmed_extra > 0 {
        text.push_str(&format!(", unarmed +{} CD", melee.unarmed_extra));
    }
    if melee.sneak_attack_extra > 0 {
        text.push_str(&format!(", sneak attacks +{} CD", melee.sneak_attack_extra));
    }
    text
}

fn skills_block(ui: &mut egui::Ui, view: &StatsView) {
    let mut any = false;
    egui::Grid::new("skill_values").num_columns(4).striped(true).show(ui, |ui| {
        for skill in Skill::ALL {
            let value = view.plan.effective(skill);
            if value == 0 && !view.plan.is_tagged(skill) {
                continue;
            }
            any = true;
            let name = view
                .skills
                .iter()
                .find(|r| r.id == skill.id())
                .map(|r| r.name.as_str())
                .unwrap_or(skill.name());
            ui.label(name);
            ui.label(egui::RichText::new(value.to_string()).strong());
            ui.label(egui::RichText::new(skill.attribute().abbreviation()).weak());
            ui.label(if view.plan.is_tagged(skill) { "tagged" } else { "" });
            ui.end_row();
        }
    });
    if !any {
        ui.label("no skills have points");
    }
}

/// What a taken perk shows when opened: its description at the ranks taken,
/// then whatever the player chose for it.
fn perk_detail(ui: &mut egui::Ui, view: &StatsView, perk: &Perk, rank: u32) {
    ui.label(render_description(&perk.description, rank));
    if let Some(choice) = view.choices.get(&perk.id) {
        ui.label(egui::RichText::new(format!("your choice: {choice}")).weak());
    }
    if perk.id == fallout_core::ids::perk::INTENSE_TRAINING && !view.trained.is_empty() {
        let mut counts: Vec<String> = Vec::new();
        for a in Attribute::ALL {
            let n = view.trained.iter().filter(|t| **t == a).count();
            if n > 0 {
                counts.push(format!("{} +{}", a.abbreviation(), n));
            }
        }
        ui.label(egui::RichText::new(format!("raised: {}", counts.join(", "))).weak());
    }
    if perk.id == fallout_core::ids::perk::SKILLED {
        for choice in view.plan.skilled_choices() {
            let parts: Vec<String> = choice
                .parts()
                .iter()
                .map(|(skill, amount)| format!("+{amount} {}", skill.name()))
                .collect();
            ui.label(egui::RichText::new(parts.join(", ")).weak());
        }
    }
    if perk.id == fallout_core::ids::perk::TAG {
        for (skill, source) in view.plan.tagged() {
            if matches!(source, TagSource::Perk(_)) {
                ui.label(egui::RichText::new(format!("tagged: {}", skill.name())).weak());
            }
        }
    }
}

/// Taken perks as openable headings in at least two columns.
fn perks_block(ui: &mut egui::Ui, view: &StatsView) {
    let mut taken: Vec<(&Perk, u32)> = view
        .perks
        .iter()
        .filter_map(|p| view.ranks.get(&p.id).map(|r| (p, *r)))
        .filter(|(_, r)| *r > 0)
        .collect();
    taken.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    if taken.is_empty() {
        ui.label("no perks taken");
        return;
    }
    let cols = columns_that_fit(ui, 280.0, 3).max(2);
    ui.columns(cols, |columns| {
        for (i, (perk, rank)) in taken.iter().enumerate() {
            let ui = &mut columns[i % cols];
            let title = if perk.ranks > 1 {
                format!("{} (rank {}/{})", perk.name, rank, perk.ranks)
            } else {
                perk.name.clone()
            };
            egui::CollapsingHeader::new(title)
                .id_salt(("stats_perk", perk.id))
                .show(ui, |ui| perk_detail(ui, view, perk, *rank));
        }
    });
}

pub fn show(ui: &mut egui::Ui, view: &StatsView) {
    let stats = derive(view.facts);

    ui.heading("stat calculation");
    ui.label("your character as it stands with the current selections");

    // ---- derived stats, in two or more columns
    section(ui, "derived stats");
    let dr = stats.damage_resistance;
    let pairs: Vec<(String, String)> = vec![
        ("max health".to_string(), stats.max_health.to_string()),
        ("defense".to_string(), stats.defense.to_string()),
        ("initiative".to_string(), stats.initiative.to_string()),
        ("melee damage".to_string(), melee_text(&stats)),
        (
            "DR".to_string(),
            format!(
                "Ph: {}  En: {}  Rd: {}  Po: {}",
                resistance(dr.physical),
                resistance(dr.energy),
                resistance(dr.radiation),
                resistance(dr.poison)
            ),
        ),
        ("max carry weight".to_string(), stats.max_carry_weight.to_string()),
        ("max luck points".to_string(), stats.max_luck_points.to_string()),
    ];
    pairs_grid(ui, "derived_stats", &pairs);

    // ---- SPECIAL on one line, like the sheet
    section(ui, "special");
    let values: Vec<(Attribute, i32)> = Attribute::ALL.iter().map(|a| (*a, view.facts.special[*a])).collect();
    special_strip(ui, &values);

    // ---- skills with perks beside them
    section(ui, "skills and perks");
    if ui.available_width() >= px(ui, 760.0) {
        // skills only need a narrow slice (about the sheet's skills table);
        // the perks get the rest
        let skills_width = px(ui, 320.0).min(ui.available_width() * 0.4);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(skills_width, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_width(skills_width);
                    skills_block(ui, view);
                },
            );
            let rest = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(rest, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_width(rest);
                perks_block(ui, view);
            });
        });
    } else {
        skills_block(ui, view);
        ui.add_space(px(ui, 8.0));
        ui.label(egui::RichText::new("perks").strong());
        perks_block(ui, view);
    }
}
