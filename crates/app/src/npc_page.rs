//! The NPC codex: every creature and NPC character in the database, with a
//! searchable, filterable list on the left and the selected stat block on
//! the right, laid out like the book's.

use eframe::egui;

use crate::scale::px;
use crate::widgets::{cell, header, pad_center, text_width};
use crate::npc_builder::{Builder, BuilderAction};
use fallout_db::{dr_cell, dr_text, export_npcs, parse_npc_file, Db, NamedText, NpcBlock, NpcDraft, NpcKind, NpcStats, NpcSummary, CUSTOM_BOOK};
use tokio::runtime::Runtime;

pub enum NpcAction {
    None,
    Back,
    /// A new player's character from this npc.
    Character(Box<NpcDraft>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum KindFilter {
    #[default]
    All,
    Creatures,
    Characters,
}

impl KindFilter {
    fn label(self) -> &'static str {
        match self {
            KindFilter::All => "creatures and characters",
            KindFilter::Creatures => "creatures",
            KindFilter::Characters => "characters",
        }
    }

    fn allows(self, kind: NpcKind) -> bool {
        match self {
            KindFilter::All => true,
            KindFilter::Creatures => kind == NpcKind::Creature,
            KindFilter::Characters => kind == NpcKind::Character,
        }
    }
}

/// What the list is grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Grouping {
    #[default]
    None,
    Tag,
    Family,
}

impl Grouping {
    fn label(self) -> &'static str {
        match self {
            Grouping::None => "no groups",
            Grouping::Tag => "group by tag",
            Grouping::Family => "group by family",
        }
    }

    /// The groups an npc is in: one for each of its tags.
    fn of(self, s: &NpcSummary) -> Vec<String> {
        let mut list = match self {
            Grouping::None => Vec::new(),
            Grouping::Tag => s.keywords.iter().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect(),
            Grouping::Family => s.family.iter().cloned().collect(),
        };
        list.sort();
        list.dedup();
        if list.is_empty() {
            list.push(if self == Grouping::Tag { "no tag" } else { "no family" }.to_string());
        }
        list
    }
}

/// (group, its npcs in the list's order), by name with the ungrouped last.
fn grouped(shown: &[NpcSummary], by: Grouping) -> Vec<(String, Vec<NpcSummary>)> {
    let mut out: Vec<(String, Vec<NpcSummary>)> = Vec::new();
    for s in shown {
        for g in by.of(s) {
            match out.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&g)) {
                Some((_, l)) => l.push(s.clone()),
                None => out.push((g, vec![s.clone()])),
            }
        }
    }
    out.sort_by_key(|(n, _)| (n.starts_with("no "), n.to_lowercase()));
    out
}

/// The list filters, kept apart from the page so they can be tested.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcFilter {
    search: String,
    /// None = every book
    book: Option<i64>,
    kind: KindFilter,
    min_level: i64,
    max_level: i64,
}

impl Default for NpcFilter {
    fn default() -> Self {
        NpcFilter { search: String::new(), book: None, kind: KindFilter::All, min_level: 0, max_level: 99 }
    }
}

impl NpcFilter {
    pub fn allows(&self, s: &NpcSummary) -> bool {
        self.kind.allows(s.kind)
            && self.book.is_none_or(|b| b == s.sourcebook_id)
            && s.level >= self.min_level
            && s.level <= self.max_level
            && s.matches(&self.search)
    }
}

enum Open {
    New(NpcKind),
    Copy(NpcSummary),
    Edit(NpcSummary),
}

#[derive(Default)]
pub struct NpcPage {
    list: Vec<NpcSummary>,
    loaded: bool,
    filter: NpcFilter,
    grouping: Grouping,
    selected: Option<(NpcKind, String)>,
    block: Option<NpcBlock>,
    error: Option<String>,
    builder: Option<Builder>,
    automatron: Option<crate::automatron::AutomatronPage>,
    confirm_delete: bool,
    message: Option<String>,
    file_path: String,
    /// Finished characters, to make npcs from: (name, id).
    characters: Vec<(String, String)>,
    find_character: String,
    /// Asked to make a character from this one.
    to_character: Option<Box<NpcDraft>>,
}

impl NpcPage {
    pub fn new() -> NpcPage {
        NpcPage::default()
    }

    pub fn set_error(&mut self, message: String) {
        self.error = Some(message);
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        match runtime.block_on(db.list_npcs()) {
            Ok(list) => {
                self.filter.max_level = list.iter().map(|s| s.level).max().unwrap_or(0).max(1);
                self.list = list;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.characters = runtime
            .block_on(db.list_characters())
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c.accepted)
            .map(|c| (if c.party.is_empty() { c.name.clone() } else { format!("{} ({})", c.name, c.party) }, c.id))
            .collect();
        self.characters.sort_by_key(|(n, _)| n.to_lowercase());
        self.loaded = true;
    }

    /// The builder with a copy of a player's character.
    pub fn from_character(&mut self, runtime: &Runtime, db: &Db, id: &str) {
        match crate::convert::npc_of(runtime, db, id) {
            Ok(draft) => {
                let title = format!("npc from {}", draft.name);
                self.builder = Some(Builder::new(runtime, db, draft, title));
                self.confirm_delete = false;
                self.message = None;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn open_builder(&mut self, runtime: &Runtime, db: &Db, how: Open) {
        let draft = match &how {
            Open::New(kind) => NpcDraft::new(*kind),
            Open::Copy(s) | Open::Edit(s) => match runtime.block_on(db.npc_draft(s.kind, &s.id)) {
                Ok(d) => d,
                Err(e) => {
                    self.error = Some(format!("{}: {e}", s.name));
                    return;
                }
            },
        };
        let (draft, title) = match how {
            Open::New(NpcKind::Creature) => (draft, "new creature".to_string()),
            Open::New(NpcKind::Character) => (draft, "new character".to_string()),
            Open::Copy(s) => {
                let mut d = draft;
                d.id = None;
                if s.sourcebook_id == CUSTOM_BOOK {
                    d.name = format!("{} (copy)", d.name);
                }
                (d, format!("copy of {} ({})", s.name, s.sourcebook))
            }
            Open::Edit(s) => (draft, format!("editing {}", s.name)),
        };
        self.builder = Some(Builder::new(runtime, db, draft, title));
        self.confirm_delete = false;
        self.message = None;
    }

    fn selected_summary(&self) -> Option<NpcSummary> {
        let (kind, id) = self.selected.as_ref()?;
        self.list.iter().find(|s| s.kind == *kind && &s.id == id).cloned()
    }

    /// The codex's buttons: new, copy, edit, delete, export, import.
    fn actions_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        let selected = self.selected_summary();
        ui.horizontal_wrapped(|ui| {
            if ui.button("new creature").clicked() {
                self.open_builder(runtime, db, Open::New(NpcKind::Creature));
            }
            if ui.button("new character").clicked() {
                self.open_builder(runtime, db, Open::New(NpcKind::Character));
            }
            if ui.button("build automatron").on_hover_text("a robot from parts (Settler's Guide)").clicked() {
                self.automatron = Some(crate::automatron::AutomatronPage::new(runtime, db));
            }
            if let Some(id) = crate::table_editor::search_menu(ui, "from a character", &mut self.find_character, &self.characters) {
                self.from_character(runtime, db, &id);
            }
            if let Some(s) = &selected {
                ui.separator();
                if ui.button("make a character").on_hover_text("character creation, with what this npc has filled in").clicked() {
                    match runtime.block_on(db.npc_draft(s.kind, &s.id)) {
                        Ok(d) => self.to_character = Some(Box::new(d)),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
                if ui.button("copy and edit").on_hover_text("make a custom npc from this one (also how to level one up)").clicked() {
                    self.open_builder(runtime, db, Open::Copy(s.clone()));
                }
                if s.sourcebook_id == CUSTOM_BOOK {
                    if ui.button("edit").clicked() {
                        self.open_builder(runtime, db, Open::Edit(s.clone()));
                    }
                    if ui.button("export").clicked() {
                        if let Ok(d) = runtime.block_on(db.npc_draft(s.kind, &s.id)) {
                            let name = format!("{}.json", s.name.replace(|c: char| !c.is_alphanumeric() && c != ' ', ""));
                            self.export(&[d], &name);
                        }
                    }
                    if self.confirm_delete {
                        ui.colored_label(egui::Color32::from_rgb(255, 150, 110), format!("delete {}?", s.name));
                        if ui.button("yes, delete").clicked() {
                            match runtime.block_on(db.delete_custom_npc(s.kind, &s.id)) {
                                Ok(()) => {
                                    self.message = Some(format!("deleted {}", s.name));
                                    self.selected = None;
                                    self.block = None;
                                    self.load(runtime, db);
                                }
                                Err(e) => self.error = Some(e.to_string()),
                            }
                            self.confirm_delete = false;
                        }
                        if ui.button("no").clicked() {
                            self.confirm_delete = false;
                        }
                    } else if ui.button("delete").clicked() {
                        self.confirm_delete = true;
                    }
                }
            }
            ui.separator();
            if ui.button("export all custom").clicked() {
                match runtime.block_on(db.custom_npc_drafts()) {
                    Ok(all) if all.is_empty() => self.message = Some("there are no custom npcs to export".into()),
                    Ok(all) => self.export(&all, "custom npcs.json"),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            if ui.button("import").clicked() {
                if let Some(path) = crate::files::pick_file("choose an npc file", &crate::files::NPCS, &self.file_path) {
                    self.file_path = path.clone();
                    let result = std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|t| parse_npc_file(&t))
                        .and_then(|drafts| runtime.block_on(db.import_npcs(&drafts)).map_err(|e| e.to_string()));
                    match result {
                        Ok(n) => {
                            self.message = Some(format!("imported {n} npc{} as custom npcs", if n == 1 { "" } else { "s" }));
                            self.load(runtime, db);
                        }
                        Err(e) => self.error = Some(format!("couldn't import: {e}")),
                    }
                }
            }
        });
    }

    fn export(&mut self, drafts: &[NpcDraft], file_name: &str) {
        let start = std::path::Path::new(&self.file_path)
            .parent()
            .map(|p| p.join(file_name).to_string_lossy().into_owned())
            .unwrap_or_else(|| file_name.to_string());
        if let Some(path) = crate::files::save_file("export npcs", &crate::files::NPCS, &start) {
            match std::fs::write(&path, export_npcs(drafts)) {
                Ok(()) => {
                    self.message = Some(format!("exported {} npc{} to {path}", drafts.len(), if drafts.len() == 1 { "" } else { "s" }));
                    self.file_path = path;
                }
                Err(e) => self.error = Some(format!("couldn't export: {e}")),
            }
        }
    }

    fn select(&mut self, runtime: &Runtime, db: &Db, summary: &NpcSummary) {
        self.selected = Some((summary.kind, summary.id.clone()));
        self.confirm_delete = false;
        match runtime.block_on(db.npc_block(summary)) {
            Ok(block) => {
                self.block = Some(block);
                self.error = None;
            }
            Err(e) => {
                self.block = None;
                self.error = Some(format!("{}: {e}", summary.name));
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> NpcAction {
        if !self.loaded {
            self.load(runtime, db);
        }
        let mut action = NpcAction::None;
        if self.builder.is_none() {
            if let Some(page) = &mut self.automatron {
                match page.show(ui) {
                    crate::automatron::AutomatronAction::None => {}
                    crate::automatron::AutomatronAction::Back => self.automatron = None,
                    crate::automatron::AutomatronAction::Build(draft) => {
                        // keep the automatron page to come back to
                        let title = format!("new automatron: {}", draft.name);
                        self.builder = Some(Builder::new(runtime, db, draft, title));
                    }
                }
                return action;
            }
        }
        if let Some(builder) = &mut self.builder {
            if let BuilderAction::Close(saved) = builder.show(ui, runtime, db) {
                self.builder = None;
                if saved.is_some() {
                    // a saved automatron is done; unsaved goes back to its parts
                    self.automatron = None;
                }
                self.load(runtime, db);
                if let Some((kind, id)) = saved {
                    if let Some(s) = self.list.iter().find(|s| s.kind == kind && s.id == id).cloned() {
                        self.select(runtime, db, &s);
                    }
                } else if let Some(s) = self.selected_summary() {
                    self.select(runtime, db, &s);
                }
            }
            return action;
        }
        ui.heading("npc codex");
        ui.add_space(px(ui, 4.0));
        self.filters_ui(ui);
        self.actions_ui(ui, runtime, db);
        if let Some(d) = self.to_character.take() {
            return NpcAction::Character(d);
        }
        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(255, 120, 100), e.as_str());
        }
        if let Some(m) = &self.message {
            ui.label(egui::RichText::new(m.as_str()).weak());
        }
        ui.add_space(px(ui, 4.0));

        let shown: Vec<NpcSummary> = self.list.iter().filter(|s| self.filter.allows(s)).cloned().collect();
        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 160.0));
        let widths = list_widths(&shown);
        // as wide as a row, but leaving at least half the page to the stat block
        let columns = if widths[3] == 0 { 3 } else { 4 };
        let row_chars = widths.iter().sum::<usize>() + 3 * (columns - 1) + 2;
        let wanted = row_chars as f32 * crate::widgets::char_width(ui) + px(ui, 30.0);
        let list_width = wanted.min(ui.available_width() * 0.5).max(px(ui, 240.0));
        let mut clicked: Option<NpcSummary> = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(list_width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(egui::vec2(list_width, height));
                ui.label(egui::RichText::new(format!("{} of {}", shown.len(), self.list.len())).weak());
                list_header(ui, widths);
                egui::ScrollArea::both().id_salt("npc_list").auto_shrink([false, false]).show(ui, |ui| {
                    if self.grouping == Grouping::None || shown.is_empty() {
                        clicked = self.list_ui(ui, &shown, widths);
                        return;
                    }
                    // open while searching
                    let search = !self.filter.search.trim().is_empty();
                    for (name, list) in grouped(&shown, self.grouping) {
                        let head = egui::CollapsingHeader::new(format!("{name} ({})", list.len())).id_salt((self.grouping.label(), &name, search)).default_open(search);
                        head.show_unindented(ui, |ui| {
                            if let Some(s) = self.list_ui(ui, &list, widths) {
                                clicked = Some(s);
                            }
                        });
                    }
                });
            });
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("npc_block").auto_shrink([false, false]).show(ui, |ui| {
                    match &self.block {
                        Some(block) => block_ui(ui, block),
                        None => {
                            ui.label(egui::RichText::new("select an npc to see its stat block").weak());
                        }
                    }
                });
            });
        });
        if let Some(s) = clicked {
            self.select(runtime, db, &s);
        }

        ui.add_space(px(ui, 6.0));
        if ui.add(crate::widgets::inverted(ui, "back")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = NpcAction::Back;
        }
        action
    }

    fn filters_ui(&mut self, ui: &mut egui::Ui) {
        let mut books: Vec<(i64, String)> = self.list.iter().map(|s| (s.sourcebook_id, s.sourcebook.clone())).collect();
        books.sort();
        books.dedup();
        ui.horizontal_wrapped(|ui| {
            ui.label("search");
            ui.add(egui::TextEdit::singleline(&mut self.filter.search).desired_width(px(ui, 200.0)).hint_text("name or keyword"));
            ui.add_space(px(ui, 8.0));
            let book_name = |id: Option<i64>| match id {
                None => "every book".to_string(),
                Some(b) => books.iter().find(|(i, _)| *i == b).map(|(_, n)| n.clone()).unwrap_or_default(),
            };
            egui::ComboBox::from_id_salt("npc_book").selected_text(book_name(self.filter.book)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.filter.book, None, "every book");
                for (id, name) in &books {
                    ui.selectable_value(&mut self.filter.book, Some(*id), name.as_str());
                }
            });
            egui::ComboBox::from_id_salt("npc_kind").selected_text(self.filter.kind.label()).show_ui(ui, |ui| {
                for k in [KindFilter::All, KindFilter::Creatures, KindFilter::Characters] {
                    ui.selectable_value(&mut self.filter.kind, k, k.label());
                }
            });
            // a combo box doesn't wrap by itself
            if ui.available_size_before_wrap().x < px(ui, 170.0) {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("npc_group").selected_text(self.grouping.label()).show_ui(ui, |ui| {
                for g in [Grouping::None, Grouping::Tag, Grouping::Family] {
                    ui.selectable_value(&mut self.grouping, g, g.label());
                }
            });
            ui.add_space(px(ui, 8.0));
            ui.label("level");
            let max = self.filter.max_level;
            ui.add(egui::DragValue::new(&mut self.filter.min_level).range(0..=max));
            ui.label("to");
            let min = self.filter.min_level;
            ui.add(egui::DragValue::new(&mut self.filter.max_level).range(min..=99));
            if ui.button("clear").clicked() {
                let top = self.list.iter().map(|s| s.level).max().unwrap_or(0).max(1);
                self.filter = NpcFilter { max_level: top, ..NpcFilter::default() };
            }
        });
    }

    /// The rows, one line of padded text each so they line up with the
    /// header above the scroll area.
    fn list_ui(&self, ui: &mut egui::Ui, shown: &[NpcSummary], widths: [usize; 4]) -> Option<NpcSummary> {
        let mut clicked = None;
        if shown.is_empty() {
            ui.label(egui::RichText::new(if self.list.is_empty() { "no npcs in the database" } else { "nothing matches" }).weak());
            return None;
        }
        let [n, l, r, b] = widths;
        ui.spacing_mut().item_spacing.y = px(ui, 2.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        for s in shown {
            let selected = self.selected.as_ref() == Some(&(s.kind, s.id.clone()));
            let mut row = format!(" {:<n$}   {:>l$}   {:<r$} ", short_name(&s.name), s.level, s.rank);
            if b > 0 {
                row.push_str(&format!("  {:<b$} ", s.sourcebook));
            }
            let label = ui.selectable_label(selected, egui::RichText::new(row).monospace());
            let label = if s.name.chars().count() > NAME_MAX { label.on_hover_text(&s.name) } else { label };
            if label.clicked() {
                clicked = Some(s.clone());
            }
        }
        clicked
    }
}

/// Characters in the name, level, type and book columns. The book column
/// is left out (0): it didn't fit beside the stat block, and the book
/// filter and the stat block both show the book.
/// Longer names are cut short in the list (the stat block shows them whole).
const NAME_MAX: usize = 28;

fn short_name(name: &str) -> String {
    if name.chars().count() > NAME_MAX {
        format!("{}…", name.chars().take(NAME_MAX - 1).collect::<String>())
    } else {
        name.to_string()
    }
}

fn list_widths(shown: &[NpcSummary]) -> [usize; 4] {
    [
        text_width(shown.iter().map(|s| s.name.as_str())).clamp(4, NAME_MAX),
        3,
        text_width(shown.iter().map(|s| s.rank.as_str())).max(4),
        0,
    ]
}

/// The list's header, kept above the scroll area so it stays in view. Each
/// header has one space either side and the rows put three spaces between
/// columns, so one extra space between headers lines them up.
fn list_header(ui: &mut egui::Ui, [n, l, r, b]: [usize; 4]) {
    ui.horizontal(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        ui.spacing_mut().item_spacing.x = crate::widgets::char_width(ui);
        // a selectable label's text sits one button padding in
        ui.add_space(ui.spacing().button_padding.x);
        ui.label(header(ui, &format!("{:<n$}", "name")));
        ui.label(header(ui, &format!("{:>l$}", "lvl")));
        ui.label(header(ui, &format!("{:<r$}", "type")));
        if b > 0 {
            ui.label(header(ui, &format!("{:<b$}", "book")));
        }
    });
}

/// A row of header cells over a row of values, each column as wide as its
/// widest text and the values centered under the headers (like the book's
/// stat tables).
pub(crate) fn stat_table(ui: &mut egui::Ui, id: &str, headers: &[&str], values: &[String]) {
    let widths: Vec<usize> = headers
        .iter()
        .zip(values)
        .map(|(h, v)| text_width([*h, v.as_str()]))
        .collect();
    egui::Grid::new(id).num_columns(headers.len()).spacing([px(ui, 4.0), px(ui, 2.0)]).show(ui, |ui| {
        for (h, w) in headers.iter().zip(&widths) {
            ui.label(header(ui, &pad_center(h, *w)));
        }
        ui.end_row();
        for (v, w) in values.iter().zip(&widths) {
            ui.label(egui::RichText::new(cell(&pad_center(v, *w))).monospace());
        }
        ui.end_row();
    });
    ui.add_space(px(ui, 6.0));
}

fn opt(v: Option<i64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "-".to_string())
}

/// "Level 5, Mutated Insect, Normal Creature (38 XP)"
pub fn level_line(block: &NpcBlock) -> String {
    let s = &block.summary;
    let mut line = format!("Level {}", s.level);
    if !s.keywords.is_empty() {
        line.push_str(&format!(", {}", s.keywords.join(" ")));
    }
    line.push_str(&format!(", {}", s.rank));
    if let Some(xp) = block.xp {
        line.push_str(&format!(" ({xp} XP)"));
    }
    line
}

/// A DR table cell wrapped narrow like the book's, so four of them fit side
/// by side.
fn dr_lines(overall: Option<i64>, by_location: &fallout_db::LocationDr) -> String {
    wrap_words(&dr_cell(overall, by_location), 12)
}

/// Words wrapped to lines of at most `width` characters (a longer word gets
/// a line of its own); a group ending in ';' always ends its line.
pub fn wrap_words(text: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        if word.ends_with(';') {
            lines.push(std::mem::take(&mut line));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(px(ui, 4.0));
    ui.label(header(ui, &title.to_uppercase()));
    ui.add_space(px(ui, 2.0));
}

fn named_lines(ui: &mut egui::Ui, entries: &[NamedText]) {
    for e in entries {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            match &e.name {
                Some(name) => {
                    ui.label(egui::RichText::new(format!("{}: ", name.to_uppercase())).strong());
                }
                None => {}
            }
            ui.label(e.text.as_str());
        });
        ui.add_space(px(ui, 3.0));
    }
}

pub(crate) fn block_ui(ui: &mut egui::Ui, block: &NpcBlock) {
    let s = &block.summary;
    ui.label(egui::RichText::new(s.name.to_uppercase()).heading().strong());
    ui.label(egui::RichText::new(level_line(block)).italics().strong());
    let kind = match s.kind {
        NpcKind::Creature => "npc_creatures",
        NpcKind::Character => "npc_characters",
    };
    if !crate::books::known(ui.ctx(), kind, &s.id) {
        ui.label(egui::RichText::new(&s.sourcebook).weak());
    }
    crate::books::line(ui, kind, &s.id);
    if let Some(d) = block.description.as_deref().filter(|d| !d.trim().is_empty()) {
        ui.add_space(px(ui, 4.0));
        ui.label(d);
    }
    if let (Some(family), Some(text)) = (&s.family, block.family_text.as_deref().filter(|t| !t.trim().is_empty())) {
        egui::CollapsingHeader::new(format!("about {}", family.to_lowercase()))
            .id_salt(("npc_family", family))
            .show(ui, |ui| {
                ui.label(text);
            });
    }
    ui.add_space(px(ui, 8.0));

    match &block.stats {
        NpcStats::Creature { body, mind, melee, guns, other } => {
            stat_table(
                ui,
                "npc_attrs",
                &["BODY", "MIND", "MELEE", "GUNS", "OTHER"],
                &[body.to_string(), mind.to_string(), opt(*melee), opt(*guns), opt(*other)],
            );
        }
        NpcStats::Character { special, special_note, skills, .. } => {
            let values: Vec<String> = special.iter().map(|v| v.to_string()).collect();
            stat_table(ui, "npc_special", &["S", "P", "E", "C", "I", "A", "L"], &values);
            if let Some(n) = special_note {
                ui.label(egui::RichText::new(n).italics());
            }
            section(ui, "skills");
            let name_w = skills.iter().map(|(n, _, _)| n.chars().count() + 1).max().unwrap_or(0);
            let half = skills.len().div_ceil(2);
            egui::Grid::new("npc_skills").num_columns(2).spacing([px(ui, 18.0), px(ui, 1.0)]).show(ui, |ui| {
                for row in 0..half {
                    for col in 0..2 {
                        match skills.get(row + col * half) {
                            Some((name, rank, tagged)) => {
                                let mark = if *tagged { '*' } else { ' ' };
                                let text = format!("{:<name_w$} {rank:>2}", format!("{mark}{name}"));
                                ui.label(egui::RichText::new(text).monospace());
                            }
                            None => {
                                ui.label("");
                            }
                        }
                    }
                    ui.end_row();
                }
            });
            ui.label(egui::RichText::new("* tag skill").weak());
            ui.add_space(px(ui, 6.0));
        }
    }

    let defense = match (&block.defense, &block.defense_note) {
        (Some(d), Some(n)) => format!("{d} ({n})"),
        (d, _) => opt(*d),
    };
    stat_table(ui, "npc_hp", &["HP", "INITIATIVE", "DEFENSE"], &[opt(block.health), opt(block.initiative), defense]);
    if let Some(n) = &block.health_note {
        ui.label(egui::RichText::new(format!("HP {n}")).italics());
    }
    if let NpcStats::Character { carry_weight, melee_bonus, luck_points, .. } = &block.stats {
        let carry = carry_weight.map(|c| format!("{c} lbs.")).unwrap_or_else(|| "-".into());
        let bonus = match melee_bonus {
            Some(b) => format!("+{b}CD"),
            None => "-".into(),
        };
        stat_table(ui, "npc_carry", &["CARRY WEIGHT", "MELEE BONUS", "LUCK POINTS"], &[carry, bonus, opt(*luck_points)]);
    }
    let pois = block.pois_dr.map(dr_text).unwrap_or_else(|| "-".into());
    stat_table(
        ui,
        "npc_dr",
        &["PHYS. DR", "ENERGY DR", "RAD. DR", "POISON DR"],
        &[
            dr_lines(block.phys_dr, &block.phys_by_location),
            dr_lines(block.enrg_dr, &block.enrg_by_location),
            dr_lines(block.rads_dr, &block.rads_by_location),
            pois,
        ],
    );
    if let Some(n) = &block.dr_note {
        ui.label(egui::RichText::new(n).italics());
    }

    section(ui, "attacks");
    if block.attacks.is_empty() {
        ui.label("None");
    }
    for a in &block.attacks {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(egui::RichText::new(format!("{}: {}", a.name.to_uppercase(), a.test())).strong());
            ui.label(format!(", {}", a.damage_line()));
        });
        ui.add_space(px(ui, 3.0));
    }

    section(ui, "special abilities");
    if block.abilities.is_empty() {
        ui.label("None");
    }
    named_lines(ui, &block.abilities);

    if !block.options.is_empty() {
        section(ui, "optional rules");
        named_lines(ui, &block.options);
    }

    if !block.items.is_empty() || !block.loot.is_empty() {
        section(ui, "inventory");
        if !block.items.is_empty() {
            ui.label(block.items.join(", "));
            ui.add_space(px(ui, 3.0));
        }
        named_lines(ui, &block.loot);
    }
    ui.add_space(px(ui, 12.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(kind: NpcKind, name: &str, level: i64, book: i64) -> NpcSummary {
        NpcSummary {
            kind,
            id: name.into(),
            name: name.into(),
            level,
            rank: "Normal Creature".into(),
            keywords: vec!["Mutated".into(), "Insect".into()],
            family: None,
            sourcebook_id: book,
            sourcebook: "Core".into(),
            xp: 10,
        }
    }

    #[test]
    fn dr_cells_wrap_narrow() {
        assert_eq!(wrap_words("9 (Torso); 7 (Head, Arms, Legs)", 12), "9 (Torso);\n7 (Head,\nArms, Legs)");
        assert_eq!(wrap_words("4 (All)", 12), "4 (All)");
    }

    #[test]
    fn grouping_lists_an_npc_under_each_tag() {
        let mut a = npc(NpcKind::Creature, "Ant", 1, 1);
        a.keywords.push("Mutated".into());
        let mut b = npc(NpcKind::Creature, "Blob", 1, 1);
        b.keywords.clear();
        b.family = Some("Blobs".into());
        let names = |by| grouped(&[a.clone(), b.clone()], by).into_iter().map(|(n, l)| (n, l.len())).collect::<Vec<_>>();
        assert_eq!(names(Grouping::Tag), [("Insect".to_string(), 1), ("Mutated".into(), 1), ("no tag".into(), 1)]);
        assert_eq!(names(Grouping::Family), [("Blobs".to_string(), 1), ("no family".into(), 1)]);
    }

    #[test]
    fn filters_combine() {
        let bug = npc(NpcKind::Creature, "Bloodbug", 5, 1);
        let raider = npc(NpcKind::Character, "Raider", 2, 3);
        let mut f = NpcFilter::default();
        assert!(f.allows(&bug) && f.allows(&raider));
        f.kind = KindFilter::Characters;
        assert!(!f.allows(&bug) && f.allows(&raider));
        f.kind = KindFilter::All;
        f.book = Some(1);
        assert!(f.allows(&bug) && !f.allows(&raider));
        f.book = None;
        f.min_level = 3;
        assert!(f.allows(&bug) && !f.allows(&raider));
        f.min_level = 0;
        f.max_level = 4;
        assert!(!f.allows(&bug) && f.allows(&raider));
        f.max_level = 99;
        f.search = "insect".into();
        assert!(f.allows(&bug));
        f.search = "deathclaw".into();
        assert!(!f.allows(&bug));
    }
}
