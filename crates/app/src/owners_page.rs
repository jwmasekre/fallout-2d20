//! Manage players and manage parties: the list, the characters that belong
//! to each, add, rename and delete, and (for parties) the sourcebooks the
//! party may use. Deleting moves the characters to the default "no player"
//! or "no party" row, which itself can be neither renamed nor deleted.

use std::collections::HashSet;

use eframe::egui;
use tokio::runtime::Runtime;

use crate::layout::columns_that_fit;
use crate::scale::px;
use crate::widgets::{fixed_cell, header};
use fallout_db::{CharacterSummary, Db, SourcebookRow, NIL_ID};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerKind {
    Players,
    Parties,
}

impl OwnerKind {
    fn title(self) -> &'static str {
        match self {
            OwnerKind::Players => "manage players",
            OwnerKind::Parties => "manage parties",
        }
    }

    fn one(self) -> &'static str {
        match self {
            OwnerKind::Players => "player",
            OwnerKind::Parties => "party",
        }
    }

    fn default_name(self) -> &'static str {
        match self {
            OwnerKind::Players => "no player",
            OwnerKind::Parties => "no party",
        }
    }
}

pub enum OwnersAction {
    None,
    Back,
    /// Open a character (sheet, or creation where it stopped).
    Open(String),
}

/// One player or party in the list.
#[derive(Debug, Clone)]
struct Owner {
    id: String,
    name: String,
    /// Parties only.
    sourcebook_ids: Vec<i64>,
}

pub struct OwnersPage {
    kind: OwnerKind,
    loaded: bool,
    generation: u64,
    owners: Vec<Owner>,
    characters: Vec<CharacterSummary>,
    sourcebooks: Vec<SourcebookRow>,
    selected: Option<String>,
    /// Edits for the selected entry.
    rename: String,
    books: HashSet<i64>,
    confirm_delete: bool,
    new_name: String,
    new_books: HashSet<i64>,
    message: Option<(bool, String)>,
}

impl OwnersPage {
    pub fn new(kind: OwnerKind) -> OwnersPage {
        OwnersPage {
            kind,
            loaded: false,
            generation: 0,
            owners: Vec::new(),
            characters: Vec::new(),
            sourcebooks: Vec::new(),
            selected: None,
            rename: String::new(),
            books: HashSet::new(),
            confirm_delete: false,
            new_name: String::new(),
            new_books: HashSet::new(),
            message: None,
        }
    }

    /// Read everything again at the next look.
    pub fn refresh(&mut self) {
        self.loaded = false;
    }

    pub fn set_error(&mut self, text: String) {
        self.say(false, text);
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded = true;
        self.generation = fallout_net::generation();
        let loaded = runtime.block_on(async {
            let owners: Vec<Owner> = match self.kind {
                OwnerKind::Players => db
                    .load_players()
                    .await?
                    .into_iter()
                    .map(|p| Owner { id: p.id, name: p.username, sourcebook_ids: Vec::new() })
                    .collect(),
                OwnerKind::Parties => db
                    .load_parties()
                    .await?
                    .into_iter()
                    .map(|p| Owner { id: p.id, name: p.name, sourcebook_ids: p.sourcebook_ids })
                    .collect(),
            };
            let characters = db.list_characters().await?;
            let sourcebooks = db.load_sourcebooks().await?;
            Ok::<_, fallout_db::DbError>((owners, characters, sourcebooks))
        });
        match loaded {
            Ok((owners, characters, sourcebooks)) => {
                self.owners = owners;
                self.characters = characters;
                // a new party starts with every sourcebook allowed
                if self.sourcebooks.is_empty() {
                    self.new_books = sourcebooks.iter().map(|b| b.id).collect();
                }
                self.sourcebooks = sourcebooks;
                if let Some(id) = self.selected.clone() {
                    if self.owners.iter().any(|o| o.id == id) {
                        self.select(&id);
                    } else {
                        self.selected = None;
                    }
                }
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn select(&mut self, id: &str) {
        if let Some(owner) = self.owners.iter().find(|o| o.id == id) {
            self.selected = Some(owner.id.clone());
            self.rename = owner.name.clone();
            self.books = owner.sourcebook_ids.iter().copied().collect();
            self.confirm_delete = false;
        }
    }

    fn characters_of(&self, id: &str) -> Vec<&CharacterSummary> {
        self.characters
            .iter()
            .filter(|c| match self.kind {
                OwnerKind::Players => c.player_id == id,
                OwnerKind::Parties => c.party_id == id,
            })
            .collect()
    }

    fn sorted_books(set: &HashSet<i64>) -> Vec<i64> {
        let mut v: Vec<i64> = set.iter().copied().collect();
        v.sort();
        v
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> OwnersAction {
        // (also when some came from the web; what's being typed stays)
        if !self.loaded || fallout_net::changed_after(fallout_net::OWNERS, self.generation) {
            let was = self.selected.as_ref().and_then(|id| self.owners.iter().find(|o| o.id == *id)).cloned();
            let typed = (self.rename.clone(), self.books.clone());
            self.load(runtime, db);
            if let Some(was) = was.filter(|w| self.selected.as_ref() == Some(&w.id)) {
                if typed.0 != was.name {
                    self.rename = typed.0;
                }
                if typed.1 != was.sourcebook_ids.iter().copied().collect() {
                    self.books = typed.1;
                }
            }
        }
        let mut action = OwnersAction::None;
        let kind = self.kind;

        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::widgets::inverted(ui, "< main menu")).clicked() {
                action = OwnersAction::Back;
            }
            ui.heading(kind.title());
        });
        // escape leaves the page, unless it is closing a text box
        let typing = ui.memory(|m| m.focused().is_some());
        if !typing && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = OwnersAction::Back;
        }
        if let Some((ok, text)) = &self.message {
            let color = if *ok { egui::Color32::from_rgb(120, 220, 140) } else { egui::Color32::from_rgb(255, 120, 100) };
            ui.colored_label(color, text.as_str());
        }
        ui.separator();

        // ---- add
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("new {}:", kind.one()));
            let edit = ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(px(ui, 260.0)));
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("add").clicked() || enter {
                add = true;
            }
        });
        if kind == OwnerKind::Parties {
            ui.horizontal_wrapped(|ui| {
                ui.label("sourcebooks for the new party:");
                for book in &self.sourcebooks {
                    let mut on = self.new_books.contains(&book.id);
                    if ui.checkbox(&mut on, book.name.as_str()).changed() {
                        if on {
                            self.new_books.insert(book.id);
                        } else {
                            self.new_books.remove(&book.id);
                        }
                    }
                }
            });
        }
        if add {
            let name = self.new_name.trim().to_string();
            let result = match kind {
                OwnerKind::Players => runtime.block_on(db.add_player(&name)),
                OwnerKind::Parties => runtime.block_on(db.add_party(&name, &Self::sorted_books(&self.new_books))),
            };
            match result {
                Ok(id) => {
                    self.say(true, format!("added {name}"));
                    self.new_name.clear();
                    self.selected = Some(id);
                    self.load(runtime, db);
                }
                Err(e) => self.say(false, e.to_string()),
            }
        }
        ui.separator();

        // ---- the list and the selected entry beside it (or below)
        let side_by_side = columns_that_fit(ui, 420.0, 2) >= 2;
        let mut pick: Option<String> = None;
        // the header stays put above a scrolling body; both use the same
        // column widths so they line up
        let list_ui = |ui: &mut egui::Ui, page: &OwnersPage, pick: &mut Option<String>| {
            let name_w = px(ui, 220.0);
            let count_w = px(ui, 90.0);
            egui::Grid::new(("owners_head", kind.one())).num_columns(2).show(ui, |ui| {
                fixed_cell(ui, name_w, |ui| {
                    ui.label(header(ui, kind.one()));
                });
                fixed_cell(ui, count_w, |ui| {
                    ui.label(header(ui, "characters"));
                });
                ui.end_row();
            });
            egui::ScrollArea::vertical()
                .id_salt(("owners_scroll", kind.one()))
                .auto_shrink([false, true])
                .max_height(ui.available_height())
                .show(ui, |ui| {
                    egui::Grid::new(("owners_list", kind.one())).num_columns(2).striped(true).show(ui, |ui| {
                        for owner in &page.owners {
                            let selected = page.selected.as_deref() == Some(owner.id.as_str());
                            let name = if owner.id == NIL_ID {
                                format!("({})", kind.default_name())
                            } else {
                                owner.name.clone()
                            };
                            fixed_cell(ui, name_w, |ui| {
                                if ui.selectable_label(selected, name).clicked() {
                                    *pick = Some(owner.id.clone());
                                }
                            });
                            fixed_cell(ui, count_w, |ui| {
                                ui.label(page.characters_of(&owner.id).len().to_string());
                            });
                            ui.end_row();
                        }
                    });
                });
        };

        let mut detail_action = DetailAction::None;
        if side_by_side {
            let list_width = px(ui, 340.0).min(ui.available_width() * 0.4);
            // the list gets the full height left on the page, so it scrolls
            // only when it is longer than the window
            let height = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(list_width, height),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(list_width);
                        list_ui(ui, self, &mut pick);
                    },
                );
                let rest = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(rest, height), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_width(rest);
                    egui::ScrollArea::vertical()
                        .id_salt(("owner_detail", kind.one()))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            detail_action = self.detail_ui(ui);
                        });
                });
            });
        } else {
            let height = (ui.available_height() * 0.4).max(px(ui, 160.0));
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| list_ui(ui, self, &mut pick),
            );
            ui.separator();
            detail_action = self.detail_ui(ui);
        }
        if let Some(id) = pick {
            self.select(&id);
        }

        match detail_action {
            DetailAction::None => {}
            DetailAction::Open(id) => action = OwnersAction::Open(id),
            DetailAction::Rename => {
                let Some(id) = self.selected.clone() else { return action };
                let name = self.rename.trim().to_string();
                let result = match kind {
                    OwnerKind::Players => runtime.block_on(db.rename_player(&id, &name)),
                    OwnerKind::Parties => runtime.block_on(db.rename_party(&id, &name)),
                };
                match result {
                    Ok(()) => {
                        self.say(true, format!("renamed to {name}"));
                        self.load(runtime, db);
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            DetailAction::SaveBooks => {
                let Some(id) = self.selected.clone() else { return action };
                match runtime.block_on(db.set_party_sourcebooks(&id, &Self::sorted_books(&self.books))) {
                    Ok(()) => {
                        self.say(true, "sourcebooks saved");
                        self.load(runtime, db);
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
            DetailAction::Delete => {
                let Some(id) = self.selected.clone() else { return action };
                let result = match kind {
                    OwnerKind::Players => runtime.block_on(db.delete_player(&id)),
                    OwnerKind::Parties => runtime.block_on(db.delete_party(&id)),
                };
                match result {
                    Ok(moved) => {
                        self.say(true, format!("deleted; {moved} character(s) moved to {}", kind.default_name()));
                        self.selected = None;
                        self.load(runtime, db);
                    }
                    Err(e) => self.say(false, e.to_string()),
                }
            }
        }
        action
    }

    /// The selected player or party: rename, sourcebooks, delete, and its
    /// characters.
    fn detail_ui(&mut self, ui: &mut egui::Ui) -> DetailAction {
        let mut out = DetailAction::None;
        let kind = self.kind;
        let Some(id) = self.selected.clone() else {
            ui.label(format!("choose a {} from the list", kind.one()));
            return out;
        };
        let is_default = id == NIL_ID;
        let original = self.owners.iter().find(|o| o.id == id).cloned();
        let Some(original) = original else {
            return out;
        };

        if is_default {
            ui.label(egui::RichText::new(format!("{} (the default; cannot be renamed or deleted)", kind.default_name())).strong());
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("name");
                ui.add(egui::TextEdit::singleline(&mut self.rename).desired_width(px(ui, 260.0)));
                let changed = self.rename.trim() != original.name.trim();
                if ui.add_enabled(changed, egui::Button::new("rename")).clicked() {
                    out = DetailAction::Rename;
                }
            });
        }

        if kind == OwnerKind::Parties {
            ui.add_space(px(ui, 6.0));
            ui.label(egui::RichText::new("sourcebooks this party may use").strong());
            ui.horizontal_wrapped(|ui| {
                for book in &self.sourcebooks {
                    let mut on = self.books.contains(&book.id);
                    if ui.checkbox(&mut on, book.name.as_str()).changed() {
                        if on {
                            self.books.insert(book.id);
                        } else {
                            self.books.remove(&book.id);
                        }
                    }
                }
            });
            let saved: HashSet<i64> = original.sourcebook_ids.iter().copied().collect();
            if ui.add_enabled(saved != self.books, egui::Button::new("save sourcebooks")).clicked() {
                out = DetailAction::SaveBooks;
            }
            ui.label(
                egui::RichText::new("characters already in the party keep what they have taken; new choices follow these books")
                    .weak(),
            );
        }

        // ---- characters
        ui.add_space(px(ui, 8.0));
        let characters = self.characters_of(&id);
        ui.label(egui::RichText::new(format!("characters ({})", characters.len())).strong());
        if characters.is_empty() {
            ui.label("none");
        } else {
            let other = match kind {
                OwnerKind::Players => "party",
                OwnerKind::Parties => "player",
            };
            egui::Grid::new(("owner_characters", kind.one())).num_columns(4).striped(true).show(ui, |ui| {
                ui.label(header(ui, "name"));
                ui.label(header(ui, "level"));
                ui.label(header(ui, "origin"));
                ui.label(header(ui, other));
                ui.end_row();
                for c in characters {
                    let name = if c.name.trim().is_empty() { "(unnamed)".to_string() } else { c.name.clone() };
                    let shown = if c.accepted { name } else { format!("{name} (in creation)") };
                    if ui.link(shown).on_hover_text("open this character").clicked() {
                        out = DetailAction::Open(c.id.clone());
                    }
                    ui.label(c.level.to_string());
                    ui.label(c.origin.as_str());
                    ui.label(match kind {
                        OwnerKind::Players => c.party.as_str(),
                        OwnerKind::Parties => c.player.as_str(),
                    });
                    ui.end_row();
                }
            });
        }

        // ---- delete
        if !is_default {
            ui.add_space(px(ui, 10.0));
            ui.horizontal_wrapped(|ui| {
                if self.confirm_delete {
                    ui.label(format!(
                        "delete {}? its characters move to {}.",
                        original.name,
                        kind.default_name()
                    ));
                    if ui.button("really delete").clicked() {
                        out = DetailAction::Delete;
                    }
                    if ui.button("keep").clicked() {
                        self.confirm_delete = false;
                    }
                } else if ui.button(format!("delete {}", kind.one())).clicked() {
                    self.confirm_delete = true;
                }
            });
        }
        out
    }
}

enum DetailAction {
    None,
    Open(String),
    Rename,
    SaveBooks,
    Delete,
}
