//! Character creation, the character sheet and levelling in the terminal.
//! A child of `creation`, so it drives the very same `Creation` the GUI
//! does: the same pages, checks and saves, only drawn as text.

use crossterm::event::{KeyCode, KeyEvent};
use fallout_core::derived::{xp_for_level, xp_to_next_level, IMMUNE};
use fallout_core::{
    defenses, derive, effective_facts, junk_weight, origin_enabled, perk_kind, render_description, Attribute,
    CharacterFacts, Limb, PerkKind, Skill, SkillPlan, TagSource,
};
use fallout_db::{export_character, Db};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use tokio::runtime::Runtime;

use super::{default_export_path, Creation, Exit, Page, Pending, SheetAction, Stage};
use crate::background_page::tui as bg;
use crate::conditions_window::tui_conditions as cond;
use crate::conditions_window::ConditionAction;
use crate::gear_windows::{tui as gear, FrameAction, GearView};
use crate::items_window::{tui as items, ItemAction, ItemsView};
use crate::mods_window::{tui as mods, ModsView};
use crate::party_roster::tui as roster;
use crate::conditions_window::{tui as addiction, PromptOutcome};
use crate::levelup_flow::{tui as lv, FlowCtx};
use crate::review_page::{carried_weight, weapon_rows};
use crate::sheet_page::record_inventory;
use crate::skills_page::tui as sk;
use crate::special_page::tui as sp;
use crate::tui::ui::{self, Checklist, Cursor, Item, Key, Picked, Picker, Prompt, Typed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SheetAct {
    /// A row that only shows something (its detail).
    Info,
    Xp,
    LevelUp,
    DeLevel,
    Luck,
    Health,
    Rads,
    Effect(i64),
    Caps,
    Junk(usize),
    Material(fallout_core::junk::Material),
    GuessJunk,
    Apparel(usize),
    Module(usize),
    Consumable(i64),
    Notes,
    Export,
    Close,
    /// A weapon (its menu: mods, legendary).
    Weapon(usize),
    EditWeapons,
    EditItems,
    Fatigue,
    Diseases,
    Addictions,
    Reading,
    Allies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Player,
    NewPlayer,
    Party,
    NewParty,
    PartyBooks,
    CreateParty,
    Name,
    Level,
    Origin,
    Ghoul,
    Trait(i64),
    Special(sp::Act),
    Skills(sk::Act),
    Background(bg::Act),
    Perk(i64),
    PerkFilters,
    Prev,
    Next,
    Accept,
    Menu,
    Info,
    Sheet(SheetAct),
    Level_(lv::Act),
    Addiction(addiction::Act),
    Items(items::Act),
    Mods(mods::Act),
    Gear(gear::Act),
    Cond(cond::Act),
    Roster(roster::Act),
}

/// What the menu of a weapon or a piece of apparel offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemMenu {
    Toggle,
    Pieces,
    Mods,
    Legendary,
}

/// What a picker is choosing.
enum PickFor {
    Player(Vec<String>),
    Party(Vec<String>),
    Origin(Vec<Option<i64>>),
    Background(Vec<i64>),
    TagSlot(usize),
    Intense(Vec<fallout_core::Attribute>),
    SkilledForm,
    SkilledFirst(Vec<Skill>),
    SkilledSecond(Vec<Skill>),
    SkilledUndo,
    PerkTag(Vec<Skill>),
    Either,
    Confirm,
    Level(lv::PickFor, Vec<Skill>),
    Overwrite(String),
    WeaponMenu(usize, Vec<ItemMenu>),
    ApparelMenu(usize, Vec<ItemMenu>),
    ItemConfirm(ItemAction),
    FrameConfirm(FrameAction),
    CondConfirm(ConditionAction),
    AddAddiction(Vec<i64>),
    AddDisease(Vec<i64>),
    AddReading(Vec<i64>),
    Roster(roster::Pick),
}

/// What is being typed.
enum TypeFor {
    NewPlayer,
    NewParty,
    Name,
    Level,
    Xp,
    Caps,
    Health,
    Notes,
    Export,
    ItemSearch,
    NewMisc,
    LegendarySearch,
    PieceHealth(usize),
    Roster(roster::Type),
}

enum CheckFor {
    PartyBooks,
    PerkFilter,
    LevelFilter,
}

enum Modal {
    Pick(Picker, PickFor),
    Type(Prompt, TypeFor),
    Check(Checklist, CheckFor),
}

/// Which list is on screen, to start each one at its top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Setup,
    Page(Page),
    Sheet,
    Level,
    Addiction,
    Items,
    Mods,
    Frame,
    Legendary,
    Conditions,
    Allies,
}

pub struct CreationTui {
    c: Creation,
    cursor: Cursor,
    view: View,
    modal: Option<Modal>,
    /// The last message for the status line.
    status: Option<String>,
    /// The list's text width last drawn.
    width: usize,
    /// Where the sheet's cursor was when a window opened over it.
    sheet_cursor: Option<Cursor>,
}

fn button(text: &str, act: Act) -> Item<Act> {
    Item::act(Line::styled(format!("[ {text} ]"), ui::accent()), act)
}

/// `name < value >` for a row that is changed with the arrows or enter.
fn field(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:<16}"), ui::dim()),
        Span::styled(format!("< {value} >"), ui::strong()),
    ])
}

fn resistance(value: i32) -> String {
    if value >= IMMUNE {
        "imm".to_string()
    } else {
        value.to_string()
    }
}

fn melee_text(stats: &fallout_core::DerivedStats) -> String {
    let melee = stats.melee_damage;
    let mut text = format!("+{} CD", melee.base);
    if melee.unarmed_extra > 0 {
        text.push_str(&format!(", unarmed +{} CD", melee.unarmed_extra));
    }
    if melee.sneak_attack_extra > 0 {
        text.push_str(&format!(", sneak attacks +{} CD", melee.sneak_attack_extra));
    }
    text
}

/// Parses "+5", "-3", "=10" or "7" against `current`: plus adds, minus
/// takes away, equals sets, a bare number adds.
fn amount(text: &str, current: i64) -> Option<i64> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix('=') {
        return rest.trim().parse::<i64>().ok();
    }
    if let Some(rest) = t.strip_prefix('-') {
        return rest.trim().parse::<i64>().ok().map(|n| current - n);
    }
    let rest = t.strip_prefix('+').unwrap_or(t);
    rest.trim().parse::<i64>().ok().map(|n| current + n)
}

impl CreationTui {
    pub fn new(c: Creation) -> CreationTui {
        CreationTui { c, cursor: Cursor::default(), view: View::Setup, modal: None, status: None, width: 80, sheet_cursor: None }
    }

    fn current_view(&self) -> View {
        if self.c.accepted {
            if self.c.addiction_prompt.is_some() {
                View::Addiction
            } else if self.c.level_flow.is_some() {
                View::Level
            } else if self.c.items_window.is_some() {
                View::Items
            } else if self.c.mods_window.is_some() {
                View::Mods
            } else if self.c.frame_window.is_some() {
                View::Frame
            } else if self.c.legendary_window.is_some() {
                View::Legendary
            } else if self.c.conditions_window.is_some() {
                View::Conditions
            } else if self.c.allies_window.is_some() {
                View::Allies
            } else {
                View::Sheet
            }
        } else {
            match self.c.stage {
                Stage::Setup => View::Setup,
                Stage::Page(p) => View::Page(p),
            }
        }
    }

    /// What the screen is called.
    pub fn title(&self) -> String {
        match self.current_view() {
            View::Setup => "new character".to_string(),
            View::Page(p) => format!("new character: {}", p.label()),
            _ => {
                let name = self.c.sheet.as_ref().map(|r| r.name.trim().to_string()).unwrap_or_default();
                format!("character sheet: {}", if name.is_empty() { "(unnamed)" } else { name.as_str() })
            }
        }
    }

    pub fn hints(&self) -> &'static str {
        if self.modal.is_some() {
            return "up/down: move   enter: choose   esc: cancel";
        }
        match self.current_view() {
            View::Setup | View::Page(_) => {
                "up/down: move   enter: change   left/right: less/more   tab: save and next page   shift+tab: back   esc: menu"
            }
            View::Sheet => "up/down: move   enter: use   left/right: less/more   l: level up   n: notes   e: export   esc: menu",
            View::Level => "up/down: move   enter: choose   f: flag a perk   tab: next step   shift+tab: back   esc: cancel",
            View::Addiction => "up/down: move   enter: choose   left/right: change   esc: cancel",
            View::Items | View::Legendary => "up/down: move   enter: add / remove / choose   left/right: less / more   esc: back to the sheet",
            View::Frame => "up/down: move   enter: choose   left/right: damage / repair   x: take a piece off   esc: back to the sheet",
            _ => "up/down: move   enter: choose   left/right: less / more   esc: back to the sheet",
        }
    }

    pub fn status(&self) -> Option<String> {
        if let Some(s) = &self.status {
            return Some(s.clone());
        }
        if let Some(e) = &self.c.error {
            return Some(e.clone());
        }
        if self.current_view() == View::Allies {
            if let Some(n) = self.c.allies_window.as_ref().and_then(roster::status) {
                return Some(n);
            }
        }
        if self.current_view() == View::Frame {
            if let Some(n) = &self.c.frame_note {
                return Some(n.clone());
            }
        }
        if self.c.accepted {
            if let Some(n) = self.c.sheet_note.as_ref().or(self.c.equip_note.as_ref()) {
                return Some(n.clone());
            }
        }
        if let (View::Page(Page::Perks), Some(n)) = (self.current_view(), &self.c.perk_note) {
            return Some(n.clone());
        }
        None
    }

    // ------------------------------------------------------------ prepare

    /// What the GUI does at the start of each frame: build pages for the
    /// current inputs, load the sheet, pick a trait's pack.
    pub fn prepare(&mut self, runtime: &Runtime, db: &Db) {
        let view = self.current_view();
        if view != self.view {
            // back on the sheet where it was left
            if self.view == View::Sheet {
                self.sheet_cursor = Some(self.cursor.clone());
            }
            self.cursor.reset();
            if view == View::Sheet {
                if let Some(c) = self.sheet_cursor.take() {
                    self.cursor = c;
                }
            }
            self.view = view;
        }
        if self.c.accepted {
            self.c.load_sheet(runtime, db);
            if let Some(r) = self.c.allies_window.as_mut() {
                roster::prepare(r, runtime, db);
            }
            return;
        }
        let Stage::Page(page) = self.c.stage else {
            return;
        };
        match page {
            Page::Special => self.c.ensure_special(),
            Page::Skills => self.c.ensure_skills(),
            Page::Perks => self.c.sync_skills_int(),
            Page::Background => {
                self.c.ensure_background();
                if let Some(origin_id) = self.c.draft.origin_id() {
                    let books = self.c.party_books();
                    let trait_ids = self.c.final_trait_ids().unwrap_or_default();
                    let cat = &self.c.catalog;
                    let view = crate::background_page::BackgroundView {
                        backgrounds: &cat.backgrounds,
                        party_books: &books,
                        sourcebooks: &cat.sourcebooks,
                        names: &cat.names,
                        tables: &cat.tables,
                    };
                    bg::prepare(&mut self.c.background, runtime, db, &view, origin_id, &trait_ids);
                }
            }
            Page::Review => self.c.ensure_review_cache(),
            Page::Origin => {
                // equipment packs tied to the traits on offer
                if let Some(options) = self.c.origin_options() {
                    for id in options.options {
                        if let Some(row) = self.c.catalog.backgrounds.iter().find(|b| b.trait_id == Some(id)).cloned() {
                            if !self.c.pack_summaries.contains_key(&row.id) {
                                let lines = crate::background_page::equipment_summary(runtime, db, &row, &self.c.catalog.names)
                                    .unwrap_or_else(|e| vec![format!("could not load the pack: {e}")]);
                                self.c.pack_summaries.insert(row.id, lines);
                            }
                        }
                    }
                }
            }
            Page::Stats => {}
        }
    }

    // --------------------------------------------------------------- rows

    fn rows(&mut self) -> Vec<Item<Act>> {
        let width = self.width;
        match self.current_view() {
            View::Setup => self.setup_rows(width),
            View::Page(page) => {
                let mut out = match page {
                    Page::Origin => self.origin_rows(width),
                    Page::Special => match self.c.special.as_ref() {
                        Some(p) => wrap_acts(sp::rows(p, &self.c.catalog.special_info, width), Act::Special),
                        None => vec![Item::text("finish the origin page first")],
                    },
                    Page::Skills => {
                        let values = self.c.special.as_ref().and_then(|s| s.final_special());
                        match (self.c.skills.as_ref(), values) {
                            (Some(p), Some(special)) => wrap_acts(
                                sk::rows(
                                    p,
                                    &self.c.catalog.skill_info,
                                    &self.c.catalog.special_info,
                                    &self.c.catalog.traits,
                                    &special,
                                    width,
                                ),
                                Act::Skills,
                            ),
                            _ => vec![Item::text("finish the earlier pages first")],
                        }
                    }
                    Page::Perks => self.perk_rows(width),
                    Page::Stats => self.stats_rows(width),
                    Page::Background => match self.c.draft.origin_id() {
                        Some(origin_id) => {
                            let books = self.c.party_books();
                            let trait_ids = self.c.final_trait_ids().unwrap_or_default();
                            let cat = &self.c.catalog;
                            let view = crate::background_page::BackgroundView {
                                backgrounds: &cat.backgrounds,
                                party_books: &books,
                                sourcebooks: &cat.sourcebooks,
                                names: &cat.names,
                                tables: &cat.tables,
                            };
                            wrap_acts(bg::rows(&self.c.background, &view, origin_id, &trait_ids, width), Act::Background)
                        }
                        None => vec![Item::text("choose an origin first")],
                    },
                    Page::Review => self.review_rows(width),
                };
                self.nav_rows(&mut out, page);
                out
            }
            View::Sheet => self.sheet_rows(width),
            View::Level => {
                let books = self.c.enabled_books();
                let (Some(flow), Some(record)) = (self.c.level_flow.as_mut(), self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let ctx = FlowCtx { record, perks: &self.c.catalog.perks, books: &books };
                wrap_acts(lv::rows(flow, &ctx, width), Act::Level_)
            }
            View::Items => {
                let (Some(state), Some(record)) = (self.c.items_window.as_ref(), self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let view = ItemsView { record, names: &self.c.catalog.names, details: &self.c.catalog.details };
                wrap_acts(items::rows(&view, state, width), Act::Items)
            }
            View::Mods => {
                let (Some(state), Some(record)) = (self.c.mods_window.as_ref(), self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let view = ModsView { record, details: &self.c.catalog.details, names: &self.c.catalog.names };
                wrap_acts(mods::rows(&view, state, width), Act::Mods)
            }
            View::Frame => {
                let (Some(frame), Some(record)) = (self.c.frame_window, self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let view = GearView { record, details: &self.c.catalog.details, names: &self.c.catalog.names };
                wrap_acts(gear::frame_rows(&view, frame, self.c.frame_note.as_deref(), width), Act::Gear)
            }
            View::Legendary => {
                let (Some(w), Some(record)) = (self.c.legendary_window.as_ref(), self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let view = GearView { record, details: &self.c.catalog.details, names: &self.c.catalog.names };
                wrap_acts(gear::legendary_rows(&view, w, width), Act::Gear)
            }
            View::Conditions => {
                let (Some(w), Some(record)) = (self.c.conditions_window.as_ref(), self.c.sheet.as_ref()) else {
                    return Vec::new();
                };
                let view = self.c.conditions_view(record);
                wrap_acts(cond::rows(&view, w, width), Act::Cond)
            }
            View::Allies => match self.c.allies_window.as_ref() {
                Some(r) => wrap_acts(roster::rows(r, width), Act::Roster),
                None => Vec::new(),
            },
            View::Addiction => match self.c.addiction_prompt.as_ref() {
                Some(p) => {
                    let mut out = vec![Item::head(addiction::title(p)), Item::blank()];
                    out.extend(wrap_acts(addiction::rows(p, width), Act::Addiction));
                    out
                }
                None => Vec::new(),
            },
        }
    }

    fn setup_rows(&self, width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = vec![Item::head("new character: player and party"), Item::blank()];
        let player = c.players.iter().find(|p| p.id == c.player_id).map(|p| p.username.clone()).unwrap_or_else(|| "no player".into());
        out.push(Item::act(field("player", &player), Act::Player).detail("enter: choose the player who owns the character"));
        out.push(button("create a player...", Act::NewPlayer));
        out.push(Item::blank());
        let party = c.party().map(|p| p.name.clone()).unwrap_or_else(|| "no party".into());
        out.push(Item::act(field("party", &party), Act::Party).detail("enter: choose the party (its sourcebooks decide what can be picked)"));
        out.extend(ui::para(&format!("sourcebooks available: {}", c.book_names(&c.party_books())), width, 2, ui::dim()));
        out.push(Item::blank());
        out.push(Item::styled("or create a new party:", ui::strong()));
        let name = if c.new_party.trim().is_empty() { "(type a name)".to_string() } else { c.new_party.clone() };
        out.push(Item::act(field("name", &name), Act::NewParty));
        out.push(
            Item::act(field("sourcebooks", &format!("{} chosen", c.new_party_books.len())), Act::PartyBooks)
                .detail(format!("enter: choose the sourcebooks\n\n{}", c.book_names(&c.new_party_books))),
        );
        if !c.new_party.trim().is_empty() && !c.new_party_books.is_empty() {
            out.push(button("create party", Act::CreateParty));
        }
        out.push(Item::blank());
        out.push(button("cancel", Act::Menu));
        out.push(button(&format!("next: {} >", Page::Origin.label()), Act::Next));
        out
    }

    fn origin_rows(&self, width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = vec![Item::head("origin select"), Item::blank()];
        let name = if c.draft.name.trim().is_empty() { "(type a name)".to_string() } else { c.draft.name.clone() };
        out.push(Item::act(field("name", &name), Act::Name).detail("enter: type the character's name"));
        out.push(
            Item::act(field("starting level", &c.draft.level.to_string()), Act::Level)
                .detail("left / right: one level less / more; enter: type it"),
        );
        let origin = c
            .draft
            .origin_id()
            .and_then(|id| c.catalog.origins.iter().find(|o| o.id == id))
            .map(|o| o.name.clone())
            .unwrap_or_else(|| "select an origin".to_string());
        out.push(Item::act(field("origin", &origin), Act::Origin).detail("enter: choose the origin"));
        let Some(origin_id) = c.draft.origin_id() else {
            return out;
        };
        let Some(row) = c.catalog.origins.iter().find(|o| o.id == origin_id) else {
            return out;
        };
        out.push(Item::blank());
        out.extend(ui::para(&row.description, width, 0, ui::dim()));
        if row.can_ghoul {
            out.push(Item::act(format!("{} play as a ghoul", ui::check(c.draft.ghoul_checked())), Act::Ghoul));
        }
        let Some(options) = c.origin_options() else {
            return out;
        };
        if !options.forced.is_empty() {
            out.push(Item::blank());
            out.push(Item::head(if options.forced.len() > 1 { "traits" } else { "trait" }));
            for id in &options.forced {
                let (name, description) = c.trait_text(*id);
                out.push(Item::act(Line::styled(name.clone(), ui::strong()), Act::Info).detail(format!("{name}\n\n{description}")));
            }
        }
        if options.picks > 0 {
            out.push(Item::blank());
            out.push(Item::head(format!(
                "select {} traits ({} of {} chosen)",
                options.picks,
                c.draft.picks().len(),
                options.picks
            )));
            let full = c.draft.picks().len() >= options.picks;
            for id in options.options.iter().copied() {
                let (name, description) = c.trait_text(id);
                let picked = c.draft.is_picked(id);
                let style = if picked || !full { ui::base() } else { ui::dim() };
                let mut detail = format!("{name}\n\n{description}");
                if let Some(pack) = c.catalog.backgrounds.iter().find(|b| b.trait_id == Some(id)) {
                    detail.push_str(&format!("\n\nequipment: {}", pack.name));
                    for line in c.pack_summaries.get(&pack.id).into_iter().flatten() {
                        detail.push_str(&format!("\n- {line}"));
                    }
                }
                out.push(Item::act(Line::styled(format!("{} {name}", ui::check(picked)), style), Act::Trait(id)).detail(detail));
            }
        }
        if !c.origin_allowed() {
            out.push(Item::blank());
            out.push(Item::styled("this origin's sourcebook is not available to the chosen party", ui::warn()));
        }
        out
    }

    /// Can they take a perk from something they read?
    fn publications(&self) -> bool {
        let books = self.c.enabled_books();
        self.c.perk_facts().is_some_and(|f| self.c.catalog.perks.iter().any(|p| p.is_read() && fallout_core::check_take(p, &f, &books).is_empty()))
    }

    fn perk_rows(&self, width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = vec![Item::head("perk select"), Item::blank()];
        let Some(facts) = c.perk_facts() else {
            out.push(Item::text("finish the earlier pages first"));
            return out;
        };
        if let Some(page) = c.skills.as_ref() {
            let remaining = page.plan().points_remaining();
            if remaining != 0 {
                out.extend(ui::para(
                    &format!(
                        "skill points: {remaining} unassigned (negative means overspent). Fix this on the skill assignment page before moving on."
                    ),
                    width,
                    0,
                    ui::warn(),
                ));
            }
        }
        let books = c.enabled_books();
        let invalid = fallout_core::invalid_taken(&c.catalog.perks, &facts, &books);
        let total = fallout_core::derived::perk_slots(facts.level, &facts.trait_ids);
        let taken: u32 = c.perk_ranks.values().sum();
        out.push(Item::styled(
            format!("perks taken: {taken} of {total} ({} remaining)", total.saturating_sub(taken)),
            ui::strong(),
        ));
        if taken > total {
            out.push(Item::styled("more perks are taken than the character is owed: drop some", ui::warn()));
        }
        for (perk_id, blockers) in &invalid {
            if let Some(perk) = c.catalog.perks.iter().find(|p| p.id == *perk_id) {
                let reasons: Vec<String> = blockers.iter().map(|b| b.to_string()).collect();
                out.extend(ui::para(&format!("{} no longer qualifies: {}", perk.name, reasons.join("; ")), width, 0, ui::bad()));
            }
        }
        let mut filter = c.perk_filter.clone();
        filter.offer_publications(self.publications());
        out.push(Item::act(
            Line::styled(format!("[ filters: {} ]", filter_summary(&filter)), ui::accent()),
            Act::PerkFilters,
        ));
        out.push(Item::styled("enter: take (another rank)   left or backspace: drop a rank   f: flag", ui::dim()));
        let picks_left = total.saturating_sub(taken);
        for book in &c.catalog.sourcebooks {
            let book_enabled = books.contains(&book.id);
            let mut visible = Vec::new();
            for perk in c.catalog.perks.iter().filter(|p| p.sourcebook_id == book.id) {
                let rank = c.perk_ranks.get(&perk.id).copied().unwrap_or(0);
                let blockers = fallout_core::check_take(perk, &facts, &books);
                let flagged = c.perk_flagged.contains(&perk.id);
                if filter.matches(perk, rank, blockers.is_empty(), flagged) {
                    visible.push((perk, blockers, rank, flagged));
                }
            }
            if visible.is_empty() {
                continue;
            }
            out.push(Item::blank());
            out.push(Item::head(if book_enabled {
                format!("{} ({})", book.name, visible.len())
            } else {
                format!("{} ({}) - disabled for this party", book.name, visible.len())
            }));
            for (perk, blockers, rank, flagged) in visible {
                let is_invalid = invalid.iter().any(|(id, _)| *id == perk.id);
                let state = if is_invalid {
                    "no longer qualifies"
                } else if rank > 0 {
                    "taken"
                } else if !blockers.is_empty() || !book_enabled {
                    "not eligible"
                } else if picks_left == 0 {
                    "eligible, no picks left"
                } else {
                    "eligible"
                };
                let style = if is_invalid {
                    ui::bad()
                } else if rank > 0 {
                    ui::accent()
                } else if state == "eligible" {
                    ui::base()
                } else {
                    ui::dim()
                };
                let ranks = if perk.ranks > 1 { format!(" {}/{}", rank, perk.ranks) } else { String::new() };
                let line = Line::from(vec![
                    Span::styled(format!("{}{}{ranks}", if flagged { "! " } else { "  " }, perk.name), style),
                    Span::styled(format!("  [{state}]"), ui::dim()),
                ]);
                let levels: Vec<String> = perk.rank_levels().iter().map(|l| l.to_string()).collect();
                let mut detail = format!(
                    "{}\nlevels: {}   ranks taken: {}/{}\n\n{}",
                    perk.name,
                    levels.join(" / "),
                    rank,
                    perk.ranks,
                    render_description(&perk.description, rank)
                );
                let req = crate::perk_page::requirement_text(perk);
                if !req.is_empty() {
                    detail.push_str(&format!("\n\nrequires: {req}"));
                }
                let lim = crate::perk_page::limit_text(perk);
                if !lim.is_empty() {
                    detail.push_str(&format!("\nlimits: {lim}"));
                }
                if !blockers.is_empty() {
                    let reasons: Vec<String> = blockers.iter().map(|b| b.to_string()).collect();
                    detail.push_str(&format!("\n\ncan't take it: {}", reasons.join("; ")));
                }
                if let Some(choice) = c.perk_choices.get(&perk.id) {
                    detail.push_str(&format!("\n\nyour choice: {choice}"));
                }
                out.push(Item::act(line, Act::Perk(perk.id)).detail(detail));
            }
        }
        out
    }

    /// The stat calculation page, and the top of the review.
    fn summary_rows(&self, out: &mut Vec<Item<Act>>, facts: &CharacterFacts, plan: &SkillPlan) {
        let c = &self.c;
        let stats = derive(facts);
        let dr = stats.damage_resistance;
        out.push(Item::head("derived stats"));
        for (k, v) in [
            ("max health", stats.max_health.to_string()),
            ("defense", stats.defense.to_string()),
            ("initiative", stats.initiative.to_string()),
            ("melee damage", melee_text(&stats)),
            (
                "DR",
                format!(
                    "Ph {}  En {}  Rd {}  Po {}",
                    resistance(dr.physical),
                    resistance(dr.energy),
                    resistance(dr.radiation),
                    resistance(dr.poison)
                ),
            ),
            ("max carry weight", stats.max_carry_weight.to_string()),
            ("max luck points", stats.max_luck_points.to_string()),
        ] {
            out.push(Item::text(Line::from(vec![Span::styled(format!("  {k:<18}"), ui::dim()), Span::styled(v, ui::strong())])));
        }
        out.push(Item::blank());
        out.push(Item::head("special"));
        let strip: Vec<String> =
            Attribute::ALL.iter().map(|a| format!("{} {:>2}", a.abbreviation(), facts.special[*a])).collect();
        out.push(Item::styled(format!("  {}", strip.join("   ")), ui::strong()));
        out.push(Item::blank());
        out.push(Item::head("skills"));
        let mut any = false;
        for skill in Skill::ALL {
            let value = plan.effective(skill);
            if value == 0 && !plan.is_tagged(skill) {
                continue;
            }
            any = true;
            let name = c.catalog.skill_info.iter().find(|r| r.id == skill.id()).map(|r| r.name.as_str()).unwrap_or(skill.name());
            out.push(Item::text(format!(
                "  {} {name:<18}{value:>2}  {}",
                if plan.is_tagged(skill) { '*' } else { ' ' },
                skill.attribute().abbreviation()
            )));
        }
        if !any {
            out.push(Item::styled("  no skills have points", ui::dim()));
        }
    }

    /// Taken perks, each with its description in the detail pane.
    fn taken_perk_rows(&self, out: &mut Vec<Item<Act>>, ranks: &[(i64, u32)], plan: &SkillPlan, trained: &[Attribute], choices: &[(i64, String)]) {
        let c = &self.c;
        out.push(Item::head("perks"));
        if ranks.is_empty() {
            out.push(Item::styled("  no perks taken", ui::dim()));
        }
        for (id, rank) in ranks {
            let Some(perk) = c.catalog.perks.iter().find(|p| p.id == *id) else {
                out.push(Item::text(format!("  perk {id}")));
                continue;
            };
            let title = if perk.ranks > 1 { format!("{} (rank {rank}/{})", perk.name, perk.ranks) } else { perk.name.clone() };
            let mut detail = format!("{title}\n\n{}", render_description(&perk.description, *rank));
            if let Some((_, choice)) = choices.iter().find(|(p, _)| p == id) {
                detail.push_str(&format!("\n\nyour choice: {choice}"));
            }
            if *id == fallout_core::ids::perk::INTENSE_TRAINING && !trained.is_empty() {
                let counts: Vec<String> = Attribute::ALL
                    .iter()
                    .filter_map(|a| {
                        let n = trained.iter().filter(|t| *t == a).count();
                        (n > 0).then(|| format!("{} +{n}", a.abbreviation()))
                    })
                    .collect();
                detail.push_str(&format!("\n\nraised: {}", counts.join(", ")));
            }
            if *id == fallout_core::ids::perk::SKILLED {
                for choice in plan.skilled_choices() {
                    detail.push_str(&format!("\n{}", super::describe_skilled(choice)));
                }
            }
            if *id == fallout_core::ids::perk::TAG {
                for (skill, source) in plan.tagged() {
                    if matches!(source, TagSource::Perk(_)) {
                        detail.push_str(&format!("\ntagged: {}", skill.name()));
                    }
                }
            }
            out.push(Item::act(format!("  {title}"), Act::Info).detail(detail));
        }
    }

    fn stats_rows(&self, _width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = vec![Item::head("stat calculation"), Item::styled("your character as it stands with the current selections", ui::dim()), Item::blank()];
        let (Some(facts), Some(skills), Some(special)) = (c.perk_facts(), c.skills.as_ref(), c.special.as_ref()) else {
            out.push(Item::text("finish the earlier pages first"));
            return out;
        };
        self.summary_rows(&mut out, &facts, skills.plan());
        out.push(Item::blank());
        let ranks: Vec<(i64, u32)> = c.perk_ranks.iter().map(|(k, v)| (*k, *v)).collect();
        let choices: Vec<(i64, String)> = c.perk_choices.iter().map(|(k, v)| (*k, v.clone())).collect();
        self.taken_perk_rows(&mut out, &ranks, skills.plan(), special.trained(), &choices);
        out
    }

    fn review_rows(&self, width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = vec![Item::head("character review"), Item::blank()];
        let (Some(facts), Some(skills), Some(inventory), Some(cache)) =
            (c.perk_facts(), c.skills.as_ref(), c.background.inventory(), c.review_cache.as_ref())
        else {
            out.push(Item::text("finish the earlier pages first"));
            return out;
        };
        let origin = c.draft.origin_id().and_then(|id| c.catalog.origins.iter().find(|o| o.id == id)).map(|o| o.name.as_str()).unwrap_or("?");
        let background = c
            .background
            .selected()
            .and_then(|id| c.catalog.backgrounds.iter().find(|b| b.id == id))
            .map(|b| b.name.as_str())
            .unwrap_or("?");
        out.push(Item::styled(format!("{}  level {}  ({} xp)", c.draft.name.trim(), c.draft.level, c.draft.starting_xp()), ui::strong()));
        out.push(Item::text(format!("origin: {origin}   background: {background}")));
        let traits: Vec<String> = facts.trait_ids.iter().map(|id| c.trait_text(*id).0).collect();
        if !traits.is_empty() {
            out.extend(ui::para(&format!("traits: {}", traits.join(", ")), width, 0, ui::base()));
        }
        out.push(Item::blank());
        self.summary_rows(&mut out, &facts, skills.plan());
        out.push(Item::blank());
        let ranks: Vec<(i64, u32)> = c.perk_ranks.iter().map(|(k, v)| (*k, *v)).collect();
        let choices: Vec<(i64, String)> = c.perk_choices.iter().map(|(k, v)| (*k, v.clone())).collect();
        let trained = c.special.as_ref().map(|s| s.trained().to_vec()).unwrap_or_default();
        self.taken_perk_rows(&mut out, &ranks, skills.plan(), &trained, &choices);
        // equipment
        let names = &c.catalog.names;
        let details = &c.catalog.details;
        out.push(Item::blank());
        out.push(Item::head("weapons"));
        if inventory.weapons.is_empty() {
            out.push(Item::styled("  no weapons", ui::dim()));
        }
        for w in weapon_rows(&inventory.weapons, &facts, skills.plan(), details, names) {
            push_weapon(&mut out, &w, Act::Info);
        }
        out.push(Item::blank());
        out.push(Item::head("apparel (worn as shown when accepted)"));
        for (i, piece) in cache.pieces.iter().enumerate() {
            let worn = cache.loadout.equipped.contains(&i);
            out.push(Item::text(format!("  {} {}", ui::check(worn), piece.name)));
        }
        if cache.pieces.is_empty() {
            out.push(Item::styled("  no apparel", ui::dim()));
        }
        out.push(Item::blank());
        out.push(Item::head("inventory"));
        out.push(Item::text(format!("  caps {}   junk {}", inventory.caps, inventory.junk)));
        let name_of = |m: &std::collections::HashMap<i64, String>, id: &i64, what: &str| {
            m.get(id).cloned().unwrap_or_else(|| format!("{what} {id}"))
        };
        for (id, q) in &inventory.consumables {
            out.push(Item::text(format!("  {} x{q}", name_of(&names.consumables, id, "consumable"))));
        }
        for (id, q) in &inventory.ammo {
            out.push(Item::text(format!("  {q} {}", name_of(&names.ammo, id, "ammo"))));
        }
        for (id, q) in &inventory.gear {
            out.push(Item::text(format!("  {} x{q}", name_of(&names.gear, id, "gear"))));
        }
        for id in &inventory.robot_modules {
            out.push(Item::text(format!("  {}", name_of(&names.robot_modules, id, "module"))));
        }
        for m in &inventory.misc {
            out.push(Item::text(format!("  {m}")));
        }
        out
    }

    fn nav_rows(&self, out: &mut Vec<Item<Act>>, page: Page) {
        out.push(Item::blank());
        let back = match page.prev() {
            Some(prev) => format!("< back: {}", prev.label()),
            None => "< back: player and party".to_string(),
        };
        out.push(button(&back, Act::Prev));
        if let Some(next) = page.next() {
            if self.ready(page) {
                out.push(button(&format!("next: {} >", next.label()), Act::Next));
            } else {
                out.push(Item::styled(format!("[ next: {} > ]  (finish this page first)", next.label()), ui::dim()));
            }
        }
        if page == Page::Review && self.c.page_enabled(Page::Review) {
            out.push(button("accept character", Act::Accept));
        }
    }

    /// Can the page move on (the GUI's "next" button)?
    fn ready(&self, page: Page) -> bool {
        let c = &self.c;
        match page {
            Page::Origin => c.origin_complete(),
            Page::Special => c.special_complete(),
            Page::Skills => c.skills_complete(),
            Page::Perks => c.perks_complete(),
            Page::Background => c.background_valid() && c.background.is_complete(),
            Page::Stats => page.next().is_some_and(|n| c.page_enabled(n)),
            Page::Review => false,
        }
    }

    // -------------------------------------------------------------- sheet

    fn sheet_rows(&self, width: usize) -> Vec<Item<Act>> {
        let c = &self.c;
        let mut out: Vec<Item<Act>> = Vec::new();
        let Some(r) = c.sheet.as_ref() else {
            out.push(Item::text("loading the character..."));
            out.push(button("main menu", Act::Sheet(SheetAct::Close)));
            return out;
        };
        let Some(special) = r.special else {
            out.push(Item::text("this character has no SPECIAL saved"));
            out.push(button("main menu", Act::Sheet(SheetAct::Close)));
            return out;
        };
        let facts = c.sheet_facts(r, special);
        let mut plan = SkillPlan::new(r.level, &r.trait_ids, special[Attribute::Intelligence]);
        if let Some(ranks) = &r.skill_ranks {
            plan.restore(ranks, &r.tags, &r.skilled);
        }
        let worn = c.catalog.details.worn_set(&r.apparel);
        let eff = effective_facts(&facts);
        let stats = derive(&eff);
        let limits = derive(&facts);
        let player = c.players.iter().find(|p| p.id == r.player_id).map(|p| p.username.as_str()).unwrap_or("");
        let party = c.parties.iter().find(|p| p.id == r.party_id).map(|p| p.name.as_str()).unwrap_or("");
        let origin = c.catalog.origins.iter().find(|o| o.id == r.origin_id);
        let background = r.background_id.and_then(|id| c.catalog.backgrounds.iter().find(|b| b.id == id));
        let name = if r.name.trim().is_empty() { "(unnamed)" } else { r.name.trim() };
        let s = |a: SheetAct| Act::Sheet(a);

        // ---- identity
        out.push(Item::styled(format!("{name} - {player}"), ui::head()));
        out.push(Item::styled(format!("party: {party}"), ui::dim()));
        out.push(
            Item::act(format!("origin: {}", origin.map(|o| o.name.as_str()).unwrap_or("?")), s(SheetAct::Info))
                .detail(origin.map(|o| o.description.clone()).unwrap_or_default()),
        );
        out.push(
            Item::act(format!("background: {}", background.map(|b| b.name.as_str()).unwrap_or("?")), s(SheetAct::Info))
                .detail(background.map(|b| b.description.clone()).unwrap_or_default()),
        );
        let to_next = xp_to_next_level(r.level, r.xp);
        out.push(
            Item::act(
                Line::from(vec![
                    Span::styled(format!("level {}   xp {}", r.level, r.xp), ui::strong()),
                    Span::styled(
                        if to_next <= 0 { "   ready to level up".to_string() } else { format!("   {to_next} xp to next level") },
                        if to_next <= 0 { ui::accent() } else { ui::dim() },
                    ),
                ]),
                s(SheetAct::Xp),
            )
            .detail("enter: add or remove xp"),
        );
        if to_next <= 0 {
            out.push(button("level up", s(SheetAct::LevelUp)));
        }
        if r.level > 1 && r.xp < xp_for_level(r.level) {
            out.push(button("de-level", s(SheetAct::DeLevel)));
        }

        // ---- special and status
        out.push(Item::blank());
        out.push(Item::head("special"));
        let strip: Vec<Span> = Attribute::ALL
            .iter()
            .map(|a| {
                let changed = eff.special[*a] != facts.special[*a];
                Span::styled(format!("{} {:>2}{}   ", a.abbreviation(), eff.special[*a], if changed { "*" } else { " " }), ui::strong())
            })
            .collect();
        let mut special_detail = String::new();
        for a in Attribute::ALL {
            if let Some(row) = c.catalog.special_info.iter().find(|x| x.id == a.id()) {
                special_detail.push_str(&format!("{}: {}\n\n", row.name, row.description));
            }
        }
        out.push(Item::act(Line::from(strip), s(SheetAct::Info)).detail(special_detail));
        if fallout_core::adrenaline_active(&facts) {
            out.push(Item::styled("* adrenaline rush: strength counts as 10 while hurt", ui::dim()));
        }
        if fallout_core::nerd_rage_active(&facts) {
            out.push(Item::styled("nerd rage: bonus dr and damage dice while under a quarter health", ui::dim()));
        }
        out.push(Item::act(field("luck points", &format!("{}/{}", r.luck_points, limits.max_luck_points)), s(SheetAct::Luck)).detail("left / right: spend or regain a luck point"));
        out.push(
            Item::act(field("health", &format!("{}/{}", r.current_health, limits.max_health)), s(SheetAct::Health))
                .detail("left / right: one less / more\nenter: type an amount (+5 heals, -3 is damage, =10 sets)"),
        );
        out.push(Item::act(field("radiation", &r.rad_points.to_string()), s(SheetAct::Rads)).detail("each one takes 1 off maximum hp\nleft / right: one less / more"));
        let def = defenses(&facts, &worn);
        for (k, v) in [
            ("defense", stats.defense.to_string()),
            ("initiative", stats.initiative.to_string()),
            ("melee damage", melee_text(&stats)),
            ("poison dr", resistance(def.poison)),
        ] {
            out.push(Item::text(Line::from(vec![Span::styled(format!("{k:<16}"), ui::dim()), Span::raw(v)])));
        }
        let fatigue = r.needs.total_fatigue() + facts.conditions.fatigue;
        let addictions = fallout_db::addictions_by_type(&c.conditions, &r.addictions);
        let addiction_names: Vec<String> = addictions
            .iter()
            .map(|(kind, list)| {
                c.conditions
                    .addiction_types
                    .get(kind)
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| list.iter().map(|id| c.catalog.names.consumables.get(id).cloned().unwrap_or_default()).collect::<Vec<_>>().join(", "))
            })
            .collect();
        let diseases: Vec<String> = r
            .diseases
            .iter()
            .filter_map(|d| c.conditions.diseases.iter().find(|x| x.id == *d))
            .map(|d| format!("{}: {}", d.name, d.effect))
            .collect();
        out.push(
            Item::act(field("fatigue", &fatigue.to_string()), s(SheetAct::Fatigue))
                .detail("enter: hunger, thirst, sleep and exposure"),
        );
        out.push(
            Item::act(field("diseases", &r.diseases.len().to_string()), s(SheetAct::Diseases))
                .detail(format!("{}\n\nenter: the diseases window", if diseases.is_empty() { "none".to_string() } else { diseases.join("\n") })),
        );
        out.push(
            Item::act(field("addictions", &addictions.len().to_string()), s(SheetAct::Addictions))
                .detail(format!("{}\n\nenter: the addictions window", if addiction_names.is_empty() { "none".to_string() } else { addiction_names.join("\n") })),
        );
        out.push(button("companion / allies", s(SheetAct::Allies)));
        if !c.effects.is_empty() {
            out.push(Item::blank());
            out.push(Item::head("active effects (enter ends one)"));
            for e in &c.effects {
                out.push(
                    Item::act(
                        format!("  {} ({}): {}", e.name, fallout_core::duration_label(&e.duration), e.effects.join(", ")),
                        s(SheetAct::Effect(e.id)),
                    )
                    .detail(format!("{}\n\n{}\n\nenter: this effect has run out", e.name, e.effects.join("\n"))),
                );
            }
        }

        // ---- damage resistance by location
        out.push(Item::blank());
        out.push(Item::head("damage resistance"));
        let d = &c.catalog.details;
        let frame = d.frame_worn(&r.apparel);
        for limb in Limb::active_for(facts.kind()) {
            let res = def.limbs.get(&limb).copied().unwrap_or_default();
            let mut line = vec![
                Span::styled(format!("  {:<11}", limb.name()), ui::strong()),
                Span::raw(format!("P {:>3}  E {:>3}  R {:>3}   ", res.physical, res.energy, resistance(res.radiation))),
            ];
            let wearing = if let Some(frame) = frame {
                r.apparel
                    .iter()
                    .find(|a| a.on_frame == Some(frame) && d.apparel.get(&a.apparel_id).is_some_and(|p| p.covers.contains(&limb)))
                    .map(|a| {
                        let name = c.catalog.names.apparel.get(&a.apparel_id).cloned().unwrap_or_default();
                        let broken = if d.piece_broken(a) { " broken" } else { "" };
                        format!("{name} {}/{}{broken}", d.piece_current_health(a), d.piece_health(a))
                    })
                    .unwrap_or_else(|| "no piece".to_string())
            } else {
                let list: Vec<&str> = worn.iter().filter(|p| p.covers.contains(&limb)).map(|p| p.name.as_str()).collect();
                if list.is_empty() { "-".to_string() } else { list.join(", ") }
            };
            line.push(Span::styled(wearing, ui::dim()));
            if let Some(slot) = crate::encounter_page::INJURY_SLOT_NAMES.iter().position(|n| *n == limb.name()) {
                let n = r.injuries[slot];
                if n > 0 {
                    line.push(Span::styled(if n > 1 { format!("  injured x{n}") } else { "  injured".to_string() }, ui::bad()));
                }
            }
            out.push(Item::text(Line::from(line)));
        }

        // ---- skills
        out.push(Item::blank());
        out.push(Item::head("skills"));
        for skill in Skill::ALL {
            let info = c.catalog.skill_info.iter().find(|x| x.id == skill.id());
            let tagged = plan.is_tagged(skill);
            let value = plan.effective(skill);
            let tn = eff.special[skill.attribute()] + value;
            out.push(
                Item::act(
                    Line::from(vec![
                        Span::styled(format!("  {} {:.<18}{value:.>2}", if tagged { '*' } else { ' ' }, skill.name()), if tagged { ui::strong() } else { ui::base() }),
                        Span::styled(format!("   {} TN {tn}", skill.attribute().abbreviation()), ui::dim()),
                    ]),
                    s(SheetAct::Info),
                )
                .detail(info.map(|i| format!("{}\n\nexamples: {}\n\n{}", i.name, i.examples, i.description)).unwrap_or_default()),
            );
        }

        // ---- weapons
        out.push(Item::blank());
        out.push(Item::head("weapons"));
        if r.weapons.is_empty() {
            out.push(Item::styled("  no weapons", ui::dim()));
        }
        for (i, w) in weapon_rows(&r.weapons, &facts, &plan, d, &c.catalog.names).iter().enumerate() {
            push_weapon(&mut out, w, s(SheetAct::Weapon(i)));
        }
        out.push(button("add / remove weapons", s(SheetAct::EditWeapons)));

        // ---- inventory
        out.push(Item::blank());
        out.push(Item::head("inventory"));
        out.push(Item::act(field("caps", &r.caps.to_string()), s(SheetAct::Caps)).detail("enter: add or remove caps"));
        for (slot, label) in ["common junk", "uncommon junk", "rare junk"].iter().enumerate() {
            out.push(Item::act(field(label, &r.junk[slot].to_string()), s(SheetAct::Junk(slot))).detail("left / right: one less / more"));
        }
        if r.specific_junk {
            for (m, n) in &r.materials {
                out.push(Item::act(field(&format!("  {}", m.name().to_lowercase()), &n.to_string()), s(SheetAct::Material(*m))).detail("left / right: one less / more"));
            }
            if let Some(text) = crate::junk_ui::generic_text(r) {
                out.push(button("say what the generic junk is", s(SheetAct::GuessJunk)).detail(&format!("{text} generic, which can't be used yet. enter: fill it in at random (the app's window lets you choose)")));
            }
        }
        let names = &c.catalog.names;
        let name_of = |m: &std::collections::HashMap<i64, String>, id: i64, what: &str| m.get(&id).cloned().unwrap_or_else(|| format!("{what} {id}"));
        if !r.apparel.is_empty() {
            out.push(Item::blank());
            out.push(Item::styled("apparel (enter: wear, mods, legendary; a frame: get in, pieces)", ui::strong()));
        }
        for (i, a) in r.apparel.iter().enumerate() {
            let is_frame = d.frames.contains(&a.apparel_id);
            let legendary = a.legendary_id.and_then(|l| d.armor_legendary.iter().find(|x| x.id == l));
            let base = name_of(&names.apparel, a.apparel_id, "apparel");
            let label = match legendary {
                Some(l) => format!("{} {base}", l.name),
                None => base,
            };
            let equipped = match a.on_frame {
                Some(f) => r.apparel.get(f).is_some_and(|x| x.equipped),
                None => a.equipped,
            };
            let mark = if is_frame {
                if a.equipped { "[in] " } else { "[out]" }
            } else if equipped {
                "[x]  "
            } else {
                "[ ]  "
            };
            let kind = d.apparel.get(&a.apparel_id).map(|p| p.kind.label()).unwrap_or("apparel");
            let weight = d.apparel_weight.get(&a.apparel_id).copied().unwrap_or(0);
            let mut detail = format!("{label} ({kind}), weight {weight}");
            let mods = crate::mods_window::apparel_mods_tooltip(d, &a.mod_ids);
            if !mods.is_empty() {
                detail.push_str(&format!("\n\n{mods}"));
            }
            if let Some(l) = legendary {
                detail.push_str(&format!("\n\nlegendary: {}: {}", l.name, l.effect));
            }
            if a.on_frame.is_some() {
                detail.push_str("\n\non a power armor frame (change the pieces from the frame)");
            }
            let style = if a.on_frame.is_some() { ui::dim() } else { ui::base() };
            out.push(Item::act(Line::styled(format!("  {mark} {label}"), style), s(SheetAct::Apparel(i))).detail(detail));
        }
        if !r.modules.is_empty() {
            out.push(Item::blank());
            out.push(Item::styled("robot modules (enter: fit / remove)", ui::strong()));
        }
        for (i, m) in r.modules.iter().enumerate() {
            out.push(Item::act(
                format!("  {} {}", ui::check(m.equipped), name_of(&names.robot_modules, m.module_id, "module")),
                s(SheetAct::Module(i)),
            ));
        }
        if !r.consumables.is_empty() {
            out.push(Item::blank());
            out.push(Item::styled("consumables (enter: use one)", ui::strong()));
        }
        for (id, qty) in &r.consumables {
            let info = c.consumable_info.get(id);
            let mut what: Vec<String> = Vec::new();
            if let Some(info) = info {
                if info.heals > 0 {
                    what.push(format!("heals {}", info.heals));
                }
                if info.rads > 0 {
                    what.push(format!("{} rads", info.rads));
                }
                what.extend(info.effects.iter().cloned());
            }
            let name = name_of(&names.consumables, *id, "consumable");
            let detail = match info {
                Some(info) => format!("{name}\n\n{} ({})", what.join(", "), fallout_core::duration_label(&info.duration)),
                None => name.clone(),
            };
            out.push(Item::act(format!("  {name} x{qty}"), s(SheetAct::Consumable(*id))).detail(detail));
        }
        let mut stacks: Vec<String> = Vec::new();
        for (id, q) in &r.ammo {
            stacks.push(format!("  {q} {}", name_of(&names.ammo, *id, "ammo")));
        }
        for (id, q) in &r.gear {
            stacks.push(format!("  {} x{q}", name_of(&names.gear, *id, "gear")));
        }
        for (n, w, q) in crate::mods_window::carried_rows(r, d, names) {
            stacks.push(format!("  {n} x{q} (mod, weight {w})"));
        }
        for m in &r.misc {
            stacks.push(format!("  {m}"));
        }
        if !stacks.is_empty() {
            out.push(Item::blank());
            out.push(Item::styled("ammo, gear and other items", ui::strong()));
            for l in stacks {
                out.push(Item::text(l));
            }
        }
        let junk = junk_weight(&facts) as i64;
        let weight = carried_weight(&record_inventory(r), d) + junk + crate::mods_window::carried_weight(r, d);
        out.push(Item::styled(format!("weight {weight} / {} (junk {junk})", stats.max_carry_weight), ui::dim()));
        out.push(button("add / remove items", s(SheetAct::EditItems)));

        // ---- traits and perks
        out.push(Item::blank());
        out.push(Item::head("traits"));
        for id in &r.trait_ids {
            let (name, description) = c.trait_text(*id);
            out.push(Item::act(format!("  {name}"), s(SheetAct::Info)).detail(format!("{name}\n\n{description}")));
        }
        out.push(Item::blank());
        let ranks: Vec<(i64, u32)> = r.perks.iter().map(|(k, v)| (*k, *v)).collect();
        self.taken_perk_rows(&mut out, &ranks, &plan, &r.trained, &r.perk_choices);
        for item in out.iter_mut() {
            if matches!(item.act, Some(Act::Info)) {
                item.act = Some(s(SheetAct::Info));
            }
        }

        out.push(button(&format!("publications read: {}", r.reading.len()), s(SheetAct::Reading)).detail("books and magazines, and the perks they teach"));

        // ---- notes and the rest
        out.push(Item::blank());
        out.push(Item::head("notes"));
        if r.notes.trim().is_empty() {
            out.push(Item::styled("  no notes", ui::dim()));
        } else {
            out.extend(ui::para(&r.notes, width, 2, ui::base()));
        }
        out.push(button("edit notes", s(SheetAct::Notes)));
        out.push(Item::blank());
        out.push(button("export to a file", s(SheetAct::Export)));
        out.push(button("main menu", s(SheetAct::Close)));
        out
    }

    // ---------------------------------------------------------------- keys

    /// A key press. `Exit::MainMenu` leaves the screen.
    pub fn key(&mut self, ev: &KeyEvent, runtime: &Runtime, db: &Db) -> Exit {
        self.status = None;
        if let Some(modal) = self.modal.take() {
            self.modal_key(modal, ev, runtime, db);
            return Exit::Stay;
        }
        let view = self.current_view();
        // page navigation
        if let View::Setup | View::Page(_) = view {
            match ev.code {
                KeyCode::Tab => {
                    self.go_next(runtime, db);
                    return Exit::Stay;
                }
                KeyCode::BackTab => {
                    self.go_back();
                    return Exit::Stay;
                }
                KeyCode::Esc => return Exit::MainMenu,
                _ => {}
            }
        }
        match (view, ev.code) {
            (View::Sheet, KeyCode::Esc) => return Exit::MainMenu,
            (View::Level, KeyCode::Esc) => {
                self.c.level_flow = None;
                return Exit::Stay;
            }
            (View::Level, KeyCode::Tab) => {
                self.level_act(lv::Act::Next, Key::Activate, runtime, db);
                return Exit::Stay;
            }
            (View::Level, KeyCode::BackTab) => {
                self.level_act(lv::Act::Back, Key::Activate, runtime, db);
                return Exit::Stay;
            }
            (View::Items | View::Mods | View::Frame | View::Legendary | View::Conditions | View::Allies, KeyCode::Esc) => {
                self.close_sub();
                return Exit::Stay;
            }
            (View::Addiction, KeyCode::Esc) => {
                // not rolled: no addiction
                self.c.addiction_prompt = None;
                return Exit::Stay;
            }
            (View::Sheet, KeyCode::Char('l')) => {
                self.sheet_act(SheetAct::LevelUp, Key::Activate, runtime, db);
                return Exit::Stay;
            }
            (View::Sheet, KeyCode::Char('n')) => {
                self.sheet_act(SheetAct::Notes, Key::Activate, runtime, db);
                return Exit::Stay;
            }
            (View::Sheet, KeyCode::Char('e')) => {
                self.sheet_act(SheetAct::Export, Key::Activate, runtime, db);
                return Exit::Stay;
            }
            _ => {}
        }
        let items = self.rows();
        self.cursor.settle(&items);
        if self.cursor.key(&items, ev) {
            return Exit::Stay;
        }
        let Some(act) = self.cursor.current(&items).copied() else {
            return Exit::Stay;
        };
        let key = match ev.code {
            // backspace drops a perk rank
            KeyCode::Backspace => Key::Dec,
            _ => match ui::row_key(ev) {
                Some(k) => k,
                None => return Exit::Stay,
            },
        };
        drop(items);
        let exit = self.act(act, key, runtime, db);
        if self.modal.is_none() && exit == Exit::Stay {
            self.refocus(act);
        }
        exit
    }

    /// Rows above the cursor can appear or go (a perk's choices): keep the
    /// cursor on the row it was on, or, after choosing a perk while
    /// levelling, move it to that perk's choices.
    fn refocus(&mut self, act: Act) {
        let items = self.rows();
        let chose_perk = matches!(act, Act::Level_(lv::Act::Perk(_)));
        let target = if chose_perk {
            items.iter().position(|i| {
                matches!(
                    i.act,
                    Some(Act::Level_(
                        lv::Act::Attr(_)
                            | lv::Act::SkilledTwo
                            | lv::Act::Undo(_)
                            | lv::Act::TagSkill
                            | lv::Act::Option(_)
                            | lv::Act::Take
                    ))
                )
            })
        } else {
            None
        };
        let target = target.or_else(|| {
            if items.get(self.cursor.pos).and_then(|i| i.act) == Some(act) {
                None
            } else {
                items.iter().position(|i| i.act == Some(act))
            }
        });
        if let Some(t) = target {
            self.cursor.pos = t;
            if t < self.cursor.top {
                self.cursor.top = t.saturating_sub(2);
            }
        }
    }

    fn go_next(&mut self, runtime: &Runtime, db: &Db) {
        match self.c.stage {
            Stage::Setup => self.c.stage = Stage::Page(Page::Origin),
            Stage::Page(page) => {
                let Some(next) = page.next() else {
                    return;
                };
                if !self.ready(page) {
                    self.status = Some("finish this page first".to_string());
                    return;
                }
                let proceed = match page {
                    Page::Origin => self.c.save_origin(runtime, db),
                    Page::Special => self.c.save_special(runtime, db),
                    Page::Skills => self.c.save_skills(runtime, db),
                    Page::Perks => self.c.save_perks(runtime, db),
                    Page::Background => self.c.save_background(runtime, db),
                    _ => true,
                };
                if proceed {
                    self.c.stage = Stage::Page(next);
                }
            }
        }
    }

    fn go_back(&mut self) {
        if let Stage::Page(page) = self.c.stage {
            self.c.stage = match page.prev() {
                Some(prev) => Stage::Page(prev),
                None => Stage::Setup,
            };
        }
    }

    fn act(&mut self, act: Act, key: Key, runtime: &Runtime, db: &Db) -> Exit {
        let activate = matches!(key, Key::Activate);
        match act {
            Act::Menu if activate => return Exit::MainMenu,
            Act::Prev if activate => self.go_back(),
            Act::Next if activate => self.go_next(runtime, db),
            Act::Accept if activate => {
                if self.c.accept(runtime, db) {
                    self.status = Some("character accepted".to_string());
                }
            }
            Act::Player if activate => {
                let ids: Vec<String> = self.c.players.iter().map(|p| p.id.clone()).collect();
                let opts = self.c.players.iter().map(|p| (p.username.clone(), true)).collect();
                let at = ids.iter().position(|i| *i == self.c.player_id).unwrap_or(0);
                self.modal = Some(Modal::Pick(Picker::new("player", opts).at(at), PickFor::Player(ids)));
            }
            Act::Party if activate => {
                let ids: Vec<String> = self.c.parties.iter().map(|p| p.id.clone()).collect();
                let opts = self.c.parties.iter().map(|p| (p.name.clone(), true)).collect();
                let at = ids.iter().position(|i| *i == self.c.party_id).unwrap_or(0);
                self.modal = Some(Modal::Pick(Picker::new("party", opts).at(at), PickFor::Party(ids)));
            }
            Act::NewPlayer if activate => {
                self.modal = Some(Modal::Type(Prompt::new("new player's name", ""), TypeFor::NewPlayer));
            }
            Act::NewParty if activate => {
                self.modal = Some(Modal::Type(Prompt::new("new party's name", self.c.new_party.clone()), TypeFor::NewParty));
            }
            Act::PartyBooks if activate => {
                let items = self.c.catalog.sourcebooks.iter().map(|b| (b.name.clone(), self.c.new_party_books.contains(&b.id))).collect();
                self.modal = Some(Modal::Check(Checklist::new("the new party's sourcebooks", items), CheckFor::PartyBooks));
            }
            Act::CreateParty if activate => {
                let c = &mut self.c;
                if !c.new_party.trim().is_empty() && !c.new_party_books.is_empty() {
                    match runtime.block_on(db.create_party(&c.new_party, &c.new_party_books)) {
                        Ok(id) => {
                            c.party_id = id;
                            c.new_party.clear();
                            c.reload_people(runtime, db);
                            self.status = Some("party created".to_string());
                        }
                        Err(e) => c.error = Some(e.to_string()),
                    }
                }
            }
            Act::Name if activate => {
                self.modal = Some(Modal::Type(Prompt::new("character name", self.c.draft.name.clone()), TypeFor::Name));
            }
            Act::Level => match key {
                Key::Inc => self.c.draft.set_level((self.c.draft.level + 1).min(100)),
                Key::Dec => self.c.draft.set_level(self.c.draft.level.saturating_sub(1).max(1)),
                Key::Activate => {
                    self.modal =
                        Some(Modal::Type(Prompt::new("starting level (1 to 100)", self.c.draft.level.to_string()), TypeFor::Level));
                }
                _ => {}
            },
            Act::Origin if activate => self.origin_picker(),
            Act::Ghoul if activate => {
                let can = self
                    .c
                    .draft
                    .origin_id()
                    .and_then(|id| self.c.catalog.origins.iter().find(|o| o.id == id))
                    .map(|o| o.can_ghoul)
                    .unwrap_or(false);
                let now = !self.c.draft.ghoul_checked();
                self.c.draft.set_ghoul(now, can);
            }
            Act::Trait(id) if activate => {
                if let Some(options) = self.c.origin_options() {
                    if !self.c.draft.toggle_pick(id, &options) {
                        self.status = Some("that many traits are chosen already: untick one first".to_string());
                    }
                }
            }
            Act::Special(a) => {
                if let Some(page) = self.c.special.as_mut() {
                    sp::act(page, a, key);
                }
            }
            Act::Skills(sk::Act::Tag(slot)) if activate => {
                if let Some(page) = self.c.skills.as_ref() {
                    if let Some(p) = sk::tag_picker(page, slot, &self.c.catalog.traits) {
                        self.modal = Some(Modal::Pick(p, PickFor::TagSlot(slot)));
                    }
                }
            }
            Act::Skills(a) => {
                if let Some(page) = self.c.skills.as_mut() {
                    sk::act(page, a, key);
                }
            }
            Act::Background(bg::Act::Choose) if activate => {
                if let Some(origin_id) = self.c.draft.origin_id() {
                    let books = self.c.party_books();
                    let trait_ids = self.c.final_trait_ids().unwrap_or_default();
                    let cat = &self.c.catalog;
                    let view = crate::background_page::BackgroundView {
                        backgrounds: &cat.backgrounds,
                        party_books: &books,
                        sourcebooks: &cat.sourcebooks,
                        names: &cat.names,
                        tables: &cat.tables,
                    };
                    let (p, ids) = bg::picker(&self.c.background, &view, origin_id, &trait_ids);
                    if ids.is_empty() {
                        self.status = Some("this origin has no backgrounds".to_string());
                    } else {
                        self.modal = Some(Modal::Pick(p, PickFor::Background(ids)));
                    }
                }
            }
            Act::Background(a) => {
                let books = self.c.party_books();
                let cat = &self.c.catalog;
                let view = crate::background_page::BackgroundView {
                    backgrounds: &cat.backgrounds,
                    party_books: &books,
                    sourcebooks: &cat.sourcebooks,
                    names: &cat.names,
                    tables: &cat.tables,
                };
                bg::act(&mut self.c.background, &view, a, key);
            }
            Act::PerkFilters if activate => {
                let any = self.publications();
                self.c.perk_filter.offer_publications(any);
                let items = lv::filter_list(&self.c.perk_filter, any);
                self.modal = Some(Modal::Check(Checklist::new("perk filters", items), CheckFor::PerkFilter));
            }
            Act::Perk(id) => self.perk_key(id, key),
            Act::Sheet(a) => {
                if a == SheetAct::Close && activate {
                    return Exit::MainMenu;
                }
                self.sheet_act(a, key, runtime, db);
            }
            Act::Level_(a) => self.level_act(a, key, runtime, db),
            Act::Items(a) => self.items_act(a, key, runtime, db),
            Act::Mods(a) => self.mods_act(a, key, runtime, db),
            Act::Gear(a) => self.gear_act(a, key, runtime, db),
            Act::Cond(a) => self.cond_act(a, key, runtime, db),
            Act::Roster(a) => self.roster_act(a, key, runtime, db),
            Act::Addiction(a) => self.addiction_act(a, key, runtime, db),
            _ => {}
        }
        Exit::Stay
    }

    fn origin_picker(&mut self) {
        let books = self.c.party_books();
        let mut options = Vec::new();
        let mut ids = Vec::new();
        for book in &self.c.catalog.sourcebooks {
            let list: Vec<_> = self.c.catalog.origins.iter().filter(|o| o.sourcebook_id == book.id).collect();
            if list.is_empty() {
                continue;
            }
            options.push((format!("-- {} --", book.name), false));
            ids.push(None);
            for o in list {
                let enabled = origin_enabled(o.sourcebook_id, &books);
                let label = if enabled { format!("  {}", o.name) } else { format!("  {} (off for this party)", o.name) };
                options.push((label, enabled));
                ids.push(Some(o.id));
            }
        }
        let at = self.c.draft.origin_id().and_then(|id| ids.iter().position(|x| *x == Some(id)));
        let mut p = Picker::new("origin", options);
        if let Some(at) = at {
            p = p.at(at);
        }
        self.modal = Some(Modal::Pick(p, PickFor::Origin(ids)));
    }

    // ------------------------------------------------------------- perks

    fn perk_key(&mut self, id: i64, key: Key) {
        let action = match key {
            Key::Activate | Key::Inc => crate::perk_page::PerkAction::Take(id),
            Key::Dec => crate::perk_page::PerkAction::Drop(id),
            Key::Char('f') => crate::perk_page::PerkAction::Flag(id),
            _ => return,
        };
        // the same checks as the GUI's buttons
        if let crate::perk_page::PerkAction::Take(_) = action {
            let Some(facts) = self.c.perk_facts() else {
                return;
            };
            let books = self.c.enabled_books();
            let Some(perk) = self.c.catalog.perks.iter().find(|p| p.id == id) else {
                return;
            };
            let blockers = fallout_core::check_take(perk, &facts, &books);
            let total = fallout_core::derived::perk_slots(facts.level, &facts.trait_ids);
            let taken: u32 = self.c.perk_ranks.values().sum();
            if !blockers.is_empty() {
                let reasons: Vec<String> = blockers.iter().map(|b| b.to_string()).collect();
                self.status = Some(format!("can't take {}: {}", perk.name, reasons.join("; ")));
                return;
            }
            if taken >= total {
                self.status = Some("no perk picks left: drop one first".to_string());
                return;
            }
        }
        if let crate::perk_page::PerkAction::Drop(_) = action {
            if self.c.perk_ranks.get(&id).copied().unwrap_or(0) == 0 {
                return;
            }
        }
        self.c.perk_action(action);
        self.open_pending();
    }

    /// The perk needs a decision: ask for it (the GUI's pop-up).
    fn open_pending(&mut self) {
        let Some(pending) = self.c.pending.clone() else {
            return;
        };
        let modal = match pending {
            Pending::Intense { drop, .. } => {
                let (Some(special), Some(now)) = (self.c.special.as_ref(), self.c.special.as_ref().and_then(|s| s.final_special())) else {
                    self.c.pending = None;
                    return;
                };
                let mut options = Vec::new();
                for a in Attribute::ALL {
                    let enabled = if drop { special.trained().contains(&a) } else { special.can_train(a) };
                    let target = if drop { now[a] - 1 } else { now[a] + 1 };
                    options.push((format!("{}: {} -> {}", a.name(), now[a], target), enabled));
                }
                let mut p = Picker::new(
                    if drop { "intense training: lower an attribute" } else { "intense training: raise an attribute" },
                    options,
                );
                if !drop {
                    p = p.with_note("raising Intelligence changes your skill points: adjust the skill page afterwards");
                }
                Modal::Pick(p, PickFor::Intense(Attribute::ALL.to_vec()))
            }
            Pending::Skilled { drop: true, .. } => {
                let Some(plan) = self.c.skills.as_ref().map(|s| s.plan()) else {
                    return;
                };
                let options = plan.skilled_choices().iter().map(|c| (super::describe_skilled(c), true)).collect();
                Modal::Pick(Picker::new("skilled: undo a selection", options), PickFor::SkilledUndo)
            }
            Pending::Skilled { drop: false, .. } => Modal::Pick(
                Picker::new(
                    "skilled: add skill ranks",
                    vec![("+2 ranks in one skill".to_string(), true), ("+1 rank in each of two skills".to_string(), true)],
                )
                .with_note("a skill cannot end up over its maximum"),
                PickFor::SkilledForm,
            ),
            Pending::Tag { drop: false, .. } => {
                let Some(plan) = self.c.skills.as_ref().map(|s| s.plan()) else {
                    return;
                };
                let options = plan.perk_tag_options();
                let labels = options.iter().map(|s| (s.name().to_string(), true)).collect();
                Modal::Pick(
                    Picker::new("tag!: choose a skill to tag", labels)
                        .with_note("if the +2 would put the skill over its maximum, ranks go back to your pool"),
                    PickFor::PerkTag(options),
                )
            }
            Pending::Tag { drop: true, .. } => {
                let Some(plan) = self.c.skills.as_ref().map(|s| s.plan()) else {
                    return;
                };
                let tagged = plan
                    .tagged()
                    .iter()
                    .rev()
                    .find(|(_, source)| matches!(source, TagSource::Perk(_)))
                    .map(|(skill, _)| skill.name());
                let text = match tagged {
                    Some(name) => format!("remove the tag from {name}"),
                    None => "remove the extra tag slot".to_string(),
                };
                Modal::Pick(Picker::new("tag!: remove the tag", vec![(text, plan.perk_tag_count() > 0)]), PickFor::Confirm)
            }
            Pending::Either { perk_id, drop: false, .. } => {
                let PerkKind::Either(a, b) = perk_kind(perk_id) else {
                    return;
                };
                Modal::Pick(Picker::new("choose an option", vec![(a.to_string(), true), (b.to_string(), true)]), PickFor::Either)
            }
            Pending::Either { perk_id, drop: true, .. } => {
                let current = self.c.perk_choices.get(&perk_id).cloned().unwrap_or_else(|| "none".to_string());
                Modal::Pick(Picker::new("remove the choice", vec![(format!("remove: {current}"), true)]), PickFor::Confirm)
            }
        };
        self.modal = Some(modal);
    }

    fn finish_pending(&mut self) {
        if let Some(p) = self.c.pending.take() {
            self.c.apply_pending(p);
        }
    }

    // ------------------------------------------------------------- sheet

    fn sheet_limits(&self) -> (i64, i64) {
        let Some(r) = self.c.sheet.as_ref() else {
            return (0, 0);
        };
        let Some(special) = r.special else {
            return (0, 0);
        };
        let stats = derive(&self.c.sheet_facts(r, special));
        (stats.max_luck_points as i64, stats.max_health as i64)
    }

    fn apply(&mut self, action: SheetAction, runtime: &Runtime, db: &Db) {
        let (_, hp) = self.sheet_limits();
        self.c.apply_sheet_action(runtime, db, action, hp);
    }

    fn sheet_act(&mut self, a: SheetAct, key: Key, runtime: &Runtime, db: &Db) {
        let activate = matches!(key, Key::Activate);
        let step = match key {
            Key::Inc => Some(1),
            Key::Dec => Some(-1),
            _ => None,
        };
        let Some(r) = self.c.sheet.as_ref() else {
            return;
        };
        match a {
            SheetAct::Info => {}
            SheetAct::Xp if activate => {
                self.modal = Some(Modal::Type(
                    Prompt::new("add / remove xp", "").with_note(format!("currently {}: +50 adds, -20 removes, =100 sets", r.xp)),
                    TypeFor::Xp,
                ));
            }
            SheetAct::Caps if activate => {
                self.modal = Some(Modal::Type(
                    Prompt::new("add / remove caps", "").with_note(format!("currently {}: +50 adds, -20 removes, =100 sets", r.caps)),
                    TypeFor::Caps,
                ));
            }
            SheetAct::LevelUp if activate => {
                if xp_to_next_level(r.level, r.xp) > 0 {
                    self.status = Some("not enough xp for the next level yet".to_string());
                } else {
                    self.apply(SheetAction::LevelUp, runtime, db);
                }
            }
            SheetAct::DeLevel if activate => self.apply(SheetAction::DeLevel, runtime, db),
            SheetAct::Luck => {
                if let Some(d) = step {
                    self.apply(SheetAction::Luck(d), runtime, db);
                }
            }
            SheetAct::Health => {
                if let Some(d) = step {
                    self.apply(SheetAction::Health(d), runtime, db);
                } else if activate {
                    let (_, max) = self.sheet_limits();
                    self.modal = Some(Modal::Type(
                        Prompt::new("health", "").with_note(format!(
                            "currently {}/{max}: +5 heals, -3 is damage, =10 sets",
                            r.current_health
                        )),
                        TypeFor::Health,
                    ));
                }
            }
            SheetAct::Rads => {
                if let Some(d) = step {
                    self.apply(SheetAction::Rads(d), runtime, db);
                }
            }
            SheetAct::Junk(slot) => {
                if let Some(d) = step {
                    self.apply(SheetAction::Junk(slot, d), runtime, db);
                }
            }
            SheetAct::Material(m) => {
                if let Some(d) = step {
                    self.apply(SheetAction::Material(m, d), runtime, db);
                }
            }
            SheetAct::GuessJunk if activate => self.c.guess_junk(runtime, db),
            SheetAct::Effect(id) if activate => self.apply(SheetAction::EndEffect(id), runtime, db),
            SheetAct::Apparel(i) if activate => self.apparel_menu(i),
            SheetAct::Weapon(i) if activate => self.weapon_menu(i),
            SheetAct::EditWeapons if activate => self.apply(SheetAction::EditWeapons, runtime, db),
            SheetAct::EditItems if activate => self.apply(SheetAction::EditItems, runtime, db),
            SheetAct::Fatigue if activate => self.apply(SheetAction::OpenFatigue, runtime, db),
            SheetAct::Diseases if activate => self.apply(SheetAction::OpenDiseases, runtime, db),
            SheetAct::Addictions if activate => self.apply(SheetAction::OpenAddictions, runtime, db),
            SheetAct::Reading if activate => self.apply(SheetAction::OpenReading, runtime, db),
            SheetAct::Allies if activate => self.apply(SheetAction::Allies, runtime, db),
            SheetAct::Module(i) if activate => self.apply(SheetAction::ToggleModule(i), runtime, db),
            SheetAct::Consumable(id) if activate => {
                // Chem Suppressant opens the addictions window, as in the GUI
                self.apply(SheetAction::UseConsumable(id), runtime, db);
            }
            SheetAct::Notes if activate => {
                self.modal = Some(Modal::Type(Prompt::new("notes", r.notes.clone()).multiline(), TypeFor::Notes));
            }
            SheetAct::Export if activate => {
                self.modal = Some(Modal::Type(
                    Prompt::new("export character", default_export_path(&r.name)).with_note("save the character as a JSON file at:"),
                    TypeFor::Export,
                ));
            }
            _ => {}
        }
    }

    fn export(&mut self, path: String, overwrite: bool) {
        let Some(r) = self.c.sheet.as_ref() else {
            return;
        };
        let path = path.trim().to_string();
        if path.is_empty() {
            return;
        }
        if std::path::Path::new(&path).exists() && !overwrite {
            self.modal = Some(Modal::Pick(
                Picker::new("that file exists", vec![("overwrite it".to_string(), true), ("cancel".to_string(), true)]),
                PickFor::Overwrite(path),
            ));
            return;
        }
        let player = self.c.players.iter().find(|p| p.id == r.player_id).map(|p| p.username.as_str()).unwrap_or("");
        let party = self.c.parties.iter().find(|p| p.id == r.party_id).map(|p| p.name.as_str()).unwrap_or("");
        let text = export_character(r, player, party);
        self.status = Some(match std::fs::write(&path, text) {
            Ok(()) => format!("saved {path}"),
            Err(e) => format!("could not save: {e}"),
        });
    }

    // ------------------------------------------------------ sub-screens

    /// Esc on a sub-screen: back to the sheet.
    fn close_sub(&mut self) {
        let c = &mut self.c;
        if c.items_window.take().is_some()
            || c.mods_window.take().is_some()
            || c.frame_window.take().is_some()
            || c.legendary_window.take().is_some()
            || c.conditions_window.take().is_some()
        {
            c.frame_note = None;
            return;
        }
        c.allies_window = None;
    }

    fn weapon_menu(&mut self, i: usize) {
        let Some(r) = self.c.sheet.as_ref() else {
            return;
        };
        let Some(w) = r.weapons.get(i) else {
            return;
        };
        let d = &self.c.catalog.details;
        let name = d.weapons.get(&w.weapon_id).map(|x| x.name.clone()).unwrap_or_else(|| "weapon".into());
        let mut opts = Vec::new();
        let mut labels = Vec::new();
        if d.weapon_mod_slots.contains_key(&w.weapon_id) {
            opts.push(ItemMenu::Mods);
            labels.push((format!("mods ({} on)", w.mod_ids.len()), true));
        }
        opts.push(ItemMenu::Legendary);
        labels.push(("legendary effect".to_string(), true));
        self.modal = Some(Modal::Pick(Picker::new(name, labels), PickFor::WeaponMenu(i, opts)));
    }

    fn apparel_menu(&mut self, i: usize) {
        let Some(r) = self.c.sheet.as_ref() else {
            return;
        };
        let Some(a) = r.apparel.get(i) else {
            return;
        };
        let d = &self.c.catalog.details;
        let name = self.c.catalog.names.apparel.get(&a.apparel_id).cloned().unwrap_or_else(|| "apparel".into());
        let mut opts = Vec::new();
        let mut labels = Vec::new();
        if d.frames.contains(&a.apparel_id) {
            opts.push(ItemMenu::Toggle);
            labels.push((if a.equipped { "get out".to_string() } else { "get in".to_string() }, true));
            opts.push(ItemMenu::Pieces);
            labels.push(("pieces on the frame".to_string(), true));
        } else {
            if a.on_frame.is_none() {
                opts.push(ItemMenu::Toggle);
                labels.push((if a.equipped { "take off".to_string() } else { "wear".to_string() }, true));
            }
            if d.apparel_mod_slots.contains_key(&a.apparel_id) {
                opts.push(ItemMenu::Mods);
                labels.push((format!("mods ({} on)", a.mod_ids.len()), true));
            }
            opts.push(ItemMenu::Legendary);
            labels.push(("legendary effect".to_string(), true));
        }
        let mut p = Picker::new(name, labels);
        if a.on_frame.is_some() {
            p = p.with_note("on a power armor frame: take it off from the frame's pieces");
        }
        self.modal = Some(Modal::Pick(p, PickFor::ApparelMenu(i, opts)));
    }

    fn confirm(&mut self, question: String, what: PickFor) {
        self.modal = Some(Modal::Pick(
            Picker::new(format!("{question}?"), vec![("yes".to_string(), true), ("no".to_string(), true)]),
            what,
        ));
    }

    fn items_act(&mut self, a: items::Act, key: Key, runtime: &Runtime, db: &Db) {
        let out = {
            let (Some(state), Some(record)) = (self.c.items_window.as_mut(), self.c.sheet.as_ref()) else {
                return;
            };
            let view = ItemsView { record, names: &self.c.catalog.names, details: &self.c.catalog.details };
            items::act(&view, state, a, key)
        };
        match out {
            items::Out::None => {}
            items::Out::Do(action) => self.c.apply_item_action(runtime, db, action),
            items::Out::Confirm(q, action) => self.confirm(q, PickFor::ItemConfirm(action)),
            items::Out::Search => {
                let current = self.c.items_window.as_ref().map(items::filter).unwrap_or_default();
                self.modal = Some(Modal::Type(Prompt::new("search", current), TypeFor::ItemSearch));
            }
            items::Out::NewMisc => {
                self.modal = Some(Modal::Type(Prompt::new("a custom item", ""), TypeFor::NewMisc));
            }
            items::Out::Close => self.c.items_window = None,
        }
    }

    fn mods_act(&mut self, a: mods::Act, key: Key, runtime: &Runtime, db: &Db) {
        let out = {
            let (Some(state), Some(record)) = (self.c.mods_window.as_ref(), self.c.sheet.as_ref()) else {
                return;
            };
            let view = ModsView { record, details: &self.c.catalog.details, names: &self.c.catalog.names };
            mods::act(&view, state, a, key)
        };
        match out {
            mods::Out::None => {}
            mods::Out::Note(n) => self.status = Some(n),
            mods::Out::Do(action) => self.c.apply_mod_action(runtime, db, action),
            mods::Out::Close => self.c.mods_window = None,
        }
    }

    fn gear_act(&mut self, a: gear::Act, key: Key, runtime: &Runtime, db: &Db) {
        let out = {
            let Some(record) = self.c.sheet.as_ref() else {
                return;
            };
            let view = GearView { record, details: &self.c.catalog.details, names: &self.c.catalog.names };
            if let Some(frame) = self.c.frame_window {
                gear::frame_act(&view, frame, a, key)
            } else if let Some(w) = self.c.legendary_window.as_mut() {
                gear::legendary_act(&view, w, a, key)
            } else {
                return;
            }
        };
        match out {
            gear::Out::None => {}
            gear::Out::Frame(action) => self.c.apply_gear(runtime, db, Some(action), None),
            gear::Out::Confirm(q, action) => self.confirm(q, PickFor::FrameConfirm(action)),
            gear::Out::Legendary(chosen) => self.c.apply_gear(runtime, db, None, Some(chosen)),
            gear::Out::PieceHealth(i) => {
                let note = self
                    .c
                    .sheet
                    .as_ref()
                    .and_then(|r| r.apparel.get(i))
                    .map(|p| {
                        let d = &self.c.catalog.details;
                        format!("currently {}/{}: +5 repairs, -3 is damage, =10 sets", d.piece_current_health(p), d.piece_health(p))
                    })
                    .unwrap_or_default();
                self.modal = Some(Modal::Type(Prompt::new("piece health", "").with_note(note), TypeFor::PieceHealth(i)));
            }
            gear::Out::Search => {
                let current = self.c.legendary_window.as_ref().map(gear::filter).unwrap_or_default();
                self.modal = Some(Modal::Type(Prompt::new("search", current), TypeFor::LegendarySearch));
            }
            gear::Out::Close => {
                self.c.frame_window = None;
                self.c.legendary_window = None;
                self.c.frame_note = None;
            }
        }
    }

    fn cond_act(&mut self, a: cond::Act, key: Key, runtime: &Runtime, db: &Db) {
        let Some(mut w) = self.c.conditions_window.take() else {
            return;
        };
        // (what to do, the choices a picker offers)
        let (out, addictive, diseases, reading) = match self.c.sheet.as_ref() {
            Some(record) => {
                let view = self.c.conditions_view(record);
                let out = cond::act(&view, &mut w, a, key);
                (out, cond::addictive(&view), cond::disease_options(&view), cond::reading_options(&view))
            }
            None => (cond::Out::None, Vec::new(), Vec::new(), Vec::new()),
        };
        self.c.conditions_window = Some(w);
        match out {
            cond::Out::PickAddiction => {
                let ids: Vec<i64> = addictive.iter().map(|(id, _)| *id).collect();
                let labels = addictive.into_iter().map(|(_, n)| (n, true)).collect();
                self.modal = Some(Modal::Pick(Picker::new("addicted to", labels), PickFor::AddAddiction(ids)));
            }
            cond::Out::PickDisease => {
                let ids: Vec<i64> = diseases.iter().map(|(id, _, _)| *id).collect();
                let labels = diseases.into_iter().map(|(_, n, ok)| (n, ok)).collect();
                self.modal = Some(Modal::Pick(Picker::new("catch which disease", labels), PickFor::AddDisease(ids)));
            }
            cond::Out::PickReading => {
                let ids: Vec<i64> = reading.iter().map(|(id, _, _)| *id).collect();
                let labels = reading.into_iter().map(|(_, n, ok)| (n, ok)).collect();
                self.modal = Some(Modal::Pick(Picker::new("they read", labels), PickFor::AddReading(ids)));
            }
            cond::Out::Do(action) => self.c.apply_condition_action(runtime, db, action),
            cond::Out::Confirm(q, action) => self.confirm(q, PickFor::CondConfirm(action)),
            cond::Out::Close => self.c.conditions_window = None,
            cond::Out::None => {}
        }
    }

    fn roster_act(&mut self, a: roster::Act, key: Key, runtime: &Runtime, db: &Db) {
        let Some(r) = self.c.allies_window.as_mut() else {
            return;
        };
        match roster::act(r, a, key, runtime, db) {
            roster::Out::None => {}
            roster::Out::Close => self.c.allies_window = None,
            roster::Out::Pick(p, what) => self.modal = Some(Modal::Pick(p, PickFor::Roster(what))),
            roster::Out::Type(p, what) => self.modal = Some(Modal::Type(p, TypeFor::Roster(what))),
        }
    }

    // ---------------------------------------------------------- level up

    fn level_act(&mut self, a: lv::Act, key: Key, runtime: &Runtime, db: &Db) {
        let books = self.c.enabled_books();
        let out = {
            let (Some(flow), Some(record)) = (self.c.level_flow.as_mut(), self.c.sheet.as_ref()) else {
                return;
            };
            let ctx = FlowCtx { record, perks: &self.c.catalog.perks, books: &books };
            lv::act(flow, &ctx, a, key)
        };
        match out {
            lv::Out::None => {}
            lv::Out::Note(n) => self.status = Some(n),
            lv::Out::Cancel => self.c.level_flow = None,
            lv::Out::Filters => {
                if let (Some(flow), Some(record)) = (self.c.level_flow.as_ref(), self.c.sheet.as_ref()) {
                    let ctx = FlowCtx { record, perks: &self.c.catalog.perks, books: &books };
                    self.modal = Some(Modal::Check(Checklist::new("perk filters", lv::filter_items(flow, &ctx)), CheckFor::LevelFilter));
                }
            }
            lv::Out::Pick(p, which, skills) => self.modal = Some(Modal::Pick(p, PickFor::Level(which, skills))),
            lv::Out::ToggleFlag(perk) => self.c.toggle_flag(runtime, db, perk),
            lv::Out::Apply => self.apply_level(runtime, db),
        }
    }

    /// Writes the finished level change.
    fn apply_level(&mut self, runtime: &Runtime, db: &Db) {
        self.status = if self.c.finish_level(runtime, db) {
            self.c.sheet.as_ref().map(|r| format!("now level {}", r.level))
        } else {
            self.c.sheet_note.take()
        };
    }

    // --------------------------------------------------------- addiction

    fn addiction_act(&mut self, a: addiction::Act, key: Key, runtime: &Runtime, db: &Db) {
        let Some(prompt) = self.c.addiction_prompt.as_mut() else {
            return;
        };
        match addiction::act(prompt, a, key) {
            PromptOutcome::Open => {}
            PromptOutcome::NotAddicted => self.c.addiction_prompt = None,
            PromptOutcome::Addicted => {
                let cid = prompt.consumable_id;
                self.c.addiction_prompt = None;
                let Some(id) = self.c.sheet.as_ref().map(|r| r.id.clone()) else {
                    return;
                };
                match runtime.block_on(db.add_addiction(&id, cid)).and_then(|()| runtime.block_on(db.load_character(&id))) {
                    Ok(record) => self.c.sheet = Some(record),
                    Err(e) => self.status = Some(format!("could not save the addiction: {e}")),
                }
            }
        }
    }

    // ------------------------------------------------------------ modals

    fn modal_key(&mut self, modal: Modal, ev: &KeyEvent, runtime: &Runtime, db: &Db) {
        match modal {
            Modal::Pick(mut p, what) => match p.key(ev) {
                Picked::Open => self.modal = Some(Modal::Pick(p, what)),
                Picked::Cancel => {
                    // a perk's decision was not made: nothing changes
                    self.c.pending = None;
                }
                Picked::Chosen(i) => self.picked(what, i, runtime, db),
            },
            Modal::Type(mut p, what) => match p.key(ev) {
                Typed::Open => self.modal = Some(Modal::Type(p, what)),
                Typed::Cancel => {}
                Typed::Done(text) => self.typed(what, text, runtime, db),
            },
            Modal::Check(mut list, what) => {
                let mut close = false;
                if let Some(i) = list.key(ev, &mut close) {
                    match what {
                        CheckFor::PartyBooks => {
                            if let Some(book) = self.c.catalog.sourcebooks.get(i) {
                                let id = book.id;
                                if self.c.new_party_books.contains(&id) {
                                    self.c.new_party_books.retain(|b| *b != id);
                                } else {
                                    self.c.new_party_books.push(id);
                                }
                            }
                            list.items = self
                                .c
                                .catalog
                                .sourcebooks
                                .iter()
                                .map(|b| (b.name.clone(), self.c.new_party_books.contains(&b.id)))
                                .collect();
                        }
                        CheckFor::PerkFilter => {
                            lv::toggle(&mut self.c.perk_filter, i);
                            list.items = lv::filter_list(&self.c.perk_filter, self.publications());
                        }
                        CheckFor::LevelFilter => {
                            let books = self.c.enabled_books();
                            if let (Some(flow), Some(record)) = (self.c.level_flow.as_mut(), self.c.sheet.as_ref()) {
                                lv::toggle_filter(flow, i);
                                list.items = lv::filter_items(flow, &FlowCtx { record, perks: &self.c.catalog.perks, books: &books });
                            }
                        }
                    }
                }
                if !close {
                    self.modal = Some(Modal::Check(list, what));
                }
            }
        }
    }

    fn picked(&mut self, what: PickFor, i: usize, runtime: &Runtime, db: &Db) {
        match what {
            PickFor::Player(ids) => {
                if let Some(id) = ids.get(i) {
                    self.c.player_id = id.clone();
                }
            }
            PickFor::Party(ids) => {
                if let Some(id) = ids.get(i) {
                    self.c.party_id = id.clone();
                }
            }
            PickFor::Origin(ids) => {
                if let Some(Some(id)) = ids.get(i) {
                    self.c.draft.select_origin(*id);
                }
            }
            PickFor::Background(ids) => {
                if let Some(id) = ids.get(i) {
                    let books = self.c.party_books();
                    let cat = &self.c.catalog;
                    let view = crate::background_page::BackgroundView {
                        backgrounds: &cat.backgrounds,
                        party_books: &books,
                        sourcebooks: &cat.sourcebooks,
                        names: &cat.names,
                        tables: &cat.tables,
                    };
                    bg::choose(&mut self.c.background, runtime, db, &view, *id);
                }
            }
            PickFor::TagSlot(slot) => {
                if let Some(page) = self.c.skills.as_mut() {
                    sk::set_tag_index(page, slot, i);
                }
            }
            PickFor::Intense(list) => {
                if let (Some(Pending::Intense { choice, .. }), Some(a)) = (self.c.pending.as_mut(), list.get(i)) {
                    *choice = Some(*a);
                }
                self.finish_pending();
            }
            PickFor::SkilledUndo => {
                if let Some(Pending::Skilled { undo, .. }) = self.c.pending.as_mut() {
                    *undo = Some(i);
                }
                self.finish_pending();
            }
            PickFor::SkilledForm => {
                let two_skills = i == 1;
                if let Some(Pending::Skilled { two, .. }) = self.c.pending.as_mut() {
                    *two = two_skills;
                }
                let Some(plan) = self.c.skills.as_ref().map(|s| s.plan()) else {
                    return;
                };
                let options = plan.skilled_options(if two_skills { 1 } else { 2 });
                let labels = options.iter().map(|s| (s.name().to_string(), true)).collect();
                self.modal = Some(Modal::Pick(Picker::new("skilled: skill", labels), PickFor::SkilledFirst(options)));
            }
            PickFor::SkilledFirst(options) => {
                let Some(skill) = options.get(i).copied() else {
                    return;
                };
                let mut two_skills = false;
                if let Some(Pending::Skilled { first, two, .. }) = self.c.pending.as_mut() {
                    *first = Some(skill);
                    two_skills = *two;
                }
                if two_skills {
                    let others: Vec<Skill> = options.iter().copied().filter(|s| *s != skill).collect();
                    let labels = others.iter().map(|s| (s.name().to_string(), true)).collect();
                    self.modal = Some(Modal::Pick(Picker::new("skilled: second skill", labels), PickFor::SkilledSecond(others)));
                } else {
                    self.finish_pending();
                }
            }
            PickFor::SkilledSecond(options) => {
                if let (Some(Pending::Skilled { second, .. }), Some(s)) = (self.c.pending.as_mut(), options.get(i)) {
                    *second = Some(*s);
                }
                self.finish_pending();
            }
            PickFor::PerkTag(options) => {
                if let (Some(Pending::Tag { choice, .. }), Some(s)) = (self.c.pending.as_mut(), options.get(i)) {
                    *choice = Some(*s);
                }
                self.finish_pending();
            }
            PickFor::Either => {
                if let Some(Pending::Either { choice, .. }) = self.c.pending.as_mut() {
                    *choice = Some(i);
                }
                self.finish_pending();
            }
            PickFor::Confirm => self.finish_pending(),
            PickFor::Level(which, skills) => {
                if let (Some(flow), Some(skill)) = (self.c.level_flow.as_mut(), skills.get(i)) {
                    lv::picked(flow, which, *skill);
                }
            }
            PickFor::WeaponMenu(index, opts) => match opts.get(i) {
                Some(ItemMenu::Mods) => self.apply(SheetAction::EditWeaponMods(index), runtime, db),
                Some(ItemMenu::Legendary) => self.apply(SheetAction::WeaponLegendary(index), runtime, db),
                _ => {}
            },
            PickFor::ApparelMenu(index, opts) => match opts.get(i) {
                Some(ItemMenu::Toggle) => self.apply(SheetAction::ToggleApparel(index), runtime, db),
                Some(ItemMenu::Pieces) => self.apply(SheetAction::EditFrame(index), runtime, db),
                Some(ItemMenu::Mods) => self.apply(SheetAction::EditApparelMods(index), runtime, db),
                Some(ItemMenu::Legendary) => self.apply(SheetAction::ApparelLegendary(index), runtime, db),
                None => {}
            },
            PickFor::ItemConfirm(action) => {
                if i == 0 {
                    self.c.apply_item_action(runtime, db, action);
                }
            }
            PickFor::FrameConfirm(action) => {
                if i == 0 {
                    self.c.apply_gear(runtime, db, Some(action), None);
                }
            }
            PickFor::CondConfirm(action) => {
                if i == 0 {
                    self.c.apply_condition_action(runtime, db, action);
                }
            }
            PickFor::AddAddiction(list) => {
                if let Some(id) = list.get(i) {
                    self.c.apply_condition_action(runtime, db, ConditionAction::AddAddiction(*id));
                }
            }
            PickFor::AddDisease(list) => {
                if let Some(id) = list.get(i) {
                    self.c.apply_condition_action(runtime, db, ConditionAction::AddDisease(*id));
                }
            }
            PickFor::AddReading(list) => {
                if let Some(id) = list.get(i) {
                    self.c.apply_condition_action(runtime, db, ConditionAction::Read(*id, true));
                }
            }
            PickFor::Roster(pick) => {
                if let Some(r) = self.c.allies_window.as_mut() {
                    if let Some((p, next)) = roster::picked(r, pick, i, runtime, db) {
                        self.modal = Some(Modal::Pick(p, PickFor::Roster(next)));
                    }
                }
            }
            PickFor::Overwrite(path) => {
                if i == 0 {
                    self.export(path, true);
                }
            }
        }
    }

    fn typed(&mut self, what: TypeFor, text: String, runtime: &Runtime, db: &Db) {
        match what {
            TypeFor::NewPlayer => {
                if text.trim().is_empty() {
                    return;
                }
                match runtime.block_on(db.create_player(&text)) {
                    Ok(id) => {
                        self.c.player_id = id;
                        self.c.reload_people(runtime, db);
                        self.status = Some("player created".to_string());
                    }
                    Err(e) => self.c.error = Some(e.to_string()),
                }
            }
            TypeFor::NewParty => self.c.new_party = text,
            TypeFor::Name => self.c.draft.name = text,
            TypeFor::Level => match text.trim().parse::<u32>() {
                Ok(n) if (1..=100).contains(&n) => self.c.draft.set_level(n),
                _ => self.status = Some("a level from 1 to 100".to_string()),
            },
            TypeFor::Xp | TypeFor::Caps => {
                let Some(r) = self.c.sheet.as_mut() else {
                    return;
                };
                let is_xp = matches!(what, TypeFor::Xp);
                let current = if is_xp { r.xp as i64 } else { r.caps };
                let Some(value) = amount(&text, current) else {
                    self.status = Some("type a number: +50 adds, -20 removes, =100 sets".to_string());
                    return;
                };
                let value = value.max(0);
                let id = r.id.clone();
                let result =
                    if is_xp { runtime.block_on(db.set_xp(&id, value)) } else { runtime.block_on(db.set_caps(&id, value)) };
                match result {
                    Ok(()) => {
                        if is_xp {
                            r.xp = value as u64;
                        } else {
                            r.caps = value;
                        }
                    }
                    Err(e) => self.status = Some(format!("could not save that: {e}")),
                }
            }
            TypeFor::Health => {
                let (_, max) = self.sheet_limits();
                let Some(r) = self.c.sheet.as_mut() else {
                    return;
                };
                let Some(value) = amount(&text, r.current_health) else {
                    self.status = Some("type a number: +5 heals, -3 is damage, =10 sets".to_string());
                    return;
                };
                let value = value.clamp(0, max.max(0));
                let id = r.id.clone();
                match runtime.block_on(db.set_current_health(&id, value)) {
                    Ok(()) => r.current_health = value,
                    Err(e) => self.status = Some(format!("could not save that: {e}")),
                }
            }
            TypeFor::Notes => {
                let Some(r) = self.c.sheet.as_mut() else {
                    return;
                };
                let id = r.id.clone();
                match runtime.block_on(db.set_notes(&id, &text)) {
                    Ok(()) => r.notes = text,
                    Err(e) => self.status = Some(format!("could not save the notes: {e}")),
                }
            }
            TypeFor::Export => self.export(text, false),
            TypeFor::ItemSearch => {
                if let Some(state) = self.c.items_window.as_mut() {
                    items::set_filter(state, text);
                }
            }
            TypeFor::NewMisc => {
                if !text.trim().is_empty() {
                    self.c.apply_item_action(runtime, db, ItemAction::AddMisc(text.trim().to_string()));
                }
            }
            TypeFor::LegendarySearch => {
                if let Some(w) = self.c.legendary_window.as_mut() {
                    gear::set_filter(w, text);
                }
            }
            TypeFor::PieceHealth(index) => {
                let Some(r) = self.c.sheet.as_ref() else {
                    return;
                };
                let Some(piece) = r.apparel.get(index) else {
                    return;
                };
                let d = &self.c.catalog.details;
                let (now, max) = (d.piece_current_health(piece), d.piece_health(piece));
                let Some(value) = amount(&text, now) else {
                    self.status = Some("type a number: +5 repairs, -3 is damage, =10 sets".to_string());
                    return;
                };
                let lost = max - value.clamp(0, max);
                self.c.apply_gear(runtime, db, Some(FrameAction::SetDamage { piece: index, lost }), None);
            }
            TypeFor::Roster(what) => {
                if let Some(r) = self.c.allies_window.as_mut() {
                    if let Some((p, next)) = roster::typed(r, what, text, runtime, db) {
                        self.modal = Some(Modal::Pick(p, PickFor::Roster(next)));
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------- draw

    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        let view = self.current_view();
        let body = if let View::Page(page) = view {
            let parts = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Min(3)])
                .split(area);
            let mut spans: Vec<Span> = vec![Span::styled("pages: ", ui::dim())];
            for p in Page::ALL {
                let style = if p == page {
                    ui::cursor()
                } else if self.c.page_enabled(p) {
                    ui::base()
                } else {
                    ui::dim()
                };
                spans.push(Span::styled(format!(" {} ", p.label()), style));
                spans.push(Span::raw(" "));
            }
            f.render_widget(Paragraph::new(Line::from(spans)).style(ui::base()), parts[0]);
            parts[1]
        } else {
            area
        };
        // the text width the rows are wrapped to
        let any_detail = true;
        let list_w = if any_detail && body.width >= 110 { body.width * 60 / 100 } else { body.width };
        self.width = list_w.saturating_sub(3) as usize;
        let items = self.rows();
        self.cursor.settle(&items);
        let title = match view {
            View::Setup => "player and party".to_string(),
            View::Page(p) => p.label().to_string(),
            View::Sheet => "character sheet".to_string(),
            View::Level => "level".to_string(),
            View::Addiction => "addiction roll".to_string(),
            View::Items => "items".to_string(),
            View::Mods => "mods".to_string(),
            View::Frame => "power armor".to_string(),
            View::Legendary => "legendary".to_string(),
            View::Conditions => "conditions".to_string(),
            View::Allies => "companion and allies".to_string(),
        };
        self.cursor.render(f, body, &items, &title);
        match self.modal.as_mut() {
            Some(Modal::Pick(p, _)) => p.render(f, area),
            Some(Modal::Type(p, _)) => p.render(f, area),
            Some(Modal::Check(c, _)) => c.render(f, area),
            None => {}
        }
    }
}

/// A weapon as two rows: the name with its numbers, and the rest in the
/// detail pane.
fn push_weapon(out: &mut Vec<Item<Act>>, w: &crate::review_page::WeaponRow, act: Act) {
    let line = Line::from(vec![
        Span::styled(format!("  {}{}", if w.tagged { "* " } else { "" }, w.name), ui::strong()),
        Span::styled(format!("   {} TN {}   {} {}   rate {}   {}", w.skill, w.tn, w.damage_marked(), w.type_marked(), w.rate, w.range), ui::dim()),
    ]);
    let mut detail = format!(
        "{}\n\nskill: {} (TN {}{})\ndamage: {} {}\neffects: {}\nrate: {}   range: {}\nqualities: {}\nammo: {}\nweight: {}",
        w.name,
        w.skill,
        w.tn,
        if w.tagged { ", tagged" } else { "" },
        w.damage,
        w.damage_type,
        if w.effects.is_empty() { "-" } else { &w.effects },
        w.rate,
        w.range,
        if w.qualities.is_empty() { "-" } else { &w.qualities },
        w.ammo,
        w.weight
    );
    if let Some(text) = w.against_text() {
        detail.push_str(&format!("\n\n* {text}"));
    }
    if !w.mods.is_empty() {
        detail.push_str(&format!("\n\n{}", w.mods));
    }
    if matches!(act, Act::Sheet(SheetAct::Weapon(_))) {
        detail.push_str("\n\nenter: mods, legendary effect");
    }
    out.push(Item::act(line, act).detail(detail));
}

/// Page-specific rows wrapped in this screen's action type.
fn wrap_acts<A: Copy>(items: Vec<Item<A>>, f: impl Fn(A) -> Act) -> Vec<Item<Act>> {
    items
        .into_iter()
        .map(|i| Item { line: i.line, act: i.act.map(&f), detail: i.detail })
        .collect()
}

fn filter_summary(f: &fallout_core::PerkFilter) -> String {
    let mut on: Vec<String> = Vec::new();
    if f.only_eligible {
        on.push("eligible only".into());
    }
    if f.only_taken {
        on.push("taken only".into());
    }
    if f.only_flagged {
        on.push("flagged only".into());
    }
    if f.only_publications {
        on.push("publications only".into());
    }
    if !f.show_taken {
        on.push("hiding taken".into());
    }
    let off: Vec<&str> = Attribute::ALL.iter().filter(|a| !f.attribute(**a)).map(|a| a.abbreviation()).collect();
    if !off.is_empty() {
        on.push(format!("hiding {}", off.join(" ")));
    }
    if !f.no_requirement {
        on.push("hiding no-requirement".into());
    }
    if on.is_empty() {
        "all perks".to_string()
    } else {
        on.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_add_take_away_or_set() {
        assert_eq!(amount("+5", 10), Some(15));
        assert_eq!(amount("-3", 10), Some(7));
        assert_eq!(amount("=4", 10), Some(4));
        assert_eq!(amount("6", 10), Some(16));
        assert_eq!(amount("abc", 10), None);
    }

    #[test]
    #[ignore]
    fn publications_are_added_and_removed() {
        let path = std::env::temp_dir().join(format!("fallout_tui_reading_{}.db", std::process::id()));
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB"), &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let who = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted).unwrap();
        let mut r = rt.block_on(db.load_character(&who.id)).unwrap();
        r.xp = fallout_core::derived::xp_for_level(r.level + 1);
        rt.block_on(db.replace_character(&r)).unwrap();
        let mut t = CreationTui::new(Creation::from_record(&rt, &db, r).unwrap());
        let read = || rt.block_on(db.load_character(&who.id)).unwrap().reading.len();
        t.apply(SheetAction::OpenReading, &rt, &db);
        assert!(t.title().starts_with("character sheet") && matches!(t.current_view(), View::Conditions));
        t.cond_act(cond::Act::PickReading, Key::Activate, &rt, &db);
        let press = |t: &mut CreationTui, code| drop(t.key(&KeyEvent::from(code), &rt, &db));
        press(&mut t, KeyCode::Enter);
        assert_eq!(read(), 1);
        let id = t.c.sheet.as_ref().unwrap().reading[0].0;

        // the level up's filters have a box for it, while it can be taken
        let boxes = |t: &mut CreationTui| {
            let books = t.c.enabled_books();
            t.sheet_act(SheetAct::LevelUp, Key::Activate, &rt, &db);
            let (flow, record) = (t.c.level_flow.take().unwrap(), t.c.sheet.as_ref().unwrap());
            lv::filter_items(&flow, &FlowCtx { record, perks: &t.c.catalog.perks, books: &books })
        };
        let magazine = t.c.catalog.perks.iter().find(|p| p.from_magazine()).unwrap().id;
        let level = t.c.sheet.as_ref().unwrap().level;
        for (read_at, last) in [(level, "only publications"), (level - 1, "unread magazines")] {
            t.c.sheet.as_mut().unwrap().reading = vec![(magazine, read_at)];
            assert_eq!(boxes(&mut t).last().unwrap().0, last);
        }
        t.c.sheet.as_mut().unwrap().reading = vec![(id, level)];

        t.cond_act(cond::Act::Read(id), Key::Activate, &rt, &db);
        assert!(t.modal.is_some(), "it asks first");
        press(&mut t, KeyCode::Enter);
        assert_eq!(read(), 0);
        let _ = std::fs::remove_file(path);
    }
}
