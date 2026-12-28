//! What a roll on the loot tables turned up, for the GM to hand out (8.13.0):
//! on the rolls page and in a place that was searched.

use std::sync::Arc;

use fallout_core::encounter_tables::EncounterTable;
use fallout_core::loot::{LootTable, LootTables};
use fallout_core::Rng;
use fallout_db::casting::Codex;
use fallout_db::finds::{loot_perks, Haul, Item, Loot};
use fallout_db::play::Rulebook;
use fallout_db::{sync_text, Db, GmTables, Location, NpcSummary};
use serde::{Deserialize, Serialize};

use crate::characters::note_version;
use crate::fights::{npcs, Person};
use crate::places::{no, Did};
use crate::session::User;
use crate::sheet::rulebook;
use crate::{Answer, App};

/// More than anyone keeps on a list.
pub const MOST: usize = 200;
/// Of what's written down one by one: a weapon, a piece of armor.
const PIECES: u32 = 50;

/// All that the GM's pages roll on.
pub struct GmBook {
    pub book: Arc<Rulebook>,
    pub loot: Loot,
    /// In the books' order, the GM's own first.
    pub tables: Vec<LootTable>,
    pub encounters: Vec<EncounterTable>,
    /// The books' places.
    pub places: Vec<Location>,
    pub npcs: Vec<NpcSummary>,
    pub codex: Codex,
}

pub async fn gm_book(app: &App, db: &Db) -> Answer<Arc<GmBook>> {
    let book = rulebook(app, db).await?;
    let rev = |table: &'static str| sqlx::query_scalar::<_, String>(table).fetch_optional(&app.accounts);
    let revs = (rev("SELECT rev FROM gm_tables").await?, rev("SELECT rev FROM codex").await?);
    let mut kept = app.gm_book.lock().await;
    if let Some((of, all)) = &*kept {
        if *of == revs && Arc::ptr_eq(&all.book, &book) {
            return Ok(all.clone());
        }
    }
    let text: Option<String> = sqlx::query_scalar("SELECT tables FROM gm_tables").fetch_optional(&app.accounts).await?;
    let own: GmTables = text.map_or(Ok(GmTables::default()), |t| serde_json::from_str(&t)).map_err(crate::broken)?;
    let mut tables = own.loot;
    tables.extend(db.loot_tables().await?);
    let npcs: Vec<NpcSummary> = npcs(app).await?.iter().map(|n| n.summary()).collect();
    let all = Arc::new(GmBook {
        loot: Loot::new(LootTables { tables: tables.iter().map(|t| (t.id.clone(), t.clone())).collect() }, book.names.clone(), book.details.clone()),
        tables,
        encounters: own.encounters,
        places: own.places,
        codex: npcs.iter().map(|n| ((n.kind, n.id.clone()), n.clone())).collect(),
        npcs,
        book,
    });
    *kept = Some((revs, all.clone()));
    Ok(all)
}

// -------------------------------------------------------------- what's shown

#[derive(Serialize)]
struct Thing {
    name: String,
    remark: String,
    /// Which piece of armor it is.
    piece: Option<String>,
    quantity: u32,
    /// It's something a character can own.
    can: bool,
    given: Option<String>,
}

#[derive(Serialize)]
pub struct Find {
    /// Its place in the list, from the end: new ones come in front.
    at: usize,
    table: String,
    name: String,
    /// "17 (8 + 9)"
    roll: Option<String>,
    down: bool,
    up: bool,
    then: Vec<String>,
    items: Vec<Thing>,
}

pub fn shown(loot: &Loot, found: &[Haul]) -> Vec<Find> {
    let thing = |i: &Item| {
        let (name, remark) = loot.found_name(i);
        Thing { name, remark, piece: loot.item_name(&i.row).filter(|_| i.row.one_of), quantity: i.quantity, can: loot.gifts(i).is_some(), given: i.given.clone() }
    };
    let find = |(i, h): (usize, &Haul)| {
        let (down, up) = loot.movable(h);
        let rolled = loot.tables.tables.get(&h.table).is_some_and(|t| t.d20s > 0);
        let roll = h.steps.first().filter(|_| rolled).map(|s| {
            let (dice, sum) = (s.dice.iter().map(u32::to_string).collect::<Vec<_>>().join(" + "), s.dice.iter().sum::<u32>());
            if s.value == sum { format!("{} ({dice})", s.value) } else { format!("{} (rolled {sum}: {dice})", s.value) }
        });
        Find {
            at: found.len() - 1 - i,
            table: h.table.clone(),
            name: loot.table_name(&h.table).into(),
            roll,
            down,
            up,
            then: h.steps.iter().skip(1).map(|s| format!("{}: {}", loot.table_name(&s.table).to_lowercase(), s.value)).collect(),
            items: h.items.iter().map(thing).collect(),
        }
    };
    found.iter().enumerate().map(find).collect()
}

/// Who things can be given to, with their perks for looting.
#[derive(Serialize)]
pub struct Taker {
    pub id: String,
    pub name: String,
    pub perks: Vec<String>,
}

pub fn takers(book: &GmBook, people: &[Person]) -> Vec<Taker> {
    people.iter().map(|p| Taker { id: p.r.id.clone(), name: p.r.name.clone(), perks: loot_perks(&book.book.perks, &p.r) }).collect()
}

// --------------------------------------------------------------- what's done

/// One thing done with the finds. `at` is from the end, and `table` what should
/// be there.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum FindAct {
    /// Up or down the table, for a Luck point.
    Move { at: usize, table: String, by: i64 },
    Discard { at: usize, table: String },
    Clear,
    Number { at: usize, table: String, item: usize, n: u32 },
    Give { at: usize, table: String, item: usize, who: String },
    GiveAll { who: String },
}

pub async fn act(app: &App, db: &Db, user: &User, loot: &Loot, people: &[Person], found: &mut Vec<Haul>, rng: &mut Rng, act: &FindAct) -> Answer<Did> {
    let gone = || no("that isn't on the list any more");
    let place = |at: usize, table: &str| found.len().checked_sub(at + 1).filter(|i| found[*i].table == table);
    match act {
        FindAct::Clear => found.clear(),
        FindAct::Move { at, table, by } => {
            let Some(i) = place(*at, table) else { return gone() };
            let (down, up) = loot.movable(&found[i]);
            if (*by < 0 && !down) || (*by > 0 && !up) {
                return no("it can't be moved any further");
            }
            found[i] = loot.moved(&found[i], (*by).clamp(-1, 1), rng);
        }
        FindAct::Discard { at, table } => {
            let Some(i) = place(*at, table) else { return gone() };
            found.remove(i);
        }
        FindAct::Number { at, table, item, n } => {
            let Some(x) = place(*at, table).and_then(|i| found[i].items.get_mut(*item)).filter(|x| x.given.is_none()) else { return gone() };
            x.quantity = (*n).clamp(1, 9999);
        }
        FindAct::Give { at, table, item, who } => {
            let Some(i) = place(*at, table).filter(|i| found[*i].items.get(*item).is_some_and(|x| x.given.is_none())) else { return gone() };
            return give(app, db, user, loot, people, found, &[(i, *item)], who).await;
        }
        FindAct::GiveAll { who } => {
            let all: Vec<(usize, usize)> = found
                .iter()
                .enumerate()
                .flat_map(|(i, h)| h.items.iter().enumerate().filter(|(_, x)| x.given.is_none()).map(move |(k, _)| (i, k)))
                .collect();
            return give(app, db, user, loot, people, found, &all, who).await;
        }
    }
    Ok(Did::default())
}

/// Hands things to a character: it's in their history.
#[allow(clippy::too_many_arguments)]
async fn give(app: &App, db: &Db, user: &User, loot: &Loot, people: &[Person], found: &mut [Haul], which: &[(usize, usize)], who: &str) -> Answer<Did> {
    let Some(p) = people.iter().find(|p| p.r.id == who) else { return no("they aren't in the party any more") };
    let (mut gifts, mut given) = (Vec::new(), Vec::new());
    for (i, k) in which {
        let item = &found[*i].items[*k];
        if matches!(item.row.kind.as_str(), "weapons" | "apparel" | "robot_modules") && item.quantity > PIECES {
            return no(format!("{} are too many of those at once", item.quantity));
        }
        if let Some(g) = loot.gifts(item) {
            gifts.extend(g);
            given.push((*i, *k));
        }
    }
    if gifts.is_empty() {
        return no("there's nothing to give");
    }
    note_version(app, who, &sync_text(&db.load_character(who).await?), "the server", true).await?;
    db.give(who, &gifts).await?;
    note_version(app, who, &sync_text(&db.load_character(who).await?), &user.signature(), true).await?;
    for (i, k) in given {
        found[i].items[k].given = Some(p.r.name.clone());
    }
    Ok(Did::default())
}
