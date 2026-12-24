//! Character creation: the player/party setup page, then the tabbed pages.
//! Only the origin page is built so far; the rest are placeholders that the
//! tabs and back/next buttons already know about.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use eframe::egui;

use crate::scale::px;
use fallout_core::ids;
use fallout_core::derived::{full_health, health_with_rads, perk_slots};
use fallout_core::skills::skill_points_total;
use fallout_core::{
    adjust, best_loadout, can_equip, derive, loadout_of, invalid_taken, ApparelPiece, Loadout, LootTables, perk_kind, Attribute, CharacterFacts, Perk, PerkFilter, PerkKind, Skill, SkillPlan,
    SkilledChoice, TagSource, CharacterRecord, Inventory,
};
use fallout_core::{
    origin_enabled, trait_options_for, OriginDraft, OriginKind, OriginTraitRow, TraitOptions,
};
use fallout_db::{
    export_character, new_id, AcceptStep, BackgroundRow, BackgroundStep, Db, DbError, ItemDetails, ItemNames, OriginRow, OriginStep, PartyRow,
    PerkStep, PlayerRow, SkillRow, SourcebookRow, SpecialRow, SpecialStep, TraitRow, NIL_ID,
};
use tokio::runtime::Runtime;

use crate::background_page::{BackgroundPage, BackgroundSnapshot, BackgroundView};
use crate::items_window::{self, ItemAction, ItemsState, ItemsView, Mode};
use crate::gear_windows::{self, FrameAction, GearView, LegendaryWindow};
use crate::conditions_window::{self, AddictionPrompt, ConditionAction, ConditionsView, ConditionsWindow, PromptOutcome};
use crate::mods_window::{self, ModAction, ModsState, ModsView};
use fallout_db::ModKind;
use crate::levelup_flow::{self, FlowCtx, FlowResult, LevelFlow};
use crate::perk_page::{self, PerkAction, PerkView};
use crate::review_page::{self, ReviewView};
use crate::sheet_page::{self, SheetAction, SheetView};
use crate::skills_page::{SkillSnapshot, SkillsPage};
use crate::special_page::{Snapshot, SpecialPage};
use crate::stats_page::{self, StatsView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Stay,
    MainMenu,
    /// The crafting page for the open character, then back.
    Craft,
    /// The stores of the joined game, in a window over the sheet.
    Stores,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Setup,
    Page(Page),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Origin,
    Special,
    Skills,
    Perks,
    Stats,
    Background,
    Review,
}

impl Page {
    const ALL: [Page; 7] = [
        Page::Origin,
        Page::Special,
        Page::Skills,
        Page::Perks,
        Page::Stats,
        Page::Background,
        Page::Review,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Origin => "origin select",
            Page::Special => "special assignment",
            Page::Skills => "skill assignment",
            Page::Perks => "perk select",
            Page::Stats => "stat calculation",
            Page::Background => "background select",
            Page::Review => "character review",
        }
    }

    fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    fn prev(self) -> Option<Page> {
        self.index().checked_sub(1).map(|i| Page::ALL[i])
    }

    fn next(self) -> Option<Page> {
        Page::ALL.get(self.index() + 1).copied()
    }

    /// Which release builds this page.
    fn arrives_in(self) -> &'static str {
        match self {
            Page::Origin => "0.1.2",
            Page::Special => "0.1.3",
            Page::Skills => "0.1.4",
            Page::Perks => "0.1.5",
            Page::Stats => "0.1.6",
            Page::Background => "0.1.7",
            Page::Review => "0.1.8",
        }
    }
}

/// Reference data, loaded once when creation starts.
struct Catalog {
    sourcebooks: Vec<SourcebookRow>,
    origins: Vec<OriginRow>,
    traits: HashMap<i64, TraitRow>,
    origin_traits: HashMap<i64, Vec<OriginTraitRow>>,
    special_info: Vec<SpecialRow>,
    skill_info: Vec<SkillRow>,
    perks: Vec<Perk>,
    backgrounds: Vec<BackgroundRow>,
    names: ItemNames,
    tables: LootTables,
    details: ItemDetails,
}

/// A small window opened from the sheet, with what is being typed.
enum SheetDialog {
    Xp(String),
    Caps(String),
    Notes(String),
    /// Health to add or remove, up to `max`.
    Health { amount: String, max: i64 },
    /// The same for a power armor piece (apparel index).
    PieceHealth { index: usize, amount: String, max: i64 },
}

/// The export window: where to write, and what happened last.
struct ExportDialog {
    path: String,
    message: Option<String>,
    /// A path the player has already agreed to overwrite.
    confirmed: Option<String>,
}

/// A file name made of letters, digits, spaces, `.`, `_` and `-` only.
fn file_stem(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|ch| if ch.is_alphanumeric() || ch == ' ' || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    if cleaned.is_empty() { "character".to_string() } else { cleaned }
}

fn default_export_path(name: &str) -> String {
    let dir = crate::platform::documents_dir();
    dir.join(format!("{}.json", file_stem(name))).to_string_lossy().into_owned()
}

/// The perk page as last saved.
#[derive(Debug, Clone, PartialEq)]
struct PerkSnapshot {
    ranks: BTreeMap<i64, u32>,
    flagged: BTreeSet<i64>,
    choices: BTreeMap<i64, String>,
    trained: Vec<Attribute>,
    plan: SkillPlan,
}

/// The apparel worn on the review page, worked out once per inventory.
struct ReviewCache {
    key: (Vec<i64>, OriginKind),
    pieces: Vec<ApparelPiece>,
    loadout: Loadout,
}

/// A decision a perk needs, shown in a pop-up until confirmed or canceled.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pending {
    Intense { drop: bool, choice: Option<Attribute> },
    Skilled { drop: bool, two: bool, first: Option<Skill>, second: Option<Skill>, undo: Option<usize> },
    Tag { drop: bool, choice: Option<Skill> },
    Either { perk_id: i64, drop: bool, choice: Option<usize> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Keep,
    Confirm,
    Cancel,
}

pub struct Creation {
    catalog: Catalog,
    players: Vec<PlayerRow>,
    parties: Vec<PartyRow>,
    stage: Stage,
    player_id: String,
    party_id: String,
    new_player: String,
    new_party: String,
    new_party_books: Vec<i64>,
    draft: OriginDraft,
    /// The origin page as last saved; later tabs unlock only while the page
    /// still matches it.
    saved_draft: Option<OriginDraft>,
    special: Option<SpecialPage>,
    saved_special: Option<Snapshot>,
    skills: Option<SkillsPage>,
    saved_skills: Option<SkillSnapshot>,
    perk_ranks: BTreeMap<i64, u32>,
    perk_flagged: BTreeSet<i64>,
    perk_choices: BTreeMap<i64, String>,
    perk_filter: PerkFilter,
    saved_perks: Option<PerkSnapshot>,
    pending: Option<Pending>,
    perk_note: Option<String>,
    background: BackgroundPage,
    saved_background: Option<BackgroundSnapshot>,
    review_cache: Option<ReviewCache>,
    accepted: bool,
    /// The saved character shown on the sheet, loaded when needed.
    sheet: Option<CharacterRecord>,
    export: Option<ExportDialog>,
    sheet_dialog: Option<SheetDialog>,
    /// Saying what the generic junk is, and whether they've been asked.
    sort_junk: Option<crate::junk_ui::SortJunk>,
    junk_asked: bool,
    /// What the last junk item broke down into.
    junk_note: Option<String>,
    /// Whether the sheet has a button for the stores of a joined game.
    pub stores: bool,
    /// Where leaving goes, for the button.
    pub home: &'static str,
    /// Made for a joined game: whose it is and the party can't be changed.
    locked: bool,
    level_flow: Option<LevelFlow>,
    items_window: Option<ItemsState>,
    /// The mods window for one weapon on the sheet.
    mods_window: Option<ModsState>,
    sheet_note: Option<String>,
    /// Why an apparel piece could not be put on; shown under the apparel.
    equip_note: Option<String>,
    /// Equipment pack lines by background id, for the trait page.
    pack_summaries: HashMap<i64, Vec<String>>,
    /// Active consumable effects of the open sheet, and whose they are.
    effects: Vec<fallout_db::ActiveEffect>,
    effects_for: Option<String>,
    /// Consumable details, loaded with the first sheet.
    consumable_info: HashMap<i64, fallout_core::ConsumableInfo>,
    /// Addiction kinds and diseases, loaded with the consumables.
    conditions: fallout_db::Conditions,
    conditions_window: Option<ConditionsWindow>,
    /// The character's companion and allies (2.3.0).
    allies_window: Option<crate::party_roster::Roster>,
    /// `fallout_net::generation()` when the sheet was last checked.
    sync_generation: u64,
    /// The party's action points, and when they were read: the GM (here or
    /// hosting) changes them while the sheet is open.
    party_ap: Option<i64>,
    party_ap_read: Option<web_time::Instant>,
    /// The frame window, for this power armor frame (apparel index).
    frame_window: Option<usize>,
    /// The sheet's scroll last frame: (at the bottom, content height).
    sheet_scroll: Option<(bool, f32)>,
    /// The sheet is still moving after a flick, and a tap is stopping it.
    sheet_rolling: bool,
    sheet_caught: bool,
    /// Scroll the sheet to this offset (its new bottom) this frame.
    sheet_follow_bottom: Option<f32>,
    /// Why the last change in the frame window didn't happen.
    frame_note: Option<String>,
    legendary_window: Option<LegendaryWindow>,
    addiction_prompt: Option<AddictionPrompt>,
    character_id: Option<String>,
    error: Option<String>,
    /// The npc this character starts from (4.5.3), and whether their stat
    /// block is showing.
    npc: Option<fallout_db::NpcDraft>,
    show_npc: bool,
    /// The character this is a new version of.
    source: Option<Source>,
}

/// The finished character a new version is made of (8.0.3). Nothing is written
/// until that's accepted, so leaving halfway leaves nothing behind.
struct Source {
    record: CharacterRecord,
    special: Option<SpecialPage>,
    /// Skill ranks from going up in level, on top of a new character's.
    extra: i32,
    /// The new version has what they carry, not the background's equipment.
    keep: bool,
    /// It's accepted and being written.
    writing: bool,
}

impl Source {
    fn new(record: CharacterRecord) -> Source {
        let ghoul = record.trait_ids.contains(&ids::traits::GHOUL);
        let kind = OriginKind::from_origin(record.origin_id, ghoul);
        let gifted = record.trait_ids.contains(&ids::traits::GIFTED);
        let special = record.special.as_ref().and_then(|s| SpecialPage::restored(kind, gifted, s, &record.gifted, &record.trained));
        let extra = match (&record.special, &record.skill_ranks) {
            (Some(s), Some(ranks)) => (ranks.total() - skill_points_total(s[Attribute::Intelligence])).max(0),
            _ => 0,
        };
        Source { record, special, extra, keep: true, writing: false }
    }

    /// Fewer when the new version is of a lower level.
    fn extra_at(&self, level: u32) -> i32 {
        let less = self.record.level.saturating_sub(level) as i32;
        (self.extra - less).max(0)
    }

    fn kind(&self) -> OriginKind {
        OriginKind::from_origin(self.record.origin_id, self.record.trait_ids.contains(&ids::traits::GHOUL))
    }

    /// Hands over what the pages of creation don't have.
    fn hand_over(&self, new: &mut CharacterRecord) {
        let old = &self.record;
        new.notes = old.notes.clone();
        new.recipes = old.recipes.clone();
        if new.level == old.level {
            new.xp = old.xp;
        }
        if !self.keep {
            return;
        }
        new.weapons = old.weapons.clone();
        new.weapon_mods = old.weapon_mods.clone();
        new.apparel_mods = old.apparel_mods.clone();
        new.consumables = old.consumables.clone();
        new.gear = old.gear.clone();
        new.ammo = old.ammo.clone();
        new.caps = old.caps;
        new.misc = old.misc.clone();
        new.junk = old.junk;
        new.materials = old.materials.clone();
        let suggested = std::mem::replace(&mut new.apparel, old.apparel.clone());
        new.modules = old.modules.clone();
        // another kind of body wears other things: what the review page chose
        if self.kind() != OriginKind::from_origin(new.origin_id, new.trait_ids.contains(&ids::traits::GHOUL)) {
            new.apparel.iter_mut().for_each(|a| a.equipped = false);
            new.modules.iter_mut().for_each(|m| m.equipped = false);
            for worn in suggested.iter().filter(|a| a.equipped) {
                if let Some(a) = new.apparel.iter_mut().find(|a| a.apparel_id == worn.apparel_id && !a.equipped && a.on_frame.is_none()) {
                    a.equipped = true;
                }
            }
        }
    }
}

/// What a character carries, as far as the background page knows it.
fn carried_by(record: &CharacterRecord) -> Inventory {
    Inventory {
        caps: record.caps.max(0) as u32,
        misc: record.misc.clone(),
        junk: record.junk[0].max(0) as u32,
        weapons: record.weapons.clone(),
        apparel: record.apparel.iter().map(|a| a.apparel_id).collect(),
        robot_modules: record.modules.iter().map(|m| m.module_id).collect(),
        consumables: record.consumables.iter().copied().collect(),
        gear: record.gear.iter().copied().collect(),
        ammo: record.ammo.iter().copied().collect(),
    }
}

fn app_version() -> (i64, i64, i64) {
    let mut parts = env!("CARGO_PKG_VERSION")
        .split('.')
        .map(|p| p.parse::<i64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

impl Creation {
    pub fn start(runtime: &Runtime, db: &Db) -> Result<Creation, DbError> {
        let (sourcebooks, origins, traits, origin_traits, special_info, skill_info, perks, backgrounds, names, tables, details, players, parties) = runtime.block_on(async {
            Ok::<_, DbError>((
                db.load_sourcebooks().await?,
                db.load_origins().await?,
                db.load_traits().await?,
                db.load_all_origin_traits().await?,
                db.load_special_info().await?,
                db.load_skill_info().await?,
                db.load_perks().await?,
                db.load_backgrounds().await?,
                db.load_item_names().await?,
                db.load_loot_tables().await?,
                db.load_item_details().await?,
                db.load_players().await?,
                db.load_parties().await?,
            ))
        })?;
        let all_books: Vec<i64> = sourcebooks.iter().map(|s| s.id).collect();
        Ok(Creation {
            catalog: Catalog {
                sourcebooks,
                origins,
                traits: traits.into_iter().map(|t| (t.id, t)).collect(),
                origin_traits,
                special_info,
                skill_info,
                perks,
                backgrounds,
                names,
                tables,
                details,
            },
            players,
            parties,
            stage: Stage::Setup,
            player_id: NIL_ID.to_string(),
            party_id: NIL_ID.to_string(),
            new_player: String::new(),
            new_party: String::new(),
            new_party_books: all_books,
            draft: OriginDraft::default(),
            saved_draft: None,
            special: None,
            saved_special: None,
            skills: None,
            saved_skills: None,
            perk_ranks: BTreeMap::new(),
            perk_flagged: BTreeSet::new(),
            perk_choices: BTreeMap::new(),
            perk_filter: PerkFilter::default(),
            saved_perks: None,
            pending: None,
            perk_note: None,
            background: BackgroundPage::new(),
            saved_background: None,
            review_cache: None,
            accepted: false,
            sheet: None,
            export: None,
            sheet_dialog: None,
            sort_junk: None,
            junk_asked: false,
            junk_note: None,
            stores: false,
            home: "main menu",
            locked: false,
            level_flow: None,
            items_window: None,
            mods_window: None,
            sheet_note: None,
            equip_note: None,
            pack_summaries: HashMap::new(),
            effects: Vec::new(),
            effects_for: None,
            consumable_info: HashMap::new(),
            conditions: fallout_db::Conditions::default(),
            conditions_window: None,
            allies_window: None,
            sync_generation: fallout_net::generation(),
            party_ap: None,
            party_ap_read: None,
            frame_window: None,
            sheet_scroll: None,
            sheet_rolling: false,
            sheet_caught: false,
            sheet_follow_bottom: None,
            frame_note: None,
            legendary_window: None,
            addiction_prompt: None,
            character_id: None,
            error: None,
            npc: None,
            show_npc: false,
            source: None,
        })
    }

    /// Whose the new character is. It starts in a party of theirs: without one
    /// there are no sourcebooks to choose from.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn set_player(&mut self, id: &str) {
        self.player_id = id.to_string();
        if let Some(p) = self.parties.iter().find(|p| p.id != NIL_ID) {
            self.party_id = p.id.clone();
        }
    }

    /// A new character for a joined game: whose it is and the party are
    /// settled, so it starts at the origin.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn for_game(&mut self, player: String, party: String) {
        self.player_id = player;
        self.party_id = party;
        self.stage = Stage::Page(Page::Origin);
        self.lock();
    }

    /// Keeps whose it is and the party as they are.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn lock(&mut self) {
        self.locked = true;
    }

    /// The character's id, once it's finished.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn finished(&self) -> Option<String> {
        self.character_id.clone().filter(|_| self.accepted)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> Exit {
        let mut exit = Exit::Stay;
        if self.accepted {
            self.sheet_ui(ui, runtime, db, &mut exit);
            return exit;
        }
        match self.stage {
            Stage::Setup => self.setup_ui(ui, runtime, db, &mut exit),
            Stage::Page(page) => self.pages_ui(ui, runtime, db, page, &mut exit),
        }
        exit
    }

    /// A phone's back gesture: closes the window on top, or else goes back a
    /// page. Windows where something half done would be lost stay open; they
    /// have a cancel button.
    pub fn back(&mut self) -> Exit {
        if self.pending.is_some()
            || self.level_flow.is_some()
            || self.addiction_prompt.is_some()
            || self.sort_junk.is_some()
            || matches!(self.sheet_dialog, Some(SheetDialog::Notes(_)))
        {
            return Exit::Stay;
        }
        let closed = [
            self.export.take().is_some(),
            self.sheet_dialog.take().is_some(),
            self.legendary_window.take().is_some(),
            self.mods_window.take().is_some(),
            self.frame_window.take().is_some(),
            self.items_window.take().is_some(),
            self.conditions_window.take().is_some(),
            self.allies_window.take().is_some(),
            std::mem::take(&mut self.show_npc),
        ];
        if closed.contains(&true) {
            return Exit::Stay;
        }
        if !self.accepted {
            if let Stage::Page(page) = self.stage {
                self.stage = page.prev().map_or(Stage::Setup, Stage::Page);
                return Exit::Stay;
            }
        }
        Exit::MainMenu
    }

    // ------------------------------------------------------------ helpers

    fn party(&self) -> Option<&PartyRow> {
        self.parties.iter().find(|p| p.id == self.party_id)
    }

    fn party_books(&self) -> Vec<i64> {
        self.party().map(|p| p.sourcebook_ids.clone()).unwrap_or_default()
    }

    fn book_names(&self, ids: &[i64]) -> String {
        let names: Vec<&str> = self
            .catalog
            .sourcebooks
            .iter()
            .filter(|s| ids.contains(&s.id))
            .map(|s| s.name.as_str())
            .collect();
        if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        }
    }

    /// The equipment pack tied to a trait (the Three Families), listed under
    /// the trait so the player sees what each Family brings.
    fn trait_pack_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, trait_id: i64) {
        let Some(row) = self.catalog.backgrounds.iter().find(|b| b.trait_id == Some(trait_id)).cloned() else {
            return;
        };
        if !self.pack_summaries.contains_key(&row.id) {
            let lines = crate::background_page::equipment_summary(runtime, db, &row, &self.catalog.names)
                .unwrap_or_else(|e| vec![format!("could not load the pack: {e}")]);
            self.pack_summaries.insert(row.id, lines);
        }
        egui::CollapsingHeader::new(format!("equipment: {}", row.name))
            .id_salt(("trait_pack", trait_id))
            .show(ui, |ui| {
                for line in self.pack_summaries.get(&row.id).into_iter().flatten() {
                    ui.label(format!("- {line}"));
                }
            });
    }

    fn trait_text(&self, id: i64) -> (String, String) {
        match self.catalog.traits.get(&id) {
            Some(t) => (t.name.clone(), t.description.clone()),
            None => (format!("trait {id}"), String::new()),
        }
    }

    fn origin_options(&self) -> Option<TraitOptions> {
        let id = self.draft.origin_id()?;
        let rows = self
            .catalog
            .origin_traits
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        Some(trait_options_for(id, rows, self.draft.is_ghoul()))
    }

    fn origin_allowed(&self) -> bool {
        let books = self.party_books();
        self.draft
            .origin_id()
            .and_then(|id| self.catalog.origins.iter().find(|o| o.id == id))
            .map(|o| origin_enabled(o.sourcebook_id, &books))
            .unwrap_or(false)
    }

    /// Conditions for leaving the origin page.
    fn origin_complete(&self) -> bool {
        match self.origin_options() {
            Some(options) => self.draft.is_complete(&options) && self.origin_allowed(),
            None => false,
        }
    }

    /// Saved, and unchanged since.
    fn origin_done(&self) -> bool {
        self.origin_complete() && self.saved_draft.as_ref() == Some(&self.draft)
    }

    fn page_done(&self, page: Page) -> bool {
        match page {
            Page::Origin => self.origin_done(),
            Page::Special => self.special_done(),
            Page::Skills => self.skills_done(),
            Page::Perks => self.perks_done(),
            // nothing to decide: done as soon as the page can be reached
            Page::Stats => self.page_enabled(Page::Stats),
            Page::Background => self.background_done(),
            _ => false,
        }
    }

    /// The character's traits as of the origin page, once it is complete.
    fn final_trait_ids(&self) -> Option<Vec<i64>> {
        let options = self.origin_options()?;
        self.draft.final_traits(&options).ok()
    }

    /// What the SPECIAL page depends on: the origin kind and whether the
    /// character has the Gifted trait.
    fn special_key(&self) -> Option<(OriginKind, bool)> {
        let origin_id = self.draft.origin_id()?;
        let kind = OriginKind::from_origin(origin_id, self.draft.is_ghoul());
        let has_gifted = self
            .final_trait_ids()
            .map(|t| t.contains(&ids::traits::GIFTED))
            .unwrap_or(false);
        Some((kind, has_gifted))
    }

    /// Builds the SPECIAL page for the current origin, or throws the old one
    /// away when the origin changed enough to change its limits.
    fn ensure_special(&mut self) {
        let Some((kind, has_gifted)) = self.special_key() else {
            return;
        };
        let fresh = match &self.special {
            Some(page) => !page.matches(kind, has_gifted),
            None => true,
        };
        if fresh {
            let mut page = match self.source.as_ref().and_then(|s| s.special.as_ref()) {
                Some(from) => SpecialPage::carried(kind, has_gifted, from),
                None => SpecialPage::new(kind, has_gifted),
            };
            if let Some(d) = self.npc.as_ref().filter(|d| !d.is_creature()) {
                let mut wanted = fallout_core::Special::default();
                Attribute::ALL.iter().zip(d.special).for_each(|(a, v)| wanted[*a] = v as i32);
                page.suggest(&wanted);
            }
            self.special = Some(page);
            self.saved_special = None;
            self.reset_perks();
        }
    }

    fn special_complete(&self) -> bool {
        self.special.as_ref().map(|p| p.is_complete()).unwrap_or(false)
    }

    /// Saved, and unchanged since.
    fn special_done(&self) -> bool {
        match (&self.special, &self.saved_special, self.special_key()) {
            (Some(page), Some(saved), Some((kind, has_gifted))) => {
                page.matches(kind, has_gifted) && page.is_complete() && page.snapshot() == *saved
            }
            _ => false,
        }
    }

    /// What the skill page depends on: level, traits and final Intelligence.
    fn skill_inputs(&self) -> Option<(u32, Vec<i64>, i32)> {
        let traits = self.final_trait_ids()?;
        let special = self.special.as_ref()?.final_special()?;
        Some((self.draft.level, traits, special[Attribute::Intelligence]))
    }

    fn ensure_skills(&mut self) {
        let Some((level, traits, intelligence)) = self.skill_inputs() else {
            return;
        };
        let fresh = match &self.skills {
            Some(page) => !page.matches(level, &traits),
            None => true,
        };
        if fresh {
            let mut page = SkillsPage::new(level, &traits, intelligence);
            if let Some(d) = self.npc.as_ref().filter(|d| !d.is_creature()) {
                let mut ranks = fallout_core::SkillSet::new();
                let mut tags = Vec::new();
                for (i, s) in (0..17).filter_map(|i| Some((i, Skill::from_id(i as i64 + 1)?))) {
                    ranks[s] = d.skills[i] as i32;
                    if d.tags[i] {
                        tags.push(s);
                    }
                }
                page.plan_mut().suggest(&ranks, &tags);
            }
            if let Some(s) = &self.source {
                page.plan_mut().set_extra(s.extra_at(level));
            }
            self.skills = Some(page);
            self.saved_skills = None;
            self.reset_perks();
            self.carry_over();
        } else if let Some(page) = self.skills.as_mut() {
            page.set_intelligence(intelligence);
        }
    }

    /// Skills and perks of the character this is a new version of, as far as
    /// the new origin, traits and level allow.
    fn carry_over(&mut self) {
        let Some(source) = self.source.take() else { return };
        let old = &source.record;
        if let (Some(ranks), Some(special), Some(skills)) = (&old.skill_ranks, self.special.as_mut(), self.skills.as_mut()) {
            let mut before = SkillPlan::new(old.level, &old.trait_ids, 0);
            before.restore(ranks, &old.tags, &old.skilled);
            let mut wanted = fallout_core::SkillSet::new();
            Skill::ALL.into_iter().for_each(|s| wanted[s] = before.effective(s));
            let (perk_tags, tags): (Vec<(Skill, _)>, Vec<(Skill, _)>) = old.tags.iter().cloned().partition(|(_, from)| matches!(from, fallout_core::skills::TagSource::Perk(_)));
            let plan = skills.plan_mut();
            plan.suggest(&fallout_core::SkillSet::new(), &tags.iter().map(|t| t.0).collect::<Vec<_>>());
            for (id, rank) in &old.perks {
                let taken = match perk_kind(*id) {
                    PerkKind::Plain => *rank,
                    PerkKind::IntenseTraining => old.trained.iter().filter(|a| special.add_training(**a)).count() as u32,
                    PerkKind::Tag => perk_tags.iter().filter(|t| plan.add_perk_tag(t.0).is_ok()).count() as u32,
                    PerkKind::Skilled => old.skilled.iter().filter(|c| plan.add_skilled((*c).clone()).is_ok()).count() as u32,
                    PerkKind::Either(..) => match old.perk_choices.iter().find(|(p, _)| p == id) {
                        Some((_, choice)) => {
                            self.perk_choices.insert(*id, choice.clone());
                            *rank
                        }
                        None => 0,
                    },
                };
                if taken > 0 {
                    self.perk_ranks.insert(*id, taken);
                }
            }
            if let Some(s) = special.final_special() {
                plan.set_intelligence(s[Attribute::Intelligence]);
            }
            plan.suggest(&wanted, &[]);
        }
        self.source = Some(source);
    }

    /// Nothing is written yet (see `Source`).
    fn held(&self) -> bool {
        self.source.as_ref().is_some_and(|s| !s.writing)
    }

    fn skills_complete(&self) -> bool {
        self.skills.as_ref().map(|p| p.is_complete()).unwrap_or(false)
    }

    /// Saved, unchanged since, and still built for the current inputs.
    fn skills_done(&self) -> bool {
        match (&self.skills, &self.saved_skills, self.skill_inputs()) {
            (Some(page), Some(saved), Some((level, traits, intelligence))) => {
                page.matches(level, &traits)
                    && page.plan().pool_is_for(intelligence)
                    && page.is_complete()
                    && page.snapshot() == *saved
            }
            _ => false,
        }
    }

    fn save_skills(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let (Some(character_id), Some(page)) = (self.character_id.clone(), self.skills.as_ref()) else {
            return false;
        };
        let step = page.step(character_id);
        let snapshot = page.snapshot();
        let written = if self.held() { Ok(()) } else { runtime.block_on(db.save_skill_step(&step)) };
        match written {
            Ok(()) => {
                self.saved_skills = Some(snapshot);
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    fn save_special(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let (Some(character_id), Some(page)) = (self.character_id.clone(), self.special.as_ref()) else {
            return false;
        };
        let Some(special) = page.final_special() else {
            return false;
        };
        let step = SpecialStep {
            character_id,
            special,
            gifted: page.gifted().to_vec(),
        };
        let snapshot = page.snapshot();
        let written = if self.held() { Ok(()) } else { runtime.block_on(db.save_special_step(&step)) };
        match written {
            Ok(()) => {
                self.saved_special = Some(snapshot);
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    /// A tab is enabled when every page before it is complete.
    fn page_enabled(&self, page: Page) -> bool {
        Page::ALL[..page.index()].iter().all(|p| self.page_done(*p))
    }

    fn reload_people(&mut self, runtime: &Runtime, db: &Db) {
        let loaded = runtime.block_on(async {
            Ok::<_, DbError>((db.load_players().await?, db.load_parties().await?))
        });
        match loaded {
            Ok((players, parties)) => {
                self.players = players;
                self.parties = parties;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn save_origin(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let Some(options) = self.origin_options() else {
            return false;
        };
        let Some(origin_id) = self.draft.origin_id() else {
            return false;
        };
        let trait_ids = match self.draft.final_traits(&options) {
            Ok(t) => t,
            Err(e) => {
                self.error = Some(format!("{e:?}"));
                return false;
            }
        };
        let character_id = self.character_id.clone().unwrap_or_else(new_id);
        let step = OriginStep {
            character_id: character_id.clone(),
            player_id: self.player_id.clone(),
            party_id: self.party_id.clone(),
            name: self.draft.name.trim().to_string(),
            level: self.draft.level,
            xp: self.draft.starting_xp(),
            origin_id,
            trait_ids,
            version: app_version(),
        };
        let written = if self.held() { Ok(()) } else { runtime.block_on(db.save_origin_step(&step)) };
        match written {
            Ok(()) => {
                self.character_id = Some(character_id);
                self.saved_draft = Some(self.draft.clone());
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    fn show_error(&self, ui: &mut egui::Ui) {
        if let Some(message) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(255, 110, 90), message);
        }
    }

    // --------------------------------------------------------------- setup

    fn setup_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, exit: &mut Exit) {
        egui::TopBottomPanel::bottom("setup_nav").show_inside(ui, |ui| {
            ui.add_space(px(ui, 4.0));
            ui.horizontal(|ui| {
                if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                    *exit = Exit::MainMenu;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(crate::widgets::inverted(ui, format!("next: {} >", Page::Origin.label())))
                        .clicked()
                    {
                        self.stage = Stage::Page(Page::Origin);
                    }
                });
            });
            ui.add_space(px(ui, 4.0));
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.heading(match (&self.npc, &self.source) {
                    (Some(d), _) => format!("new character from {}", d.name),
                    (_, Some(s)) => format!("a new version of {}", s.record.name.trim()),
                    _ => "new character".to_string(),
                });
                ui.add_space(px(ui, 8.0));

                if self.locked {
                    let player = self.players.iter().find(|p| p.id == self.player_id).map(|p| p.username.as_str()).unwrap_or_default();
                    let party = self.party().map(|p| p.name.as_str()).unwrap_or_default();
                    ui.label(format!("for {player} in {party}, the game you joined"));
                    ui.label(format!("sourcebooks available: {}", self.book_names(&self.party_books())));
                    ui.weak("the GM chooses the party's sourcebooks");
                    ui.add_space(px(ui, 10.0));
                    self.show_error(ui);
                    return;
                }

                // (on the web it's whoever signed in)
                if !crate::platform::web() {
                    self.setup_player_ui(ui, runtime, db);
                }

                // ---- party
                ui.label(egui::RichText::new("party").strong());
                let party_text = self
                    .party()
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "no party".to_string());
                egui::ComboBox::from_id_salt("party_combo")
                    .selected_text(party_text)
                    .width(px(ui, 280.0))
                    .show_ui(ui, |ui| {
                        for p in &self.parties {
                            ui.selectable_value(&mut self.party_id, p.id.clone(), p.name.as_str());
                        }
                    });
                let books = self.party_books();
                ui.label(format!("sourcebooks available: {}", self.book_names(&books)));

                if !crate::platform::web() {
                    self.setup_new_party_ui(ui, runtime, db);
                }
                ui.add_space(px(ui, 10.0));
                self.show_error(ui);
            });
        });
    }

    fn setup_player_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        // ---- player
        ui.label(egui::RichText::new("player").strong());
        let player_text = self
            .players
            .iter()
            .find(|p| p.id == self.player_id)
            .map(|p| p.username.clone())
            .unwrap_or_else(|| "no player".to_string());
        egui::ComboBox::from_id_salt("player_combo")
            .selected_text(player_text)
            .width(px(ui, 280.0))
            .show_ui(ui, |ui| {
                for p in &self.players {
                    ui.selectable_value(&mut self.player_id, p.id.clone(), p.username.as_str());
                }
            });
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_player);
            if ui.button("create player").clicked() && !self.new_player.trim().is_empty() {
                match runtime.block_on(db.create_player(&self.new_player)) {
                    Ok(id) => {
                        self.player_id = id;
                        self.new_player.clear();
                        self.reload_people(runtime, db);
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        });

        ui.add_space(px(ui, 14.0));
    }

    fn setup_new_party_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        ui.add_space(px(ui, 8.0));
        ui.label("or create a new party:");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_party);
        });
        for book in &self.catalog.sourcebooks {
            let mut on = self.new_party_books.contains(&book.id);
            if ui.checkbox(&mut on, book.name.as_str()).changed() {
                if on {
                    self.new_party_books.push(book.id);
                } else {
                    self.new_party_books.retain(|b| *b != book.id);
                }
            }
        }
        let can_create = !self.new_party.trim().is_empty() && !self.new_party_books.is_empty();
        if ui
            .add_enabled(can_create, egui::Button::new("create party"))
            .clicked()
        {
            match runtime.block_on(db.create_party(&self.new_party, &self.new_party_books)) {
                Ok(id) => {
                    self.party_id = id;
                    self.new_party.clear();
                    self.reload_people(runtime, db);
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
    }

    // -------------------------------------------------------------- pages

    fn pages_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, page: Page, exit: &mut Exit) {
        if page == Page::Special {
            self.ensure_special();
        }
        if page == Page::Skills {
            self.ensure_skills();
        }
        if page == Page::Perks {
            self.sync_skills_int();
        }
        if page == Page::Background {
            self.ensure_background();
        }
        if page == Page::Review {
            self.ensure_review_cache();
        }
        self.npc_window(ui.ctx());
        egui::TopBottomPanel::top("creation_tabs").show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // keep each tab on one line; the row wraps between tabs instead
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                if ui.add(crate::widgets::inverted(ui, self.home)).clicked() {
                    *exit = Exit::MainMenu;
                }
                // seven tabs would fill a third of a phone
                if crate::layout::narrow(ui) {
                    let at = Page::ALL.iter().position(|p| *p == page).unwrap_or(0);
                    egui::ComboBox::from_id_salt("creation_page")
                        .selected_text(format!("{} of {}: {}", at + 1, Page::ALL.len(), page.label()))
                        .show_ui(ui, |ui| {
                            for p in Page::ALL {
                                let enabled = self.page_enabled(p) || p == page;
                                if ui.add_enabled(enabled, egui::SelectableLabel::new(p == page, p.label())).clicked() {
                                    self.stage = Stage::Page(p);
                                }
                            }
                        });
                    return;
                }
                ui.separator();
                for p in Page::ALL {
                    let enabled = self.page_enabled(p) || p == page;
                    let response = ui.add_enabled(enabled, egui::SelectableLabel::new(p == page, p.label()));
                    if response.clicked() {
                        self.stage = Stage::Page(p);
                    }
                }
            });
            if let Some(s) = &self.source {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.weak(format!(
                    "a new version of {} (level {}): change what you like. Nothing is saved until you accept it on the last page, and {} stays as they are.",
                    s.record.name.trim(), s.record.level, s.record.name.trim()
                ));
            }
            if let Some(d) = &self.npc {
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(self.show_npc, "stat block").clicked() {
                        self.show_npc = !self.show_npc;
                    }
                    let what = match page {
                        Page::Special if d.is_creature() => "a creature has no S.P.E.C.I.A.L. to start from",
                        Page::Special => "scaled down from theirs to a new character's points; change what you like",
                        Page::Skills if d.is_creature() => "a creature has no skills to start from",
                        Page::Skills => "their tags and ranks, as far as a new character's points go",
                        Page::Origin => "their name, level and likely origin; a higher level means more perks to pick",
                        Page::Background => "what they carried goes in the character's notes, to add by hand",
                        _ => "",
                    };
                    ui.weak(format!("from {}. {what}", d.name).trim_end().trim_end_matches(". ").to_string());
                });
            }
        });

        egui::TopBottomPanel::bottom("creation_nav").show_inside(ui, |ui| {
            ui.add_space(px(ui, 4.0));
            let short = crate::layout::narrow(ui);
            ui.horizontal(|ui| {
                let back_label = match page.prev() {
                    _ if short => "< back".to_string(),
                    Some(prev) => format!("< back: {}", prev.label()),
                    None => "< back: player and party".to_string(),
                };
                if ui.add(crate::widgets::inverted(ui, back_label)).clicked() {
                    self.stage = match page.prev() {
                        Some(prev) => Stage::Page(prev),
                        None => Stage::Setup,
                    };
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if page == Page::Review {
                        let ready = self.page_enabled(Page::Review);
                        if ui
                            .add_enabled(ready, crate::widgets::inverted(ui, "accept character"))
                            .clicked()
                        {
                            self.accept(runtime, db);
                        }
                    }
                    if let Some(next) = page.next() {
                        let ready = match page {
                            Page::Origin => self.origin_complete(),
                            Page::Special => self.special_complete(),
                            Page::Skills => self.skills_complete(),
                            Page::Perks => self.perks_complete(),
                            Page::Background => self.background_valid() && self.background.is_complete(),
                            _ => self.page_enabled(next),
                        };
                        let clicked = ui
                            .add_enabled(ready, crate::widgets::inverted(ui, if short { "next >".to_string() } else { format!("next: {} >", next.label()) }))
                            .clicked();
                        if clicked {
                            let proceed = match page {
                                Page::Origin => self.save_origin(runtime, db),
                                Page::Special => self.save_special(runtime, db),
                                Page::Skills => self.save_skills(runtime, db),
                                Page::Perks => self.save_perks(runtime, db),
                                Page::Background => self.save_background(runtime, db),
                                _ => true,
                            };
                            if proceed {
                                self.stage = Stage::Page(next);
                            }
                        }
                    }
                });
            });
            ui.add_space(px(ui, 4.0));
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match page {
                Page::Origin => self.origin_ui(ui, runtime, db),
                Page::Special => {
                    let info = &self.catalog.special_info;
                    if let Some(special) = self.special.as_mut() {
                        special.show(ui, info);
                    }
                    self.show_error(ui);
                }
                Page::Stats => self.stats_ui(ui),
                Page::Review => self.review_ui(ui),
                Page::Background => self.background_ui(ui, runtime, db),
                Page::Perks => {
                    if let Some(action) = self.perks_ui(ui) {
                        self.perk_action(action);
                    }
                }
                Page::Skills => {
                    let skill_info = &self.catalog.skill_info;
                    let attributes = &self.catalog.special_info;
                    let traits = &self.catalog.traits;
                    let values = self.special.as_ref().and_then(|s| s.final_special());
                    if let (Some(page), Some(special)) = (self.skills.as_mut(), values) {
                        page.show(ui, skill_info, attributes, traits, &special);
                    }
                    self.show_error(ui);
                }
                other => {
                    ui.heading(other.label());
                    ui.add_space(px(ui, 8.0));
                    ui.label(format!("arrives in {}", other.arrives_in()));
                }
            });
        });

        if page == Page::Perks {
            let ctx = ui.ctx().clone();
            self.resolution_ui(&ctx);
        }
    }

    fn origin_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        ui.heading("origin select");
        ui.add_space(px(ui, 8.0));

        ui.horizontal(|ui| {
            ui.label("name");
            ui.text_edit_singleline(&mut self.draft.name);
        });
        ui.horizontal(|ui| {
            ui.label("starting level");
            let mut level = self.draft.level;
            if ui.add(egui::DragValue::new(&mut level).range(1..=100)).changed() {
                self.draft.set_level(level);
            }
        });

        // ---- origin dropdown, grouped by sourcebook
        let party_books = self.party_books();
        let selected_text = self
            .draft
            .origin_id()
            .and_then(|id| self.catalog.origins.iter().find(|o| o.id == id))
            .map(|o| o.name.clone())
            .unwrap_or_else(|| "select an origin".to_string());
        let mut chosen: Option<i64> = None;
        ui.horizontal(|ui| {
            ui.label("origin");
            egui::ComboBox::from_id_salt("origin_combo")
                .selected_text(selected_text)
                .width(px(ui, 340.0))
                .show_ui(ui, |ui| {
                    for book in &self.catalog.sourcebooks {
                        ui.label(egui::RichText::new(book.name.as_str()).strong());
                        for origin in self.catalog.origins.iter().filter(|o| o.sourcebook_id == book.id) {
                            let enabled = origin_enabled(origin.sourcebook_id, &party_books);
                            let label = if enabled {
                                origin.name.clone()
                            } else {
                                format!("{} (disabled: {} is off for this party)", origin.name, book.name)
                            };
                            let selected = self.draft.origin_id() == Some(origin.id);
                            let response = ui
                                .add_enabled_ui(enabled, |ui| ui.selectable_label(selected, label))
                                .inner;
                            if response.clicked() {
                                chosen = Some(origin.id);
                            }
                        }
                        ui.separator();
                    }
                });
        });
        if let Some(id) = chosen {
            self.draft.select_origin(id);
        }

        // ---- the chosen origin
        let Some(origin_id) = self.draft.origin_id() else {
            ui.add_space(px(ui, 8.0));
            ui.label("select an origin to continue");
            return;
        };
        let Some(origin) = self.catalog.origins.iter().find(|o| o.id == origin_id).cloned() else {
            return;
        };
        ui.add_space(px(ui, 8.0));
        ui.label(origin.description.as_str());
        crate::books::line(ui, "origins", origin.id);

        if origin.can_ghoul {
            let mut ghoul = self.draft.ghoul_checked();
            if ui.checkbox(&mut ghoul, "play as a ghoul").changed() {
                self.draft.set_ghoul(ghoul, origin.can_ghoul);
            }
        }

        let Some(options) = self.origin_options() else {
            return;
        };
        ui.separator();
        if !options.forced.is_empty() {
            ui.label(egui::RichText::new(if options.forced.len() > 1 { "traits" } else { "trait" }).strong());
            for id in &options.forced {
                let (name, description) = self.trait_text(*id);
                ui.label(egui::RichText::new(name).strong());
                ui.label(description);
                crate::books::line(ui, "traits", *id);
                ui.add_space(px(ui, 4.0));
            }
        }
        if options.picks > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "select {} traits ({} of {} chosen)",
                    options.picks,
                    self.draft.picks().len(),
                    options.picks
                ))
                .strong(),
            );
            let full = self.draft.picks().len() >= options.picks;
            for id in options.options.iter().copied() {
                let (name, description) = self.trait_text(id);
                let picked = self.draft.is_picked(id);
                let mut checked = picked;
                ui.add_enabled_ui(picked || !full, |ui| {
                    if ui.checkbox(&mut checked, name).changed() {
                        self.draft.toggle_pick(id, &options);
                    }
                });
                ui.indent(("trait_description", id), |ui| {
                    ui.label(egui::RichText::new(description).weak());
                    crate::books::line(ui, "traits", id);
                    self.trait_pack_ui(ui, runtime, db, id);
                });
            }
        }

        ui.add_space(px(ui, 10.0));
        if !self.origin_allowed() {
            ui.label("this origin's sourcebook is not available to the chosen party");
        }
        self.show_error(ui);
    }
}


// ===================================================================== perks

fn skill_combo(ui: &mut egui::Ui, label: &str, current: &mut Option<Skill>, options: &[Skill]) {
    egui::ComboBox::from_label(label)
        .selected_text(current.map(|s| s.name()).unwrap_or("select a skill"))
        .show_ui(ui, |ui| {
            for skill in options {
                if ui.selectable_label(*current == Some(*skill), skill.name()).clicked() {
                    *current = Some(*skill);
                }
            }
        });
}

fn describe_skilled(choice: &SkilledChoice) -> String {
    let parts: Vec<String> = choice
        .parts()
        .iter()
        .map(|(skill, amount)| format!("+{amount} {}", skill.name()))
        .collect();
    parts.join(", ")
}

impl Creation {
    /// Forget every perk decision (the pages they changed were rebuilt).
    /// Flags stay.
    fn reset_perks(&mut self) {
        self.perk_ranks.clear();
        self.perk_choices.clear();
        self.saved_perks = None;
        self.pending = None;
        if let Some(special) = self.special.as_mut() {
            special.clear_training();
        }
    }

    /// Intelligence can change on the perk page (Intense Training).
    fn sync_skills_int(&mut self) {
        let intelligence = self
            .special
            .as_ref()
            .and_then(|s| s.final_special())
            .map(|f| f[Attribute::Intelligence]);
        if let (Some(page), Some(value)) = (self.skills.as_mut(), intelligence) {
            page.set_intelligence(value);
        }
    }

    fn enabled_books(&self) -> HashSet<i64> {
        self.party_books().into_iter().collect()
    }

    /// The character as the perk rules see it right now.
    fn perk_facts(&self) -> Option<CharacterFacts> {
        let origin_id = self.draft.origin_id()?;
        let trait_ids = self.final_trait_ids()?;
        let special = self.special.as_ref()?.final_special()?;
        let mut perk_ranks = HashMap::new();
        let mut names = HashSet::new();
        for (id, rank) in &self.perk_ranks {
            perk_ranks.insert(*id, *rank);
            if let Some(perk) = self.catalog.perks.iter().find(|p| p.id == *id) {
                names.insert(perk.name.clone());
            }
        }
        Some(CharacterFacts {
            level: self.draft.level,
            origin_id,
            is_ghoul: self.draft.is_ghoul(),
            trait_ids,
            special,
            perk_ranks,
            taken_perk_names: names,
            has_companion: false,
            current_health: None,
            junk: 0,
            junk_pounds: None,
            // (whatever they have, they read the book for)
            book_perks_unlocked: self.source.iter().flat_map(|s| s.record.perks.iter().map(|p| p.0)).collect(),
            conditions: Default::default(),
            rads: 0,
        })
    }

    fn perk_snapshot(&self) -> Option<PerkSnapshot> {
        Some(PerkSnapshot {
            ranks: self.perk_ranks.clone(),
            flagged: self.perk_flagged.clone(),
            choices: self.perk_choices.clone(),
            trained: self.special.as_ref()?.trained().to_vec(),
            plan: self.skills.as_ref()?.plan().clone(),
        })
    }

    /// The condition for moving on: exactly the owed number of perks, all of
    /// them still qualifying, and the skill pool settled (perks can change it).
    fn perks_complete(&self) -> bool {
        let Some(facts) = self.perk_facts() else {
            return false;
        };
        let owed = perk_slots(facts.level, &facts.trait_ids);
        let taken: u32 = self.perk_ranks.values().sum();
        taken == owed
            && invalid_taken(&self.catalog.perks, &facts, &self.enabled_books()).is_empty()
            && self.skills_complete()
    }

    /// Saved, and unchanged since.
    fn perks_done(&self) -> bool {
        self.saved_perks.is_some() && self.perk_snapshot() == self.saved_perks && self.perks_complete()
    }

    fn save_perks(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let (Some(character_id), Some(special), Some(skills)) =
            (self.character_id.clone(), self.special.as_ref(), self.skills.as_ref())
        else {
            return false;
        };
        let Some(final_special) = special.final_special() else {
            return false;
        };
        let plan = skills.plan();
        let step = PerkStep {
            character_id,
            special: final_special,
            gifted: special.gifted().to_vec(),
            trained: special.trained().to_vec(),
            ranks: *plan.ranks(),
            tags: plan.tagged(),
            skilled: plan.skilled_choices().to_vec(),
            perks: self.perk_ranks.iter().map(|(k, v)| (*k, *v)).collect(),
            flagged: self.perk_flagged.iter().copied().collect(),
            choices: self.perk_choices.iter().map(|(k, v)| (*k, v.clone())).collect(),
        };
        let skills_snapshot = skills.snapshot();
        let perk_snapshot = self.perk_snapshot();
        let written = if self.held() { Ok(()) } else { runtime.block_on(db.save_perk_step(&step)) };
        match written {
            Ok(()) => {
                // the perk step writes the skills too
                self.saved_skills = Some(skills_snapshot);
                self.saved_perks = perk_snapshot;
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    fn perks_ui(&mut self, ui: &mut egui::Ui) -> Option<PerkAction> {
        let Some(facts) = self.perk_facts() else {
            ui.heading("perk select");
            ui.label("finish the earlier pages first");
            return None;
        };
        if let Some(page) = self.skills.as_ref() {
            let remaining = page.plan().points_remaining();
            if remaining != 0 {
                ui.colored_label(
                    egui::Color32::from_rgb(255, 190, 80),
                    format!(
                        "skill points: {remaining} unassigned (negative means overspent). \
                         Fix this on the skill assignment page before moving on."
                    ),
                );
            }
        }
        if let Some(note) = &self.perk_note {
            ui.label(note.as_str());
        }
        let books = self.enabled_books();
        let invalid = invalid_taken(&self.catalog.perks, &facts, &books);
        let view = PerkView {
            perks: &self.catalog.perks,
            sourcebooks: &self.catalog.sourcebooks,
            enabled_books: &books,
            facts: &facts,
            ranks: &self.perk_ranks,
            flagged: &self.perk_flagged,
            picks_total: perk_slots(facts.level, &facts.trait_ids),
            picks_taken: self.perk_ranks.values().sum(),
            invalid: &invalid,
        };
        let action = perk_page::show(ui, &view, &mut self.perk_filter);
        self.show_error(ui);
        action
    }

    fn bump_rank(&mut self, perk_id: i64, up: bool) {
        let rank = self.perk_ranks.get(&perk_id).copied().unwrap_or(0);
        let new = if up { rank + 1 } else { rank.saturating_sub(1) };
        if new == 0 {
            self.perk_ranks.remove(&perk_id);
        } else {
            self.perk_ranks.insert(perk_id, new);
        }
    }

    fn perk_action(&mut self, action: PerkAction) {
        self.perk_note = None;
        match action {
            PerkAction::Flag(id) => {
                if !self.perk_flagged.remove(&id) {
                    self.perk_flagged.insert(id);
                }
            }
            PerkAction::Take(id) => match perk_kind(id) {
                PerkKind::Plain => self.bump_rank(id, true),
                PerkKind::IntenseTraining => {
                    self.pending = Some(Pending::Intense { drop: false, choice: None })
                }
                PerkKind::Skilled => {
                    self.pending = Some(Pending::Skilled {
                        drop: false,
                        two: false,
                        first: None,
                        second: None,
                        undo: None,
                    })
                }
                PerkKind::Tag => self.pending = Some(Pending::Tag { drop: false, choice: None }),
                PerkKind::Either(..) => {
                    self.pending = Some(Pending::Either { perk_id: id, drop: false, choice: None })
                }
            },
            PerkAction::Drop(id) => match perk_kind(id) {
                PerkKind::Plain => self.bump_rank(id, false),
                PerkKind::IntenseTraining => {
                    self.pending = Some(Pending::Intense { drop: true, choice: None })
                }
                PerkKind::Skilled => {
                    self.pending = Some(Pending::Skilled {
                        drop: true,
                        two: false,
                        first: None,
                        second: None,
                        undo: None,
                    })
                }
                PerkKind::Tag => self.pending = Some(Pending::Tag { drop: true, choice: None }),
                PerkKind::Either(..) => {
                    self.pending = Some(Pending::Either { perk_id: id, drop: true, choice: None })
                }
            },
        }
    }

    // ------------------------------------------------------------ pop-ups

    fn resolution_ui(&mut self, ctx: &egui::Context) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let title = match &pending {
            Pending::Intense { drop: false, .. } => "intense training: raise an attribute",
            Pending::Intense { drop: true, .. } => "intense training: lower an attribute",
            Pending::Skilled { drop: false, .. } => "skilled: add skill ranks",
            Pending::Skilled { drop: true, .. } => "skilled: undo a selection",
            Pending::Tag { drop: false, .. } => "tag!: choose a skill to tag",
            Pending::Tag { drop: true, .. } => "tag!: remove the tag",
            Pending::Either { drop: false, .. } => "choose an option",
            Pending::Either { drop: true, .. } => "remove the choice",
        };
        let mut outcome = Outcome::Keep;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                let valid = match &mut pending {
                    Pending::Intense { drop, choice } => self.intense_ui(ui, *drop, choice),
                    Pending::Skilled { drop, two, first, second, undo } => {
                        self.skilled_ui(ui, *drop, two, first, second, undo)
                    }
                    Pending::Tag { drop, choice } => self.tag_ui(ui, *drop, choice),
                    Pending::Either { perk_id, drop, choice } => self.either_ui(ui, *perk_id, *drop, choice),
                };
                ui.add_space(px(ui, 8.0));
                ui.horizontal(|ui| {
                    if ui.add_enabled(valid, egui::Button::new("confirm")).clicked() {
                        outcome = Outcome::Confirm;
                    }
                    if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                        outcome = Outcome::Cancel;
                    }
                });
            });
        match outcome {
            Outcome::Keep => self.pending = Some(pending),
            Outcome::Cancel => {}
            Outcome::Confirm => self.apply_pending(pending),
        }
    }

    fn intense_ui(&self, ui: &mut egui::Ui, drop: bool, choice: &mut Option<Attribute>) -> bool {
        let (Some(special), Some(now)) = (
            self.special.as_ref(),
            self.special.as_ref().and_then(|s| s.final_special()),
        ) else {
            return false;
        };
        if drop {
            ui.label("choose an attribute this perk raised, to lower by one:");
        } else {
            ui.label("choose an attribute that is not at its maximum, to raise by one:");
        }
        for a in Attribute::ALL {
            let value = now[a];
            let enabled = if drop { special.trained().contains(&a) } else { special.can_train(a) };
            let target = if drop { value - 1 } else { value + 1 };
            ui.add_enabled_ui(enabled, |ui| {
                if ui
                    .radio(*choice == Some(a), format!("{}: {} -> {}", a.name(), value, target))
                    .clicked()
                {
                    *choice = Some(a);
                }
            });
        }
        if *choice == Some(Attribute::Intelligence) {
            ui.label("this changes your skill points: adjust the skill assignment page afterwards");
        }
        choice.is_some()
    }

    fn skilled_ui(
        &self,
        ui: &mut egui::Ui,
        drop: bool,
        two: &mut bool,
        first: &mut Option<Skill>,
        second: &mut Option<Skill>,
        undo: &mut Option<usize>,
    ) -> bool {
        let Some(plan) = self.skills.as_ref().map(|s| s.plan()) else {
            return false;
        };
        if drop {
            ui.label("choose the selection to undo:");
            for (i, choice) in plan.skilled_choices().iter().enumerate() {
                if ui.radio(*undo == Some(i), describe_skilled(choice)).clicked() {
                    *undo = Some(i);
                }
            }
            return undo.is_some();
        }
        if ui.radio_value(two, false, "+2 ranks in one skill").changed() {
            *second = None;
        }
        ui.radio_value(two, true, "+1 rank in each of two skills");
        let options = plan.skilled_options(if *two { 1 } else { 2 });
        skill_combo(ui, "skill", first, &options);
        if *two {
            let others: Vec<Skill> = options.iter().copied().filter(|s| Some(*s) != *first).collect();
            skill_combo(ui, "second skill", second, &others);
        }
        ui.label("a skill cannot end up over its maximum");
        first.is_some() && (!*two || (second.is_some() && *second != *first))
    }

    fn tag_ui(&self, ui: &mut egui::Ui, drop: bool, choice: &mut Option<Skill>) -> bool {
        let Some(plan) = self.skills.as_ref().map(|s| s.plan()) else {
            return false;
        };
        if drop {
            let tagged = plan
                .tagged()
                .iter()
                .rev()
                .find(|(_, source)| matches!(source, TagSource::Perk(_)))
                .map(|(skill, _)| skill.name());
            match tagged {
                Some(name) => ui.label(format!("this removes the tag from {name}")),
                None => ui.label("this removes the extra tag slot"),
            };
            return plan.perk_tag_count() > 0;
        }
        ui.label("choose a skill to tag:");
        let options = plan.perk_tag_options();
        skill_combo(ui, "skill", choice, &options);
        ui.label("if the +2 would put the skill over its maximum, ranks go back to your pool");
        choice.is_some()
    }

    fn either_ui(&self, ui: &mut egui::Ui, perk_id: i64, drop: bool, choice: &mut Option<usize>) -> bool {
        let PerkKind::Either(a, b) = perk_kind(perk_id) else {
            return false;
        };
        if drop {
            let current = self.perk_choices.get(&perk_id).map(String::as_str).unwrap_or("none");
            ui.label(format!("this removes your choice: {current}"));
            return true;
        }
        for (i, label) in [a, b].into_iter().enumerate() {
            if ui.radio(*choice == Some(i), label).clicked() {
                *choice = Some(i);
            }
        }
        choice.is_some()
    }

    fn apply_pending(&mut self, pending: Pending) {
        match pending {
            Pending::Intense { drop, choice: Some(a) } => {
                let changed = match self.special.as_mut() {
                    Some(special) if drop => special.remove_training(a),
                    Some(special) => special.add_training(a),
                    None => false,
                };
                if changed {
                    self.bump_rank(ids::perk::INTENSE_TRAINING, !drop);
                }
            }
            Pending::Skilled { drop: false, two, first: Some(first), second, .. } => {
                let choice = if two {
                    match second {
                        Some(second) => SkilledChoice::Two(first, second),
                        None => return,
                    }
                } else {
                    SkilledChoice::One(first)
                };
                let added = self
                    .skills
                    .as_mut()
                    .map(|s| s.plan_mut().add_skilled(choice).is_ok())
                    .unwrap_or(false);
                if added {
                    self.bump_rank(ids::perk::SKILLED, true);
                }
            }
            Pending::Skilled { drop: true, undo: Some(index), .. } => {
                let removed = self
                    .skills
                    .as_mut()
                    .and_then(|s| s.plan_mut().remove_skilled(index))
                    .is_some();
                if removed {
                    self.bump_rank(ids::perk::SKILLED, false);
                }
            }
            Pending::Tag { drop: false, choice: Some(skill) } => {
                let result = self.skills.as_mut().map(|s| s.plan_mut().add_perk_tag(skill));
                if let Some(Ok(returned)) = result {
                    self.bump_rank(ids::perk::TAG, true);
                    if returned > 0 {
                        self.perk_note = Some(format!(
                            "tagging {} put it over its maximum: {returned} rank(s) went back to your skill pool",
                            skill.name()
                        ));
                    }
                }
            }
            Pending::Tag { drop: true, .. } => {
                if let Some(page) = self.skills.as_mut() {
                    if page.plan().perk_tag_count() > 0 {
                        page.plan_mut().remove_last_perk_tag();
                        self.bump_rank(ids::perk::TAG, false);
                    }
                }
            }
            Pending::Either { perk_id, drop: false, choice: Some(index) } => {
                if let PerkKind::Either(a, b) = perk_kind(perk_id) {
                    let text = if index == 0 { a } else { b };
                    self.perk_choices.insert(perk_id, text.to_string());
                    self.bump_rank(perk_id, true);
                }
            }
            Pending::Either { perk_id, drop: true, .. } => {
                self.perk_choices.remove(&perk_id);
                self.bump_rank(perk_id, false);
            }
            _ => {}
        }
        self.sync_skills_int();
    }
}

impl Creation {
    fn stats_ui(&self, ui: &mut egui::Ui) {
        let (Some(facts), Some(skills), Some(special)) =
            (self.perk_facts(), self.skills.as_ref(), self.special.as_ref())
        else {
            ui.heading("stat calculation");
            ui.label("finish the earlier pages first");
            return;
        };
        let view = StatsView {
            facts: &facts,
            plan: skills.plan(),
            perks: &self.catalog.perks,
            ranks: &self.perk_ranks,
            choices: &self.perk_choices,
            trained: special.trained(),
            attributes: &self.catalog.special_info,
            skills: &self.catalog.skill_info,
        };
        stats_page::show(ui, &view);
    }
}

impl Creation {
    /// The chosen background belongs to the current origin.
    fn background_valid(&self) -> bool {
        match (self.background.selected(), self.draft.origin_id()) {
            (Some(id), Some(origin_id)) => self
                .catalog
                .backgrounds
                .iter()
                .any(|b| b.id == id && b.origin_id == origin_id),
            _ => false,
        }
    }

    /// A different origin means different backgrounds: start the page over.
    fn ensure_background(&mut self) {
        if self.background.selected().is_some() && !self.background_valid() {
            self.background = BackgroundPage::new();
            self.background.carry(self.source.as_ref().filter(|s| s.keep).map(|s| carried_by(&s.record)));
            self.saved_background = None;
        }
    }

    /// Saved, unchanged since, and still for this origin.
    fn background_done(&self) -> bool {
        self.background_valid()
            && self.background.is_complete()
            && self.saved_background.as_ref() == Some(&self.background.snapshot())
    }

    fn save_background(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let (Some(character_id), Some(background_id), Some(inventory)) = (
            self.character_id.clone(),
            self.background.selected(),
            self.background.inventory(),
        ) else {
            return false;
        };
        let step = BackgroundStep {
            character_id,
            background_id,
            inventory,
        };
        let written = if self.held() { Ok(()) } else { runtime.block_on(db.save_background_step(&step)) };
        match written {
            Ok(()) => {
                self.saved_background = Some(self.background.snapshot());
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    fn background_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) {
        let Some(origin_id) = self.draft.origin_id() else {
            ui.label("choose an origin first");
            return;
        };
        let books = self.party_books();
        let view = BackgroundView {
            backgrounds: &self.catalog.backgrounds,
            party_books: &books,
            sourcebooks: &self.catalog.sourcebooks,
            names: &self.catalog.names,
            tables: &self.catalog.tables,
        };
        let trait_ids = self.final_trait_ids().unwrap_or_default();
        if let Some(s) = &mut self.source {
            let before = s.keep;
            ui.radio_value(&mut s.keep, true, "keep what they carry (weapons, gear, caps, junk)");
            ui.radio_value(&mut s.keep, false, "start over with the background's equipment");
            ui.weak("notes and known recipes come along either way; injuries, radiation, addictions and diseases don't");
            ui.add_space(px(ui, 6.0));
            if s.keep != before {
                self.background.carry(Some(carried_by(&s.record)).filter(|_| s.keep));
            }
        }
        self.background.show(ui, runtime, db, &view, origin_id, &trait_ids);
        self.show_error(ui);
    }
}

impl Creation {
    fn ensure_review_cache(&mut self) {
        let Some(inventory) = self.background.inventory() else {
            return;
        };
        let Some(origin_id) = self.draft.origin_id() else {
            return;
        };
        let kind = OriginKind::from_origin(origin_id, self.draft.is_ghoul());
        let key = (inventory.apparel.clone(), kind);
        let stale = self.review_cache.as_ref().map(|c| c.key != key).unwrap_or(true);
        if stale {
            let pieces: Vec<ApparelPiece> = inventory
                .apparel
                .iter()
                .filter_map(|id| self.catalog.details.apparel.get(id).cloned())
                .collect();
            let loadout = best_loadout(&pieces, kind);
            self.review_cache = Some(ReviewCache { key, pieces, loadout });
        }
    }

    fn review_ui(&self, ui: &mut egui::Ui) {
        let (Some(facts), Some(skills), Some(inventory), Some(cache)) = (
            self.perk_facts(),
            self.skills.as_ref(),
            self.background.inventory(),
            self.review_cache.as_ref(),
        ) else {
            ui.heading("character review");
            ui.label("finish the earlier pages first");
            return;
        };
        let origin = self
            .draft
            .origin_id()
            .and_then(|id| self.catalog.origins.iter().find(|o| o.id == id))
            .map(|o| o.name.as_str())
            .unwrap_or("?");
        let background = self
            .background
            .selected()
            .and_then(|id| self.catalog.backgrounds.iter().find(|b| b.id == id))
            .map(|b| b.name.as_str())
            .unwrap_or("?");
        let view = ReviewView {
            name: self.draft.name.trim(),
            level: self.draft.level,
            xp: self.draft.starting_xp(),
            origin,
            background,
            kind: cache.key.1,
            facts: &facts,
            plan: skills.plan(),
            perks: &self.catalog.perks,
            ranks: &self.perk_ranks,
            choices: &self.perk_choices,
            traits: &self.catalog.traits,
            inventory: &inventory,
            details: &self.catalog.details,
            names: &self.catalog.names,
            pieces: &cache.pieces,
            loadout: &cache.loadout,
            skills: &self.catalog.skill_info,
            attributes: &self.catalog.special_info,
        };
        review_page::show(ui, &view);
        self.show_error(ui);
    }

    /// Wears the best apparel, sets starting health and luck, and marks the
    /// character as accepted.
    fn accept(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let Some(source) = &mut self.source else { return self.accept_steps(runtime, db) };
        source.writing = true;
        let done = self.save_origin(runtime, db)
            && self.save_special(runtime, db)
            && self.save_skills(runtime, db)
            && self.save_perks(runtime, db)
            && self.save_background(runtime, db)
            && self.accept_steps(runtime, db);
        let handed = match (&self.source, self.character_id.clone()) {
            (Some(source), Some(id)) if done => runtime.block_on(async {
                let mut new = db.load_character(&id).await?;
                source.hand_over(&mut new);
                db.replace_character(&new).await
            }),
            _ => Ok(()),
        };
        if let Err(e) = &handed {
            self.error = Some(e.to_string());
        }
        if done && handed.is_ok() {
            self.source = None;
            return true;
        }
        // all of it or nothing
        self.accepted = false;
        if let Some(id) = &self.character_id {
            let _ = runtime.block_on(db.delete_character(id));
        }
        if let Some(source) = &mut self.source {
            source.writing = false;
        }
        false
    }

    fn accept_steps(&mut self, runtime: &Runtime, db: &Db) -> bool {
        let (Some(character_id), Some(facts), Some(cache)) = (
            self.character_id.clone(),
            self.perk_facts(),
            self.review_cache.as_ref(),
        ) else {
            return false;
        };
        let stats = derive(&facts);
        let step = AcceptStep {
            character_id,
            luck_points: stats.max_luck_points as i64,
            max_health: stats.max_health as i64,
            equipped_apparel: cache
                .loadout
                .equipped
                .iter()
                .map(|i| cache.pieces[*i].id)
                .collect(),
        };
        match runtime.block_on(db.accept_character(&step)) {
            Ok(()) => {
                self.accepted = true;
                self.error = None;
                if let (Some(d), Some(id)) = (self.npc.take(), &self.character_id) {
                    if let Err(e) = runtime.block_on(db.set_notes(id, &crate::convert::notes_for(&d))) {
                        self.sheet_note = Some(format!("the npc's notes weren't saved: {e}"));
                    }
                }
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    /// Reads the sheet's character (again, when a hosted game changed it)
    /// and its active effects. Both the GUI and the terminal call this.
    fn load_sheet(&mut self, runtime: &Runtime, db: &Db) {
        // a hosted game changed this character: read it again (2.6.0)
        let generation = fallout_net::generation();
        if generation != self.sync_generation {
            if let Some(id) = &self.character_id {
                if fallout_net::changed_after(id, self.sync_generation) {
                    self.sheet = None;
                }
            }
            self.sync_generation = generation;
        }
        if self.sheet.is_none() {
            if let Some(id) = self.character_id.clone() {
                match runtime.block_on(db.load_character(&id)) {
                    Ok(r) => {
                        self.sheet = Some(r);
                        self.mods_window = None;
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        }
        if self.party_ap_read.is_none_or(|t| t.elapsed().as_secs_f32() > 1.0) {
            self.party_ap_read = Some(web_time::Instant::now());
            let party = self.sheet.as_ref().map(|r| r.party_id.clone()).filter(|p| p != NIL_ID);
            // (a browser doesn't hear about them yet)
            let party = party.filter(|_| !crate::platform::web());
            self.party_ap = party.and_then(|p| runtime.block_on(db.load_party_ap(&p)).ok()).map(|(ap, _)| ap);
        }
        // active effects (and the consumable details) for this character
        if let Some(id) = self.sheet.as_ref().map(|r| r.id.clone()) {
            if self.effects_for.as_deref() != Some(id.as_str()) {
                self.effects_for = Some(id.clone());
                if self.consumable_info.is_empty() {
                    match runtime.block_on(db.load_consumables()) {
                        Ok(info) => self.consumable_info = info,
                        Err(e) => self.sheet_note = Some(format!("could not load consumables: {e}")),
                    }
                    match runtime.block_on(db.load_conditions()) {
                        Ok(c) => self.conditions = c,
                        Err(e) => self.sheet_note = Some(format!("could not load addictions and diseases: {e}")),
                    }
                }
                match runtime.block_on(db.load_effects(&id)) {
                    Ok(list) => self.effects = list,
                    Err(e) => self.sheet_note = Some(format!("could not load active effects: {e}")),
                }
            }
        }
    }

    /// What the fatigue / addiction / disease windows show.
    fn conditions_view<'a>(&'a self, record: &'a CharacterRecord) -> ConditionsView<'a> {
        let disease_fatigue = fallout_core::condition_mods(
            &fallout_core::Needs::default(),
            &record
                .diseases
                .iter()
                .filter_map(|d| self.conditions.diseases.iter().find(|x| x.id == *d))
                .map(|d| d.effect.as_str())
                .collect::<Vec<_>>(),
        )
        .fatigue;
        ConditionsView { record, conditions: &self.conditions, names: &self.catalog.names, effects: &self.effects, disease_fatigue }
    }

    /// The character on the sheet as the rules see it right now.
    fn sheet_facts(&self, record: &CharacterRecord, special: fallout_core::Special) -> CharacterFacts {
        CharacterFacts {
            level: record.level,
            origin_id: record.origin_id,
            is_ghoul: record.trait_ids.contains(&ids::traits::GHOUL),
            trait_ids: record.trait_ids.clone(),
            special,
            perk_ranks: record.perks.iter().map(|(k, v)| (*k, *v)).collect(),
            taken_perk_names: record
                .perks
                .iter()
                .filter_map(|(id, _)| self.catalog.perks.iter().find(|p| p.id == *id))
                .map(|p| p.name.clone())
                .collect(),
            has_companion: false,
            current_health: Some(record.current_health.clamp(0, i32::MAX as i64) as i32),
            junk: record.junk.iter().map(|j| (*j).max(0) as u32).sum(),
            junk_pounds: record.junk_pounds(),
            book_perks_unlocked: HashSet::new(),
            // well rested, and diseases like Needle Spine and Sludge Lung
            rads: record.rad_points.clamp(0, i32::MAX as i64) as i32,
            conditions: fallout_core::condition_mods(
                &record.needs,
                &record
                    .diseases
                    .iter()
                    .filter_map(|d| self.conditions.diseases.iter().find(|x| x.id == *d))
                    .map(|d| d.effect.as_str())
                    // and active effects, like Moonshine's +2 max HP
                    .chain(self.effects.iter().flat_map(|e| e.effects.iter().map(String::as_str)))
                    .collect::<Vec<_>>(),
            ),
        }
    }

    /// The character whose sheet is open.
    pub fn sheet_id(&self) -> Option<String> {
        self.sheet.as_ref().map(|r| r.id.clone())
    }

    /// The character sheet for a finished character.
    fn sheet_ui(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, exit: &mut Exit) {
        self.load_sheet(runtime, db);
        let Some(record) = self.sheet.as_ref() else {
            ui.heading("character sheet");
            self.show_error(ui);
            if ui.add(crate::widgets::inverted(ui, self.home)).clicked() {
                *exit = Exit::MainMenu;
            }
            return;
        };
        let origin_kind = OriginKind::from_origin(
            record.origin_id,
            record.trait_ids.contains(&ids::traits::GHOUL),
        );
        let Some(special) = record.special else {
            ui.label("this character has no SPECIAL saved");
            if ui.add(crate::widgets::inverted(ui, self.home)).clicked() {
                *exit = Exit::MainMenu;
            }
            return;
        };
        let facts = self.sheet_facts(record, special);
        let mut plan = SkillPlan::new(record.level, &record.trait_ids, special[Attribute::Intelligence]);
        if let Some(ranks) = &record.skill_ranks {
            plan.restore(ranks, &record.tags, &record.skilled);
        }
        // in power armor: the frame's pieces; otherwise what is worn
        let worn_all: Vec<ApparelPiece> = self.catalog.details.worn_set(&record.apparel);
        // exactly what the player has put on, not the best possible set
        let loadout = loadout_of(&worn_all, origin_kind);
        let worn = worn_all;
        let stats = derive(&facts);
        let (max_lp, max_hp) = (stats.max_luck_points as i64, stats.max_health as i64);

        let player = self
            .players
            .iter()
            .find(|p| p.id == record.player_id)
            .map(|p| p.username.as_str())
            .unwrap_or("");
        let party = self
            .parties
            .iter()
            .find(|p| p.id == record.party_id)
            .map(|p| p.name.as_str())
            .unwrap_or("");
        let view = SheetView {
            record,
            player,
            party,
            party_ap: self.party_ap,
            origin: self.catalog.origins.iter().find(|o| o.id == record.origin_id),
            background: record
                .background_id
                .and_then(|id| self.catalog.backgrounds.iter().find(|b| b.id == id)),
            facts: &facts,
            plan: &plan,
            perks: &self.catalog.perks,
            traits: &self.catalog.traits,
            details: &self.catalog.details,
            names: &self.catalog.names,
            worn: &worn,
            loadout: &loadout,
            attributes: &self.catalog.special_info,
            note: self.sheet_note.as_deref(),
            junk_note: self.junk_note.as_deref(),
            stores: self.stores,
            equip_note: self.equip_note.as_deref(),
            effects: &self.effects,
            consumables: &self.consumable_info,
            conditions: &self.conditions,
        };
        // At the bottom, opening something below (a perk) keeps the view at
        // the new bottom. egui's own stick_to_bottom also jumps a freshly
        // opened sheet to the end, so this follows only when the view was at
        // the bottom last frame and the page has grown since.
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if let Some(offset) = self.sheet_follow_bottom.take() {
            area = area.vertical_scroll_offset(offset);
        }
        let output = area.show(ui, |ui| sheet_page::show(ui, &view));
        sheet_page::pinned(ui, &view, output.inner_rect);
        // a tap that stops a rolling page doesn't press what's under it
        let (pressed, released) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.any_released()));
        self.sheet_caught |= pressed && self.sheet_rolling;
        let caught = self.sheet_caught;
        self.sheet_caught &= !released;
        self.sheet_rolling = output.state.velocity().y.abs() > 40.0;
        let max_offset = (output.content_size.y - output.inner_rect.height()).max(0.0);
        let at_bottom = max_offset > 0.0 && output.state.offset.y >= max_offset - 2.0;
        let mut following = false;
        if let Some((was_bottom, height)) = self.sheet_scroll {
            if was_bottom && output.content_size.y > height + 1.0 {
                // the exact new bottom (egui doesn't clamp a larger offset);
                // a perk opens over a few frames, so keep following
                self.sheet_follow_bottom = Some(max_offset);
                following = true;
                ui.ctx().request_repaint();
            }
        }
        self.sheet_scroll = Some((at_bottom || following, output.content_size.y));
        let action = if caught { SheetAction::None } else { output.inner };
        let mut todo: Option<SheetAction> = None;
        match action {
            SheetAction::Close => {
                self.mods_window = None;
                self.conditions_window = None;
                self.addiction_prompt = None;
                self.frame_window = None;
                self.legendary_window = None;
                *exit = Exit::MainMenu;
            }
            SheetAction::None => {}
            SheetAction::Craft => *exit = Exit::Craft,
            SheetAction::Stores => *exit = Exit::Stores,
            SheetAction::Export => {
                self.export = Some(ExportDialog {
                    path: default_export_path(&record.name),
                    message: None,
                    confirmed: None,
                });
            }
            other => todo = Some(other),
        }
        if let Some(dialog) = self.export.as_mut() {
            let mut close = false;
            egui::Window::new("export character")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    if crate::platform::player_only() {
                        ui.label("save the character as a JSON file.");
                        if let Some(message) = crate::files::handed_over() {
                            dialog.message = Some(message);
                        }
                    } else {
                        ui.label("save the character as a JSON file at:");
                        ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(crate::layout::dialog_width(ui, 520.0)));
                        if ui.button("browse...").clicked() {
                            if let Some(path) = crate::files::save_file("save the character", &crate::files::JSON, &dialog.path) {
                                dialog.path = path;
                            }
                        }
                    }
                    if let Some(message) = &dialog.message {
                        ui.label(message.as_str());
                    }
                    ui.horizontal(|ui| {
                        if crate::platform::player_only() {
                            if ui.button(if crate::platform::web() { "download" } else { "choose where..." }).clicked() {
                                let name = std::path::Path::new(&dialog.path).file_name().unwrap_or("character.json".as_ref());
                                if let Err(e) = crate::files::give(&name.to_string_lossy(), &export_character(record, player, party)) {
                                    dialog.message = Some(e);
                                }
                            }
                        } else if ui.button("save").clicked() {
                            let path = dialog.path.trim().to_string();
                            let exists = std::path::Path::new(&path).exists();
                            if exists && dialog.confirmed.as_deref() != Some(path.as_str()) {
                                dialog.message = Some("that file exists; press save again to overwrite it".to_string());
                                dialog.confirmed = Some(path);
                            } else {
                                let text = export_character(record, player, party);
                                dialog.message = Some(match std::fs::write(&path, text) {
                                    Ok(()) => format!("saved {path}"),
                                    Err(e) => format!("could not save: {e}"),
                                });
                            }
                        }
                        if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.export = None;
            }
        }
        if let Some(action) = todo {
            self.apply_sheet_action(runtime, db, action, max_lp, max_hp);
        }
        self.sheet_windows(ui.ctx(), runtime, db);
        self.level_flow_ui(ui.ctx(), runtime, db);
        self.items_window_ui(ui.ctx(), runtime, db);
        self.mods_window_ui(ui.ctx(), runtime, db);
        self.conditions_window_ui(ui.ctx(), runtime, db);
        self.allies_window_ui(ui.ctx(), runtime, db);
        self.addiction_prompt_ui(ui.ctx(), runtime, db);
        self.gear_windows_ui(ui.ctx(), runtime, db);
    }

    /// Carries out a button on the sheet: write to the database first, then
    /// update the copy on screen, so the two never disagree.
    fn apply_sheet_action(&mut self, runtime: &Runtime, db: &Db, action: SheetAction, max_lp: i64, max_hp: i64) {
        self.sheet_note = None;
        self.junk_note = None;
        self.equip_note = None;
        // maximum HP before rads, and whether radiation does anything to them
        let facts = self.sheet.as_ref().and_then(|r| Some(self.sheet_facts(r, r.special?)));
        let full_hp = facts.as_ref().map_or(max_hp, |f| i64::from(full_health(f)));
        let no_rads = facts.as_ref().is_some_and(|f| derive(f).damage_resistance.radiation >= fallout_core::derived::IMMUNE);
        let Some(record) = self.sheet.as_mut() else {
            return;
        };
        let id = record.id.clone();
        let outcome: Result<(), DbError> = match action {
            SheetAction::Luck(d) => {
                let value = adjust(record.luck_points, d, 0, max_lp);
                let r = runtime.block_on(db.set_luck_points(&id, value));
                if r.is_ok() {
                    record.luck_points = value;
                }
                r
            }
            SheetAction::Health(d) => {
                let value = adjust(record.current_health, d, 0, max_hp);
                let r = runtime.block_on(db.set_current_health(&id, value));
                if r.is_ok() {
                    record.current_health = value;
                }
                r
            }
            SheetAction::Rads(d) => {
                let value = adjust(record.rad_points, d, 0, i64::MAX);
                let health = health_with_rads(full_hp, value, record.current_health);
                let r = runtime.block_on(db.set_rads(&id, value, health));
                if r.is_ok() {
                    record.rad_points = value;
                    record.current_health = health;
                }
                r
            }
            SheetAction::ToggleModule(i) => {
                let now = record.modules.get(i).map(|m| !m.equipped);
                match now {
                    Some(now) => {
                        let r = runtime.block_on(db.set_module_equipped(&id, i, now));
                        if r.is_ok() {
                            record.modules[i].equipped = now;
                        }
                        r
                    }
                    None => Ok(()),
                }
            }
            SheetAction::ToggleApparel(i) => {
                let Some(item) = record.apparel.get(i).cloned() else {
                    return;
                };
                let now = !item.equipped;
                let details = &self.catalog.details;
                let kind = OriginKind::from_origin(record.origin_id, record.trait_ids.contains(&ids::traits::GHOUL));
                // a frame: get in or out
                if details.frames.contains(&item.apparel_id) {
                    if now {
                        if let Err(block) = fallout_core::can_wear_power_armor(kind) {
                            self.equip_note = Some(block.message());
                            return;
                        }
                    }
                    let r = runtime.block_on(db.set_in_frame(&id, i, now));
                    if r.is_ok() {
                        for (j, a) in record.apparel.iter_mut().enumerate() {
                            if details.frames.contains(&a.apparel_id) {
                                a.equipped = j == i && now;
                            }
                        }
                    }
                    if let Err(e) = r {
                        self.sheet_note = Some(format!("could not save that: {e}"));
                    }
                    return;
                }
                if item.on_frame.is_some() {
                    self.equip_note = Some("that piece is on a frame; take it off the frame first".to_string());
                    return;
                }
                if now {
                    let worn: Vec<ApparelPiece> = record
                        .apparel
                        .iter()
                        .enumerate()
                        .filter(|(j, a)| *j != i && a.equipped && a.on_frame.is_none() && !details.frames.contains(&a.apparel_id))
                        .filter_map(|(_, a)| details.apparel.get(&a.apparel_id).cloned())
                        .collect();
                    if let Some(piece) = self.catalog.details.apparel.get(&item.apparel_id) {
                        if let Err(block) = can_equip(&worn, piece, kind) {
                            self.equip_note = Some(block.message());
                            return;
                        }
                    }
                }
                let r = runtime.block_on(db.set_apparel_equipped(&id, i, now));
                if r.is_ok() {
                    record.apparel[i].equipped = now;
                }
                r
            }
            SheetAction::UseConsumable(cid) => match self.consumable_info.get(&cid) {
                None => Err(DbError::NotFound(format!("consumable {cid}"))),
                Some(info) => {
                    let lead_belly = record.perks.iter().find(|(p, _)| *p == ids::perk::LEAD_BELLY).map_or(0, |(_, r)| *r);
                    let (gained, rolled) = fallout_core::irradiated(&mut fallout_core::Rng::from_time(), info, lead_belly, no_rads);
                    let mut out = fallout_core::use_consumable(info, record.current_health, full_hp, record.rad_points, gained);
                    if !rolled.is_empty() {
                        out.notes.insert(0, rolled);
                    }
                    let alcoholic = fallout_core::is_alcoholic(&info.effects);
                    let party = record.perks.iter().any(|(p, r)| *p == ids::perk::PARTY_BOY_GIRL && *r > 0);
                    // Party Boy/Girl heals 2 HP drinking alcohol
                    if alcoholic && party {
                        let most = (full_hp - out.rads).max(0);
                        out.health = (out.health + 2).min(most.max(out.health));
                    }
                    let r = runtime.block_on(db.use_consumable(&id, cid, out.health, out.rads, out.lasting.as_ref()));
                    if r.is_ok() {
                        record.current_health = out.health;
                        record.rad_points = out.rads;
                        if let Some(n) = record.consumables.iter().position(|(i, q)| *i == cid && *q > 0) {
                            record.consumables[n].1 -= 1;
                            if record.consumables[n].1 == 0 {
                                record.consumables.remove(n);
                            }
                        }
                        if !out.notes.is_empty() {
                            self.sheet_note = Some(format!("{}: {}", info.name, out.notes.join(", ")));
                        }
                        match fallout_core::addiction_cure(&info.effects) {
                            // Addictol, Radscorpion Egg Omelette...: every addiction that can be cured
                            fallout_core::AddictionCure::All => {
                                let curable: Vec<i64> = record
                                    .addictions
                                    .iter()
                                    .copied()
                                    .filter(|c| !self.conditions.addiction_type_of(*c).is_some_and(|t| t.permanent))
                                    .collect();
                                if runtime.block_on(db.remove_addictions(&id, &curable)).is_ok() {
                                    record.addictions.retain(|c| !curable.contains(c));
                                }
                            }
                            // Chem Suppressant: the player picks one to cure
                            fallout_core::AddictionCure::One if !record.addictions.is_empty() => {
                                self.conditions_window = Some(ConditionsWindow::Addictions { pick: None });
                                self.sheet_note = Some(format!("{}: cure one addiction", info.name));
                            }
                            _ => {}
                        }
                        // an addictive one asks for the addiction roll, unless the
                        // character already has that addiction
                        let kind = self.conditions.addiction_of.get(&cid).copied();
                        let already = record
                            .addictions
                            .iter()
                            .any(|c| *c == cid || (kind.is_some() && self.conditions.addiction_of.get(c).copied() == kind));
                        if info.addiction > 0 && already {
                            let name = self
                                .conditions
                                .addiction_type_of(cid)
                                .map(|t| t.name.clone())
                                .unwrap_or_else(|| format!("{} addiction", info.name));
                            self.sheet_note = Some(format!("already has {name}: no addiction roll"));
                        }
                        if info.addiction > 0 && !already {
                            let chem_resistant = record
                                .perks
                                .iter()
                                .find(|(p, _)| *p == ids::perk::CHEM_RESISTANT)
                                .map(|(_, r)| *r)
                                .unwrap_or(0);
                            let rules = fallout_core::addiction_rules(
                                alcoholic,
                                chem_resistant,
                                party,
                                blood_cleanser(&self.catalog.details, &record.apparel),
                            );
                            self.addiction_prompt =
                                Some(AddictionPrompt::new(cid, info.name.clone(), info.addiction, alcoholic, rules));
                        }
                        // read the effects back on the next frame
                        self.effects_for = None;
                    }
                    r
                }
            },
            SheetAction::EndEffect(effect_id) => {
                let r = runtime.block_on(db.end_effect(&id, effect_id));
                if r.is_ok() {
                    self.effects.retain(|e| e.id != effect_id);
                }
                r
            }
            SheetAction::Junk(slot, d) => {
                let current = record.junk.get(slot).copied().unwrap_or(0);
                let value = adjust(current, d, 0, i64::MAX);
                let r = runtime.block_on(db.set_junk(&id, slot, value));
                if r.is_ok() {
                    if let Some(cell) = record.junk.get_mut(slot) {
                        *cell = value;
                    }
                    let over = i64::from(fallout_core::junk::known(&record.materials, slot)) - value;
                    fallout_core::junk::trim(&mut record.materials, slot, over.max(0) as u32);
                }
                r
            }
            SheetAction::Material(m, d) => {
                let r = runtime.block_on(db.add_material(&id, m, d));
                if r.is_ok() {
                    let n = record.materials.entry(m).or_insert(0);
                    *n = (i64::from(*n) + d).max(0) as u32;
                    record.materials.retain(|_, n| *n > 0);
                    record.junk[m.rarity()] += d;
                }
                r
            }
            SheetAction::SortJunk => {
                self.sort_junk = Some(crate::junk_ui::SortJunk::new());
                Ok(())
            }
            SheetAction::BreakDown(at, way) => {
                let item = record.misc.get(at).and_then(|m| fallout_core::junk::item_name(&fallout_core::crafting::split_misc(m).0)).unwrap_or_default();
                match fallout_core::junk::parts(item).get(way) {
                Some(p) => {
                    let got = p.roll(&mut fallout_core::Rng::from_time());
                    let r = runtime.block_on(async {
                        db.salvage_junk_item(&id, item, &got).await?;
                        db.load_character(&id).await
                    });
                    r.map(|now| {
                        *record = now;
                        let got = if got.is_empty() { "nothing usable".to_string() } else { fallout_core::junk::text(&got) };
                        self.junk_note = Some(format!("{item}: {got}"));
                    })
                }
                None => Ok(()),
                }
            }
            SheetAction::Injury(slot, d) => {
                let mut injuries = record.injuries;
                if let Some(n) = injuries.get_mut(slot) {
                    *n = adjust(*n, d, 0, 99);
                }
                let r = runtime.block_on(db.set_injuries(&id, &injuries));
                if r.is_ok() {
                    record.injuries = injuries;
                }
                r
            }
            SheetAction::WeaponAmmo(i, d) => match record.weapons.get(i).and_then(|w| self.catalog.details.weapon_ammo(w)) {
                Some(a) => {
                    let have: u32 = record.ammo.iter().filter(|(x, _)| *x == a.loaded).map(|(_, q)| *q).sum();
                    let value = adjust(i64::from(have), d, 0, 99_999) as u32;
                    let r = runtime.block_on(db.set_stack(&id, fallout_db::StackKind::Ammo, a.loaded, value));
                    if r.is_ok() {
                        let at = record.ammo.iter().position(|(x, _)| *x == a.loaded).unwrap_or(record.ammo.len());
                        record.ammo.retain(|(x, _)| *x != a.loaded);
                        if value > 0 {
                            record.ammo.insert(at.min(record.ammo.len()), (a.loaded, value));
                        }
                    }
                    r
                }
                None => Ok(()),
            },
            SheetAction::LoadAmmo(i, ammo) => {
                let usual = record.weapons.get(i).and_then(|w| self.catalog.details.weapon_ammo(w)).map(|a| a.usual);
                let load = Some(ammo).filter(|a| Some(*a) != usual);
                let r = runtime.block_on(db.set_weapon_ammo(&id, i, load));
                if r.is_ok() {
                    if let Some(w) = record.weapons.get_mut(i) {
                        w.ammo_id = load;
                    }
                }
                r
            }
            SheetAction::Xp => {
                self.sheet_dialog = Some(SheetDialog::Xp(String::new()));
                Ok(())
            }
            SheetAction::HealthBox => {
                self.sheet_dialog = Some(SheetDialog::Health { amount: String::new(), max: max_hp });
                Ok(())
            }
            SheetAction::PieceHealthBox(index) => {
                let max = record.apparel.get(index).map(|a| self.catalog.details.piece_health(a)).unwrap_or(0);
                self.sheet_dialog = Some(SheetDialog::PieceHealth { index, amount: String::new(), max });
                Ok(())
            }
            SheetAction::Caps => {
                self.sheet_dialog = Some(SheetDialog::Caps(String::new()));
                Ok(())
            }
            SheetAction::Allies => {
                let mut roster = crate::party_roster::Roster::new(&record.party_id, Some(id.clone()));
                roster.allow_edit = false;
                self.allies_window = Some(roster);
                Ok(())
            }
            SheetAction::Notes => {
                self.sheet_dialog = Some(SheetDialog::Notes(record.notes.clone()));
                Ok(())
            }
            SheetAction::LevelUp => {
                self.level_flow = Some(LevelFlow::up(record));
                Ok(())
            }
            SheetAction::DeLevel => {
                self.level_flow = LevelFlow::down(record);
                Ok(())
            }
            SheetAction::EditWeapons => {
                self.items_window = Some(ItemsState::new(Mode::Weapons));
                Ok(())
            }
            SheetAction::EditItems => {
                self.items_window = Some(ItemsState::new(Mode::Items));
                Ok(())
            }
            SheetAction::PieceDamage { index, lost } => {
                let r = runtime.block_on(db.set_apparel_damage(&id, index, lost));
                if r.is_ok() {
                    if let Some(a) = record.apparel.get_mut(index) {
                        a.health_lost = lost.max(0);
                    }
                }
                r
            }
            SheetAction::EditFrame(i) => {
                self.frame_window = Some(i);
                self.frame_note = None;
                Ok(())
            }
            SheetAction::WeaponLegendary(i) => {
                self.legendary_window = Some(LegendaryWindow::new(ModKind::Weapon, i));
                Ok(())
            }
            SheetAction::ApparelLegendary(i) => {
                self.legendary_window = Some(LegendaryWindow::new(ModKind::Apparel, i));
                Ok(())
            }
            SheetAction::OpenFatigue => {
                self.conditions_window = Some(ConditionsWindow::Fatigue);
                Ok(())
            }
            SheetAction::OpenAddictions => {
                self.conditions_window = Some(ConditionsWindow::Addictions { pick: None });
                Ok(())
            }
            SheetAction::OpenDiseases => {
                self.conditions_window = Some(ConditionsWindow::Diseases { rolled: None, pick: None });
                Ok(())
            }
            SheetAction::EditWeaponMods(i) => {
                self.mods_window = Some(ModsState::new(ModKind::Weapon, i));
                Ok(())
            }
            SheetAction::EditApparelMods(i) => {
                self.mods_window = Some(ModsState::new(ModKind::Apparel, i));
                Ok(())
            }
            SheetAction::None | SheetAction::Close | SheetAction::Export | SheetAction::Craft | SheetAction::Stores => Ok(()),
        };
        if let Err(e) = outcome {
            self.sheet_note = Some(format!("could not save that: {e}"));
        }
    }

    /// The add/remove weapons and items windows. Each change is written, then
    /// the character is read back so the sheet shows what the database holds.
    fn items_window_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let mut action: Option<ItemAction> = None;
        let open = {
            let (Some(state), Some(record)) = (self.items_window.as_mut(), self.sheet.as_ref()) else {
                return;
            };
            let view = ItemsView { record, names: &self.catalog.names, details: &self.catalog.details };
            items_window::show(ctx, &view, state, &mut action)
        };
        if !open {
            self.items_window = None;
        }
        let Some(action) = action else {
            return;
        };
        self.apply_item_action(runtime, db, action);
    }

    /// Writes an add / remove items change and reads the character back.
    fn apply_item_action(&mut self, runtime: &Runtime, db: &Db, action: ItemAction) {
        let Some((id, misc)) = self.sheet.as_ref().map(|r| (r.id.clone(), r.misc.clone())) else {
            return;
        };
        let result: Result<(), DbError> = runtime.block_on(async {
            match action {
                ItemAction::AddWeapon(w) => db.add_weapon(&id, w).await,
                ItemAction::RemoveWeapon(i) => db.remove_weapon(&id, i).await,
                ItemAction::AddApparel(a) => db.add_apparel(&id, a).await,
                ItemAction::RemoveApparel(i) => db.remove_apparel(&id, i).await,
                ItemAction::AddModule(m) => db.add_module(&id, m).await,
                ItemAction::RemoveModule(i) => db.remove_module(&id, i).await,
                ItemAction::SetStack(kind, item, quantity) => db.set_stack(&id, kind, item, quantity).await,
                ItemAction::AmmoEffects(ammo, effects) => {
                    db.set_ammo_effects(ammo, &effects).await?;
                    if let Some(a) = self.catalog.details.ammo.get_mut(&ammo) {
                        a.effects = effects;
                    }
                    Ok(())
                }
                ItemAction::AddMisc(text) => {
                    let mut list = misc.clone();
                    list.push(text);
                    db.set_misc(&id, &list).await
                }
                ItemAction::SetCarriedMod(kind, mod_id, for_id, quantity) => {
                    db.set_carried_mod(&id, kind, mod_id, for_id, quantity).await
                }
                ItemAction::RemoveMisc(i) => {
                    let mut list = misc.clone();
                    if i < list.len() {
                        list.remove(i);
                    }
                    db.set_misc(&id, &list).await
                }
            }
        });
        match result.and_then(|()| runtime.block_on(db.load_character(&id))) {
            Ok(record) => {
                self.sheet = Some(record);
                self.sheet_note = None;
            }
            Err(e) => self.sheet_note = Some(format!("could not change the items: {e}")),
        }
    }

    /// The mods window for a weapon. Each change is written, then the
    /// character is read back. Besides the attach or detach itself:
    /// - a mod that brings a weapon (a bayonet) adds it on, and takes it
    ///   away again when the mod comes off or is swapped out;
    /// - a mod in a slot that closes (a muzzle whose bracketed barrel came
    ///   off) comes off into the inventory too.
    fn mods_window_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let mut action: Option<ModAction> = None;
        let open = {
            let (Some(state), Some(record)) = (self.mods_window.as_mut(), self.sheet.as_ref()) else {
                return;
            };
            let view = ModsView { record, details: &self.catalog.details, names: &self.catalog.names };
            mods_window::show(ctx, &view, state, &mut action)
        };
        if !open {
            self.mods_window = None;
        }
        let Some(action) = action else {
            return;
        };
        self.apply_mod_action(runtime, db, action);
    }

    /// Writes a mods window change (on the item the window is open for) and
    /// reads the character back.
    fn apply_mod_action(&mut self, runtime: &Runtime, db: &Db, action: ModAction) {
        let Some((kind, mut index)) = self.mods_window.as_ref().map(|s| (s.kind, s.index)) else {
            return;
        };
        let Some(id) = self.sheet.as_ref().map(|r| r.id.clone()) else {
            return;
        };
        let change = match action {
            ModAction::Attach { mod_id, for_id } => fallout_db::ModChange::Attach { mod_id, for_id },
            ModAction::Detach(mod_id) => fallout_db::ModChange::Detach(mod_id),
        };
        let changed = match kind {
            ModKind::Weapon => runtime.block_on(db.change_weapon_mod(&id, index, change, &self.catalog.details)),
            ModKind::Apparel => runtime.block_on(db.change_apparel_mod(&id, index, change)),
        };
        let result: Result<(), DbError> =
            match changed {
                Ok(new_index) => {
                    index = new_index;
                    Ok(())
                }
                Err(e) => Err(e),
            };
        if let Some(state) = self.mods_window.as_mut() {
            state.index = index;
        }
        match result.and_then(|()| runtime.block_on(db.load_character(&id))) {
            Ok(record) => {
                self.sheet = Some(record);
                self.sheet_note = None;
            }
            Err(e) => self.sheet_note = Some(format!("could not change the mods: {e}")),
        }
    }

    /// The fatigue, addictions or diseases window. Each change is written,
    /// then the character is read back.
    fn conditions_window_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let mut action: Option<ConditionAction> = None;
        let (open, id) = {
            let (Some(window), Some(record)) = (self.conditions_window.as_mut(), self.sheet.as_ref()) else {
                return;
            };
            let disease_fatigue = fallout_core::condition_mods(
                &fallout_core::Needs::default(),
                &record
                    .diseases
                    .iter()
                    .filter_map(|d| self.conditions.diseases.iter().find(|x| x.id == *d))
                    .map(|d| d.effect.as_str())
                    .collect::<Vec<_>>(),
            )
            .fatigue;
            let view = ConditionsView {
                record,
                conditions: &self.conditions,
                names: &self.catalog.names,
                effects: &self.effects,
                disease_fatigue,
            };
            (conditions_window::show(ctx, &view, window, &mut action), record.id.clone())
        };
        if !open {
            self.conditions_window = None;
        }
        let Some(action) = action else {
            return;
        };
        let _ = id;
        self.apply_condition_action(runtime, db, action);
    }

    /// Writes a fatigue / addiction / disease change and reads the
    /// character back.
    fn apply_condition_action(&mut self, runtime: &Runtime, db: &Db, action: ConditionAction) {
        let Some(id) = self.sheet.as_ref().map(|r| r.id.clone()) else {
            return;
        };
        let result = runtime.block_on(async {
            match action {
                ConditionAction::SetNeeds(needs) => db.set_needs(&id, &needs).await,
                ConditionAction::AddAddiction(c) => db.add_addiction(&id, c).await,
                ConditionAction::RemoveAddictions(list) => db.remove_addictions(&id, &list).await,
                ConditionAction::AddDisease(d) => db.add_disease(&id, d).await,
                ConditionAction::RemoveDisease(i) => db.remove_disease(&id, i).await,
            }
        });
        match result.and_then(|()| runtime.block_on(db.load_character(&id))) {
            Ok(record) => {
                self.sheet = Some(record);
                self.sheet_note = None;
            }
            Err(e) => self.sheet_note = Some(format!("could not save that: {e}")),
        }
    }

    /// The power armor frame and legendary effect windows. Each change is
    /// written, then the character is read back.
    fn gear_windows_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let Some(record) = self.sheet.as_ref() else {
            return;
        };
        let id = record.id.clone();
        let view = GearView { record, details: &self.catalog.details, names: &self.catalog.names };
        let mut frame_action: Option<FrameAction> = None;
        let mut legendary_action: gear_windows::LegendaryAction = None;
        let mut close_frame = false;
        let mut close_legendary = false;
        if let Some(frame) = self.frame_window {
            close_frame = !gear_windows::frame_window(ctx, &view, frame, self.frame_note.as_deref(), &mut frame_action);
        }
        if let Some(w) = self.legendary_window.as_mut() {
            close_legendary = !gear_windows::legendary_window(ctx, &view, w, &mut legendary_action);
        }
        let _ = id;
        if close_frame {
            self.frame_window = None;
        }
        if close_legendary {
            self.legendary_window = None;
        }
        self.apply_gear(runtime, db, frame_action, legendary_action);
    }

    /// Writes a frame window or legendary window change (on the item the
    /// window is open for) and reads the character back.
    fn apply_gear(
        &mut self,
        runtime: &Runtime,
        db: &Db,
        frame_action: Option<FrameAction>,
        legendary_action: gear_windows::LegendaryAction,
    ) {
        let Some(record) = self.sheet.as_ref() else {
            return;
        };
        let id = record.id.clone();
        // getting in checks the pieces can be worn by this character
        let kind = OriginKind::from_origin(record.origin_id, record.trait_ids.contains(&ids::traits::GHOUL));
        let blocked = match frame_action {
            Some(FrameAction::SetIn(true)) => fallout_core::can_wear_power_armor(kind).err().map(|b| b.message()),
            _ => None,
        };
        if let Some(message) = blocked {
            self.frame_note = Some(message.clone());
            self.equip_note = Some(message);
            return;
        }
        if frame_action.is_some() {
            self.frame_note = None;
        }
        let result: Option<Result<(), DbError>> = match (self.frame_window, frame_action) {
            (Some(frame), Some(FrameAction::Attach { piece, replacing })) => {
                Some(runtime.block_on(db.attach_to_frame(&id, piece, frame, replacing)))
            }
            (Some(_), Some(FrameAction::Detach(piece))) => Some(runtime.block_on(db.detach_from_frame(&id, piece))),
            (Some(frame), Some(FrameAction::SetIn(inside))) => Some(runtime.block_on(db.set_in_frame(&id, frame, inside))),
            (Some(_), Some(FrameAction::SetDamage { piece, lost })) => {
                Some(runtime.block_on(db.set_apparel_damage(&id, piece, lost)))
            }
            (Some(_), Some(FrameAction::HealthBox(piece))) => {
                let max = self
                    .sheet
                    .as_ref()
                    .and_then(|r| r.apparel.get(piece))
                    .map(|a| self.catalog.details.piece_health(a))
                    .unwrap_or(0);
                self.sheet_dialog = Some(SheetDialog::PieceHealth { index: piece, amount: String::new(), max });
                None
            }
            (Some(frame), Some(FrameAction::RepairAll)) => {
                let pieces: Vec<usize> = self
                    .sheet
                    .as_ref()
                    .map(|r| r.apparel.iter().enumerate().filter(|(_, a)| a.on_frame == Some(frame) && a.health_lost > 0).map(|(i, _)| i).collect())
                    .unwrap_or_default();
                Some(runtime.block_on(async {
                    for p in pieces {
                        db.set_apparel_damage(&id, p, 0).await?;
                    }
                    Ok(())
                }))
            }
            _ => None,
        }
        .or_else(|| {
            let w = self.legendary_window.as_ref()?;
            let chosen = legendary_action?;
            Some(runtime.block_on(db.set_legendary(w.kind, &id, w.index, chosen)))
        });
        let Some(result) = result else {
            return;
        };
        match result.and_then(|()| runtime.block_on(db.load_character(&id))) {
            Ok(record) => {
                self.sheet = Some(record);
                self.sheet_note = None;
            }
            Err(e) => self.sheet_note = Some(format!("could not save that: {e}")),
        }
    }

    /// The addiction roll after using an addictive consumable.
    fn addiction_prompt_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let Some(prompt) = self.addiction_prompt.as_mut() else {
            return;
        };
        let Some(id) = self.sheet.as_ref().map(|r| r.id.clone()) else {
            self.addiction_prompt = None;
            return;
        };
        match conditions_window::prompt(ctx, prompt) {
            PromptOutcome::Open => {}
            PromptOutcome::NotAddicted => self.addiction_prompt = None,
            PromptOutcome::Addicted => {
                let cid = prompt.consumable_id;
                self.addiction_prompt = None;
                match runtime
                    .block_on(db.add_addiction(&id, cid))
                    .and_then(|()| runtime.block_on(db.load_character(&id)))
                {
                    Ok(record) => self.sheet = Some(record),
                    Err(e) => self.sheet_note = Some(format!("could not save the addiction: {e}")),
                }
            }
        }
    }

    /// The level-up / de-level window, and writing its result.
    fn level_flow_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        if self.level_flow.is_none() {
            return;
        }
        let books = self.enabled_books();
        let mut flag_toggle: Option<(i64, bool)> = None;
        let (cancel, updated) = {
            let (Some(flow), Some(record)) = (self.level_flow.as_mut(), self.sheet.as_ref()) else {
                return;
            };
            let fctx = FlowCtx { record, perks: &self.catalog.perks, books: &books };
            match levelup_flow::show(ctx, &fctx, flow) {
                FlowResult::Open => (false, None),
                FlowResult::ToggleFlag(perk) => {
                    let on = !record.flagged.contains(&perk);
                    match runtime.block_on(db.set_flagged(&record.id, perk, on)) {
                        Ok(()) => flag_toggle = Some((perk, on)),
                        Err(e) => self.sheet_note = Some(format!("could not save the flag: {e}")),
                    }
                    (false, None)
                }
                FlowResult::Cancel => (true, None),
                FlowResult::Apply => match levelup_flow::apply(record, flow) {
                    Ok(done) => (false, Some((done, flow.new_level))),
                    Err(message) => {
                        self.sheet_note = Some(message);
                        (true, None)
                    }
                },
            }
        };
        if let (Some((perk, on)), Some(record)) = (flag_toggle, self.sheet.as_mut()) {
            record.flagged.retain(|p| *p != perk);
            if on {
                record.flagged.push(perk);
            }
        }
        if cancel {
            self.level_flow = None;
        }
        let Some((updated, new_level)) = updated else {
            return;
        };
        let (Some(special), Some(ranks)) = (updated.special, updated.skill_ranks) else {
            self.sheet_note = Some("this character has no skills or SPECIAL saved".to_string());
            self.level_flow = None;
            return;
        };
        let step = PerkStep {
            character_id: updated.id.clone(),
            special,
            gifted: updated.gifted.clone(),
            trained: updated.trained.clone(),
            ranks,
            tags: updated.tags.clone(),
            skilled: updated.skilled.clone(),
            perks: updated.perks.clone(),
            flagged: updated.flagged.clone(),
            choices: updated.perk_choices.clone(),
        };
        match runtime.block_on(db.save_level_change(&step, new_level)) {
            Ok(()) => {
                self.sheet = Some(updated);
                self.sheet_note = None;
            }
            Err(e) => self.sheet_note = Some(format!("could not save the level change: {e}")),
        }
        self.level_flow = None;
    }

    /// The small windows opened from the sheet: xp, caps and notes.
    fn allies_window_ui(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let Some(roster) = self.allies_window.as_mut() else {
            return;
        };
        let mut open = true;
        let screen = ctx.screen_rect();
        let shown = egui::Window::new("companion and allies")
            .open(&mut open)
            .collapsible(false)
            .default_size([(screen.width() * 0.7).max(screen.width().min(500.0) - 24.0), screen.height() * 0.7])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(if crate::platform::phone() {
                        "the GM edits them, and the rest of the party's NPCs, on their computer"
                    } else {
                        "the whole party's NPCs, and editing them, are on the manage campaign page"
                    })
                    .weak(),
                );
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    roster.show(ui, runtime, db);
                });
            });
        crate::widgets::invert_close(ctx, shown.as_ref());
        if !open {
            self.allies_window = None;
        }
    }

    /// Fills in what the generic junk is at random (the terminal version).
    pub(crate) fn guess_junk(&mut self, runtime: &Runtime, db: &Db) {
        let Some(record) = self.sheet.as_mut() else { return };
        let mut rng = fallout_core::Rng::from_time();
        let mut what = fallout_core::junk::Known::new();
        for slot in 0..3 {
            what.extend(fallout_core::junk::guess(&mut rng, slot, record.generic_junk(slot)));
        }
        match runtime.block_on(db.identify_junk(&record.id, &what)) {
            Ok(()) => {
                for (m, n) in what {
                    *record.materials.entry(m).or_insert(0) += n;
                }
            }
            Err(e) => self.sheet_note = Some(format!("could not save that: {e}")),
        }
    }

    /// Specific junk: asks what the generic junk is, once when the sheet is
    /// opened, or whenever it's called up.
    fn junk_window(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        let Some(record) = self.sheet.as_mut() else { return };
        if !record.specific_junk {
            self.junk_asked = false;
            self.sort_junk = None;
            return;
        }
        if !self.junk_asked {
            self.junk_asked = true;
            if crate::junk_ui::generic_text(record).is_some() {
                self.sort_junk = Some(crate::junk_ui::SortJunk::new());
            }
        }
        let Some(w) = self.sort_junk.as_mut() else { return };
        match w.show(ctx, record) {
            crate::junk_ui::Sorted::Not => {}
            crate::junk_ui::Sorted::Later => self.sort_junk = None,
            crate::junk_ui::Sorted::Is(what) => {
                match runtime.block_on(db.identify_junk(&record.id, &what)) {
                    Ok(()) => {
                        for (m, n) in what {
                            *record.materials.entry(m).or_insert(0) += n;
                        }
                    }
                    Err(e) => self.sheet_note = Some(format!("could not save that: {e}")),
                }
                self.sort_junk = None;
            }
        }
    }

    fn sheet_windows(&mut self, ctx: &egui::Context, runtime: &Runtime, db: &Db) {
        self.junk_window(ctx, runtime, db);
        let Some(dialog) = self.sheet_dialog.as_mut() else {
            return;
        };
        let Some(record) = self.sheet.as_mut() else {
            return;
        };
        let id = record.id.clone();
        let mut close = false;
        let mut failure: Option<String> = None;
        let title = match &*dialog {
            SheetDialog::Xp(_) => "add / remove xp",
            SheetDialog::Caps(_) => "add / remove caps",
            SheetDialog::Notes(_) => "notes",
            SheetDialog::Health { .. } => "add / remove health",
            SheetDialog::PieceHealth { .. } => "add / remove power armor health",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| match dialog {
                SheetDialog::Health { amount, max } => {
                    health_box(ui, runtime, db, &id, record, amount, *max, None, &mut close, &mut failure);
                }
                SheetDialog::PieceHealth { index, amount, max } => {
                    health_box(ui, runtime, db, &id, record, amount, *max, Some(*index), &mut close, &mut failure);
                }
                SheetDialog::Notes(text) => {
                    // twice the old 10 rows by 480, but never wider than the screen
                    let width = px(ui, 960.0).min(ui.ctx().screen_rect().width() * 0.85);
                    // long notes scroll, so the buttons stay on the screen
                    let room = (ui.ctx().screen_rect().height() - px(ui, 140.0)).max(px(ui, 60.0));
                    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(text).desired_rows(20).desired_width(width));
                    });
                    ui.horizontal(|ui| {
                        if ui.button("save").clicked() {
                            match runtime.block_on(db.set_notes(&id, text)) {
                                Ok(()) => {
                                    record.notes = text.clone();
                                    close = true;
                                }
                                Err(e) => failure = Some(e.to_string()),
                            }
                        }
                        if ui.add(crate::widgets::inverted(ui, "cancel")).clicked() {
                            close = true;
                        }
                    });
                }
                SheetDialog::Xp(amount) | SheetDialog::Caps(amount) => {
                    let is_xp = title == "add / remove xp";
                    let current = if is_xp { record.xp as i64 } else { record.caps };
                    ui.label(format!("currently {current}"));
                    ui.horizontal(|ui| {
                        ui.label("amount");
                        ui.add(egui::TextEdit::singleline(amount).desired_width(px(ui, 120.0)));
                    });
                    let parsed = amount.trim().parse::<i64>().ok().filter(|n| *n >= 0);
                    if parsed.is_none() && !amount.trim().is_empty() {
                        ui.label("enter a whole number, 0 or more");
                    }
                    ui.horizontal(|ui| {
                        for (label, sign) in [("add", 1i64), ("remove", -1i64)] {
                            if ui.add_enabled(parsed.is_some(), egui::Button::new(label)).clicked() {
                                let value = (current + sign * parsed.unwrap_or(0)).max(0);
                                let result = if is_xp {
                                    runtime.block_on(db.set_xp(&id, value))
                                } else {
                                    runtime.block_on(db.set_caps(&id, value))
                                };
                                match result {
                                    Ok(()) => {
                                        if is_xp {
                                            record.xp = value as u64;
                                        } else {
                                            record.caps = value;
                                        }
                                        close = true;
                                    }
                                    Err(e) => failure = Some(e.to_string()),
                                }
                            }
                        }
                        if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
                            close = true;
                        }
                    });
                }
            });
        if let Some(message) = failure {
            self.sheet_note = Some(format!("could not save that: {message}"));
        }
        if close {
            self.sheet_dialog = None;
        }
    }
}

impl Creation {
    /// Opens a saved character: a finished one goes to the sheet, an
    /// unfinished one resumes at its first page that is not saved yet.
    /// Creation with what an npc has filled in where the rules allow; every
    /// step is still the player's.
    pub fn from_npc(runtime: &Runtime, db: &Db, draft: fallout_db::NpcDraft, party: Option<String>) -> Result<Creation, DbError> {
        let mut c = Creation::start(runtime, db)?;
        if let Some(p) = party {
            c.party_id = p;
        }
        c.draft.name = draft.name.trim().to_string();
        c.draft.set_level(draft.level.clamp(1, 100) as u32);
        if let Some(origin) = crate::convert::origin_for(&draft).and_then(|name| c.catalog.origins.iter().find(|o| o.name == name)) {
            c.draft.select_origin(origin.id);
        }
        c.npc = Some(draft);
        Ok(c)
    }

    fn npc_window(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.npc else { return };
        let shown = egui::Window::new(&d.name)
            .id(egui::Id::new("creation_npc"))
            .default_pos([ctx.screen_rect().right() - crate::scale::px_ctx(ctx, 560.0), crate::scale::px_ctx(ctx, 130.0)])
            .open(&mut self.show_npc)
            .default_size([crate::scale::px_ctx(ctx, 520.0), crate::scale::px_ctx(ctx, 560.0)])
            .max_height(ctx.screen_rect().height() - crate::scale::px_ctx(ctx, 80.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| crate::npc_page::block_ui(ui, &d.to_block("npc")));
            });
        crate::widgets::invert_close(ctx, shown.as_ref());
    }

    pub fn from_record(runtime: &Runtime, db: &Db, record: CharacterRecord) -> Result<Creation, DbError> {
        let mut c = Creation::start(runtime, db)?;
        c.character_id = Some(record.id.clone());
        c.player_id = record.player_id.clone();
        c.party_id = record.party_id.clone();
        if record.accepted {
            c.accepted = true;
            c.sheet = Some(record);
            return Ok(c);
        }
        c.fill(&record);

        // the first page that is not saved
        let target = [Page::Origin, Page::Special, Page::Skills, Page::Perks, Page::Background]
            .into_iter()
            .find(|p| !c.page_done(*p))
            .unwrap_or(Page::Review);
        c.stage = Stage::Page(target);
        Ok(c)
    }

    /// A finished character back in creation, as a second one: the pages are
    /// filled in, and changing the origin keeps what that allows (8.0.3).
    pub fn again(runtime: &Runtime, db: &Db, record: CharacterRecord) -> Result<Creation, DbError> {
        let mut c = Creation::start(runtime, db)?;
        c.character_id = Some(new_id());
        c.player_id = record.player_id.clone();
        c.party_id = record.party_id.clone();
        c.source = Some(Source::new(record.clone()));
        c.fill(&record);
        c.background.carry(Some(carried_by(&record)));
        c.stage = Stage::Page(Page::Origin);
        Ok(c)
    }

    /// The pages as the character has them.
    fn fill(&mut self, record: &CharacterRecord) {
        let c = self;
        // origin page
        c.draft.name = record.name.clone();
        c.draft.set_level(record.level);
        c.draft.select_origin(record.origin_id);
        let can_ghoul = c
            .catalog
            .origins
            .iter()
            .find(|o| o.id == record.origin_id)
            .map(|o| o.can_ghoul)
            .unwrap_or(false);
        if record.origin_id != ids::origin::GHOUL {
            c.draft.set_ghoul(record.trait_ids.contains(&ids::traits::GHOUL), can_ghoul);
        }
        if let Some(options) = c.origin_options() {
            for id in &record.trait_ids {
                if !options.forced.contains(id) {
                    c.draft.toggle_pick(*id, &options);
                }
            }
        }
        if c.origin_complete() && c.final_trait_ids().map(|t| t == record.trait_ids).unwrap_or(false) {
            c.saved_draft = Some(c.draft.clone());
        }

        // SPECIAL
        if c.saved_draft.is_some() {
            if let (Some(special), Some((kind, has_gifted))) = (record.special, c.special_key()) {
                if let Some(page) = SpecialPage::restored(kind, has_gifted, &special, &record.gifted, &record.trained) {
                    c.saved_special = Some(page.snapshot());
                    c.special = Some(page);
                }
            }
        }

        // skills
        if let (Some(ranks), Some((level, traits, intelligence))) = (record.skill_ranks.as_ref(), c.skill_inputs()) {
            let mut page = SkillsPage::restored(level, &traits, intelligence, ranks, &record.tags, &record.skilled);
            if let Some(s) = &c.source {
                page.plan_mut().set_extra(s.extra_at(level));
            }
            c.saved_skills = Some(page.snapshot());
            c.skills = Some(page);
        }

        // perks
        c.perk_ranks = record.perks.iter().map(|(k, v)| (*k, *v)).collect();
        c.perk_flagged = record.flagged.iter().copied().collect();
        c.perk_choices = record.perk_choices.iter().cloned().collect();
        if c.perks_complete() {
            c.saved_perks = c.perk_snapshot();
        }

        // background
        if let Some(background_id) = record.background_id {
            c.background = BackgroundPage::restored(background_id, carried_by(record));
            if c.background_valid() {
                c.saved_background = Some(c.background.snapshot());
            }
        }
    }
}

/// In power armor with a mod that re-rolls addiction rolls (Blood Cleanser).
fn blood_cleanser(details: &fallout_db::ItemDetails, apparel: &[fallout_core::OwnedApparel]) -> bool {
    let Some(frame) = details.frame_worn(apparel) else {
        return false;
    };
    apparel
        .iter()
        .filter(|a| a.on_frame == Some(frame))
        .flat_map(|a| a.mod_ids.iter())
        .filter_map(|m| details.apparel_mods.get(m))
        .any(|m| m.effects.iter().any(|e| e.to_lowercase().contains("addiction roll")))
}

/// The add / remove box for health: the character's (`piece` None) or a
/// power armor piece's. Adding stops at `max`, removing at 0.
#[allow(clippy::too_many_arguments)]
fn health_box(
    ui: &mut egui::Ui,
    runtime: &Runtime,
    db: &Db,
    id: &str,
    record: &mut CharacterRecord,
    amount: &mut String,
    max: i64,
    piece: Option<usize>,
    close: &mut bool,
    failure: &mut Option<String>,
) {
    let current = match piece {
        Some(i) => (max - record.apparel.get(i).map(|a| a.health_lost).unwrap_or(0)).max(0),
        None => record.current_health,
    };
    ui.label(format!("currently {current} / {max}"));
    ui.horizontal(|ui| {
        ui.label("amount");
        ui.add(egui::TextEdit::singleline(amount).desired_width(px(ui, 120.0)));
    });
    let parsed = amount.trim().parse::<i64>().ok().filter(|n| *n >= 0);
    if parsed.is_none() && !amount.trim().is_empty() {
        ui.label("enter a whole number, 0 or more");
    }
    ui.horizontal(|ui| {
        for (label, sign) in [("add", 1i64), ("remove", -1i64)] {
            if ui.add_enabled(parsed.is_some(), egui::Button::new(label)).clicked() {
                let value = (current + sign * parsed.unwrap_or(0)).clamp(0, max.max(current));
                let result = match piece {
                    Some(i) => runtime.block_on(db.set_apparel_damage(id, i, max - value)),
                    None => runtime.block_on(db.set_current_health(id, value)),
                };
                match result {
                    Ok(()) => {
                        match piece {
                            Some(i) => {
                                if let Some(a) = record.apparel.get_mut(i) {
                                    a.health_lost = (max - value).max(0);
                                }
                            }
                            None => record.current_health = value,
                        }
                        *close = true;
                    }
                    Err(e) => *failure = Some(e.to_string()),
                }
            }
        }
        if ui.add(crate::widgets::inverted(ui, "close")).clicked() {
            *close = true;
        }
    });
}

#[cfg(computer)]
#[path = "tui/page_creation.rs"]
pub(crate) mod tui;

#[cfg(test)]
mod tests {
    use super::*;

    /// Decides whatever is still open, any way the rules allow.
    fn finish_pages(c: &mut Creation, rt: &Runtime, db: &Db) {
        let options = c.origin_options().unwrap();
        for id in options.options.clone() {
            if !c.origin_complete() {
                c.draft.toggle_pick(id, &options);
            }
        }
        assert!(c.origin_complete() && c.save_origin(rt, db), "{:?}", c.error);
        c.ensure_special();
        if !c.special_complete() {
            let mut most = fallout_core::Special::default();
            Attribute::ALL.into_iter().for_each(|a| most[a] = 10);
            c.special.as_mut().unwrap().suggest(&most);
        }
        assert!(c.special_complete() && c.save_special(rt, db));
        c.ensure_skills();
        let settle = |c: &mut Creation| {
            let plan = c.skills.as_mut().unwrap().plan_mut();
            for _ in 0..2 {
                for slot in 0..plan.slots().len() {
                    if plan.tag(slot).is_none() && !plan.slot_locked(slot) {
                        let first = plan.slot_options(slot)[0];
                        plan.set_tag(slot, Some(first)).unwrap();
                    }
                }
            }
            while let Some(s) = Skill::ALL.into_iter().find(|s| plan.can_increase(*s)) {
                plan.increase(s);
            }
        };
        settle(c);
        assert!(c.skills_complete() && c.save_skills(rt, db), "{}", c.skills.as_ref().unwrap().plan().points_remaining());
        c.sync_skills_int();
        for _ in 0..200 {
            if c.perks_complete() {
                break;
            }
            let facts = c.perk_facts().unwrap();
            let books = c.enabled_books();
            let owed = perk_slots(facts.level, &facts.trait_ids);
            if let Some((id, _)) = invalid_taken(&c.catalog.perks, &facts, &books).first() {
                c.perk_ranks.remove(id);
            } else if c.perk_ranks.values().sum::<u32>() > owed {
                let id = *c.perk_ranks.keys().find(|id| perk_kind(**id) == PerkKind::Plain).unwrap();
                c.bump_rank(id, false);
            } else if c.perk_ranks.values().sum::<u32>() < owed {
                let free = c.catalog.perks.iter().find(|p| perk_kind(p.id) == PerkKind::Plain && fallout_core::perks::check_take(p, &facts, &books).is_empty());
                c.bump_rank(free.expect("a perk to take").id, true);
            } else {
                settle(c);
            }
        }
        assert!(c.perks_complete() && c.save_perks(rt, db));
        c.ensure_background();
        if !c.background_valid() {
            let (origin, traits, books) = (c.draft.origin_id().unwrap(), c.final_trait_ids().unwrap(), c.party_books());
            let row = c.catalog.backgrounds.iter().find(|b| crate::background_page::offered(b, origin, &traits) && books.contains(&b.sourcebook_id)).unwrap().clone();
            c.background.pick(rt, db, &row);
        }
        assert!(c.background_valid() && c.background.is_complete() && c.save_background(rt, db));
        c.ensure_review_cache();
        assert!(c.page_enabled(Page::Review));
    }

    /// New versions of the characters in a copy of the database in
    /// FALLOUT_DB: as they are, and as every other origin.
    #[test]
    #[ignore]
    fn a_new_version() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_again_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let load = |id: &str| rt.block_on(db.load_character(id)).unwrap();
        let count = || rt.block_on(db.list_characters()).unwrap().len();
        let mut looked = 0;
        for who in rt.block_on(db.list_characters()).unwrap().into_iter().filter(|c| c.accepted) {
            let mut old = load(&who.id);
            old.notes = "remember the well".into();
            old.xp += 7;
            old.junk = [5, 4, 3];
            old.materials.clear();
            old.rad_points = 2;
            rt.block_on(db.replace_character(&old)).unwrap();
            let old = load(&who.id);
            let before = count();

            // nothing changed: every page is done as it comes
            let mut c = Creation::again(&rt, &db, old.clone()).unwrap();
            if c.origin_complete() {
                let open: Vec<_> = Page::ALL.iter().filter(|p| **p != Page::Review && !c.page_done(**p)).map(|p| p.label()).collect();
                println!("{} level {}: still open {open:?}", old.name, old.level);
                if open.is_empty() {
                    looked += 1;
                    c.ensure_review_cache();
                    assert_eq!(count(), before, "nothing is written yet");
                    assert!(c.accept(&rt, &db), "{:?}", c.error);
                    let new = load(&c.finished().unwrap());
                    assert_ne!(new.id, old.id);
                    let mut same = new.clone();
                    (same.id, same.version, same.prerelease) = (old.id.clone(), old.version, old.prerelease.clone());
                    // they start healthy
                    (same.current_health, same.luck_points, same.rad_points, same.injuries) = (old.current_health, old.luck_points, old.rad_points, old.injuries);
                    (same.needs, same.diseases, same.addictions, same.effects) = (old.needs.clone(), old.diseases.clone(), old.addictions.clone(), old.effects.clone());
                    same.condition_texts = old.condition_texts.clone();
                    let sorted = |mut r: CharacterRecord| {
                        r.trait_ids.sort();
                        r.perks.sort();
                        r.trained.sort_by_key(|a| a.id());
                        r
                    };
                    assert_eq!(sorted(same), sorted(old.clone()));
                    assert_eq!((new.rad_points, new.current_health > 0), (0, true));
                    assert_eq!(load(&old.id), old, "the first one stays");
                }
            }

            // another origin
            if old.special.is_none() || old.party_id == NIL_ID && c.party_books().is_empty() {
                continue;
            }
            for origin in c.catalog.origins.iter().map(|o| (o.id, o.sourcebook_id)).collect::<Vec<_>>() {
                let mut c = Creation::again(&rt, &db, old.clone()).unwrap();
                if origin.0 == old.origin_id || !c.party_books().contains(&origin.1) {
                    continue;
                }
                let before = count();
                c.draft.select_origin(origin.0);
                finish_pages(&mut c, &rt, &db);
                assert_eq!(count(), before);
                assert!(c.accept(&rt, &db), "{:?}", c.error);
                assert_eq!(count(), before + 1);
                let new = load(&c.finished().unwrap());
                assert_eq!((new.origin_id, new.level, new.xp, &new.notes), (origin.0, old.level, old.xp, &old.notes));
                assert_eq!((&new.weapons, new.caps, new.junk, &new.ammo), (&old.weapons, old.caps, old.junk, &old.ammo));
                assert_eq!(new.apparel.len(), old.apparel.len());
                let total = |r: &CharacterRecord| r.skill_ranks.unwrap().total() - skill_points_total(r.special.unwrap()[Attribute::Intelligence]);
                assert_eq!(total(&new), total(&old).max(0), "{}: ranks from levels", old.name);
                rt.block_on(db.delete_character(&new.id)).unwrap();
            }
        }
        assert!(looked > 0);

        // starting equipment instead of theirs
        let old = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted && c.level == 1 && c.party_id != NIL_ID).unwrap();
        let old = load(&old.id);
        let mut c = Creation::again(&rt, &db, old.clone()).unwrap();
        c.source.as_mut().unwrap().keep = false;
        c.background.carry(None);
        assert!(!c.background_valid(), "a background's choices are made again");
        let _ = std::fs::remove_file(path);
    }

    /// Which of a character's things are from books a party doesn't use.
    #[test]
    #[ignore]
    fn other_sourcebooks() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_books_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let who = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| c.accepted && c.party_id != NIL_ID).unwrap();
        let mut r = rt.block_on(db.load_character(&who.id)).unwrap();
        r.origin_id = ids::origin::NIGHTKIN;
        let party = rt.block_on(db.create_party("core only", &[1])).unwrap();
        let found = rt.block_on(db.outside_books(&r, &party)).unwrap();
        assert!(found[0].starts_with("Nightkin ("), "{found:?}");
        assert!(rt.block_on(db.outside_books(&r, NIL_ID)).unwrap().is_empty());
        let all: Vec<i64> = rt.block_on(db.load_sourcebooks()).unwrap().iter().map(|b| b.id).collect();
        rt.block_on(db.set_party_sourcebooks(&party, &all)).unwrap();
        assert!(rt.block_on(db.outside_books(&r, &party)).unwrap().is_empty());
        let _ = std::fs::remove_file(path);
    }
}
