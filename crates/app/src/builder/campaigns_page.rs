//! The list of campaigns, and starting a new one.

use eframe::egui;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::campaign::{templates, Campaign};
use fallout_db::new_id;

use super::open::{Codex, Env};
use super::parts::{examples, level_box, sure, WARN};

pub enum Wants {
    Nothing,
    Open(String),
    Deleted(String),
}

pub struct CampaignsPage {
    list: Vec<Campaign>,
    codex: Codex,
    new: Campaign,
    asking: Option<String>,
    message: Option<String>,
}

fn blank() -> Campaign {
    Campaign { template: "prize".into(), ..Default::default() }
}

impl Default for CampaignsPage {
    fn default() -> CampaignsPage {
        CampaignsPage { list: Vec::new(), codex: Codex::default(), new: blank(), asking: None, message: None }
    }
}

/// Links a campaign to a party, and takes over how many they are. Returns
/// the level they're at.
pub fn link_party(c: &mut Campaign, codex: &Codex, party: Option<String>) -> Option<i64> {
    let found = party.as_deref().and_then(|p| codex.party(p));
    c.party_id = party;
    found.map(|(n, real)| {
        c.characters = n;
        real.level
    })
}

/// Choosing a party. Returns the new choice.
pub fn party_box(ui: &mut egui::Ui, id: &str, codex: &Codex, now: Option<&str>) -> Option<Option<String>> {
    let mut chosen = now.map(str::to_string);
    egui::ComboBox::from_id_salt(id).width(px(ui, 220.0)).selected_text(now.map_or("not yet", |p| codex.party_name(p))).show_ui(ui, |ui| {
        if !codex.party_needed {
            ui.selectable_value(&mut chosen, None, "not yet");
        }
        for p in &codex.parties {
            ui.selectable_value(&mut chosen, Some(p.id.clone()), p.name.as_str());
        }
    });
    (chosen.as_deref() != now).then_some(chosen)
}

impl CampaignsPage {
    pub fn reload(&mut self, env: &Env) {
        let read = env.runtime.block_on(env.db.campaigns()).and_then(|list| Ok((list, Codex::load(env, None)?)));
        match read {
            Ok((list, codex)) => (self.list, self.codex) = (list, codex),
            Err(e) => self.message = Some(e.to_string()),
        }
        if env.web {
            // (the party it was for isn't online any more)
            self.list.retain(|c| c.party_id.is_some());
            let gone = self.new.party_id.as_ref().is_none_or(|p| self.codex.parties.iter().all(|x| x.id != *p));
            if gone {
                self.link(self.codex.parties.first().map(|p| p.id.clone()));
            }
        }
    }

    fn link(&mut self, party: Option<String>) {
        if let Some(level) = link_party(&mut self.new, &self.codex, party) {
            self.new.start_level = level;
        }
    }

    pub fn trouble(&mut self, text: String) {
        self.message = Some(text);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &Env, open: Option<&str>) -> Wants {
        let mut wants = Wants::Nothing;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("campaigns");
            if let Some(m) = &self.message {
                ui.colored_label(WARN, m.as_str());
            }
            if self.list.is_empty() {
                ui.weak("none yet: start one below");
            }
            for c in &self.list {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(egui::Button::new(c.name.as_str()).selected(open == Some(c.id.as_str()))).clicked() {
                        wants = Wants::Open(c.id.clone());
                    }
                    let shape = templates::campaign_shape(&c.template).map_or("blank", |s| s.label);
                    let party = c.party_id.as_deref().map(|p| format!(", {}", self.codex.party_name(p))).unwrap_or_default();
                    ui.weak(format!("{shape}, from level {}, {} characters{party}", c.start_level, c.characters));
                    if sure(ui, &mut self.asking, &c.id, "delete") {
                        match env.runtime.block_on(env.db.delete_campaign(&c.id)) {
                            Ok(()) => wants = Wants::Deleted(c.id.clone()),
                            Err(e) => self.message = Some(e.to_string()),
                        }
                    }
                });
            }
            ui.add_space(px(ui, 12.0));
            ui.separator();
            if let Some(id) = self.new_ui(ui, env) {
                wants = Wants::Open(id);
            }
        });
        if !matches!(wants, Wants::Nothing) {
            self.reload(env);
        }
        wants
    }

    fn new_ui(&mut self, ui: &mut egui::Ui, env: &Env) -> Option<String> {
        ui.label(header(ui, "NEW CAMPAIGN"));
        ui.add_space(px(ui, 4.0));
        egui::Grid::new("new_campaign").num_columns(2).spacing([px(ui, 16.0), px(ui, 8.0)]).show(ui, |ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut self.new.name).desired_width(px(ui, 320.0)));
            ui.end_row();
            ui.label("party");
            ui.horizontal(|ui| {
                if let Some(p) = party_box(ui, "new_party", &self.codex, self.new.party_id.as_deref()) {
                    self.link(p);
                }
                ui.weak(match (env.web, self.codex.parties.is_empty()) {
                    (false, _) => "needed to send fights and places to the main program, and for the web; can wait",
                    (true, false) => "fights and places go to this party's pages",
                    (true, true) => "none is on the web yet: put one online in your desktop app",
                });
            });
            ui.end_row();
            ui.label("starting level");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.new.start_level).range(1..=50));
                ui.weak("every fight is measured against this, plus the XP gained before it");
            });
            ui.end_row();
            ui.label("characters");
            ui.add(egui::DragValue::new(&mut self.new.characters).range(1..=12));
            ui.end_row();
            ui.label("level at the end");
            ui.horizontal(|ui| {
                let usual = templates::campaign_shape(&self.new.template).map_or(0, |s| s.levels);
                level_box(ui, &mut self.new.end_level, self.new.start_level + usual.max(1));
                ui.weak("if you have one in mind: the levels in between are spread to fit");
            });
            ui.end_row();
            ui.label("levels come from");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.new.milestones, false, "XP");
                ui.radio_value(&mut self.new.milestones, true, "milestones");
            });
            ui.end_row();
        });
        ui.add_space(px(ui, 8.0));
        ui.strong("shape");
        for s in templates::CAMPAIGNS {
            ui.add_space(px(ui, 4.0));
            ui.radio_value(&mut self.new.template, s.key.to_string(), s.label);
            ui.indent(s.key, |ui| {
                ui.label(s.about);
                if s.levels > 0 {
                    ui.weak(format!("usually about {} levels", s.levels));
                }
                examples(ui, s.examples);
            });
        }
        ui.add_space(px(ui, 8.0));
        let named = !self.new.name.trim().is_empty();
        let party = !env.web || self.new.party_id.is_some();
        let why = if named { "it needs a party" } else { "give it a name first" };
        if !ui.add_enabled(named && party, egui::Button::new("start")).on_disabled_hover_text(why).clicked() {
            return None;
        }
        let campaign = Campaign { id: new_id(), ..self.new.clone() };
        let o = templates::start(campaign, &mut new_id);
        match env.runtime.block_on(env.db.create_campaign(&o)) {
            Ok(()) => {
                self.new = blank();
                if env.web {
                    self.link(o.campaign.party_id.clone());
                }
                self.message = None;
                Some(o.campaign.id)
            }
            Err(e) => {
                self.message = Some(e.to_string());
                None
            }
        }
    }
}
