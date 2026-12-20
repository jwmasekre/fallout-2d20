//! The NPC codex: every creature and NPC character in the database, with a
//! searchable, filterable list on the left and the selected stat block on
//! the right, laid out like the book's.

use eframe::egui;

use crate::scale::px;
use crate::widgets::{cell, header, pad_center, text_width};
use fallout_db::{dr_cell, dr_text, Db, NamedText, NpcBlock, NpcKind, NpcStats, NpcSummary};
use tokio::runtime::Runtime;

pub enum NpcAction {
    None,
    Back,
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

#[derive(Default)]
pub struct NpcPage {
    list: Vec<NpcSummary>,
    loaded: bool,
    filter: NpcFilter,
    selected: Option<(NpcKind, String)>,
    block: Option<NpcBlock>,
    error: Option<String>,
}

impl NpcPage {
    pub fn new() -> NpcPage {
        NpcPage::default()
    }

    fn load(&mut self, runtime: &Runtime, db: &Db) {
        match runtime.block_on(db.list_npcs()) {
            Ok(list) => {
                self.filter.max_level = list.iter().map(|s| s.level).max().unwrap_or(0).max(1);
                self.list = list;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.loaded = true;
    }

    fn select(&mut self, runtime: &Runtime, db: &Db, summary: &NpcSummary) {
        self.selected = Some((summary.kind, summary.id.clone()));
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
        ui.heading("npc codex");
        ui.add_space(px(ui, 4.0));
        self.filters_ui(ui);
        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(255, 120, 100), e.as_str());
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
                    clicked = self.list_ui(ui, &shown, widths);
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
        if ui.button("back").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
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
            let mut row = format!(" {:<n$}   {:>l$}   {:<r$} ", s.name, s.level, s.rank);
            if b > 0 {
                row.push_str(&format!("  {:<b$} ", s.sourcebook));
            }
            if ui.selectable_label(selected, egui::RichText::new(row).monospace()).clicked() {
                clicked = Some(s.clone());
            }
        }
        clicked
    }
}

/// Characters in the name, level, type and book columns. The book column
/// is left out (0) while everything shown is from one book.
fn list_widths(shown: &[NpcSummary]) -> [usize; 4] {
    let one_book = shown.windows(2).all(|w| w[0].sourcebook_id == w[1].sourcebook_id);
    [
        text_width(shown.iter().map(|s| s.name.as_str())).max(4),
        3,
        text_width(shown.iter().map(|s| s.rank.as_str())).max(4),
        if one_book { 0 } else { text_width(shown.iter().map(|s| s.sourcebook.as_str())).max(4) },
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
/// widest text and the values centred under the headers (like the book's
/// stat tables).
fn stat_table(ui: &mut egui::Ui, id: &str, headers: &[&str], values: &[String]) {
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

fn block_ui(ui: &mut egui::Ui, block: &NpcBlock) {
    let s = &block.summary;
    ui.label(egui::RichText::new(s.name.to_uppercase()).heading().strong());
    ui.label(egui::RichText::new(level_line(block)).italics().strong());
    ui.label(egui::RichText::new(&s.sourcebook).weak());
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
        }
    }

    #[test]
    fn dr_cells_wrap_narrow() {
        assert_eq!(wrap_words("9 (Torso); 7 (Head, Arms, Legs)", 12), "9 (Torso);\n7 (Head,\nArms, Legs)");
        assert_eq!(wrap_words("4 (All)", 12), "4 (All)");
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
