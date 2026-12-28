//! What the GM runs in more than one place at once: in the desktop app, on the
//! web's own pages, and in the app in a browser (8.14.0). Each kind says how
//! it's read, written and put together.

use std::collections::{HashMap, HashSet};
use std::future::Future;

use fallout_core::campaign::Outline;
use fallout_db::{
    campaign_from_text, campaign_text, with_pages,
    car_from_text, car_text, trial_from_text, trial_text, trip_from_text, trip_text, with_attempts, with_miles, with_rides, Car, Trial, Trip, companion_from_text, companion_text, store_from_text, store_text, with_play, with_trades, Fellow, NpcRole, Store, deck_from_text, deck_text, faction_from_text, faction_text, fight_from_text, fight_text, location_from_text, location_text, outer_first, town_from_text, town_text, with_deeds, with_draws,
    with_moves, with_news, with_searches, Db, DbError, Deck, FactionRecord, Fight, Location, PlaceKind, Town,
};

/// A thing the GM runs on both sides: either makes it, changes it and deletes
/// it. Players change some of them too.
pub(crate) trait Run: Clone + Send + Sync {
    /// Its route: `/api/sync/<path>`.
    const PATH: &'static str;
    /// Players change it on the web, so the log says when that came here.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    const TOLD: bool = false;
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn party(&self) -> &str;
    /// What else shows it here: a character's sheet, or its own page.
    fn shown_with(&self) -> Option<&str> {
        None
    }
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
    /// Those that aren't for any party: the server doesn't get them, or not
    /// any more.
    fn without_party(_db: &Db) -> impl Future<Output = Result<Vec<String>, DbError>> + Send {
        async { Ok(Vec::new()) }
    }
    /// Those of a party that the server can't have as they are.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn left_out(_db: &Db, _party: &str) -> impl Future<Output = Result<HashSet<String>, DbError>> + Send {
        async { Ok(HashSet::new()) }
    }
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

/// The party's companions, allies and recurring NPCs.
impl Run for Fellow {
    const PATH: &'static str = "companions";
    const TOLD: bool = true;
    fn id(&self) -> &str {
        &self.npc.id
    }
    fn name(&self) -> &str {
        self.npc.name()
    }
    fn party(&self) -> &str {
        &self.npc.party_id
    }
    fn shown_with(&self) -> Option<&str> {
        self.npc.owner_id.as_deref()
    }
    fn text(&self) -> String {
        companion_text(self)
    }
    fn read(text: &str) -> Result<Fellow, DbError> {
        companion_from_text(text)
    }
    fn with(&self, was: &Fellow, there: &Fellow) -> Fellow {
        with_play(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.party_npcs(party).await?.into_iter().map(|n| n.id).collect())
    }
    /// (whom they follow isn't in the party)
    async fn left_out(db: &Db, party: &str) -> Result<HashSet<String>, DbError> {
        let members = db.party_members(party).await?;
        let lost = |n: &fallout_db::PartyNpc| n.role != NpcRole::Npc && !members.iter().any(|m| n.owner_id.as_ref() == Some(&m.id));
        Ok(db.party_npcs(party).await?.into_iter().filter(lost).map(|n| n.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Fellow, DbError> {
        db.fellow(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_companions(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Fellow>, &Fellow)>) -> Result<(), DbError> {
        db.agree_companion(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_companion(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.drop_party_npc(id).await
    }
}

/// What a party has on the road (8.18.0): its vehicles.
impl Run for Car {
    const PATH: &'static str = "vehicles";
    fn id(&self) -> &str {
        &self.v.id
    }
    fn name(&self) -> &str {
        &self.v.name
    }
    fn party(&self) -> &str {
        &self.v.party_id
    }
    fn text(&self) -> String {
        car_text(self)
    }
    fn read(text: &str) -> Result<Car, DbError> {
        car_from_text(text)
    }
    fn with(&self, was: &Car, there: &Car) -> Car {
        with_rides(self, was, there)
    }
    fn adopt(&self, mut there: Car) -> Car {
        there.trunk.rev = self.trunk.rev;
        there
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.party_vehicles(party).await?.into_iter().map(|v| v.id).collect())
    }
    /// (whose it is isn't in the party)
    async fn left_out(db: &Db, party: &str) -> Result<HashSet<String>, DbError> {
        let members = db.party_members(party).await?;
        let lost = |v: &fallout_db::PartyVehicle| v.owner_id.as_ref().is_some_and(|o| !members.iter().any(|m| m.id == *o));
        Ok(db.party_vehicles(party).await?.into_iter().filter(lost).map(|v| v.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Car, DbError> {
        db.car(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Vehicle, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Car>, &Car)>) -> Result<(), DbError> {
        db.agree_car(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_party_vehicle(id).await
    }
}

/// Journeys and camps.
impl Run for Trip {
    const PATH: &'static str = "travels";
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        Trip::name(self)
    }
    fn party(&self) -> &str {
        &self.party_id
    }
    fn text(&self) -> String {
        trip_text(self)
    }
    fn read(text: &str) -> Result<Trip, DbError> {
        trip_from_text(text)
    }
    fn with(&self, was: &Trip, there: &Trip) -> Trip {
        with_miles(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        db.trip_ids(party).await
    }
    async fn load(db: &Db, id: &str) -> Result<Trip, DbError> {
        db.trip(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Travel, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Trip>, &Trip)>) -> Result<(), DbError> {
        db.agree_trip(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_travel(id).await
    }
}

/// Campaigns being written, once they're for a party (8.23.0).
impl Run for Outline {
    const PATH: &'static str = "campaigns";
    fn id(&self) -> &str {
        &self.campaign.id
    }
    fn name(&self) -> &str {
        &self.campaign.name
    }
    fn party(&self) -> &str {
        self.campaign.party_id.as_deref().unwrap_or_default()
    }
    fn shown_with(&self) -> Option<&str> {
        Some(&self.campaign.id)
    }
    fn text(&self) -> String {
        campaign_text(self)
    }
    fn read(text: &str) -> Result<Outline, DbError> {
        campaign_from_text(text)
    }
    fn with(&self, was: &Outline, there: &Outline) -> Outline {
        with_pages(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        db.campaign_ids(party).await
    }
    async fn without_party(db: &Db) -> Result<Vec<String>, DbError> {
        db.campaigns_without_party().await
    }
    async fn load(db: &Db, id: &str) -> Result<Outline, DbError> {
        db.campaign_outline(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Campaign, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Outline>, &Outline)>) -> Result<(), DbError> {
        db.agree_campaign(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_campaign(id).await
    }
}

/// Extended tests, by what's their id everywhere.
impl Run for Trial {
    const PATH: &'static str = "tests";
    fn id(&self) -> &str {
        &self.test.uid
    }
    fn name(&self) -> &str {
        &self.test.name
    }
    fn party(&self) -> &str {
        &self.test.party_id
    }
    fn text(&self) -> String {
        trial_text(self)
    }
    fn read(text: &str) -> Result<Trial, DbError> {
        trial_from_text(text)
    }
    fn with(&self, was: &Trial, there: &Trial) -> Trial {
        with_attempts(self, was, there)
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        db.trial_ids(party).await
    }
    async fn load(db: &Db, id: &str) -> Result<Trial, DbError> {
        db.trial(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_places(PlaceKind::Test, host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Trial>, &Trial)>) -> Result<(), DbError> {
        db.agree_trial(id, host, text, now).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed_place(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_trial(id).await
    }
}

/// A party's stores, open or not (8.15.0; before that only the open ones).
impl Run for Store {
    const PATH: &'static str = "stores";
    const TOLD: bool = true;
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn party(&self) -> &str {
        &self.party_id
    }
    fn shown_with(&self) -> Option<&str> {
        Some(&self.id)
    }
    fn text(&self) -> String {
        store_text(self)
    }
    fn read(text: &str) -> Result<Store, DbError> {
        store_from_text(text)
    }
    fn with(&self, was: &Store, there: &Store) -> Store {
        with_trades(self, was, there)
    }
    fn adopt(&self, there: Store) -> Store {
        Store { rev: self.rev, ..there }
    }
    async fn of_party(db: &Db, party: &str) -> Result<Vec<String>, DbError> {
        Ok(db.stores(party).await?.into_iter().map(|s| s.id).collect())
    }
    async fn load(db: &Db, id: &str) -> Result<Store, DbError> {
        db.store(id).await
    }
    async fn agreed(db: &Db, host: &str) -> Result<HashMap<String, String>, DbError> {
        db.agreed_stores(host).await
    }
    async fn agree(db: &Db, id: &str, host: &str, text: &str, now: Option<(Option<&Store>, &Store)>) -> Result<(), DbError> {
        // (its own `rev` says whether it's still as it was)
        db.agree_store(id, host, text, now.map(|(_, now)| now)).await
    }
    async fn forget(db: &Db, id: &str, host: &str) -> Result<(), DbError> {
        db.forget_agreed(id, host).await
    }
    async fn delete(db: &Db, id: &str) -> Result<(), DbError> {
        db.delete_store(id).await
    }
}
