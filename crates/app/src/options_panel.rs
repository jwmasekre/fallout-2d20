//! "What can I do?" (3.1.2) on the character sheet and on the current turn
//! of an encounter: `fallout_core::options` with this character's numbers.

use std::collections::HashMap;

use eframe::egui;
use fallout_core::combat::{InjuryKind, RangeBand};
use fallout_core::ids::{perk, traits};
use fallout_core::options::{options, warnings, Armed, Group, Situation, Trained};
use fallout_core::{derive, effective_facts, junk_weight, CharacterFacts, CharacterRecord, OriginKind, Perk, Skill, SkillPlan};
use fallout_db::{ItemDetails, ItemNames, TraitRow};

use crate::hints::hint;
use crate::review_page::{carried_weight, weapon_rows};
use crate::scale::px;

/// The characters table's injury slots, by location.
pub const INJURY_SLOT_NAMES: [&str; fallout_core::INJURY_SLOTS] = [
    "Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg", "Optics", "Body", "Arm 1", "Arm 2", "Arm 3",
    "Thruster", "Left Track", "Right Track", "Wheel",
];

/// Everything carried, junk and loose mods included.
pub fn total_weight(record: &CharacterRecord, facts: &CharacterFacts, details: &ItemDetails) -> i64 {
    carried_weight(&crate::sheet_page::record_inventory(record), details)
        + junk_weight(facts) as i64
        + crate::mods_window::carried_weight(record, details)
}

/// The character as the rules see them right now.
pub struct Who<'a> {
    pub record: &'a CharacterRecord,
    pub facts: &'a CharacterFacts,
    pub plan: &'a SkillPlan,
    pub perks: &'a [Perk],
    pub traits: &'a HashMap<i64, TraitRow>,
    pub details: &'a ItemDetails,
    pub names: &'a ItemNames,
    pub party_ap: Option<i64>,
    /// Marked as dying in an encounter.
    pub dying: bool,
    pub in_combat: bool,
}

pub fn situation(w: &Who) -> Situation {
    let (r, details, names) = (w.record, w.details, w.names);
    let eff = effective_facts(w.facts);
    let stats = derive(&eff);
    let robot = matches!(eff.kind(), OriginKind::Robot(_));
    let weapons = weapon_rows(&r.weapons, w.facts, w.plan, details, names)
        .into_iter()
        .map(|row| {
            let uses = row.ammo.trim().to_string();
            let left = r.ammo.iter().filter(|(id, _)| names.ammo.get(id).is_some_and(|n| n.trim() == uses)).map(|(_, q)| i64::from(*q)).sum();
            Armed {
                damage: {
                    let usual = [row.damage.trim(), row.damage_type.trim()].join(" ").trim().to_string();
                    row.against_text().map(|a| format!("{usual} ({a})")).unwrap_or(usual)
                },
                rate: row.rate.trim().parse().unwrap_or(0),
                range: RangeBand::parse(&row.range).map(|b| b.name().to_string()).unwrap_or_default(),
                ammo: (!uses.is_empty() && uses != "-").then_some((uses, left)),
                qualities: row.qualities.replace('\n', " ").split(',').map(fallout_core::rules::base_name).filter(|q| !q.is_empty()).collect(),
                skill: row.skill_kind,
                target: row.tn.trim().parse().ok(),
                name: row.name,
            }
        })
        .collect();
    let chems = r
        .consumables
        .iter()
        .filter(|(id, q)| *q > 0 && if robot { details.repair_kits.contains(id) } else { details.chems.contains(id) })
        .map(|(id, q)| (names.consumables.get(id).cloned().unwrap_or_else(|| format!("consumable {id}")), *q));
    // the same chem can be in the list twice (two sourcebooks)
    let mut stacked: Vec<(String, u32)> = Vec::new();
    for (name, q) in chems {
        match stacked.iter_mut().find(|(n, _)| *n == name) {
            Some((_, have)) => *have += q,
            None => stacked.push((name, q)),
        }
    }
    let mut perks: Vec<(String, String)> = r
        .perks
        .iter()
        .filter_map(|(id, rank)| {
            let p = w.perks.iter().find(|p| p.id == *id)?;
            Some((p.name.clone(), fallout_core::render_description(&p.description, *rank as u32)))
        })
        .chain(r.trait_ids.iter().filter_map(|id| w.traits.get(id)).map(|t| (t.name.clone(), t.description.clone())))
        .collect();
    perks.sort();
    let mut injuries = Vec::new();
    for (slot, name) in INJURY_SLOT_NAMES.iter().enumerate() {
        for _ in 0..r.injuries[slot].max(0) {
            injuries.push(InjuryKind::of(name));
        }
    }
    Situation {
        special: eff.special,
        skills: Skill::ALL.into_iter().map(|s| Trained { rank: w.plan.effective(s), tagged: w.plan.is_tagged(s) }).collect(),
        defense: i64::from(stats.defense),
        luck_points: r.luck_points,
        max_luck_points: i64::from(stats.max_luck_points),
        party_ap: w.party_ap,
        fatigue: r.needs.total_fatigue() + w.facts.conditions.fatigue,
        injuries,
        down: w.dying || r.current_health <= 0,
        carried: total_weight(r, w.facts, details),
        max_carry: i64::from(stats.max_carry_weight),
        robot,
        chems: stacked,
        weapons,
        action_boy: eff.perk_rank(perk::ACTION_BOY_GIRL),
        dodger: eff.perk_rank(perk::DODGER),
        healer: eff.perk_rank(perk::HEALER),
        fast_shot: w.facts.has_trait(traits::FAST_SHOT),
        perks,
        in_combat: w.in_combat,
    }
}

/// The panel, closed until asked for; open, it stays open from page to page
/// and turn to turn.
pub fn show(ui: &mut egui::Ui, w: &Who) {
    crate::dice_window::lend(ui.ctx(), &w.record.name, || situation(w));
    let id = if w.in_combat { "options_turn" } else { "options_sheet" };
    egui::CollapsingHeader::new(egui::RichText::new("what can I do?").heading())
        .id_salt(egui::Id::new(id))
        .show_unindented(ui, |ui| {
            let s = situation(w);
            for (rule, text) in warnings(&s) {
                hint(ui.colored_label(egui::Color32::from_rgb(255, 190, 80), text), &[rule]);
            }
            let groups = options(&s);
            let cols = crate::layout::columns_that_fit(ui, 460.0, 2);
            if cols == 1 || groups.len() < 2 {
                groups.iter().for_each(|g| group_ui(ui, g));
                return;
            }
            // what a turn is made of on the left, what to spend on the right
            ui.columns(2, |c| {
                for (i, g) in groups.iter().enumerate() {
                    group_ui(&mut c[usize::from(i >= 3)], g);
                }
            });
        });
}

fn group_ui(ui: &mut egui::Ui, g: &Group) {
    ui.add_space(px(ui, 4.0));
    ui.label(crate::widgets::header(ui, &g.title));
    for c in &g.choices {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let visuals = ui.visuals();
        let (name, text) = if c.blocked.is_some() {
            (visuals.weak_text_color(), visuals.weak_text_color())
        } else {
            (visuals.strong_text_color(), visuals.text_color())
        };
        let mut job = egui::text::LayoutJob::default();
        job.append(&c.name, 0.0, egui::TextFormat { underline: egui::Stroke::new(1.0_f32, name), ..egui::TextFormat::simple(font.clone(), name) });
        let mut rest = String::new();
        if let Some(why) = &c.blocked {
            rest.push_str(&format!(" ({why})"));
        }
        if !c.detail.is_empty() {
            rest.push_str(&format!(": {}", c.detail.replace('\n', "\n  ")));
        }
        job.append(&rest, 0.0, egui::TextFormat::simple(font, text));
        // (columns justify their text otherwise)
        let r = ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| ui.add(egui::Label::new(job).wrap())).inner;
        if !c.rule.is_empty() {
            hint(r, &[c.rule]);
        }
    }
}
