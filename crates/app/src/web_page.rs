//! The GM's connection to the web server (8.0.0): its address, the key, and
//! which parties are online. See `fallout_net::web_sync`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use tokio::runtime::Runtime;

use crate::scale::px;
use crate::settings::WebSettings;
use crate::widgets::header;
use fallout_db::{Db, PartyRow, NIL_ID};
use fallout_net::web_sync::{clean_address, remembered_parties, Missing, WebSync, EVERY};

const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 90);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);

#[derive(Default)]
pub struct WebPage {
    sync: Option<WebSync>,
    /// What it was started with: database, address, key.
    running: Option<(PathBuf, String, String)>,
    /// What's typed and not connected yet.
    typed: Option<(String, String)>,
    message: Option<String>,
    parties: Option<Vec<PartyRow>>,
    generation: u64,
    /// The party about to go offline.
    asking: Option<String>,
}

impl WebPage {
    /// Starts and stops with the settings and the database.
    pub fn keep(&mut self, ctx: &egui::Context, runtime: &Runtime, db: Option<(&Db, PathBuf)>, web: &mut WebSettings) {
        let wanted = db.filter(|_| web.on).map(|(db, path)| (db, (path, web.address.clone(), web.key.clone())));
        if wanted.as_ref().map(|(_, w)| w) != self.running.as_ref() {
            self.sync = None;
            self.running = None;
            if let Some((db, with)) = wanted {
                // taking a party offline is only ever done by hand
                for id in remembered_parties(runtime, db, &with.1) {
                    if !web.parties.contains(&id) {
                        web.parties.push(id);
                    }
                }
                let started = WebSync::start(runtime, db.clone(), &with.1, &with.2, online(web), EVERY);
                self.message = started.as_ref().err().cloned();
                self.sync = started.ok();
                self.running = Some(with);
            }
        }
        if let Some(sync) = &self.sync {
            for id in sync.made_there() {
                if !web.parties.contains(&id) {
                    web.parties.push(id);
                }
            }
            if fallout_net::changed_after(fallout_net::OWNERS, self.generation) {
                self.parties = None;
            }
            self.generation = fallout_net::generation();
            // changes from the web arrive in the background
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    pub fn sync(&self) -> Option<&WebSync> {
        self.sync.as_ref()
    }

    /// "online" for the main menu.
    pub fn summary(&self) -> Option<String> {
        let s = self.sync.as_ref()?.state();
        Some(match (&s.error, s.missing.len()) {
            (Some(_), _) => "web server: there's a problem".into(),
            (None, 0) if s.connected => "web server: connected".into(),
            (None, 0) => "web server: connecting".into(),
            (None, _) => "web server: a question for you".into(),
        })
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, web: &mut WebSettings) {
        ui.add_space(px(ui, 12.0));
        ui.separator();
        ui.heading("web server");
        if let Some(m) = &self.message {
            ui.colored_label(WARN, m.as_str());
        }
        if !web.on {
            self.connect_ui(ui, web);
            return;
        }
        let state = self.sync.as_ref().map(WebSync::state).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(web.address.as_str()).strong());
            match (&state.error, state.synced) {
                (Some(e), _) => ui.colored_label(WARN, e.as_str()),
                (None, Some(t)) => ui.colored_label(OK, format!("the same on both sides {}s ago", t.elapsed().as_secs())),
                (None, None) => ui.label("connecting..."),
            };
            if ui.button("disconnect").clicked() {
                web.on = false;
            }
        });
        for (id, name) in &state.missing {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(WARN, format!("{name} is on the server but no longer here"));
                let Some(sync) = &self.sync else { return };
                if ui.button("get it back").clicked() {
                    sync.decide(id, Missing::GetBack);
                }
                if ui.button("delete it there too").clicked() {
                    sync.decide(id, Missing::DeleteThere);
                }
            });
        }
        ui.label(header(ui, "PARTIES ONLINE"));
        let parties = self.parties.get_or_insert_with(|| {
            runtime.block_on(db.load_parties()).map(|p| p.into_iter().filter(|p| p.id != NIL_ID).collect()).unwrap_or_default()
        });
        let mut changed = false;
        for p in parties.iter() {
            let mut on = web.parties.contains(&p.id);
            if ui.checkbox(&mut on, p.name.as_str()).changed() {
                if on {
                    web.parties.push(p.id.clone());
                    changed = true;
                } else {
                    self.asking = Some(p.id.clone());
                }
            }
            if self.asking.as_ref() == Some(&p.id) {
                ui.horizontal_wrapped(|ui| {
                    ui.label("its characters go off the web, and its players can't open them there. They stay here.");
                    if ui.button("take it offline").clicked() {
                        web.parties.retain(|x| *x != p.id);
                        self.asking = None;
                        changed = true;
                    }
                    if ui.add(crate::widgets::inverted(ui, "keep it online")).clicked() {
                        self.asking = None;
                    }
                });
            }
        }
        if changed {
            if let Some(sync) = &self.sync {
                sync.set_parties(online(web));
            }
        }
        egui::CollapsingHeader::new(header(ui, "LOG")).id_salt("web_log").show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("web_log_lines").max_height(px(ui, 200.0)).stick_to_bottom(true).show(ui, |ui| {
                for l in &state.log {
                    ui.label(l.as_str());
                }
            });
        });
    }

    fn connect_ui(&mut self, ui: &mut egui::Ui, web: &mut WebSettings) {
        ui.label("Your own web server lets players open their characters in a browser. This app keeps its own database, and the two stay the same (docs/web.md).");
        let (address, key) = self.typed.get_or_insert_with(|| (web.address.clone(), web.key.clone()));
        let width = px(ui, 320.0);
        egui::Grid::new("web_connect").num_columns(2).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label("address");
            ui.add(egui::TextEdit::singleline(address).hint_text("https://fallout.example.org").desired_width(width));
            ui.end_row();
            ui.label("key");
            ui.add(egui::TextEdit::singleline(key).password(true).hint_text("from its accounts page").desired_width(width));
            ui.end_row();
        });
        if ui.add_enabled(!address.trim().is_empty() && !key.trim().is_empty(), egui::Button::new("connect")).clicked() {
            match clean_address(address) {
                Ok(clean) => {
                    (web.on, web.address, web.key) = (true, clean, key.trim().to_string());
                    self.message = None;
                    self.typed = None;
                }
                Err(e) => self.message = Some(e),
            }
        }
        ui.label(egui::RichText::new("connecting sends the books' and your own items, your players' names, and the parties you put online. Your NPCs, encounters and notes stay here.").weak());
    }

    /// Parties made meanwhile show next time.
    pub fn forget(&mut self) {
        self.parties = None;
        self.asking = None;
    }
}

fn online(web: &WebSettings) -> HashSet<String> {
    web.parties.iter().cloned().collect()
}
