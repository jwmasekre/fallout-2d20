//! Manage characters: the list of everything in the database, with open,
//! duplicate and delete. Import arrives in 0.2.3.

use eframe::egui;

use crate::scale::px;
use fallout_db::{import_character, CharacterSummary, Db, PartyRow, PlayerRow};
use tokio::runtime::Runtime;

pub enum ManageAction {
    None,
    Back,
    Open(String),
    /// A second version of this character, in creation.
    Again(String),
    /// Make an npc from this character.
    Npc(String),
}

#[derive(Default)]
pub struct ManagePage {
    list: Vec<CharacterSummary>,
    loaded: bool,
    selected: Option<String>,
    confirm_delete: Option<String>,
    error: Option<String>,
    import: Option<ImportDialog>,
    assign: Option<AssignDialog>,
    /// Whose the imported characters are (8.0.0).
    player: Option<String>,
}

/// Choosing a new player and party for one character.
struct AssignDialog {
    character_id: String,
    name: String,
    players: Vec<PlayerRow>,
    parties: Vec<PartyRow>,
    player_id: String,
    party_id: String,
    record: fallout_core::CharacterRecord,
    /// What they have from books the party doesn't use, for the party it was
    /// looked up for.
    outside: Option<(String, Vec<String>)>,
}

struct ImportDialog {
    path: String,
    message: Option<String>,
}

impl ManagePage {
    pub fn new() -> ManagePage {
        ManagePage::default()
    }

    /// In a browser everything is one player's.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn for_player(id: &str) -> ManagePage {
        ManagePage { player: Some(id.to_string()), ..Default::default() }
    }

    /// Reads the list again.
    pub fn forget(&mut self) {
        self.loaded = false;
    }

    pub fn set_error(&mut self, message: String) {
        self.error = Some(message);
    }

    fn reload(&mut self, runtime: &Runtime, db: &Db) {
        match runtime.block_on(db.list_characters()) {
            Ok(list) => {
                if let Some(sel) = &self.selected {
                    if !list.iter().any(|c| &c.id == sel) {
                        self.selected = None;
                    }
                }
                self.list = list;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.loaded = true;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> ManageAction {
        if !self.loaded {
            self.reload(runtime, db);
        }
        let mut action = ManageAction::None;
        ui.heading("manage characters");
        ui.add_space(px(ui, 6.0));

        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(255, 120, 100), e.as_str());
        }

        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - px(ui, if crate::layout::narrow(ui) { 130.0 } else { 90.0 })).max(120.0))
            .show(ui, |ui| {
                if self.list.is_empty() {
                    ui.label("no characters yet");
                }
                if crate::platform::phone() || crate::layout::narrow(ui) {
                    for c in &self.list {
                        let name = if c.name.trim().is_empty() { "(unnamed)" } else { c.name.trim() };
                        let state = if c.accepted { format!("level {}", c.level) } else { "unfinished".to_string() };
                        let text = format!("{name}\n{state}, {}, {}", c.origin, c.player);
                        let on = self.selected.as_deref() == Some(c.id.as_str());
                        let button = egui::Button::new(text).selected(on).wrap().min_size(egui::vec2(ui.available_width(), 0.0));
                        if ui.add(button).clicked() {
                            // a second tap opens it
                            if on {
                                action = ManageAction::Open(c.id.clone());
                            }
                            self.selected = Some(c.id.clone());
                        }
                    }
                    return;
                }
                egui::Grid::new("manage_characters").num_columns(6).striped(true).show(ui, |ui| {
                    for head in ["name", "player", "party", "origin", "level", "status"] {
                        ui.label(egui::RichText::new(head).strong());
                    }
                    ui.end_row();
                    for c in &self.list {
                        let name = if c.name.trim().is_empty() { "(unnamed)" } else { c.name.trim() };
                        let selected = self.selected.as_deref() == Some(c.id.as_str());
                        if ui.selectable_label(selected, name).clicked() {
                            self.selected = Some(c.id.clone());
                        }
                        ui.label(c.player.as_str());
                        ui.label(c.party.as_str());
                        ui.label(c.origin.as_str());
                        ui.label(c.level.to_string());
                        ui.label(if c.accepted { "ready" } else { "unfinished" });
                        ui.end_row();
                    }
                });
            });

        ui.add_space(px(ui, 8.0));
        let selected = self
            .selected
            .clone()
            .and_then(|id| self.list.iter().find(|c| c.id == id).cloned());
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "back")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                action = ManageAction::Back;
            }
            let has = selected.is_some();
            let open_label = match &selected {
                Some(c) if !c.accepted => "continue",
                _ => "open",
            };
            if ui.add_enabled(has, egui::Button::new(open_label)).clicked() {
                if let Some(c) = &selected {
                    action = ManageAction::Open(c.id.clone());
                }
            }
            if ui.add_enabled(has, egui::Button::new("duplicate")).clicked() {
                if let Some(c) = &selected {
                    match runtime.block_on(db.duplicate_character(&c.id)) {
                        Ok(new_id) => {
                            self.selected = Some(new_id);
                            reload = true;
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            // (on the web that's up to the GM)
            if !crate::platform::web() && ui.add_enabled(has, egui::Button::new("player / party")).clicked() {
                if let Some(c) = &selected {
                    let loaded = runtime.block_on(async {
                        Ok::<_, fallout_db::DbError>((
                            db.load_character(&c.id).await?,
                            db.load_players().await?,
                            db.load_parties().await?,
                        ))
                    });
                    match loaded {
                        Ok((record, players, parties)) => {
                            self.assign = Some(AssignDialog {
                                character_id: c.id.clone(),
                                name: c.name.clone(),
                                players,
                                parties,
                                player_id: record.player_id.clone(),
                                party_id: record.party_id.clone(),
                                record,
                                outside: None,
                            });
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            let ready = selected.as_ref().is_some_and(|c| c.accepted);
            if ui
                .add_enabled(ready, egui::Button::new("new version"))
                .on_hover_text("a copy in character creation, to change the origin or anything else; this one stays as it is")
                .clicked()
            {
                if let Some(c) = &selected {
                    action = ManageAction::Again(c.id.clone());
                }
            }
            // (for the GM's tools, which a phone and a browser don't have)
            if !crate::platform::player_only() && ui.add_enabled(ready, egui::Button::new("make an npc")).on_hover_text("a copy in the npc builder; the character stays as it is").clicked() {
                if let Some(c) = &selected {
                    action = ManageAction::Npc(c.id.clone());
                }
            }
            if ui.add_enabled(has, egui::Button::new("delete")).clicked() {
                self.confirm_delete = selected.as_ref().map(|c| c.id.clone());
            }
            if ui.button("import").clicked() {
                let dir = crate::platform::documents_dir();
                self.import = Some(ImportDialog {
                    path: if crate::platform::web() { String::new() } else { dir.join("character.json").to_string_lossy().into_owned() },
                    message: None,
                });
            }
        });

        if let Some(id) = self.confirm_delete.clone() {
            let name = self
                .list
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.title())
                .unwrap_or_default();
            let mut choice = None;
            egui::Window::new("delete character")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("delete {name}? this cannot be undone."));
                    ui.horizontal(|ui| {
                        if ui.button("delete").clicked() {
                            choice = Some(true);
                        }
                        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                            choice = Some(false);
                        }
                    });
                });
            match choice {
                Some(true) => {
                    match runtime.block_on(db.delete_character(&id)) {
                        Ok(()) => {
                            self.selected = None;
                            reload = true;
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                    self.confirm_delete = None;
                }
                Some(false) => self.confirm_delete = None,
                None => {}
            }
        }
        if let Some(dialog) = self.assign.as_mut() {
            let mut close = false;
            let mut save = false;
            if dialog.outside.as_ref().is_none_or(|(party, _)| *party != dialog.party_id) {
                let found = runtime.block_on(db.outside_books(&dialog.record, &dialog.party_id)).unwrap_or_default();
                dialog.outside = Some((dialog.party_id.clone(), found));
            }
            egui::Window::new("player and party")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("who plays {}, and in which party?", dialog.name));
                    let player_text = dialog
                        .players
                        .iter()
                        .find(|p| p.id == dialog.player_id)
                        .map(|p| p.username.clone())
                        .unwrap_or_else(|| "?".to_string());
                    egui::ComboBox::from_label("player")
                        .selected_text(player_text)
                        .show_ui(ui, |ui| {
                            for p in &dialog.players {
                                ui.selectable_value(&mut dialog.player_id, p.id.clone(), p.username.as_str());
                            }
                        });
                    let party_text = dialog
                        .parties
                        .iter()
                        .find(|p| p.id == dialog.party_id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "?".to_string());
                    egui::ComboBox::from_label("party")
                        .selected_text(party_text)
                        .show_ui(ui, |ui| {
                            for p in &dialog.parties {
                                ui.selectable_value(&mut dialog.party_id, p.id.clone(), p.name.as_str());
                            }
                        });
                    if let Some((_, outside)) = &dialog.outside {
                        crate::widgets::outside_books(ui, outside);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("save").clicked() {
                            save = true;
                        }
                        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            if save {
                match runtime.block_on(db.set_character_owner(&dialog.character_id, &dialog.player_id, &dialog.party_id)) {
                    Ok(()) => {
                        close = true;
                        reload = true;
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            if close {
                self.assign = None;
            }
        }
        if let Some(dialog) = self.import.as_mut() {
            let mut close = false;
            let mut imported: Option<String> = None;
            egui::Window::new("import character")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    if crate::platform::web() {
                        ui.label(if dialog.path.is_empty() { "choose a character JSON file" } else { dialog.path.as_str() });
                    } else {
                        ui.label("path of the character JSON file:");
                        ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(crate::layout::dialog_width(ui, 520.0)));
                    }
                    if ui.button("browse...").clicked() {
                        crate::files::ask_file("character", "choose a character file", &crate::files::JSON, &dialog.path);
                    }
                    match crate::files::picked("character") {
                        Some(Ok(path)) => dialog.path = path,
                        Some(Err(e)) => dialog.message = Some(e),
                        None => {}
                    }
                    if let Some(message) = &dialog.message {
                        ui.label(message.as_str());
                    }
                    ui.horizontal(|ui| {
                        if ui.button("import").clicked() {
                            let result = crate::files::read_text(dialog.path.trim())
                                .and_then(|text| import_character(&text).map_err(|e| e.to_string()))
                                .and_then(|mut record| {
                                    if let Some(player) = &self.player {
                                        record.player_id = player.clone();
                                    }
                                    let id = record.id.clone();
                                    runtime
                                        .block_on(db.insert_character(&record))
                                        .map(|()| id)
                                        .map_err(|e| format!("could not add the character: {e}"))
                                });
                            match result {
                                Ok(id) => imported = Some(id),
                                Err(message) => dialog.message = Some(message),
                            }
                        }
                        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            if let Some(id) = imported {
                self.selected = Some(id);
                close = true;
                reload = true;
            }
            if close {
                self.import = None;
            }
        }
        if reload {
            self.reload(runtime, db);
        }
        action
    }
}
