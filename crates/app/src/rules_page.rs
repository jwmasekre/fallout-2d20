//! The rules reference (3.1.0): the table's cheat sheet, searchable, with
//! page numbers and the table's own house rules. It docks at the side of
//! the window or opens in one of its own; F1 or the top bar shows it.

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui;
use fallout_core::rules::{self, Section, RULES};
use fallout_db::{Db, ExtraRule, HouseRule};
use tokio::runtime::Runtime;

use crate::books;
use crate::hints::{self, Notes};
use crate::scale::{px, px_ctx};
use crate::settings::Settings;

/// Room the page itself needs; with less than this left the reference
/// floats over it instead of docking.
const PAGE_MIN: f32 = 800.0; // the smallest window the pages are made for
const PANEL_MIN: f32 = 280.0;
const PANEL_DEFAULT: f32 = 380.0;

#[derive(Default)]
pub struct RulesPage {
    search: String,
    /// `None` shows every section.
    section: Option<Section>,
    /// Entries opened to their full text (by key).
    open: HashSet<String>,
    loaded: bool,
    house: Vec<HouseRule>,
    extra: Vec<ExtraRule>,
    /// The same, for the hints on the sheet.
    notes: Arc<Notes>,
    /// Every entry's page in the books.
    refs: Arc<fallout_db::PageRefs>,
    /// The entry a hint opened: marked until another one is clicked.
    marked: Option<String>,
    /// Bring the marked entry into view on the next draw.
    scroll: bool,
    /// The house rule being written.
    editing: Option<HouseRule>,
    /// Asked to delete this one; a second click does it.
    deleting: Option<i64>,
    error: Option<String>,
}

fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("rules")
}

enum Ask {
    New(Section, Option<&'static str>),
    Edit(HouseRule),
    Save,
    CancelEdit,
    Delete(i64),
}

impl RulesPage {
    /// Another database: read it again.
    pub fn forget(&mut self) {
        self.loaded = false;
        self.house.clear();
        self.extra.clear();
        self.notes = Arc::default();
        self.refs = Arc::default();
    }

    fn load(&mut self, runtime: &Runtime, db: Option<&Db>) {
        let Some(db) = db.filter(|_| !self.loaded) else {
            return;
        };
        self.loaded = true;
        match runtime.block_on(async { Ok::<_, fallout_db::DbError>((db.house_rules().await?, db.extra_rules().await?, db.load_page_refs().await?)) }) {
            Ok((house, extra, refs)) => {
                self.refs = Arc::new(refs);
                self.house = house;
                self.extra = extra;
                self.notes = Arc::new(Notes { house: self.house.clone(), extra: self.extra.clone() });
            }
            Err(e) => self.error = Some(format!("could not read the house rules: {e}")),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, runtime: &Runtime, db: Option<&Db>) {
        // a clicked hint opens the reference at its rule
        if let Some(id) = hints::take_goto(ctx) {
            if settings.rules_open && settings.rules_detached {
                ctx.send_viewport_cmd_to(viewport_id(), egui::ViewportCommand::Focus);
            }
            settings.rules_open = true;
            self.go_to(id);
        }
        self.load(runtime, db);
        // house rules are the GM's to write, and a browser has only one window
        let ready = db.is_some() && !crate::platform::web();
        books::publish(ctx, &self.refs, &settings.books);
        hints::publish(ctx, settings.rule_hints.then(|| self.notes.clone()));
        if !settings.rules_open {
            return;
        }
        let mut ask = None;
        if settings.rules_detached && !crate::platform::player_only() {
            let builder = egui::ViewportBuilder::default()
                .with_title("Fallout 2d20 - rules")
                .with_inner_size([520.0, 800.0])
                .with_min_inner_size([320.0, 300.0]);
            ctx.show_viewport_immediate(viewport_id(), builder, |ctx, class| {
                if class == egui::ViewportClass::Embedded {
                    // no second window here: float over the page
                    self.floating(ctx, settings, ready, &mut ask);
                    return;
                }
                egui::CentralPanel::default().show(ctx, |ui| self.contents(ui, settings, ready, &mut ask));
                if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::F1)) {
                    settings.rules_open = false;
                }
            });
        } else {
            let room = ctx.available_rect().width() - px_ctx(ctx, PAGE_MIN);
            let min = px_ctx(ctx, PANEL_MIN);
            if room >= min {
                egui::SidePanel::right("rules_panel")
                    .resizable(true)
                    .default_width(px_ctx(ctx, PANEL_DEFAULT).min(room))
                    .width_range(min..=room)
                    .show(ctx, |ui| self.contents(ui, settings, ready, &mut ask));
            } else {
                self.floating(ctx, settings, ready, &mut ask);
            }
        }
        if let (Some(ask), Some(db)) = (ask, db) {
            self.answer(ask, runtime, db);
        }
    }

    fn go_to(&mut self, id: String) {
        self.search.clear();
        self.section = hints::section_of(&id);
        self.open.insert(id.clone());
        self.marked = Some(id);
        self.scroll = true;
    }

    fn floating(&mut self, ctx: &egui::Context, settings: &mut Settings, ready: bool, ask: &mut Option<Ask>) {
        let screen = ctx.available_rect();
        if crate::platform::phone() {
            // over the whole page: there's no room beside it
            egui::Window::new("rules").title_bar(false).fixed_rect(screen.shrink(8.0)).show(ctx, |ui| self.contents(ui, settings, ready, ask));
            return;
        }
        egui::Window::new("rules")
            .default_width(px_ctx(ctx, PANEL_DEFAULT).min(screen.width() * 0.8))
            .default_height(screen.height() * 0.8)
            .default_pos(egui::pos2(screen.right() - px_ctx(ctx, PANEL_DEFAULT) - 24.0, screen.top() + 12.0))
            .show(ctx, |ui| self.contents(ui, settings, ready, ask));
    }

    fn answer(&mut self, ask: Ask, runtime: &Runtime, db: &Db) {
        self.error = None;
        let result = match ask {
            Ask::New(section, about) => {
                let title = about.and_then(rules::rule).map(|r| r.title.to_string()).unwrap_or_default();
                self.editing = Some(HouseRule {
                    section: section.key().to_string(),
                    about: about.map(str::to_string),
                    title,
                    ..Default::default()
                });
                return;
            }
            Ask::Edit(rule) => {
                self.editing = Some(rule);
                return;
            }
            Ask::CancelEdit => {
                self.editing = None;
                return;
            }
            Ask::Save => match self.editing.as_ref() {
                Some(rule) => runtime.block_on(db.save_house_rule(rule)).map(|_| ()),
                None => return,
            },
            Ask::Delete(id) => runtime.block_on(db.delete_house_rule(id)),
        };
        match result {
            Ok(()) => {
                self.editing = None;
                self.deleting = None;
                self.loaded = false;
            }
            Err(e) => self.error = Some(format!("could not save that: {e}")),
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui, settings: &mut Settings, ready: bool, ask: &mut Option<Ask>) {
        ui.horizontal(|ui| {
            ui.heading("rules");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(crate::widgets::inverted(ui, "x")).on_hover_text("close (F1)").clicked() {
                    settings.rules_open = false;
                }
                let label = if settings.rules_detached { "dock" } else { "pop-out" };
                if !crate::platform::player_only() && ui.button(label).clicked() {
                    settings.rules_detached = !settings.rules_detached;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("search");
            // always there, so the box keeps its place (and the focus)
            if ui.add_enabled(!self.search.is_empty(), egui::Button::new("clear")).clicked() {
                self.search.clear();
            }
            let was_empty = self.search.trim().is_empty();
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.search).id_salt("rules_search").desired_width(f32::INFINITY),
            );
            // a new search looks everywhere; picking a section narrows it
            if edit.changed() && was_empty {
                self.section = None;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.section.is_none(), "all").clicked() {
                self.section = None;
            }
            for s in Section::ALL {
                if ui.selectable_label(self.section == Some(s), s.label()).clicked() {
                    self.section = Some(s);
                }
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        self.editor(ui, ask);
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.list(ui, ready, ask));
    }

    fn list(&mut self, ui: &mut egui::Ui, ready: bool, ask: &mut Option<Ask>) {
        let mut any = false;
        for section in Section::ALL {
            if self.section.is_some_and(|s| s != section) {
                continue;
            }
            let view = section_view(section, &self.search, &self.house, &self.extra);
            if view.is_empty() {
                continue;
            }
            any = true;
            ui.add_space(px(ui, 6.0));
            ui.label(egui::RichText::new(section.label().to_uppercase()).heading().color(ui.visuals().hyperlink_color));
            let mut group = "";
            for entry in &view {
                if entry.group != group {
                    group = entry.group;
                    ui.add_space(px(ui, 4.0));
                    ui.label(egui::RichText::new(group).strong().underline());
                }
                self.entry(ui, entry, section, ready, ask);
            }
            if ready && self.search.trim().is_empty() && ui.small_button("+ house rule").clicked() {
                *ask = Some(Ask::New(section, None));
            }
        }
        if !any {
            ui.label("nothing matches that");
        }
    }

    fn entry(&mut self, ui: &mut egui::Ui, entry: &Entry, section: Section, ready: bool, ask: &mut Option<Ask>) {
        let open = self.open.contains(&entry.id);
        let mut job = egui::text::LayoutJob::default();
        let font = egui::TextStyle::Body.resolve(ui.style());
        let strong = ui.visuals().strong_text_color();
        let text = ui.visuals().text_color();
        job.append(if open { "- " } else { "+ " }, 0.0, egui::TextFormat::simple(font.clone(), ui.visuals().weak_text_color()));
        let mut title = egui::TextFormat::simple(font.clone(), strong);
        let marked = self.marked.as_deref() == Some(entry.id.as_str());
        if marked {
            title.background = ui.visuals().selection.bg_fill;
        }
        title.underline = egui::Stroke::new(1.0_f32, strong);
        job.append(&entry.title, 0.0, title);
        if !entry.short.is_empty() {
            job.append(&format!(": {}", entry.short), 0.0, egui::TextFormat::simple(font, text));
        }
        job.wrap.max_width = ui.available_width();
        let line = ui.add(egui::Label::new(job).wrap().sense(egui::Sense::click()));
        if marked && self.scroll {
            self.scroll = false;
            line.scroll_to_me(Some(egui::Align::TOP));
        }
        if line.clicked() {
            self.marked = None;
            if open {
                self.open.remove(&entry.id);
            } else {
                self.open.insert(entry.id.clone());
            }
        }
        let indent = ui.id().with(&entry.id);
        if open {
            ui.indent(indent, |ui| {
                if !entry.text.is_empty() {
                    ui.label(&entry.text);
                }
                ui.horizontal_wrapped(|ui| {
                    match entry.page {
                        Some((book, page)) => books::page_link(ui, book, page),
                        None => {
                            ui.weak(&entry.source);
                        }
                    }
                    if ready {
                        if let Some(key) = entry.key {
                            if ui.small_button("add a house rule").clicked() {
                                *ask = Some(Ask::New(section, Some(key)));
                            }
                        }
                    }
                });
            });
        }
        for rule in &entry.house {
            ui.indent(indent.with(rule.id), |ui| {
                // a rule about an entry sits under it; one of its own has
                // its title in the line above
                if entry.key.is_some() {
                    ui.label(egui::RichText::new(format!("house rule: {}", rule.title)).strong());
                }
                ui.label(&rule.text);
                ui.horizontal(|ui| {
                    if ui.small_button("edit").clicked() {
                        *ask = Some(Ask::Edit(rule.clone()));
                    }
                    if self.deleting == Some(rule.id) {
                        if ui.small_button("really delete").clicked() {
                            *ask = Some(Ask::Delete(rule.id));
                        }
                        if ui.small_button("keep").clicked() {
                            self.deleting = None;
                        }
                    } else if ui.small_button("delete").clicked() {
                        self.deleting = Some(rule.id);
                    }
                });
            });
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, ask: &mut Option<Ask>) {
        let Some(rule) = self.editing.as_mut() else {
            return;
        };
        ui.separator();
        let about = rule.about.as_deref().and_then(rules::rule);
        match about {
            Some(r) => ui.strong(format!("house rule about {}", r.title)),
            None => ui.strong(if rule.id == 0 { "new house rule" } else { "house rule" }),
        };
        ui.add(egui::TextEdit::singleline(&mut rule.title).hint_text("title").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut rule.text).hint_text("the rule").desired_rows(3).desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            let ok = !rule.title.trim().is_empty() && !rule.text.trim().is_empty();
            if ui.add_enabled(ok, egui::Button::new("save")).clicked() {
                *ask = Some(Ask::Save);
            }
            if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                *ask = Some(Ask::CancelEdit);
            }
        });
    }
}

/// One entry as both front ends list it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Unique over the whole list.
    pub id: String,
    pub group: &'static str,
    pub title: String,
    pub short: String,
    pub text: String,
    /// Where it comes from: the book and page, "house rule", ...
    pub source: String,
    /// (sourcebook id, page), to open its PDF there.
    pub page: Option<(i64, i64)>,
    /// The official rule's key, when it is one.
    pub key: Option<&'static str>,
    /// The house rules about it (or the one it is).
    pub house: Vec<HouseRule>,
}

/// What a section shows for this search: the official rules (each with the
/// house rules about it), then other books' qualities and effects, then the
/// section's own house rules.
pub fn section_view(section: Section, search: &str, house: &[HouseRule], extra: &[ExtraRule]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let supplement = |e: &ExtraRule, group: &'static str| Entry {
        id: hints::extra_id(e),
        group,
        title: e.name.clone(),
        short: e.text.clone(),
        text: String::new(),
        source: "from another sourcebook".to_string(),
        page: e.page,
        key: None,
        house: Vec::new(),
    };
    let mut effects: Vec<Entry> = Vec::new();
    if section == Section::Combat {
        effects.extend(extra.iter().filter(|e| e.effect).map(|e| supplement(e, "damage effects")));
    }
    let mut last_group = "";
    for r in RULES.iter().filter(|r| r.section == section) {
        if last_group == "damage effects" && r.group != last_group {
            out.append(&mut effects);
        }
        last_group = r.group;
        out.push(Entry {
            id: r.key.to_string(),
            group: r.group,
            title: r.title.to_string(),
            short: r.short.to_string(),
            text: r.text.to_string(),
            source: r.reference(),
            page: Some((r.book(), i64::from(r.page))),
            key: Some(r.key),
            house: house.iter().filter(|h| h.about.as_deref() == Some(r.key)).cloned().collect(),
        });
    }
    out.append(&mut effects);
    if section == Section::Qualities {
        out.extend(extra.iter().filter(|e| !e.effect).map(|e| supplement(e, "")));
    }
    for h in house.iter().filter(|h| h.section == section.key()) {
        if h.about.as_deref().and_then(rules::rule).is_some() {
            continue;
        }
        out.push(Entry {
            id: format!("house {}", h.id),
            group: "house rules",
            title: h.title.clone(),
            short: String::new(),
            text: String::new(),
            source: "house rule".to_string(),
            page: None,
            key: None,
            house: vec![h.clone()],
        });
    }
    out.retain(|e| {
        let mut texts = vec![e.title.as_str(), e.short.as_str(), e.text.as_str(), e.group, section.label()];
        for h in &e.house {
            texts.push(&h.title);
            texts.push(&h.text);
        }
        rules::matches(search, &texts)
    });
    out
}

#[cfg(computer)]
#[path = "tui/page_rules.rs"]
pub(crate) mod tui;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn house_rules_sit_with_what_they_are_about() {
        let house = vec![
            HouseRule { id: 1, section: "luck".into(), about: Some("luck_reroll".into()), title: "Kinder".into(), text: "keep the best".into() },
            HouseRule { id: 2, section: "luck".into(), about: None, title: "Lucky hat".into(), text: "wear it".into() },
        ];
        let view = section_view(Section::Luck, "", &house, &[]);
        let official = view.iter().find(|e| e.key == Some("luck_reroll")).unwrap();
        // the official text stays as it is
        assert_eq!(official.title, "Miss Fortune");
        assert_eq!(official.house.len(), 1);
        assert_eq!(view.last().unwrap().title, "Lucky hat");
        // a search finds it through either
        assert_eq!(section_view(Section::Luck, "best", &house, &[]).len(), 1);
        assert_eq!(section_view(Section::Luck, "lucky hat", &house, &[]).len(), 1);
    }

    #[test]
    fn supplement_effects_join_the_damage_effects() {
        let extra = vec![ExtraRule { name: "Arc".into(), text: "jumps".into(), effect: true, page: None }];
        let view = section_view(Section::Combat, "", &[], &extra);
        let i = view.iter().position(|e| e.title == "Arc").unwrap();
        assert_eq!(view[i - 1].group, "damage effects");
        assert_eq!(view[i + 1].group, "injuries and dying");
        assert!(section_view(Section::Luck, "", &[], &extra).iter().all(|e| e.title != "Arc"));
    }
}
