//! The campaign builder's pages (7.4.0). They were in `crates/campaign`; since
//! 8.23.0 they're here, because the GM's browser has them too. What's around
//! them there is in `crates/campaign/src/app.rs`, in a browser in `web.rs`.

mod campaigns_page;
mod cast_page;
mod export_page;
mod fight;
mod levels_page;
mod map_page;
mod open;
mod outline_page;
mod parts;
mod play_page;

use eframe::egui;
use fallout_db::DbError;
use serde::{Deserialize, Serialize};

pub use open::{Env, Open};
pub use parts::{OK, WARN};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Campaigns,
    Outline,
    Levels,
    Map,
    Cast,
    Play,
    Export,
}

impl Page {
    pub const ALL: [(Page, &'static str); 7] = [
        (Page::Campaigns, "campaigns"),
        (Page::Outline, "outline"),
        (Page::Levels, "levels"),
        (Page::Map, "map"),
        (Page::Cast, "cast and places"),
        (Page::Play, "play"),
        (Page::Export, "export"),
    ];
}

#[derive(Default)]
struct Pages {
    campaigns: campaigns_page::CampaignsPage,
    outline: outline_page::OutlinePage,
    map: map_page::MapPage,
    cast: cast_page::CastPage,
    play: play_page::PlayPage,
    export: export_page::ExportPage,
}

/// Which campaign is open, and which page of it.
#[derive(Default)]
pub struct Builder {
    pub page: Page,
    pub open: Option<Open>,
    pages: Pages,
}

impl Builder {
    /// Carries on with a campaign, if it's still there.
    pub fn start(env: &Env, campaign: Option<&str>, page: Page) -> Builder {
        let mut b = Builder::default();
        b.pages.campaigns.reload(env);
        // it may have been deleted since
        b.open = campaign.and_then(|id| Open::new(env, id).ok()).filter(|o| !env.web || o.o.campaign.party_id.is_some());
        b.page = if b.open.is_some() { page } else { Page::Campaigns };
        b
    }

    pub fn campaign(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.o.campaign.id.as_str())
    }

    pub fn save(&mut self, env: &Env) {
        if let Some(open) = &mut self.open {
            open.save(env);
        }
    }

    /// Leaving now would lose something.
    pub fn unsaved(&self) -> bool {
        self.open.as_ref().is_some_and(|o| !o.is_saved())
    }

    /// The database may have changed: characters gain XP, NPCs and places are
    /// added, and somebody may have written on the other side.
    pub fn reload(&mut self, env: &Env) {
        self.pages.campaigns.reload(env);
        let Some(open) = &mut self.open else { return };
        let gone = match open.catch_up(env) {
            // (deleted while it's open)
            Err(DbError::NotFound(_)) => true,
            Err(e) => {
                open.say(false, e.to_string());
                false
            }
            Ok(()) => env.web && open.o.campaign.party_id.is_none(),
        };
        if gone {
            let name = open.o.campaign.name.clone();
            self.close();
            self.pages.campaigns.trouble(format!("\"{name}\" isn't here any more: it was deleted elsewhere, or its party is gone"));
        } else {
            open.reload_codex(env);
        }
    }

    fn close(&mut self) {
        let campaigns = std::mem::take(&mut self.pages.campaigns);
        *self = Builder { pages: Pages { campaigns, ..Default::default() }, ..Default::default() };
    }

    /// The pages to choose from, and whether everything is saved.
    pub fn tabs(&mut self, ui: &mut egui::Ui, env: &Env) {
        let mut to = None;
        for (page, label) in Page::ALL {
            let there = page == Page::Campaigns || self.open.is_some();
            if ui.add_enabled(there, egui::Button::new(label).selected(self.page == page)).clicked() && self.page != page {
                to = Some(page);
            }
        }
        if let Some(page) = to {
            self.page = page;
            self.reload(env);
        }
        let Some(open) = &mut self.open else { return };
        ui.separator();
        if ui.add_enabled(open.can_undo(), egui::Button::new("undo")).on_hover_text("takes back the last change that was saved").clicked() {
            open.undo(env);
        }
        if open.failed {
            ui.colored_label(WARN, "not saved");
            if ui.button("try again").clicked() {
                open.save(env);
            }
        } else {
            ui.weak(if open.is_saved() { "saved" } else { "..." });
        }
    }

    pub fn message(&mut self, ui: &mut egui::Ui) {
        let Some(open) = &mut self.open else { return };
        let mut close = false;
        if let Some((ok, text)) = &open.message {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(if *ok { OK } else { WARN }, text.as_str());
                close = ui.small_button("ok").clicked();
            });
        }
        if close {
            open.message = None;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &Env) {
        let Some(open) = self.open.as_mut().filter(|_| self.page != Page::Campaigns) else {
            return self.list(ui, env);
        };
        let go = match self.page {
            Page::Outline => {
                self.pages.outline.show(ui, open, env);
                None
            }
            Page::Levels => levels_page::show(ui, open),
            Page::Map => self.pages.map.show(ui, open),
            Page::Cast => self.pages.cast.show(ui, open, env),
            Page::Play => self.pages.play.show(ui, open),
            Page::Export => {
                self.pages.export.show(ui, open);
                None
            }
            Page::Campaigns => None,
        };
        // a page asks for a node to be opened
        if let Some(id) = go {
            self.reveal(&id);
        }
        if let Some(open) = &mut self.open {
            open.settle(ui.ctx(), env);
        }
    }

    /// The outline, with this chapter, quest, act or scene.
    pub fn reveal(&mut self, id: &str) {
        if let Some(open) = &mut self.open {
            self.pages.outline.reveal(open, id);
            self.page = Page::Outline;
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, env: &Env) {
        let now = self.campaign().map(str::to_string);
        match self.pages.campaigns.show(ui, env, now.as_deref()) {
            campaigns_page::Wants::Nothing => {}
            campaigns_page::Wants::Open(id) => {
                if let Some(o) = &mut self.open {
                    o.save(env);
                    if o.failed {
                        self.pages.campaigns.trouble("the campaign that's open could not be saved: see above".into());
                        return;
                    }
                }
                match Open::new(env, &id) {
                    Ok(o) => {
                        self.close();
                        self.open = Some(o);
                        self.page = Page::Outline;
                    }
                    Err(e) => self.pages.campaigns.trouble(e.to_string()),
                }
            }
            campaigns_page::Wants::Deleted(id) => {
                if now.as_deref() == Some(id.as_str()) {
                    self.open = None;
                }
            }
        }
    }
}
