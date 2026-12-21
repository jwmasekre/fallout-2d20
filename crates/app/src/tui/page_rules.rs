//! The rules reference in the terminal: F1 opens it over any screen. House
//! rules show here; they are written in the GUI.

use crossterm::event::{KeyCode, KeyEvent};
use fallout_core::rules::Section;
use fallout_db::{Db, ExtraRule, HouseRule};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::Frame;
use tokio::runtime::Runtime;

use super::section_view;
use crate::tui::ui::{self, Cursor, Item, Key, Prompt, Typed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Section,
    Search,
    Read,
}

pub struct RulesTui {
    house: Vec<HouseRule>,
    extra: Vec<ExtraRule>,
    section: Option<Section>,
    search: String,
    prompt: Option<Prompt>,
    cursor: Cursor,
}

impl RulesTui {
    /// Without a database (or one not updated yet) the core rules still show.
    pub fn new(runtime: &Runtime, db: Option<&Db>) -> RulesTui {
        let (house, extra) = match db {
            Some(db) => (
                runtime.block_on(db.house_rules()).unwrap_or_default(),
                runtime.block_on(db.extra_rules()).unwrap_or_default(),
            ),
            None => Default::default(),
        };
        RulesTui { house, extra, section: None, search: String::new(), prompt: None, cursor: Cursor::default() }
    }

    pub fn hints(&self) -> &'static str {
        if self.prompt.is_some() {
            "enter: search   esc: cancel"
        } else {
            "up/down: move   left/right: section   /: search   esc or F1: close"
        }
    }

    fn rows(&self) -> Vec<Item<Act>> {
        let section = self.section.map(|s| s.label()).unwrap_or("all");
        let search = if self.search.is_empty() { "(everything)" } else { self.search.as_str() };
        let field = |label: &str, value: &str| {
            Line::from(vec![
                Span::styled(format!("{label:<9}"), ui::dim()),
                Span::styled(format!("< {value} >"), ui::strong()),
            ])
        };
        let mut out = vec![
            Item::act(field("section", section), Act::Section).detail("left / right: another section"),
            Item::act(field("search", search), Act::Search).detail("enter or /: type words to look for"),
        ];
        for s in Section::ALL {
            if self.section.is_some_and(|only| only != s) {
                continue;
            }
            let view = section_view(s, &self.search, &self.house, &self.extra);
            if view.is_empty() {
                continue;
            }
            out.push(Item::blank());
            out.push(Item::head(s.label().to_uppercase()));
            let mut group = "";
            for e in view {
                if e.group != group {
                    group = e.group;
                    out.push(Item::styled(format!(" {group}"), ui::accent()));
                }
                let mut spans = vec![Span::styled(format!("  {}", e.title), ui::strong())];
                if !e.short.is_empty() {
                    spans.push(Span::raw(format!(": {}", e.short)));
                }
                if !e.house.is_empty() && e.key.is_some() {
                    spans.push(Span::styled("  (house rule)", ui::warn()));
                }
                let mut detail = e.title.clone();
                for part in [&e.short, &e.text] {
                    if !part.is_empty() {
                        detail.push_str(&format!("\n\n{part}"));
                    }
                }
                for h in &e.house {
                    if e.key.is_some() {
                        detail.push_str(&format!("\n\nhouse rule: {}", h.title));
                    }
                    detail.push_str(&format!("\n\n{}", h.text));
                }
                detail.push_str(&format!("\n\n{}", e.source));
                out.push(Item::act(Line::from(spans), Act::Read).detail(detail));
            }
        }
        if out.len() == 2 {
            out.push(Item::blank());
            out.push(Item::styled("nothing matches that", ui::dim()));
        }
        out
    }

    fn turn(&mut self, dir: isize) {
        let n = Section::ALL.len() as isize + 1;
        let now = self.section.and_then(|s| Section::ALL.iter().position(|x| *x == s)).map(|i| i as isize + 1).unwrap_or(0);
        let next = (now + dir).rem_euclid(n);
        self.section = if next == 0 { None } else { Some(Section::ALL[next as usize - 1]) };
        self.cursor.reset();
    }

    /// Returns true when it should close.
    pub fn key(&mut self, ev: &KeyEvent) -> bool {
        if let Some(prompt) = self.prompt.as_mut() {
            match prompt.key(ev) {
                Typed::Open => {}
                Typed::Cancel => self.prompt = None,
                Typed::Done(text) => {
                    self.prompt = None;
                    self.search = text.trim().to_string();
                    // a new search looks everywhere; left / right narrows it
                    self.section = None;
                    self.cursor.reset();
                }
            }
            return false;
        }
        match ev.code {
            KeyCode::Esc | KeyCode::F(1) => return true,
            KeyCode::Left => self.turn(-1),
            KeyCode::Right => self.turn(1),
            KeyCode::Char('/') => self.prompt = Some(Prompt::new("search the rules", self.search.clone())),
            _ => {
                let items = self.rows();
                self.cursor.settle(&items);
                if !self.cursor.key(&items, ev)
                    && ui::row_key(ev) == Some(Key::Activate)
                    && self.cursor.current(&items) == Some(&Act::Search)
                {
                    self.prompt = Some(Prompt::new("search the rules", self.search.clone()));
                }
            }
        }
        false
    }

    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        let items = self.rows();
        self.cursor.settle(&items);
        self.cursor.render(f, area, &items, "rules");
        if let Some(p) = &self.prompt {
            p.render(f, area);
        }
    }
}
