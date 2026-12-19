//! The content editor: browse any table in the database, add, change and
//! delete rows, and load rows from a CSV file. Meant for entering the
//! contents of a new sourcebook without a separate database tool.
//!
//! Foreign key columns are drop-downs of the rows they point at, long text
//! gets a multi-line box, and the database file is copied to a backup before
//! the first change of each run.

use std::collections::HashMap;
use std::path::Path;

use eframe::egui;
use tokio::runtime::Runtime;

use crate::layout::columns_that_fit;
use crate::scale::px;
use fallout_db::{input_to_cell, Cell, ColumnInfo, ColumnKind, Db, ForeignKey, TableData};

const PAGE_SIZE: i64 = 50;
/// Cells longer than this are cut off in the grid (the editor shows it all).
const GRID_TEXT_CHARS: usize = 48;

pub enum ContentAction {
    None,
    Back,
}

/// A row being added or changed. `rowid` is `None` for a new row.
struct Editor {
    rowid: Option<i64>,
    values: Vec<String>,
    original: Vec<String>,
    confirm_delete: bool,
}

struct CsvDialog {
    path: String,
    message: Option<String>,
}

pub struct ContentPage {
    tables: Vec<String>,
    table: Option<String>,
    data: Option<TableData>,
    search: String,
    page: i64,
    needs_reload: bool,
    loaded_tables: bool,
    options: HashMap<String, Vec<(String, String)>>,
    editor: Option<Editor>,
    csv: Option<CsvDialog>,
    message: Option<(bool, String)>,
    backed_up: bool,
}

impl ContentPage {
    pub fn new() -> ContentPage {
        ContentPage {
            tables: Vec::new(),
            table: None,
            data: None,
            search: String::new(),
            page: 0,
            needs_reload: true,
            loaded_tables: false,
            options: HashMap::new(),
            editor: None,
            csv: None,
            message: None,
            backed_up: false,
        }
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.message = Some((ok, text.into()));
    }

    fn load_tables(&mut self, runtime: &Runtime, db: &Db) {
        self.loaded_tables = true;
        match runtime.block_on(db.content_tables()) {
            Ok(tables) => {
                if self.table.is_none() {
                    self.table = tables.first().cloned();
                }
                self.tables = tables;
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn reload(&mut self, runtime: &Runtime, db: &Db) {
        self.needs_reload = false;
        let Some(table) = self.table.clone() else {
            self.data = None;
            return;
        };
        match runtime.block_on(db.content_rows(&table, &self.search, self.page * PAGE_SIZE, PAGE_SIZE)) {
            Ok(data) => {
                // the choices for every foreign key column on this table
                for column in &data.columns {
                    if let Some(key) = &column.foreign_key {
                        let name = format!("{}.{}", key.table, key.column);
                        if let std::collections::hash_map::Entry::Vacant(slot) = self.options.entry(name) {
                            if let Ok(list) = runtime.block_on(db.content_options(key)) {
                                slot.insert(list);
                            }
                        }
                    }
                }
                self.data = Some(data);
            }
            Err(e) => {
                self.data = None;
                self.say(false, e.to_string());
            }
        }
    }

    /// Copies the database file once per run, before the first change.
    fn ensure_backup(&mut self, runtime: &Runtime, db: &Db, path: &Path) -> Result<(), String> {
        if self.backed_up {
            return Ok(());
        }
        runtime.block_on(db.checkpoint()).map_err(|e| e.to_string())?;
        let copy = fallout_db::backup(path).map_err(|e| format!("could not back up the database: {e}"))?;
        self.backed_up = true;
        self.say(true, format!("backup saved as {}", copy.display()));
        Ok(())
    }

    fn open_editor(&mut self, rowid: Option<i64>, values: Vec<String>) {
        self.editor = Some(Editor { rowid, original: values.clone(), values, confirm_delete: false });
    }

    fn save(&mut self, runtime: &Runtime, db: &Db, path: &Path) {
        let (Some(table), Some(data), Some(editor)) = (self.table.clone(), self.data.as_ref(), self.editor.as_ref()) else {
            return;
        };
        let updating = editor.rowid.is_some();
        let mut values: Vec<(String, Cell)> = Vec::new();
        for (i, column) in data.columns.iter().enumerate() {
            let text = &editor.values[i];
            if updating && *text == editor.original[i] {
                continue;
            }
            match input_to_cell(column, text, updating) {
                Ok(Some(cell)) => values.push((column.name.clone(), cell)),
                Ok(None) => {}
                Err(message) => {
                    self.say(false, message);
                    return;
                }
            }
        }
        let rowid = editor.rowid;
        if let Err(e) = self.ensure_backup(runtime, db, path) {
            self.say(false, e);
            return;
        }
        let result = match rowid {
            Some(id) => runtime.block_on(db.content_update(&table, id, &values)).map(|()| id),
            None => runtime.block_on(db.content_insert(&table, &values)),
        };
        match result {
            Ok(id) => {
                self.say(true, if updating { "row saved".to_string() } else { format!("row added (row {id})") });
                self.editor = None;
                self.options.clear();
                self.needs_reload = true;
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn delete(&mut self, runtime: &Runtime, db: &Db, path: &Path) {
        let (Some(table), Some(rowid)) = (self.table.clone(), self.editor.as_ref().and_then(|e| e.rowid)) else {
            return;
        };
        if let Err(e) = self.ensure_backup(runtime, db, path) {
            self.say(false, e);
            return;
        }
        match runtime.block_on(db.content_delete(&table, rowid)) {
            Ok(()) => {
                self.say(true, "row deleted");
                self.editor = None;
                self.options.clear();
                self.needs_reload = true;
            }
            Err(e) => self.say(false, e.to_string()),
        }
    }

    fn import_csv(&mut self, runtime: &Runtime, db: &Db, path: &Path) {
        let (Some(table), Some(dialog)) = (self.table.clone(), self.csv.as_ref()) else {
            return;
        };
        let file = dialog.path.trim().to_string();
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) => {
                if let Some(d) = self.csv.as_mut() {
                    d.message = Some(format!("could not read the file: {e}"));
                }
                return;
            }
        };
        if let Err(e) = self.ensure_backup(runtime, db, path) {
            if let Some(d) = self.csv.as_mut() {
                d.message = Some(e);
            }
            return;
        }
        match runtime.block_on(db.content_import_csv(&table, &text)) {
            Ok(n) => {
                self.say(true, format!("added {n} row(s) to {table}"));
                self.csv = None;
                self.options.clear();
                self.needs_reload = true;
            }
            Err(e) => {
                if let Some(d) = self.csv.as_mut() {
                    d.message = Some(format!("nothing was added: {e}"));
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, db_path: &Path) -> ContentAction {
        if !self.loaded_tables {
            self.load_tables(runtime, db);
        }
        if self.needs_reload {
            self.reload(runtime, db);
        }
        let mut action = ContentAction::None;

        ui.horizontal_wrapped(|ui| {
            if ui.button("< main menu").clicked() {
                action = ContentAction::Back;
            }
            ui.heading("database content");
        });
        ui.label(
            egui::RichText::new("changes are written to the database straight away; a backup copy is saved before the first change")
                .weak(),
        );
        if let Some((ok, text)) = &self.message {
            let color = if *ok { egui::Color32::from_rgb(120, 220, 140) } else { egui::Color32::from_rgb(255, 120, 100) };
            ui.colored_label(color, text.as_str());
        }
        ui.add_space(px(ui, 4.0));

        // ---- table, search, paging
        let mut changed_table = false;
        let mut searched = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("table");
            let current = self.table.clone().unwrap_or_default();
            egui::ComboBox::from_id_salt("content_table")
                .selected_text(current.clone())
                .width(px(ui, 240.0))
                .show_ui(ui, |ui| {
                    for name in &self.tables {
                        if ui.selectable_label(*name == current, name).clicked() && *name != current {
                            self.table = Some(name.clone());
                            changed_table = true;
                        }
                    }
                });
            ui.label("search");
            let search = ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(px(ui, 220.0)));
            if search.changed() {
                searched = true;
            }
        });
        if changed_table {
            self.page = 0;
            self.search.clear();
            self.editor = None;
            self.needs_reload = true;
        }
        if searched {
            self.page = 0;
            self.needs_reload = true;
        }

        let total = self.data.as_ref().map(|d| d.total).unwrap_or(0);
        let pages = ((total + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.page > 0, egui::Button::new("<")).clicked() {
                self.page -= 1;
                self.needs_reload = true;
            }
            ui.label(format!("page {} of {} ({} rows)", self.page + 1, pages, total));
            if ui.add_enabled(self.page + 1 < pages, egui::Button::new(">")).clicked() {
                self.page += 1;
                self.needs_reload = true;
            }
            ui.separator();
            if ui.button("new row").clicked() {
                if let Some(data) = &self.data {
                    let blank = vec![String::new(); data.columns.len()];
                    self.open_editor(None, blank);
                }
            }
            if ui.button("import csv...").clicked() {
                self.csv = Some(CsvDialog { path: String::new(), message: None });
            }
            if ui.button("reload").clicked() {
                self.options.clear();
                self.needs_reload = true;
            }
        });
        ui.separator();

        // ---- the rows and, beside them (or below when narrow), the editor
        let Some(data) = self.data.clone() else {
            ui.label("no table to show");
            self.csv_window(ui.ctx(), runtime, db, db_path);
            return action;
        };
        let mut chosen: Option<(i64, Vec<String>)> = None;
        let side_by_side = columns_that_fit(ui, 520.0, 2) >= 2 && self.editor.is_some();
        let mut save_now = false;
        let mut delete_now = false;
        let mut cancel = false;
        let mut duplicate = false;

        let mut rows_ui = |ui: &mut egui::Ui, selected: Option<i64>| {
            egui::ScrollArea::both().id_salt("content_rows").auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("content_grid").striped(true).show(ui, |ui| {
                    ui.label("");
                    for column in &data.columns {
                        let title = if column.primary_key { format!("{} (key)", column.name) } else { column.name.clone() };
                        ui.label(egui::RichText::new(title).strong());
                    }
                    ui.end_row();
                    for (rowid, cells) in &data.rows {
                        let texts: Vec<String> = cells.iter().map(Cell::display).collect();
                        if ui.selectable_label(selected == Some(*rowid), "edit").clicked() {
                            chosen = Some((*rowid, texts.clone()));
                        }
                        for text in &texts {
                            let one_line = text.replace('\n', " ");
                            let shown = if one_line.chars().count() > GRID_TEXT_CHARS {
                                let cut: String = one_line.chars().take(GRID_TEXT_CHARS).collect();
                                format!("{cut}...")
                            } else {
                                one_line
                            };
                            ui.label(shown);
                        }
                        ui.end_row();
                    }
                });
            });
        };

        let selected = self.editor.as_ref().and_then(|e| e.rowid);
        if side_by_side {
            ui.columns(2, |cols| {
                rows_ui(&mut cols[0], selected);
                if let Some(editor) = self.editor.as_mut() {
                    editor_ui(&mut cols[1], &data.columns, editor, &self.options, &mut save_now, &mut delete_now, &mut cancel, &mut duplicate);
                }
            });
        } else {
            if let Some(editor) = self.editor.as_mut() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    editor_ui(ui, &data.columns, editor, &self.options, &mut save_now, &mut delete_now, &mut cancel, &mut duplicate);
                });
            }
            rows_ui(ui, selected);
        }

        if let Some((rowid, texts)) = chosen {
            self.open_editor(Some(rowid), texts);
        }
        if duplicate {
            if let Some(editor) = self.editor.as_ref() {
                // a copy for adding: keys are left blank so new ones are made
                let mut values = editor.values.clone();
                for (i, column) in data.columns.iter().enumerate() {
                    if column.primary_key {
                        values[i].clear();
                    }
                }
                self.open_editor(None, values);
            }
        }
        if cancel {
            self.editor = None;
        }
        if save_now {
            self.save(runtime, db, db_path);
        }
        if delete_now {
            self.delete(runtime, db, db_path);
        }
        self.csv_window(ui.ctx(), runtime, db, db_path);
        action
    }

    fn csv_window(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db, db_path: &Path) {
        let Some(table) = self.table.clone() else {
            return;
        };
        let mut run = false;
        let mut close = false;
        if let Some(dialog) = self.csv.as_mut() {
            egui::Window::new("import csv")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!("add rows to {table} from a CSV file."));
                    ui.label("the first line names the columns (any of them, in any order); leave a field empty to use the default.");
                    ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(px(ui, 520.0)));
                    if ui.button("browse...").clicked() {
                        if let Some(path) = crate::files::pick_file("choose a CSV file", &crate::files::CSV, &dialog.path) {
                            dialog.path = path;
                        }
                    }
                    if let Some(message) = &dialog.message {
                        ui.colored_label(egui::Color32::from_rgb(255, 120, 100), message.as_str());
                    }
                    ui.horizontal(|ui| {
                        if ui.button("import").clicked() {
                            run = true;
                        }
                        if ui.button("cancel").clicked() {
                            close = true;
                        }
                    });
                });
        }
        if run {
            self.import_csv(runtime, db, db_path);
        }
        if close {
            self.csv = None;
        }
    }
}

/// The form for one row.
#[allow(clippy::too_many_arguments)]
fn editor_ui(
    ui: &mut egui::Ui,
    columns: &[ColumnInfo],
    editor: &mut Editor,
    options: &HashMap<String, Vec<(String, String)>>,
    save: &mut bool,
    delete: &mut bool,
    cancel: &mut bool,
    duplicate: &mut bool,
) {
    let heading = match editor.rowid {
        Some(id) => format!("editing row {id}"),
        None => "new row".to_string(),
    };
    ui.label(egui::RichText::new(heading).strong());
    egui::ScrollArea::vertical().id_salt("content_editor").max_height(px(ui, 520.0)).show(ui, |ui| {
        egui::Grid::new("content_form").num_columns(2).spacing([px(ui, 10.0), px(ui, 6.0)]).show(ui, |ui| {
            for (i, column) in columns.iter().enumerate() {
                let mut label = column.name.clone();
                if column.not_null && !column.has_default && !column.primary_key {
                    label.push_str(" *");
                }
                ui.label(label);
                let value = &mut editor.values[i];
                match &column.foreign_key {
                    Some(key) => fk_combo(ui, i, key, value, options),
                    None => {
                        let long = value.contains('\n')
                            || value.chars().count() > 80
                            || ["description", "text", "notes", "effect"].iter().any(|w| column.name.contains(w));
                        if long && column.kind() == ColumnKind::Text {
                            ui.add(egui::TextEdit::multiline(value).desired_rows(4).desired_width(px(ui, 340.0)));
                        } else {
                            ui.add(egui::TextEdit::singleline(value).desired_width(px(ui, 340.0)));
                        }
                    }
                }
                ui.end_row();
            }
        });
    });
    ui.label(egui::RichText::new("* needed. Leave a new row's key empty to get the next free one.").weak());
    ui.horizontal_wrapped(|ui| {
        if ui.button("save").clicked() {
            *save = true;
        }
        if ui.button("cancel").clicked() {
            *cancel = true;
        }
        if editor.rowid.is_some() {
            if ui.button("use as new row").on_hover_text("copy these values into a new row").clicked() {
                *duplicate = true;
            }
            if editor.confirm_delete {
                if ui.button("really delete").clicked() {
                    *delete = true;
                }
                if ui.button("keep").clicked() {
                    editor.confirm_delete = false;
                }
            } else if ui.button("delete").clicked() {
                editor.confirm_delete = true;
            }
        }
    });
}

fn fk_combo(ui: &mut egui::Ui, index: usize, key: &ForeignKey, value: &mut String, options: &HashMap<String, Vec<(String, String)>>) {
    let list = options.get(&format!("{}.{}", key.table, key.column));
    let Some(list) = list else {
        ui.add(egui::TextEdit::singleline(value).desired_width(px(ui, 340.0)));
        return;
    };
    let shown = if value.is_empty() {
        "(none)".to_string()
    } else {
        match list.iter().find(|(k, _)| k == value) {
            Some((k, label)) if label != k => format!("{k} - {label}"),
            _ => value.clone(),
        }
    };
    egui::ComboBox::from_id_salt(("content_fk", index))
        .selected_text(shown)
        .width(px(ui, 340.0))
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_empty(), "(none)").clicked() {
                value.clear();
            }
            for (k, label) in list {
                let text = if label == k { k.clone() } else { format!("{k} - {label}") };
                if ui.selectable_label(value == k, text).clicked() {
                    *value = k.clone();
                }
            }
        });
}
