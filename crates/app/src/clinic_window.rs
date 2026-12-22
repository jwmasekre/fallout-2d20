//! Treatment in a medical store (6.4.0): First Aid with a stimpak, RadAway
//! and a glass of water, or a cure for addictions. Opened from the store.

use eframe::egui;
use fallout_core::clinic::Clinic;
use fallout_core::dice_pool::{combat_dice, combat_total, d20s, Test};
use fallout_core::{effective_facts, Need, Rng};
use fallout_db::{Conditions, Treatment};

use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::encounter_page::INJURY_SLOT_NAMES;
use crate::scale::px;
use crate::travel_page::plural;
use crate::widgets::{header, inverted};

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

#[derive(Default)]
pub struct ClinicWindow {
    patient: Option<String>,
    /// The vendor's First Aid.
    rolled: Option<(Test, Vec<u32>)>,
    pub said: Option<(bool, String)>,
}

pub enum Outcome {
    Open,
    Close,
    /// Who, what changes, and how it reads.
    Treat(String, Treatment, String),
}

impl ClinicWindow {
    pub fn show(&mut self, ctx: &egui::Context, store: &str, c: &Clinic, members: &[Member], conditions: &Conditions, rng: &mut Rng) -> Outcome {
        let mut out = Outcome::Open;
        egui::Window::new(format!("treatment at {store}"))
            .id(egui::Id::new("clinic_window"))
            .collapsible(false)
            .default_width(crate::scale::px_ctx(ctx, 560.0))
            .max_height(ctx.screen_rect().height() * 0.85)
            .vscroll(true)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                self.contents(ui, c, members, conditions, rng, &mut out);
                ui.add_space(px(ui, 6.0));
                if ui.add(inverted(ui, "close")).clicked() {
                    out = Outcome::Close;
                }
            });
        out
    }

    fn contents(&mut self, ui: &mut egui::Ui, c: &Clinic, members: &[Member], conditions: &Conditions, rng: &mut Rng, out: &mut Outcome) {
        ui.horizontal_wrapped(|ui| {
            ui.label("patient");
            let label = |m: &Member| format!("{} ({} caps)", m.record.name, m.record.caps);
            let current = members.iter().find(|m| Some(&m.record.id) == self.patient.as_ref()).map(label).unwrap_or_else(|| "choose".into());
            egui::ComboBox::from_id_salt("clinic_patient").selected_text(current).width(px(ui, 220.0)).show_ui(ui, |ui| {
                for m in members.iter().filter(|m| m.facts.is_some()) {
                    if ui.selectable_label(Some(&m.record.id) == self.patient.as_ref(), label(m)).clicked() {
                        self.patient = Some(m.record.id.clone());
                        self.rolled = None;
                        self.said = None;
                    }
                }
            });
            crate::books::page_link(ui, 3, 50);
        });
        // always a line, so the window doesn't jump
        match &self.said {
            Some((ok, text)) => ui.add(egui::Label::new(egui::RichText::new(text).color(if *ok { OK } else { WARN })).wrap()),
            None => ui.label(" "),
        };
        let Some(m) = members.iter().find(|m| Some(&m.record.id) == self.patient.as_ref()) else { return };
        let Some(facts) = &m.facts else { return };
        if facts.kind().is_robot() {
            ui.label("a robot: chems and doctors do nothing for them");
            return;
        }
        let r = &m.record;
        // rads hold the maximum down until they're gone
        let max = (i64::from(fallout_core::derived::derive(&effective_facts(facts)).max_health) - r.rad_points).max(0);
        let injuries: Vec<(usize, i64)> = r.injuries.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| (i, *n)).collect();
        let count: i64 = injuries.iter().map(|(_, n)| n).sum();

        ui.label(header(ui, &format!("FIRST AID: {} CAPS", c.heal_caps)));
        ui.label(format!("{}/{max} HP, {}. With {}: {} HP, whatever the roll says.", r.current_health, if count == 1 { "1 injury".to_string() } else { format!("{count} injuries") }, c.stimpak, c.hp));
        if r.rad_points > 0 {
            ui.weak(format!("{} HP of their maximum is lost to rads: purge those first", r.rad_points));
        }
        let test = c.first_aid(count);
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("INT + Medicine, TN {}, difficulty {}", test.target, test.difficulty));
            let can = r.caps >= c.heal_caps && (r.current_health < max || count > 0);
            let why = if r.caps < c.heal_caps { "not enough caps" } else { "there's nothing to treat" };
            if self.rolled.is_none() && ui.add_enabled(can, egui::Button::new("treat them")).on_disabled_hover_text(why).clicked() {
                self.rolled = Some((test, d20s(rng, 2)));
                self.said = None;
            }
        });
        if let Some((test, dice)) = &mut self.rolled {
            if let Some(i) = test_dice(ui, test, dice) {
                dice[i] = d20s(rng, 1)[0];
            }
            let result = test.result(dice);
            let hp = |healing: bool| (r.current_health + c.healed(&result, healing)).min(max.max(r.current_health));
            let mut pick = None;
            ui.horizontal_wrapped(|ui| {
                if !result.passed {
                    ui.colored_label(WARN, "failed: only the stimpak helps");
                    if ui.button(format!("{} HP", hp(false))).clicked() {
                        pick = Some((hp(false), None));
                    }
                    return;
                }
                ui.colored_label(OK, "passed: pick one");
                if ui.button(format!("heal, to {} HP", hp(true))).on_hover_text("the vendor's Medicine rank, and 2 more for each AP").clicked() {
                    pick = Some((hp(true), None));
                }
                for (slot, _) in &injuries {
                    if ui.button(format!("treat the {} injury, to {} HP", INJURY_SLOT_NAMES[*slot].to_lowercase(), hp(false))).clicked() {
                        pick = Some((hp(false), Some(*slot)));
                    }
                }
            });
            if let Some((health, injury)) = pick {
                let mut text = format!("{}: {health}/{max} HP", r.name);
                if let Some(slot) = injury {
                    text.push_str(&format!(", {} injury treated", INJURY_SLOT_NAMES[slot].to_lowercase()));
                }
                *out = Outcome::Treat(r.id.clone(), Treatment { health: Some(health), injury, caps: c.heal_caps, ..Default::default() }, text);
                self.rolled = None;
            }
        }

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, &format!("PURGE RADS: {} CAPS", c.rads_caps)));
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{}. {} takes away {}, with a glass of purified water.", plural(r.rad_points, "rad"), c.radaway, c.rads));
            let can = r.caps >= c.rads_caps && r.rad_points > 0;
            let why = if r.caps < c.rads_caps { "not enough caps" } else { "they have no rads" };
            if ui.add_enabled(can, egui::Button::new("treat them")).on_disabled_hover_text(why).clicked() {
                let mut needs = r.needs;
                // purified water is two steps under the core rules
                for _ in 0..if needs.parched { 1 } else { 2 } {
                    needs.step(Need::Thirst, -1);
                }
                let rads = (r.rad_points - c.rads).max(0);
                let thirst = needs.state(Need::Thirst);
                let text = format!("{}: {}, {}", r.name, plural(rads, "rad"), Need::Thirst.states()[thirst as usize]);
                *out = Outcome::Treat(r.id.clone(), Treatment { rads: Some(rads), thirst: Some(thirst), caps: c.rads_caps, ..Default::default() }, text);
            }
        });

        ui.add_space(px(ui, 6.0));
        ui.label(header(ui, &format!("CURE ADDICTIONS: {} CAPS", c.cure_caps)));
        // some last forever
        let groups = fallout_db::addictions_by_type(conditions, &r.addictions);
        let (stay, cured): (Vec<_>, Vec<_>) = groups.into_iter().partition(|(kind, _)| conditions.addiction_types.get(kind).is_some_and(|t| t.permanent));
        ui.horizontal_wrapped(|ui| {
            ui.label(match cured.len() {
                0 => "no addictions to cure.".to_string(),
                1 => "1 addiction.".into(),
                n => format!("{n} addictions, all at once."),
            });
            if !stay.is_empty() {
                ui.weak("nothing helps with a permanent one");
            }
            let can = r.caps >= c.cure_caps && !cured.is_empty();
            let why = if r.caps < c.cure_caps { "not enough caps" } else { "there's nothing to cure" };
            if ui.add_enabled(can, egui::Button::new("treat them")).on_disabled_hover_text(why).clicked() {
                let hours = 2 + combat_total(&combat_dice(rng, 2)).0;
                let text = format!("{}: free of addictions after {hours} hours, dizzy and sick until then", r.name);
                *out = Outcome::Treat(r.id.clone(), Treatment { cured: cured.into_iter().flat_map(|(_, ids)| ids).collect(), caps: c.cure_caps, ..Default::default() }, text);
            }
        });
    }
}
