//! A settlement or a faction on two sides (8.12.0), and since 8.13.0 a place
//! to scavenge and the encounter deck: the GM's desktop app and
//! the GM's pages on the web. As with fights (`web_fights.rs`), either can make
//! and delete them; what was changed on one side only is taken over piece by
//! piece, and for anything changed on both this side's counts. Income, people
//! and the like add up, and so do things in the stockpile.

use std::collections::HashMap;

use fallout_core::faction::Faction;
use fallout_core::settlement::Settlement;
use fallout_core::store::{StoreKind, StoreSize};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::pieces::{merged, Kinds};
use crate::{store_from_text, Location, store_text, with_trades, Db, DbError, FactionRecord, SettlementRecord, Store};

/// Of a place to scavenge: what was found adds up.
const SEARCHED: Kinds = Kinds { whole: &[], sums: &["searches"], lists: &["haul"] };

const KINDS: Kinds = Kinds {
    whole: &[],
    sums: &["income", "people", "brahmin", "happiness", "food_store", "water_store"],
    // (a faction's)
    lists: &["deeds"],
};

/// A settlement and its stockpile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Town {
    pub s: SettlementRecord,
    pub stock: Store,
}

#[derive(Serialize, Deserialize)]
struct Shared<T> {
    id: String,
    party_id: String,
    name: String,
    visible: bool,
    state: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stock: Option<String>,
}

fn read<T: DeserializeOwned>(text: &str, what: &str) -> Result<Shared<T>, DbError> {
    serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a {what}: {e}")))
}

pub fn town_text(t: &Town) -> String {
    let s = &t.s;
    let shared = Shared { id: s.id.clone(), party_id: s.party_id.clone(), name: s.name.clone(), visible: s.visible, state: &s.state, stock: Some(store_text(&t.stock)) };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn town_from_text(text: &str) -> Result<Town, DbError> {
    let s: Shared<Settlement> = read(text, "settlement")?;
    // (the players don't trade with it)
    let stock = Store { visible: false, ..store_from_text(s.stock.as_deref().unwrap_or_default())? };
    if (&stock.id, &stock.party_id) != (&s.id, &s.party_id) {
        return Err(DbError::Invalid("that isn't a settlement: its stockpile is another's".into()));
    }
    Ok(Town { s: SettlementRecord { id: s.id, party_id: s.party_id, name: s.name, visible: s.visible, state: s.state }, stock })
}

pub fn faction_text(f: &FactionRecord) -> String {
    let shared = Shared { id: f.id.clone(), party_id: f.party_id.clone(), name: f.name.clone(), visible: f.visible, state: &f.state, stock: None };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn faction_from_text(text: &str) -> Result<FactionRecord, DbError> {
    let s: Shared<Faction> = read(text, "faction")?;
    Ok(FactionRecord { id: s.id, party_id: s.party_id, name: s.name, visible: s.visible, state: s.state })
}

/// A place to scavenge (8.13.0) is a party's; the books' never change.
pub fn location_text(l: &Location) -> String {
    serde_json::to_string(l).unwrap_or_default()
}

pub fn location_from_text(text: &str) -> Result<Location, DbError> {
    let l: Location = serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a place: {e}")))?;
    if l.id.is_empty() || l.party_id.is_none() || l.scale > 3 || l.degree > 3 {
        return Err(DbError::Invalid("that isn't a party's place".into()));
    }
    Ok(l)
}

/// A party's encounter deck (8.13.0): the cards that are out of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deck {
    pub party_id: String,
    pub out: Vec<u32>,
}

pub fn deck_text(d: &Deck) -> String {
    serde_json::to_string(d).unwrap_or_default()
}

pub fn deck_from_text(text: &str) -> Result<Deck, DbError> {
    let d: Deck = serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("that isn't a deck: {e}")))?;
    if d.out.len() > 52 || d.out.iter().any(|c| !(1..=52).contains(c)) {
        return Err(DbError::Invalid("there are no such cards".into()));
    }
    Ok(d)
}

/// A card that either side took out is out, and one it put back is back.
pub fn with_draws(here: &Deck, was: &Deck, there: &Deck) -> Deck {
    let mut out: Vec<u32> = here.out.iter().copied().filter(|c| there.out.contains(c) || !was.out.contains(c)).collect();
    out.extend(there.out.iter().filter(|c| !here.out.contains(c) && !was.out.contains(c)));
    Deck { party_id: here.party_id.clone(), out }
}

pub fn with_searches(here: &Location, was: &Location, there: &Location) -> Location {
    // (what was inside a place that's gone is by itself)
    together(&SEARCHED, here, was, there)
}

fn both<T: Serialize + DeserializeOwned + Clone>(here: &T, was: &T, there: &T) -> T {
    together(&KINDS, here, was, there)
}

pub(crate) fn together<T: Serialize + DeserializeOwned + Clone>(kinds: &Kinds, here: &T, was: &T, there: &T) -> T {
    let value = |x: &T| serde_json::to_value(x).ok();
    let (h, w, t) = (value(here), value(was), value(there));
    merged(kinds, "", h.as_ref(), w.as_ref(), t.as_ref()).and_then(|v: Value| serde_json::from_value(v).ok()).unwrap_or_else(|| here.clone())
}

/// What one side made of a name or a tick, unless the other changed it too.
pub(crate) fn picked<T: PartialEq + Clone>(here: &T, was: &T, there: &T) -> T {
    if here == was { there.clone() } else { here.clone() }
}

/// `here`, with what was done to it elsewhere between `was` and `there`.
pub fn with_days(here: &SettlementRecord, was: &SettlementRecord, there: &SettlementRecord) -> SettlementRecord {
    let day = |s: &SettlementRecord| s.state.day;
    // both ended a day: one of them, not a bit of each
    let mut state = if day(here) != day(was) && day(there) != day(was) { here.state.clone() } else { both(&here.state, &was.state, &there.state) };
    if state != here.state {
        state.happiness = state.happiness.clamp(1, 20);
    }
    SettlementRecord { name: picked(&here.name, &was.name, &there.name), visible: picked(&here.visible, &was.visible, &there.visible), state, ..here.clone() }
}

pub fn with_news(here: &Town, was: &Town, there: &Town) -> Town {
    Town { s: with_days(&here.s, &was.s, &there.s), stock: with_trades(&here.stock, &was.stock, &there.stock) }
}

pub fn with_deeds(here: &FactionRecord, was: &FactionRecord, there: &FactionRecord) -> FactionRecord {
    FactionRecord {
        name: picked(&here.name, &was.name, &there.name),
        visible: picked(&here.visible, &was.visible, &there.visible),
        state: both(&here.state, &was.state, &there.state),
        ..here.clone()
    }
}

/// What a place is in `web_places`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    Settlement,
    Faction,
    /// To scavenge (8.13.0).
    Location,
    /// Its id is the party's.
    Deck,
    /// These two have tables of their own for what was agreed (`web_stores`,
    /// `web_companions`).
    Store,
    Companion,
    /// These three are the road's (8.18.0, `web_road.rs`).
    Vehicle,
    Travel,
    /// An extended test, by its `uid`.
    Test,
    /// One being written, for a party (8.23.0, `web_campaigns.rs`).
    Campaign,
}

impl PlaceKind {
    pub fn key(self) -> &'static str {
        match self {
            PlaceKind::Settlement => "settlement",
            PlaceKind::Faction => "faction",
            PlaceKind::Location => "location",
            PlaceKind::Deck => "deck",
            PlaceKind::Store => "store",
            PlaceKind::Companion => "companion",
            PlaceKind::Vehicle => "vehicle",
            PlaceKind::Travel => "travel",
            PlaceKind::Test => "test",
            PlaceKind::Campaign => "campaign",
        }
    }
}

impl Db {
    pub async fn settlement(&self, id: &str) -> Result<SettlementRecord, DbError> {
        let party: Option<String> = sqlx::query_scalar("SELECT party_id FROM settlements WHERE id = ?1").bind(id).fetch_optional(self.pool()).await?;
        let list = self.settlements(&party.unwrap_or_default()).await?;
        list.into_iter().find(|s| s.id == id).ok_or_else(|| DbError::NotFound("that settlement is gone".into()))
    }

    pub async fn faction(&self, id: &str) -> Result<FactionRecord, DbError> {
        let party: Option<String> = sqlx::query_scalar("SELECT party_id FROM factions WHERE id = ?1").bind(id).fetch_optional(self.pool()).await?;
        let list = self.factions(&party.unwrap_or_default()).await?;
        list.into_iter().find(|f| f.id == id).ok_or_else(|| DbError::NotFound("that faction is gone".into()))
    }

    pub async fn town(&self, id: &str) -> Result<Town, DbError> {
        let s = self.settlement(id).await?;
        let stock = match self.store(id).await {
            Ok(stock) => stock,
            Err(DbError::NotFound(_)) => Store { id: id.into(), ..Store::new(&s.party_id, &s.name, StoreKind::General, StoreSize::Merchant) },
            Err(e) => return Err(e),
        };
        Ok(Town { s, stock })
    }

    /// Saves a settlement and its stockpile, both or neither.
    pub async fn save_town(&self, t: &Town) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_store_in(&mut tx, &t.stock).await?;
        Self::save_settlement_in(&mut tx, &t.s).await?;
        tx.commit().await?;
        Ok(())
    }

    /// What each was when it was last the same at `host`; also those deleted
    /// here since.
    pub async fn agreed_places(&self, kind: PlaceKind, host: &str) -> Result<HashMap<String, String>, DbError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT place_id, agreed FROM web_places WHERE host = ?1 AND kind = ?2").bind(host).bind(kind.key()).fetch_all(self.pool()).await?;
        Ok(rows.into_iter().collect())
    }

    pub(crate) async fn note_agreed(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, kind: PlaceKind, id: &str, host: &str, agreed: &str) -> Result<(), DbError> {
        sqlx::query("INSERT INTO web_places (place_id, host, kind, agreed) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (place_id, host) DO UPDATE SET agreed = ?4")
            .bind(id)
            .bind(host)
            .bind(kind.key())
            .bind(agreed)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    /// Whether it's still what it was. (Another connection reads what was there
    /// before; the caller has written already, so nobody else does.)
    pub(crate) fn still<T: PartialEq>(was: Option<&T>, here: Result<T, DbError>) -> Result<(), DbError> {
        match (was, here) {
            (Some(was), Ok(here)) if here == *was => Ok(()),
            (None, Err(DbError::NotFound(_))) => Ok(()),
            (_, Err(e)) if !matches!(e, DbError::NotFound(_)) => Err(e),
            _ => Err(DbError::Conflict),
        }
    }

    /// Notes what one is at `host`, and saves it as it became here, if it's
    /// still as it was (`None`: not here): both or neither.
    pub async fn agree_town(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Town>, &Town)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Settlement, id, host, agreed).await?;
        if let Some((was, now)) = now {
            Self::still(was, self.town(id).await)?;
            Self::save_store_in(&mut tx, &now.stock).await?;
            Self::save_settlement_in(&mut tx, &now.s).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn agree_faction(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&FactionRecord>, &FactionRecord)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Faction, id, host, agreed).await?;
        if let Some((was, now)) = now {
            Self::still(was, self.faction(id).await)?;
            Self::save_faction_in(&mut tx, now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn agree_location(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Location>, &Location)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Location, id, host, agreed).await?;
        if let Some((was, now)) = now {
            Self::still(was, self.location(id).await)?;
            Self::save_location_in(&mut tx, now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn deck(&self, party_id: &str) -> Result<Deck, DbError> {
        Ok(Deck { party_id: party_id.into(), out: self.deck_out(party_id).await? })
    }

    /// The one a party has, if any card was ever drawn.
    pub async fn used_deck(&self, party_id: &str) -> Result<Option<Deck>, DbError> {
        let there: Option<String> = sqlx::query_scalar("SELECT party_id FROM encounter_decks WHERE party_id = ?1").bind(party_id).fetch_optional(self.pool()).await?;
        match there {
            Some(_) => Ok(Some(self.deck(party_id).await?)),
            None => Ok(None),
        }
    }

    pub async fn drop_deck(&self, party_id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM encounter_decks WHERE party_id = ?1").bind(party_id).execute(self.pool()).await?;
        Ok(())
    }

    pub async fn agree_deck(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Deck>, &Deck)>) -> Result<(), DbError> {
        if let Some((was, now)) = now {
            Self::still(was, self.deck(id).await)?;
            self.set_deck_out(id, &now.out).await?;
        }
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Deck, id, host, agreed).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn forget_agreed_place(&self, id: &str, host: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM web_places WHERE place_id = ?1 AND host = ?2").bind(id).bind(host).execute(self.pool()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settle::{material, materials};
    use fallout_core::faction::Deed;

    fn town() -> Town {
        let state = Settlement { people: 5, income: 4, notes: "a spy".into(), ..Default::default() };
        let s = SettlementRecord { id: "t".into(), party_id: "p".into(), name: "Drumlin".into(), visible: true, state };
        let stock = Store { id: "t".into(), stock: vec![materials(0, 10)], ..Store::new("p", "Drumlin", StoreKind::General, StoreSize::Merchant) };
        Town { s, stock }
    }

    #[test]
    fn text_and_back() {
        let t = town();
        let back = town_from_text(&town_text(&t)).unwrap();
        assert_eq!((&back.s, &back.stock.stock, back.stock.visible), (&t.s, &t.stock.stock, false));
        let f = FactionRecord::new("p", "Minutemen", Faction::default());
        assert_eq!(faction_from_text(&faction_text(&f)).unwrap(), f);
        assert!(town_from_text(&faction_text(&f)).is_err() && faction_from_text("{}").is_err());
        let other = Town { stock: Store { id: "x".into(), ..t.stock.clone() }, ..t };
        assert!(town_from_text(&town_text(&other)).is_err());
    }

    #[test]
    fn both_sides_count() {
        let was = town();
        let (mut here, mut there) = (was.clone(), was.clone());
        // there a day passes, here they get Income, another name and a guard
        let mut rng = fallout_core::Rng::new(1);
        there.s.state.end_day(0, &mut rng);
        there.s.state.income = 6;
        there.stock.stock[0].quantity = 13;
        here.s.state.income = 5;
        here.s.state.job_mut("guard").people = 2;
        here.s.name = "Drumlin Diner".into();
        here.stock.stock[0].quantity = 8;
        let now = with_news(&here, &was, &there);
        assert_eq!((now.s.state.day, now.s.state.income, now.s.state.log.len()), (2, 7, 1));
        assert_eq!((now.s.name.as_str(), now.s.state.job("guard").unwrap().people, material(&now.stock.stock, 0)), ("Drumlin Diner", 2, 11));
        // the same day ended on both: one of them
        here.s.state.end_day(0, &mut rng);
        here.s.state.income = 1;
        let now = with_news(&here, &was, &there);
        assert_eq!((now.s.state.day, now.s.state.income), (2, 1));
        assert_eq!(with_news(&was, &was, &there).s, there.s);
    }

    #[test]
    fn the_same_on_both_sides_counts_twice() {
        let was = Location::new("p", "Mart");
        let mut now = was.clone();
        now.searches = 1;
        assert_eq!(with_searches(&now, &was, &now).searches, 2);
        assert_eq!(with_searches(&now, &now, &now).searches, 1);
        let back = location_from_text(&location_text(&now)).unwrap();
        assert!(back == now && location_from_text("{}").is_err());
        let deck = |out: &[u32]| Deck { party_id: "p".into(), out: out.to_vec() };
        assert_eq!(with_draws(&deck(&[1, 2, 9]), &deck(&[1, 2]), &deck(&[2, 3])).out, [2, 9, 3]);
        assert!(deck_from_text(&deck_text(&deck(&[53]))).is_err());
    }

    #[test]
    fn deeds_add_up() {
        let was = FactionRecord::new("p", "Minutemen", Faction { deeds: vec![Deed { good: true, what: "helped".into(), who: None }], ..Default::default() });
        let (mut here, mut there) = (was.clone(), was.clone());
        here.state.deeds.push(Deed { good: false, what: "stole".into(), who: None });
        there.state.deeds.push(Deed { good: true, what: "paid".into(), who: None });
        there.state.set_rank(None, "the party", 3, "a test");
        let now = with_deeds(&here, &was, &there);
        assert_eq!(now.state.deeds.iter().map(|d| d.what.as_str()).collect::<Vec<_>>(), ["helped", "stole", "paid"]);
        assert_eq!((now.state.party.rank, now.state.log.len()), (3, 1));
        // the list cleared there, and one more here
        there.state.deeds.clear();
        assert_eq!(with_deeds(&here, &was, &there).state.deeds.len(), 1);
    }
}
