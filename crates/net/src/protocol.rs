//! What host and players say to each other.

use std::net::SocketAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use fallout_core::vehicle::Owned;
use fallout_db::NpcDraft;

pub const UDP_PORT: u16 = 47620;
pub const TCP_PORT: u16 = 47621;
pub const DISCOVER: &[u8] = b"FALLOUT2D20-DISCOVER";
pub const APP_NAME: &str = "fallout_2d20";
/// Requests bigger than this are refused (a character is a few KB).
pub const MAX_LINE: usize = 4 * 1024 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(6);

/// A host's answer to a discovery broadcast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Announce {
    pub app: String,
    pub version: String,
    pub host: String,
    pub port: u16,
    pub parties: Vec<HostedInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostedInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub id: String,
    pub name: String,
}

/// One of the player's characters on the host, with its revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteChar {
    pub id: String,
    pub name: String,
    pub level: i64,
    pub rev: String,
}

/// A party character, for the party overview.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyCard {
    pub id: String,
    pub name: String,
    pub player: String,
    pub origin: String,
    pub level: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub luck: i64,
    pub max_luck: i64,
    pub rads: i64,
    pub defense: i64,
    pub initiative: i64,
    pub injuries: i64,
    pub mine: bool,
}

/// A companion or ally of one of the player's characters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionView {
    pub id: String,
    pub name: String,
    pub role: String,
    pub owner: String,
    pub hp: i64,
    pub max_hp: i64,
    pub luck: i64,
    pub injuries: Vec<String>,
    pub notes: String,
    pub draft: NpcDraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferStatus {
    pub character_id: String,
    /// "pending", "accepted" or "rejected"
    pub state: String,
}

/// A store the GM has opened to the players (3.7.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopView {
    pub id: String,
    pub name: String,
    pub keeper: String,
    /// "weapons and ammo, shop"
    pub about: String,
    pub caps: i64,
    /// Purchases go through without the GM.
    pub free: bool,
    pub lines: Vec<ShopLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopLine {
    /// `Stock::key`
    pub key: String,
    pub kind: String,
    pub item: Option<i64>,
    pub name: String,
    pub rarity: Option<i64>,
    pub quantity: u32,
    pub price: i64,
}

/// A trade a player asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeStatus {
    pub id: u64,
    pub store: String,
    pub character: String,
    /// "2 Stimpak for Pipe Gun"
    pub summary: String,
    /// "pending", "approved" or "declined"
    pub state: String,
    /// What was paid; below 0, what they got.
    pub caps: i64,
    /// From the GM.
    pub message: String,
}

/// Where the party stands with a faction or place (4.4.0).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FactionView {
    pub name: String,
    pub place: bool,
    pub about: String,
    /// 0 hostile to 5 allied
    pub rank: i32,
    pub meaning: String,
    /// This player's characters with a rank of their own: (name, rank, meaning).
    pub own: Vec<(String, i32, String)>,
}

/// A vehicle of the party's, or of one of its characters (5.2.0).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VehicleView {
    pub id: String,
    pub name: String,
    /// Whose it is: a character's name, or none for the party's.
    pub owner: Option<String>,
    /// Without the GM's notes.
    pub state: Owned,
    /// "Stimpak x2"
    pub trunk: Vec<String>,
}

/// A settlement as the players see it (4.3.0): how it's doing and what their
/// characters could do there. The GM runs it, so there's nothing to send back.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SettlementView {
    pub id: String,
    pub name: String,
    pub about: String,
    pub leader: String,
    pub day: i32,
    /// "friendly"
    pub reputation: String,
    /// (name, value, short of what they need)
    pub numbers: Vec<(String, String, bool)>,
    pub actions: Vec<ActionView>,
    /// Odd jobs the locals would give a friend: (name, attribute, what).
    pub tasks: Vec<(String, String, String)>,
    /// "lounge: 3 of 5 days"
    pub building: Vec<String>,
    /// "guard post x2"
    pub built: Vec<String>,
    pub stockpile: Vec<String>,
    pub residents: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ActionView {
    pub name: String,
    pub what: String,
    /// The characters the GM has doing it today, by name.
    pub who: Vec<String>,
    /// And how many of the locals.
    pub people: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub party: String,
    /// The party's action points (3.1.2).
    pub ap: i64,
    pub characters: Vec<RemoteChar>,
    pub offers: Vec<OfferStatus>,
    pub cards: Vec<PartyCard>,
    pub companions: Vec<CompanionView>,
    pub shops: Vec<ShopView>,
    pub trades: Vec<TradeStatus>,
    pub settlements: Vec<SettlementView>,
    pub factions: Vec<FactionView>,
    pub vehicles: Vec<VehicleView>,
    /// The party plays with specific junk (5.3.0).
    pub specific_junk: bool,
    /// The optional thirst rules (6.3.0).
    pub parched: bool,
    /// The sourcebooks the party may use (8.0.0).
    pub sourcebooks: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// What do you host? (the same answer as discovery, over TCP, for when
    /// discovery is blocked)
    Hello,
    Join { version: String, party_id: String, code: String },
    NewPlayer { token: String, name: String },
    Choose { token: String, player_id: String },
    Poll { token: String },
    Pull { token: String, character_id: String },
    /// A change made during the session; refused if the host's copy moved
    /// on since `base_rev`.
    Push { token: String, character_id: String, text: String, base_rev: String },
    /// A character the player built or imported, new to the host.
    Upload { token: String, character_id: String, text: String },
    /// Changes made offline, for the GM to accept or reject.
    Offer { token: String, character_id: String, text: String },
    Companion { token: String, npc_id: String, hp: i64, luck: i64, injuries: Vec<String>, notes: String },
    /// Buy from and sell to a store: (`Stock::key`, how many).
    Trade { token: String, store_id: String, character_id: String, buy: Vec<(String, u32)>, sell: Vec<(String, u32)>, note: String },
    CancelTrade { token: String, trade_id: u64 },
    Leave { token: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Hello(Announce),
    Joined { token: String, host: String, party_id: String, party: String, players: Vec<PlayerInfo> },
    Players { players: Vec<PlayerInfo> },
    Chosen { player: PlayerInfo },
    Status(Status),
    Character { character_id: String, text: String, rev: String },
    Pushed { rev: String },
    Conflict { rev: String },
    Uploaded { character_id: String, rev: String },
    Traded(TradeStatus),
    Done,
    Error { message: String },
}

/// Send one request and wait for the answer.
pub async fn call(addr: SocketAddr, req: &Request) -> Result<Response, String> {
    let work = async {
        let stream = TcpStream::connect(addr).await.map_err(|e| format!("can't reach the host: {e}"))?;
        let (read, mut write) = stream.into_split();
        let mut line = serde_json::to_string(req).map_err(|e| e.to_string())?;
        line.push('\n');
        write.write_all(line.as_bytes()).await.map_err(|e| e.to_string())?;
        write.flush().await.map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(read);
        let mut answer = String::new();
        reader.read_line(&mut answer).await.map_err(|e| e.to_string())?;
        if answer.trim().is_empty() {
            return Err("the host closed the connection".to_string());
        }
        serde_json::from_str::<Response>(answer.trim()).map_err(|e| format!("a reply the app doesn't understand: {e}"))
    };
    match tokio::time::timeout(TIMEOUT, work).await {
        Ok(r) => r,
        Err(_) => Err("the host didn't answer in time".to_string()),
    }
}
