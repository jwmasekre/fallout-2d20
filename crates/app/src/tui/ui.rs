//! The pieces every terminal screen is built from: the colours (the GUI
//! theme or the terminal's own), a scrolling list of rows with a cursor and
//! a detail pane, and the pop-ups (pick one, type something, tick boxes).

use std::cell::Cell;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap};
use ratatui::Frame;

use crate::theme::Palette;

// ------------------------------------------------------------------ colours

/// The colours a screen is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The terminal's own colours (named ANSI colours and its default
    /// foreground and background) instead of the theme's RGB values.
    pub terminal: bool,
    pub bg: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub border: Color,
    pub warn: Color,
    pub bad: Color,
}

fn rgb(c: [u8; 3]) -> Color {
    Color::Rgb(c[0], c[1], c[2])
}

impl Look {
    pub fn from_palette(p: &Palette) -> Look {
        Look {
            terminal: false,
            bg: rgb(p.background),
            text: rgb(p.text),
            dim: rgb(p.dim_text),
            accent: rgb(p.accent),
            border: rgb(p.border),
            warn: Color::Rgb(255, 190, 80),
            bad: Color::Rgb(255, 110, 90),
        }
    }

    pub fn terminal() -> Look {
        Look {
            terminal: true,
            bg: Color::Reset,
            text: Color::Reset,
            dim: Color::DarkGray,
            accent: Color::Green,
            border: Color::Gray,
            warn: Color::Yellow,
            bad: Color::Red,
        }
    }
}

thread_local! {
    static LOOK: Cell<Look> = Cell::new(Look::terminal());
}

pub fn set_look(look: Look) {
    LOOK.with(|l| l.set(look));
}

pub fn look() -> Look {
    LOOK.with(|l| l.get())
}

/// Plain text on the background.
pub fn base() -> Style {
    let l = look();
    Style::default().fg(l.text).bg(l.bg)
}

pub fn dim() -> Style {
    Style::default().fg(look().dim)
}

pub fn strong() -> Style {
    Style::default().fg(look().text).add_modifier(Modifier::BOLD)
}

pub fn head() -> Style {
    Style::default().fg(look().accent).add_modifier(Modifier::BOLD)
}

pub fn accent() -> Style {
    Style::default().fg(look().accent)
}

pub fn warn() -> Style {
    Style::default().fg(look().warn)
}

pub fn bad() -> Style {
    Style::default().fg(look().bad)
}

/// The row under the cursor.
pub fn cursor() -> Style {
    let l = look();
    if l.terminal {
        Style::default().add_modifier(Modifier::REVERSED)
    } else {
        Style::default().fg(match l.bg {
            Color::Rgb(..) => l.bg,
            _ => Color::Black,
        })
        .bg(l.accent)
    }
}

pub fn border() -> Style {
    Style::default().fg(look().border)
}

pub fn block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(border())
        .title(Span::styled(format!(" {title} "), head()))
}

// --------------------------------------------------------------------- text

/// Word-wraps `text` to `width` columns (at least 10). Blank lines stay.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(10);
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let wl = word.chars().count();
            let ll = line.chars().count();
            if ll > 0 && ll + 1 + wl > width {
                out.push(std::mem::take(&mut line));
            }
            if wl > width {
                // a word longer than the line: cut it
                let mut rest: Vec<char> = word.chars().collect();
                while rest.len() > width {
                    if !line.is_empty() {
                        out.push(std::mem::take(&mut line));
                    }
                    out.push(rest.drain(..width).collect());
                }
                line = rest.into_iter().collect();
                continue;
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

/// `text` cut to `width` characters, with "..." when it was longer.
pub fn clip(text: &str, width: usize) -> String {
    let n = text.chars().count();
    if n <= width {
        text.to_string()
    } else if width <= 3 {
        text.chars().take(width).collect()
    } else {
        let mut s: String = text.chars().take(width - 3).collect();
        s.push_str("...");
        s
    }
}

/// `[x]` or `[ ]`.
pub fn check(on: bool) -> &'static str {
    if on {
        "[x]"
    } else {
        "[ ]"
    }
}

// ---------------------------------------------------------------------- keys

/// What a key does to the row under the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Enter or space.
    Activate,
    /// Left or `-`.
    Dec,
    /// Right or `+`.
    Inc,
    /// Any other letter or digit, for row-specific keys (`f` to flag).
    Char(char),
}

/// The row key for a key press, if it is one.
pub fn row_key(ev: &KeyEvent) -> Option<Key> {
    if ev.modifiers.contains(KeyModifiers::CONTROL) || ev.modifiers.contains(KeyModifiers::ALT) {
        return None;
    }
    match ev.code {
        KeyCode::Enter | KeyCode::Char(' ') => Some(Key::Activate),
        KeyCode::Left | KeyCode::Char('-') => Some(Key::Dec),
        KeyCode::Right | KeyCode::Char('+') | KeyCode::Char('=') => Some(Key::Inc),
        KeyCode::Char(c) => Some(Key::Char(c)),
        _ => None,
    }
}

// ---------------------------------------------------------------------- rows

/// One line of a list: its text, what happens when the cursor is on it,
/// and longer text for the detail pane while it is.
pub struct Item<A> {
    pub line: Line<'static>,
    pub act: Option<A>,
    pub detail: Vec<Line<'static>>,
}

impl<A> Item<A> {
    pub fn text(line: impl Into<Line<'static>>) -> Item<A> {
        Item { line: line.into(), act: None, detail: Vec::new() }
    }

    pub fn act(line: impl Into<Line<'static>>, act: A) -> Item<A> {
        Item { line: line.into(), act: Some(act), detail: Vec::new() }
    }

    pub fn blank() -> Item<A> {
        Item::text(Line::default())
    }

    pub fn styled(text: impl Into<String>, style: Style) -> Item<A> {
        Item::text(Line::styled(text.into(), style))
    }

    /// A heading.
    pub fn head(text: impl Into<String>) -> Item<A> {
        Item::styled(text, head())
    }

    /// Text for the detail pane (blank lines separate paragraphs).
    pub fn detail(mut self, text: impl Into<String>) -> Item<A> {
        let text = text.into();
        if !text.trim().is_empty() {
            for line in text.split('\n') {
                self.detail.push(Line::raw(line.to_string()));
            }
        }
        self
    }
}

/// Wrapped text as rows, each indented by `indent` spaces.
pub fn para<A>(text: &str, width: usize, indent: usize, style: Style) -> Vec<Item<A>> {
    let pad = " ".repeat(indent);
    wrap(text, width.saturating_sub(indent))
        .into_iter()
        .map(|l| Item::styled(format!("{pad}{l}"), style))
        .collect()
}

/// Where a list's cursor and view are.
#[derive(Debug, Clone, Default)]
pub struct Cursor {
    /// The row under the cursor.
    pub pos: usize,
    /// The first row shown.
    pub top: usize,
    /// Rows the view showed last time.
    height: usize,
    len: usize,
}

impl Cursor {
    fn actionable<A>(items: &[Item<A>], i: usize) -> bool {
        items.get(i).is_some_and(|it| it.act.is_some())
    }

    fn visible(&self, i: usize) -> bool {
        i >= self.top && i < self.top + self.height.max(1)
    }

    fn max_top(&self) -> usize {
        self.len.saturating_sub(self.height.max(1))
    }

    /// Back to the top.
    pub fn reset(&mut self) {
        self.pos = 0;
        self.top = 0;
    }

    /// Keeps the cursor on a row that does something.
    pub fn settle<A>(&mut self, items: &[Item<A>]) {
        self.len = items.len();
        if Self::actionable(items, self.pos) {
            return;
        }
        if let Some(i) = (self.pos..items.len()).find(|i| Self::actionable(items, *i)) {
            self.pos = i;
        } else if let Some(i) = (0..self.pos.min(items.len())).rev().find(|i| Self::actionable(items, *i)) {
            self.pos = i;
        } else {
            self.pos = 0;
        }
    }

    /// One step up (`-1`) or down (`1`). The view scrolls through text a
    /// line at a time and the cursor jumps to the next row that does
    /// something once it is in view.
    pub fn step<A>(&mut self, items: &[Item<A>], dir: isize) {
        self.len = items.len();
        let scroll = |c: &mut Cursor| {
            let t = c.top as isize + dir;
            c.top = t.clamp(0, c.max_top() as isize) as usize;
        };
        if !self.visible(self.pos) || !Self::actionable(items, self.pos) {
            // the cursor is off screen: pick up the first row in view
            let in_view: Vec<usize> =
                (self.top..(self.top + self.height).min(items.len())).filter(|i| Self::actionable(items, *i)).collect();
            let pick = if dir > 0 { in_view.first() } else { in_view.last() };
            match pick {
                Some(i) => self.pos = *i,
                None => scroll(self),
            }
            return;
        }
        let target = if dir > 0 {
            (self.pos + 1..items.len()).find(|i| Self::actionable(items, *i))
        } else {
            (0..self.pos).rev().find(|i| Self::actionable(items, *i))
        };
        match target {
            Some(t) if self.visible(t) => {
                self.pos = t;
                // show the text right under (or over) the row too
                if dir > 0 && t + 1 >= self.top + self.height && self.top < self.max_top() {
                    self.top += 1;
                }
                if dir < 0 && t > 0 && t <= self.top && self.top > 0 && !Self::actionable(items, t - 1) {
                    self.top -= 1;
                }
            }
            Some(t) => {
                scroll(self);
                if self.visible(t) {
                    self.pos = t;
                }
            }
            None => scroll(self),
        }
    }

    /// A page up or down: the view moves a screen, the cursor with it.
    pub fn page<A>(&mut self, items: &[Item<A>], dir: isize) {
        self.len = items.len();
        if items.is_empty() {
            return;
        }
        let delta = self.height.max(2) - 1;
        let old_top = self.top;
        self.top = if dir > 0 { (self.top + delta).min(self.max_top()) } else { self.top.saturating_sub(delta) };
        let moved = self.top as isize - old_top as isize;
        let shift = if moved == 0 { dir * delta as isize } else { moved };
        let target = (self.pos as isize + shift).clamp(0, items.len() as isize - 1) as usize;
        // the row that does something nearest the target, in view
        let end = (self.top + self.height.max(1)).min(items.len());
        if let Some(best) = (self.top..end).filter(|i| Self::actionable(items, *i)).min_by_key(|i| i.abs_diff(target)) {
            self.pos = best;
        }
    }

    pub fn home<A>(&mut self, items: &[Item<A>]) {
        self.top = 0;
        self.pos = 0;
        self.settle(items);
    }

    pub fn end<A>(&mut self, items: &[Item<A>]) {
        self.len = items.len();
        self.top = self.max_top();
        if let Some(i) = (0..items.len()).rev().find(|i| Self::actionable(items, *i)) {
            self.pos = i;
        }
    }

    /// The action of the row under the cursor, when it is in view.
    pub fn current<'a, A>(&self, items: &'a [Item<A>]) -> Option<&'a A> {
        if !self.visible(self.pos) {
            return None;
        }
        items.get(self.pos).and_then(|it| it.act.as_ref())
    }

    /// Moves the cursor for the list keys. `true` when the key was one.
    pub fn key<A>(&mut self, items: &[Item<A>], ev: &KeyEvent) -> bool {
        match ev.code {
            KeyCode::Up => self.step(items, -1),
            KeyCode::Down => self.step(items, 1),
            KeyCode::PageUp => self.page(items, -1),
            KeyCode::PageDown => self.page(items, 1),
            KeyCode::Home => self.home(items),
            KeyCode::End => self.end(items),
            _ => return false,
        }
        true
    }

    /// Draws the rows in `area` with a scrollbar, and the detail of the row
    /// under the cursor beside them (or under them when narrow).
    pub fn render<A>(&mut self, f: &mut Frame, area: Rect, items: &[Item<A>], title: &str) {
        let any_detail = items.iter().any(|i| !i.detail.is_empty());
        let (list_area, detail_area) = if any_detail {
            if area.width >= 110 {
                let parts = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
                    .split(area);
                (parts[0], Some(parts[1]))
            } else {
                let h = (area.height / 3).clamp(5, 12);
                let parts = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(5), Constraint::Length(h)])
                    .split(area);
                (parts[0], Some(parts[1]))
            }
        } else {
            (area, None)
        };
        let outer = block(title);
        let inner = outer.inner(list_area);
        f.render_widget(outer, list_area);
        self.height = inner.height as usize;
        self.len = items.len();
        // follow the cursor (unless the reader scrolled off it through text)
        if self.pos < self.top && Self::actionable(items, self.pos) && self.top - self.pos <= 1 {
            self.top = self.pos;
        }
        if self.top > self.max_top() {
            self.top = self.max_top();
        }
        let width = inner.width as usize;
        let lines: Vec<Line> = items
            .iter()
            .enumerate()
            .skip(self.top)
            .take(self.height)
            .map(|(i, it)| {
                if i == self.pos && it.act.is_some() {
                    let mut line = it.line.clone();
                    let used: usize = line.spans.iter().map(|s| s.content.chars().count()).sum();
                    if used < width {
                        line.spans.push(Span::raw(" ".repeat(width - used)));
                    }
                    line.patch_style(cursor())
                } else {
                    it.line.clone()
                }
            })
            .collect();
        f.render_widget(Paragraph::new(lines).style(base()), inner);
        if items.len() > self.height {
            let mut state = ScrollbarState::new(self.max_top() + 1).position(self.top);
            f.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(None)
                    .end_symbol(None)
                    .style(border()),
                list_area,
                &mut state,
            );
        }
        if let Some(area) = detail_area {
            let detail = items
                .get(self.pos)
                .filter(|_| self.visible(self.pos))
                .map(|i| i.detail.clone())
                .unwrap_or_default();
            let p = Paragraph::new(detail).style(base()).wrap(Wrap { trim: false }).block(block("detail"));
            f.render_widget(p, area);
        }
    }
}

// ------------------------------------------------------------------- pop-ups

/// A centred box `w` by `h` cells (clamped to the screen).
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

/// Pick one of a list. Greyed options can't be picked.
pub struct Picker {
    pub title: String,
    /// Text over the options.
    pub note: Vec<String>,
    pub options: Vec<(String, bool)>,
    cursor: usize,
    top: usize,
}

pub enum Picked {
    Open,
    Cancel,
    Chosen(usize),
}

impl Picker {
    pub fn new(title: impl Into<String>, options: Vec<(String, bool)>) -> Picker {
        let cursor = options.iter().position(|(_, on)| *on).unwrap_or(0);
        Picker { title: title.into(), note: Vec::new(), options, cursor, top: 0 }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Picker {
        self.note.push(note.into());
        self
    }

    /// Starts on this option.
    pub fn at(mut self, i: usize) -> Picker {
        if i < self.options.len() {
            self.cursor = i;
        }
        self
    }

    pub fn key(&mut self, ev: &KeyEvent) -> Picked {
        let n = self.options.len();
        match ev.code {
            KeyCode::Esc => return Picked::Cancel,
            KeyCode::Up if n > 0 => self.cursor = (self.cursor + n - 1) % n,
            KeyCode::Down if n > 0 => self.cursor = (self.cursor + 1) % n,
            KeyCode::PageUp => self.cursor = self.cursor.saturating_sub(10),
            KeyCode::PageDown if n > 0 => self.cursor = (self.cursor + 10).min(n - 1),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = n.saturating_sub(1),
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.options.get(self.cursor).is_some_and(|(_, on)| *on) {
                    return Picked::Chosen(self.cursor);
                }
            }
            KeyCode::Char(c) => {
                // jump to the next option starting with the letter
                let c = c.to_ascii_lowercase();
                for k in 1..=n {
                    let i = (self.cursor + k) % n;
                    if self.options[i].0.trim_start().to_ascii_lowercase().starts_with(c) {
                        self.cursor = i;
                        break;
                    }
                }
            }
            _ => {}
        }
        Picked::Open
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect) {
        let widest = self
            .options
            .iter()
            .map(|(t, _)| t.chars().count())
            .chain(self.note.iter().map(|n| n.chars().count().min(70)))
            .chain([self.title.chars().count() + 4])
            .max()
            .unwrap_or(20) as u16;
        let w = (widest + 6).clamp(30, area.width.saturating_sub(4).max(30));
        let note: Vec<String> = self.note.iter().flat_map(|n| wrap(n, (w - 4) as usize)).collect();
        let h = (self.options.len() + note.len() + if note.is_empty() { 0 } else { 1 }) as u16 + 2;
        let rect = centered(area, w, h.min(area.height.saturating_sub(2)).max(5));
        f.render_widget(Clear, rect);
        let outer = block(&self.title);
        let inner = outer.inner(rect);
        f.render_widget(outer, rect);
        let mut lines: Vec<Line> = note.into_iter().map(|n| Line::styled(n, dim())).collect();
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let room = (inner.height as usize).saturating_sub(lines.len()).max(1);
        if self.cursor < self.top {
            self.top = self.cursor;
        }
        if self.cursor >= self.top + room {
            self.top = self.cursor + 1 - room;
        }
        for (i, (text, on)) in self.options.iter().enumerate().skip(self.top).take(room) {
            let mut style = if *on { base() } else { dim() };
            if i == self.cursor {
                style = style.patch(cursor());
            }
            let pad = (inner.width as usize).saturating_sub(text.chars().count() + 1);
            lines.push(Line::styled(format!(" {text}{}", " ".repeat(pad)), style));
        }
        f.render_widget(Paragraph::new(lines).style(base()), inner);
    }
}

/// Type a line (or several) of text.
pub struct Prompt {
    pub title: String,
    pub note: Vec<String>,
    pub text: String,
    pub multiline: bool,
}

pub enum Typed {
    Open,
    Cancel,
    Done(String),
}

impl Prompt {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Prompt {
        Prompt { title: title.into(), note: Vec::new(), text: text.into(), multiline: false }
    }

    pub fn multiline(mut self) -> Prompt {
        self.multiline = true;
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Prompt {
        self.note.push(note.into());
        self
    }

    pub fn key(&mut self, ev: &KeyEvent) -> Typed {
        let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
        match ev.code {
            KeyCode::Esc => return Typed::Cancel,
            KeyCode::Char('s') if ctrl => return Typed::Done(self.text.clone()),
            KeyCode::F(2) => return Typed::Done(self.text.clone()),
            KeyCode::Enter if self.multiline && !ctrl => self.text.push('\n'),
            KeyCode::Enter => return Typed::Done(self.text.clone()),
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Tab if self.multiline => self.text.push_str("    "),
            KeyCode::Char('u') if ctrl => self.text.clear(),
            KeyCode::Char(c) if !ctrl => self.text.push(c),
            _ => {}
        }
        Typed::Open
    }

    pub fn render(&self, f: &mut Frame, area: Rect) {
        let w = if self.multiline { area.width.saturating_sub(8).min(100) } else { 64.min(area.width.saturating_sub(4)) };
        let inner_w = w.saturating_sub(2) as usize;
        let mut lines: Vec<Line> = self.note.iter().flat_map(|n| wrap(n, inner_w)).map(|n| Line::styled(n, dim())).collect();
        let hint = if self.multiline {
            "enter: new line   ctrl+s or f2: save   esc: cancel"
        } else {
            "enter: done   esc: cancel   ctrl+u: clear"
        };
        let mut body: Vec<String> = Vec::new();
        for l in self.text.split('\n') {
            let mut chunk = wrap_hard(l, inner_w.saturating_sub(1).max(1));
            body.append(&mut chunk);
        }
        if let Some(last) = body.last_mut() {
            last.push('█');
        }
        let max_body = if self.multiline { (area.height as usize).saturating_sub(lines.len() + 6).max(3) } else { 3 };
        let skip = body.len().saturating_sub(max_body);
        let shown: Vec<String> = body.into_iter().skip(skip).collect();
        let body_rows = if self.multiline { max_body } else { shown.len() };
        let h = (lines.len() + body_rows + 3) as u16;
        let rect = centered(area, w, h + 2);
        f.render_widget(Clear, rect);
        let outer = block(&self.title);
        let inner = outer.inner(rect);
        f.render_widget(outer, rect);
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        for s in shown {
            lines.push(Line::styled(s, strong()));
        }
        while lines.len() < (h as usize).saturating_sub(1) {
            lines.push(Line::default());
        }
        lines.push(Line::styled(hint, dim()));
        f.render_widget(Paragraph::new(lines).style(base()), inner);
    }
}

/// Cuts a line into pieces of `width` characters (no word breaks: the
/// text being typed should show exactly).
fn wrap_hard(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(width.max(1)).map(|c| c.iter().collect()).collect()
}

/// A set of boxes to tick. Changes are live; esc or enter on "done" closes.
pub struct Checklist {
    pub title: String,
    pub items: Vec<(String, bool)>,
    cursor: usize,
}

impl Checklist {
    pub fn new(title: impl Into<String>, items: Vec<(String, bool)>) -> Checklist {
        Checklist { title: title.into(), items, cursor: 0 }
    }

    /// `Some(i)` when box `i` was toggled; `close` is set when done.
    pub fn key(&mut self, ev: &KeyEvent, close: &mut bool) -> Option<usize> {
        let n = self.items.len() + 1;
        match ev.code {
            KeyCode::Esc => *close = true,
            KeyCode::Up => self.cursor = (self.cursor + n - 1) % n,
            KeyCode::Down => self.cursor = (self.cursor + 1) % n,
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.cursor == self.items.len() {
                    *close = true;
                } else {
                    return Some(self.cursor);
                }
            }
            _ => {}
        }
        None
    }

    pub fn render(&self, f: &mut Frame, area: Rect) {
        let w = self.items.iter().map(|(t, _)| t.chars().count()).max().unwrap_or(10) as u16 + 12;
        let rect = centered(area, w.max(30), self.items.len() as u16 + 4);
        f.render_widget(Clear, rect);
        let outer = block(&self.title);
        let inner = outer.inner(rect);
        f.render_widget(outer, rect);
        let mut lines: Vec<Line> = Vec::new();
        for (i, (text, on)) in self.items.iter().enumerate() {
            let mut style = base();
            if i == self.cursor {
                style = style.patch(cursor());
            }
            lines.push(Line::styled(format!(" {} {text} ", check(*on)), style));
        }
        lines.push(Line::default());
        let mut style = accent();
        if self.cursor == self.items.len() {
            style = style.patch(cursor());
        }
        lines.push(Line::styled(" done ", style));
        f.render_widget(Paragraph::new(lines).style(base()), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_keeps_words_whole_and_cuts_long_ones() {
        assert_eq!(wrap("one two three four", 10), vec!["one two", "three four"]);
        assert_eq!(wrap("a\n\nb", 10), vec!["a", "", "b"]);
        assert_eq!(wrap("abcdefghijklmnop", 10), vec!["abcdefghij", "klmnop"]);
        assert_eq!(clip("abcdefgh", 6), "abc...");
    }

    #[test]
    fn the_cursor_skips_text_and_scrolls_through_it() {
        let mut items: Vec<Item<u8>> = Vec::new();
        items.push(Item::text("title"));
        items.push(Item::act("a", 1));
        for _ in 0..10 {
            items.push(Item::text("text"));
        }
        items.push(Item::act("b", 2));
        let mut c = Cursor { height: 5, ..Default::default() };
        c.settle(&items);
        assert_eq!(c.current(&items), Some(&1));
        // down scrolls the text a line at a time until "b" comes into view
        for _ in 0..7 {
            c.step(&items, 1);
        }
        assert_eq!(c.current(&items), None);
        for _ in 0..3 {
            c.step(&items, 1);
        }
        assert_eq!(c.current(&items), Some(&2));
    }
}
