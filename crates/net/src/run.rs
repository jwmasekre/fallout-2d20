//! What the GM runs in more than one place at once: in the desktop app, on the
//! web's own pages, and in the app in a browser (8.14.0). Each kind says how
//! it's read, written and put together.

use std::collections::HashMap;
use std::future::Future;

use fallout_db::{
    companion_from_text, companion_text, with_play, PartyNpc, deck_from_text, deck_text, faction_from_text, faction_text, fight_from_text, fight_text, location_from_text, location_text, outer_first, town_from_text, town_text, with_deeds, with_draws,
    with_moves, with_news, with_searches, Db, DbError, Deck, FactionRecord, Fight, Location, PlaceKind, Town,
};

/// A thing the GM runs on both sides: either makes it, changes it and deletes
/// it. (For `Both`, players only change what the GM's app sent.)
pub(crate) trait Run: Clone + Send + Sync {
    /// Its route: `/api/sync/<path>`.
    const PATH: &'static str;
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn party(&self) -> &str;
    fn text(&self) -> String;
    fn read(text: &str) -> Result<Self, DbError>;
    /// `self`, with what was done on the web between `was` and `there`.
    fn with(&self, was: &Self, there: &Self) -> Self;
    /// `there` in the place of `self`, which wasn't changed here.
    fn adopt(&self, there: Self) -> Self {
        there
    }
    /// There's something to it: the server hears of it.
    fn worth(&self) -> bool {
        true
    }
    /// The ids of a party's.
    fn of_party(db: &Db, party: &str) -> impl Future<Output = Result<Vec<String>, DbError>> + Send;
    fn load(db: &Db, id: &str) -> impl Future<Output = Result<Self, DbError>> + Send;
    fn agreed(db: &Db, host: &str) -> impl Future<Output = Result<HashMap<String, String>, DbError>> + Send;
    /// Notes what it is there and, with (as it was here, as it is now), saves it.
    fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Self>, &Self)>) -> impl Future<Output = Result<(), DbError>> + Send;
    fn forget(db: &Db, id: &str, host: &str) -> impl Future<Output = Result<(), DbError>> + Send;
    fn delete(db: &Db, id: &str) -> impl Future<Output = Result<(), DbError>> + Send;
}

impl Run for Fight {
    const PATH: &'static str = "fights";
    fn id(&self) -> &str {
        &self.enc.id
    }
    fn name(&self) -> &str {
        &self.enc.name
    }
    fn party(&self) -> &str {
        &self.enc.party_id
    }
    fn text(&self) -> String {
        fight_text(self)
    }
    fn read(text: &str) -> Result<Fight, DbError> {
        fight_from_text(text)
    }
    fn with(&self, was: &Fight, there: &Fight) -> Fight {
        with_moves(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.encounters(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Fight, DbError> {
        db.fight(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_fights(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Fight>, &Fight)>) -> Result<(), DbError> {
        db.agree_fight(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_fight(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_encounter(id).await
    }
}

impl Run for Town {
    const PATH: &'static str = "settlements";
    fn id(&self) -> &str {
        &self.s.id
    }
    fn name(&self) -> &str {
        &self.s.name
    }
    fn party(&self) -> &str {
        &self.s.party_id
    }
    fn text(&self) -> String {
        town_text(self)
    }
    fn read(text: &str) -> Result<Town, DbError> {
        town_from_text(text)
    }
    fn with(&self, was: &Town, there: &Town) -> Town {
        with_news(self, was, there)
    }
    fn adopt(&self, mut there: Town) -> Town {
        // (this database's own count of the stockpile's changes)
        there.stock.rev = self.stock.rev;
        there
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.settlements(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Town, DbError> {
        db.town(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Settlement, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Town>, &Town)>) -> Result<(), DbError> {
        db.agree_town(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_settlement(id).await
    }
}

impl Run for FactionRecord {
    const PATH: &'static str = "factions";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn party(&self) -> &str {
        &self.party_id
    }
    fn text(&self) -> String {
        faction_text(self)
    }
    fn read(text: &str) -> Result<FactionRecord, DbError> {
        faction_from_text(text)
    }
    fn with(&self, was: &FactionRecord, there: &FactionRecord) -> FactionRecord {
        with_deeds(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.factions(party).await?.into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<FactionRecord, DbError> {
        db.faction(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Faction, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&FactionRecord>, &FactionRecord)>) -> Result<(), DbError> {
        db.agree_faction(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_faction(id).await
    }
}

impl Run for Location {
    const PATH: &'static str = "locations";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn party(&self) -> &str {
        self.party_id.as_deref().unwrap_or_default()
    }
    fn text(&self) -> String {
        location_text(self)
    }
    fn read(text: &str) -> Result<Location, DbError> {
        location_from_text(text)
    }
    fn with(&self, was: &Location, there: &Location) -> Location {
        with_searches(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(outer_first(db.locations(party).await?).into_iter().map(|x| x.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Location, DbError> {
        db.location(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Location, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Location>, &Location)>) -> Result<(), DbError> {
        db.agree_location(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    /// (what's inside it that was deleted too comes before it)
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_location_only(id).await
    }
}

/// A party always has one; its id is the party's.
impl Run for Deck {
    const PATH: &'static str = "decks";
    fn id(&self) -> &str {
        &self.party_id
    }
    fn name(&self) -> &str {
        "the encounter deck"
    }
    fn party(&self) -> &str {
        &self.party_id
    }
    fn text(&self) -> String {
        deck_text(self)
    }
    fn read(text: &str) -> Result<Deck, DbError> {
        deck_from_text(text)
    }
    fn with(&self, was: &Deck, there: &Deck) -> Deck {
        with_draws(self, was, there)
    }
    fn worth(&self) -> bool {
        !self.out.is_empty()
    }
    async fn of_party(_: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(vec![party.to_string()])
    }
    async fn load(db: &Db, id: &str) -> Result<Deck, DbError> {
        db.deck(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Deck, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Deck>, &Deck)>) -> Result<(), DbError> {
        db.agree_deck(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.set_deck_out(id, &[]).await
    }
}

/// For the app in a browser: the desktop app has its own way with them
/// (`web_sync::Both`), and makes and deletes them.
impl Run for PartyNpc {
    const PATH: &'static str = "companions";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        PartyNpc::name(self)
    }
    fn party(&self) -> &str {
        &self.party_id
    }
    fn text(&self) -> String {
        companion_text(self)
    }
    fn read(text: &str) -> Result<PartyNpc, DbError> {
        companion_from_text(text)
    }
    /// (what it is comes from there; what happened to it here is added)
    fn with(&self, was: &PartyNpc, there: &PartyNpc) -> PartyNpc {
        with_play(there, was, self)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.party_npcs(party).await?.into_iter().map(|n| n.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<PartyNpc, DbError> {
        db.companion(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_companions(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&PartyNpc>, &PartyNpc)>) -> Result<(), DbError> {
        match now {
            Some((Some(was), now)) => db.agree_companion(id, host, text, Some((was, now))).await,
            Some((None, now)) => {
                db.put_party_npc(now).await?;
                db.agree_companion(id, host, text, None).await
            }
            None => db.agree_companion(id, host, text, None).await,
        }
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_companion(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.remove_party_npc(id).await
    }
}
