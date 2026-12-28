//! What the web server and its clients (the browser app, the GM's desktop app)
//! say to each other (8.0.0). JSON over https.

use fallout_db::{GmChange, OwnModel, PartyRule, OwnTable, TableChange, NpcChange, NpcDraft, ItemChange, ItemAsk, ItemDraft, ItemRequest};
use serde::{Deserialize, Serialize};


/// Who is signed in, and what the front page has to know before that.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Me {
    pub user: Option<Account>,
    /// Signing in with Google is set up.
    pub google: bool,
    /// The game data has arrived from the GM's app.
    pub ready: bool,
    pub version: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    /// Their username, or their Google address without one.
    pub name: String,
    pub username: Option<String>,
    pub google: Option<String>,
    pub password: bool,
    pub gm: bool,
    pub player_id: Option<String>,
    /// The colors of the site's pages (8.5.1).
    #[serde(default)]
    pub theme: Option<String>,
    /// Those of the theme "custom" (8.25.2).
    #[serde(default)]
    pub palette: Option<Palette>,
    /// May open the GM's sourcebook PDFs (8.25.0).
    #[serde(default)]
    pub books: bool,
}

/// Every color the app uses; the site has all but `tint`, the CRT phosphor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette {
    pub background: [u8; 3],
    pub panel: [u8; 3],
    pub text: [u8; 3],
    pub dim_text: [u8; 3],
    pub accent: [u8; 3],
    pub border: [u8; 3],
    pub tint: [u8; 3],
}

/// A sourcebook PDF on the server, for whoever may open it (8.25.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookOnline {
    pub id: i64,
    /// The PDF's page number minus the printed one.
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterLine {
    pub id: String,
    pub name: String,
    pub origin: String,
    pub level: u32,
    pub ready: bool,
    pub player: Named,
    pub party: Named,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDoc {
    pub id: String,
    pub player_id: String,
    pub party_id: String,
    /// The character file format (`fallout_db::sync_text`).
    pub text: String,
    pub rev: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Save {
    pub text: String,
    /// The revision these changes were made on.
    pub base_rev: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewCharacter {
    pub id: String,
    pub party_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub rev: String,
    /// The character as it is now, when that isn't what was sent.
    pub text: Option<String>,
    /// What was changed on both sides, where the other's was kept.
    pub kept_theirs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub error: String,
}

/// All that the browser app shows, besides the game data.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppState {
    /// Of all this: ask with it, and the answer is `null` until something
    /// changed.
    pub rev: String,
    pub account: Account,
    /// Whoever the characters belong to, and the person's own player.
    pub players: Vec<Named>,
    pub parties: Vec<PartyInfo>,
    pub characters: Vec<CharacterDoc>,
    /// The GM's own items (8.17.0), which can be newer than the game data.
    #[serde(default)]
    pub items: Vec<ItemDraft>,
    /// What the person asked the GM to add, and the answers.
    #[serde(default)]
    pub requests: Vec<ItemRequest>,
    /// For a GM: what players ask for (8.19.0).
    #[serde(default)]
    pub asked: Vec<ItemRequest>,
    #[serde(default)]
    pub books: Vec<BookOnline>,
}

/// A player asks for an item in one of their parties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewItem {
    pub party_id: String,
    pub ask: ItemAsk,
}

/// A GM saves an item in the browser (8.19.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemEdit {
    pub item: ItemDraft,
    /// As it was when they opened it.
    pub was: Option<ItemDraft>,
}

/// A GM saves an NPC of the codex in the browser (8.20.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcEdit {
    /// (a draft doesn't take its id along)
    pub id: String,
    pub npc: NpcDraft,
    /// As it was when they opened it.
    pub was: Option<NpcDraft>,
}

/// A GM saves one of their loot or encounter tables in the browser (8.21.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableEdit {
    pub table: OwnTable,
    /// As it was when they opened it.
    pub was: Option<OwnTable>,
}

/// A GM saves a vehicle model or mod of their own in the browser (8.22.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEdit {
    pub model: OwnModel,
    /// As it was when they opened it.
    pub was: Option<OwnModel>,
}

/// And chooses a rule for a party.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEdit {
    pub rule: PartyRule,
    pub on: bool,
}

/// The GM's answer: the item as it's approved, or None to decline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAnswer {
    pub approved: Option<ItemDraft>,
    #[serde(default)]
    pub words: String,
}

// ---------------------------------------------- the GM's desktop app (a key)

/// What the server has.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ServerInfo {
    /// The app version it was built from.
    pub version: String,
    /// `Db::version` of its game database; both sides need the same. Without
    /// one yet, the version it would make.
    pub db_version: i64,
    /// `Db::game_data_rev`, once it has a game.
    pub game_rev: Option<String>,
    /// Which version of `Db::gm_data` it has, for the GM's browser (8.14.0).
    #[serde(default)]
    pub gm_rev: Option<String>,
    /// Custom items the GM changed in a browser (8.19.0), until the desktop app
    /// says that it has them.
    #[serde(default)]
    pub item_changes: Vec<ItemChange>,
    /// And NPCs of the codex (8.20.0).
    #[serde(default)]
    pub npc_changes: Vec<NpcChange>,
    /// And loot and encounter tables (8.21.0).
    #[serde(default)]
    pub table_changes: Vec<TableChange>,
    /// And vehicle models and the parties' rules (8.22.0).
    #[serde(default)]
    pub gm_changes: Vec<GmChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyInfo {
    pub id: String,
    pub name: String,
    pub sourcebooks: Vec<i64>,
    pub specific_junk: bool,
    pub parched: bool,
}

/// The GM's players, and the parties they put online. Replaces what the server
/// had, except where characters or accounts still use it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Owners {
    pub players: Vec<Named>,
    pub parties: Vec<PartyInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncLine {
    pub id: String,
    pub name: String,
    pub player_id: String,
    pub party_id: String,
    pub rev: String,
    /// The GM's app has had it before.
    pub seen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SyncList {
    /// For the app in the GM's browser (8.14.0): ask for news with it.
    #[serde(default)]
    pub rev: String,
    pub characters: Vec<SyncLine>,
    /// Deleted on the web: (id, by whom).
    pub deleted: Vec<(String, String)>,
    /// The stores it has, and the party NPCs: (id, party, which version by
    /// `fallout_db::store_rev`). `DELETED` for one that was deleted on the web.
    #[serde(default)]
    pub stores: Vec<(String, String, String)>,
    #[serde(default)]
    pub companions: Vec<(String, String, String)>,
    /// The action points of each party (8.10.0).
    #[serde(default)]
    pub ap: Vec<(String, fallout_db::Ap)>,
    /// The fights it has (8.11.0), the same way.
    #[serde(default)]
    pub fights: Vec<(String, String, String)>,
    /// The settlements and factions it has (8.12.0), as the fights.
    #[serde(default)]
    pub settlements: Vec<(String, String, String)>,
    #[serde(default)]
    pub factions: Vec<(String, String, String)>,
    /// The places to scavenge and the encounter decks (8.13.0), as the fights.
    #[serde(default)]
    pub locations: Vec<(String, String, String)>,
    #[serde(default)]
    pub decks: Vec<(String, String, String)>,
    /// Vehicles, journeys and camps, and extended tests (8.18.0), as the fights.
    #[serde(default)]
    pub vehicles: Vec<(String, String, String)>,
    #[serde(default)]
    pub travels: Vec<(String, String, String)>,
    #[serde(default)]
    pub tests: Vec<(String, String, String)>,
    #[serde(default)]
    pub campaigns: Vec<(String, String, String)>,
    /// Which version of `fallout_db::GmTables`.
    #[serde(default)]
    pub tables: Option<String>,
    /// Which version of the codex's NPCs it has, for the GM's pages.
    #[serde(default)]
    pub codex: Option<String>,
    /// And of the vehicle models and mods, for the GM's browser.
    #[serde(default)]
    pub models: Option<String>,
    /// There are `ServerInfo::item_changes`, `npc_changes`,
    /// `table_changes` or `gm_changes`.
    #[serde(default)]
    pub changes: bool,
    /// Trades waiting for the GM, oldest first.
    #[serde(default)]
    pub trades: Vec<WebTrade>,
    /// Items players made, the same way (8.17.0).
    #[serde(default)]
    pub requests: Vec<ItemRequest>,
}

/// The version of something that isn't there any more.
pub const DELETED: &str = "deleted";

/// A trade a player asked for on the web (8.7.0). Goods by `Stock::key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebTrade {
    pub id: u64,
    pub party_id: String,
    pub store_id: String,
    pub store: String,
    pub character_id: String,
    pub character: String,
    pub player_id: String,
    pub player: String,
    pub buy: Vec<(String, u32)>,
    pub sell: Vec<(String, u32)>,
    pub note: String,
    pub summary: String,
}

/// A store as the GM's app has it (`fallout_db::store_text`), or a companion
/// (`fallout_db::companion_text`), or a fight (`fallout_db::fight_text`), a
/// settlement or a faction (`fallout_db::town_text`, `faction_text`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedDoc {
    pub text: String,
    /// The version on the server that this replaces; `None` for a new one.
    pub base_rev: Option<String>,
}

/// A party's action points, changed since they were `was` on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedAp {
    pub was: fallout_db::Ap,
    pub now: fallout_db::Ap,
}

/// A character from the GM's app: new to the server, or moved to another
/// player or party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub player_id: String,
    pub party_id: String,
    /// Only for a new one.
    pub text: Option<String>,
}
