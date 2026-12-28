//! What a party has on the road, on two sides (8.18.0): its vehicles, journeys
//! and camps, and extended tests. The GM's desktop app and the GM's browser
//! both make, change and delete them, as with settlements (`web_places.rs`).
//!
//! The condition of a party's vehicle is kept here only: a fight it's in has it
//! without (`web_fights.rs`), or every hit would count twice.

use fallout_core::camp::Camp;
use fallout_core::journey::Journey;
use fallout_core::store::{StoreKind, StoreSize};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;

use crate::pieces::Kinds;
use crate::travels::Travel;
use crate::web_places::{picked, together, PlaceKind};
use crate::{store_from_text, store_text, with_trades, Attempt, Db, DbError, ExtendedTest, PartyVehicle, Store};

fn invalid(what: &str) -> impl Fn(serde_json::Error) -> DbError + '_ {
    move |e| DbError::Invalid(format!("that isn't {what}: {e}"))
}

// --------------------------------------------------------------- vehicles

/// A party's vehicle and its trunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Car {
    pub v: PartyVehicle,
    pub trunk: Store,
}

#[derive(Serialize, Deserialize)]
struct SharedCar {
    vehicle: PartyVehicle,
    trunk: String,
}

const DRIVEN: Kinds = Kinds { whole: &["vehicle"], sums: &["health", "fuel", "bottles", "miles"], lists: &["mods"] };

pub fn car_text(c: &Car) -> String {
    serde_json::to_string(&SharedCar { vehicle: c.v.clone(), trunk: store_text(&c.trunk) }).unwrap_or_default()
}

pub fn car_from_text(text: &str) -> Result<Car, DbError> {
    let s: SharedCar = serde_json::from_str(text).map_err(invalid("a vehicle"))?;
    // (nobody trades with it)
    let trunk = Store { visible: false, ..store_from_text(&s.trunk)? };
    if s.vehicle.id.is_empty() || (&trunk.id, &trunk.party_id) != (&s.vehicle.id, &s.vehicle.party_id) {
        return Err(DbError::Invalid("that isn't a vehicle: its trunk is another's".into()));
    }
    Ok(Car { v: s.vehicle, trunk })
}

/// `here`, with what was done to it elsewhere between `was` and `there`.
pub fn with_repairs(here: &PartyVehicle, was: &PartyVehicle, there: &PartyVehicle) -> PartyVehicle {
    let mut now: PartyVehicle = together(&DRIVEN, here, was, there);
    if now != *here && now != *there {
        // (a full tank on both sides is one)
        let built = now.state.built();
        now.state.health = now.state.health.min(built.health.max(here.state.health));
        now.state.fuel = now.state.fuel.min(built.max_fuel.max(here.state.fuel));
    }
    now
}

pub fn with_rides(here: &Car, was: &Car, there: &Car) -> Car {
    Car { v: with_repairs(&here.v, &was.v, &there.v), trunk: with_trades(&here.trunk, &was.trunk, &there.trunk) }
}

// ----------------------------------------------------- journeys and camps

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnTheRoad {
    Journey(Journey),
    Camp(Camp),
}

/// A journey or a camp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trip {
    pub id: String,
    pub party_id: String,
    pub created: String,
    pub state: OnTheRoad,
}

#[derive(Serialize, Deserialize)]
struct SharedTrip {
    id: String,
    party_id: String,
    created: String,
    kind: String,
    state: Value,
}

impl Trip {
    pub fn name(&self) -> &str {
        let (name, without) = match &self.state {
            OnTheRoad::Journey(j) => (&j.to, "a journey"),
            OnTheRoad::Camp(c) => (&c.name, "a camp"),
        };
        if name.trim().is_empty() { without } else { name }
    }

    fn parts(&self) -> (&'static str, Value) {
        match &self.state {
            OnTheRoad::Journey(j) => (Journey::KIND, serde_json::to_value(j).unwrap_or_default()),
            OnTheRoad::Camp(c) => (Camp::KIND, serde_json::to_value(c).unwrap_or_default()),
        }
    }
}

fn on_the_road(kind: &str, state: Value) -> Result<OnTheRoad, DbError> {
    fn read<T: DeserializeOwned>(state: Value) -> Result<T, DbError> {
        serde_json::from_value(state).map_err(invalid("a journey or a camp"))
    }
    match kind {
        Journey::KIND => read(state).map(OnTheRoad::Journey),
        Camp::KIND => read(state).map(OnTheRoad::Camp),
        _ => Err(DbError::Invalid("that isn't a journey or a camp".into())),
    }
}

pub fn trip_text(t: &Trip) -> String {
    let (kind, state) = t.parts();
    let shared = SharedTrip { id: t.id.clone(), party_id: t.party_id.clone(), created: t.created.clone(), kind: kind.into(), state };
    serde_json::to_string(&shared).unwrap_or_default()
}

pub fn trip_from_text(text: &str) -> Result<Trip, DbError> {
    let s: SharedTrip = serde_json::from_str(text).map_err(invalid("a journey or a camp"))?;
    if s.id.is_empty() {
        return Err(DbError::Invalid("that isn't a journey or a camp".into()));
    }
    Ok(Trip { state: on_the_road(&s.kind, s.state)?, id: s.id, party_id: s.party_id, created: s.created })
}

/// One side's or the other's: half a day of each makes no sense.
pub fn with_miles(here: &Trip, was: &Trip, there: &Trip) -> Trip {
    Trip { state: picked(&here.state, &was.state, &there.state), ..here.clone() }
}

// --------------------------------------------------------- extended tests

/// An extended test and what was tried, the oldest first. The numbers they have
/// in a database aren't in the text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub test: ExtendedTest,
    pub attempts: Vec<Attempt>,
}

const TRIED: Kinds = Kinds {
    whole: &[],
    sums: &["effort_left", "achieved", "minutes_used", "difficulty_reduction", "resistance_reduction", "extra_dice"],
    lists: &["attempts"],
};

pub fn trial_text(t: &Trial) -> String {
    serde_json::to_string(t).unwrap_or_default()
}

pub fn trial_from_text(text: &str) -> Result<Trial, DbError> {
    let t: Trial = serde_json::from_str(text).map_err(invalid("an extended test"))?;
    if t.test.uid.is_empty() || t.test.name.trim().is_empty() {
        return Err(DbError::Invalid("that isn't an extended test".into()));
    }
    Ok(t)
}

pub fn with_attempts(here: &Trial, was: &Trial, there: &Trial) -> Trial {
    let mut now = together(&TRIED, here, was, there);
    now.test.id = here.test.id;
    now
}

/// The test alone, as the page has it open.
pub fn with_effort(here: &ExtendedTest, was: &ExtendedTest, there: &ExtendedTest) -> ExtendedTest {
    ExtendedTest { id: here.id, ..together(&TRIED, here, was, there) }
}

impl Db {
    // ------------------------------------------------------------ vehicles

    pub async fn car(&self, id: &str) -> Result<Car, DbError> {
        let v = self.party_vehicle(id).await?.ok_or_else(|| DbError::NotFound("that vehicle is gone".into()))?;
        let trunk = match self.store(id).await {
            Ok(trunk) => trunk,
            Err(DbError::NotFound(_)) => Store { id: id.into(), ..Store::new(&v.party_id, &v.name, StoreKind::General, StoreSize::Merchant) },
            Err(e) => return Err(e),
        };
        Ok(Car { v, trunk: Store { visible: false, ..trunk } })
    }

    /// The vehicle and its trunk, both or neither.
    pub async fn save_car(&self, c: &Car) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_store_in(&mut tx, &c.trunk).await?;
        Self::save_party_vehicle_in(&mut tx, &c.v).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn agree_car(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Car>, &Car)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Vehicle, id, host, agreed).await?;
        if let Some((was, now)) = now {
            Self::still(was, self.car(id).await)?;
            Self::save_store_in(&mut tx, &now.trunk).await?;
            Self::save_party_vehicle_in(&mut tx, &now.v).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // -------------------------------------------------- journeys and camps

    /// Of both kinds.
    pub async fn trip_ids(&self, party_id: &str) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar("SELECT id FROM travels WHERE party_id = ?1 ORDER BY created, id").bind(party_id).fetch_all(self.pool()).await?)
    }

    pub async fn trip(&self, id: &str) -> Result<Trip, DbError> {
        let r = sqlx::query("SELECT party_id, kind, state, created FROM travels WHERE id = ?1").bind(id).fetch_optional(self.pool()).await?;
        let r = r.ok_or_else(|| DbError::NotFound("that journey or camp is gone".into()))?;
        let state = serde_json::from_str(&r.try_get::<String, _>("state")?).map_err(invalid("a journey or a camp"))?;
        Ok(Trip { id: id.into(), party_id: r.try_get("party_id")?, created: r.try_get("created")?, state: on_the_road(&r.try_get::<String, _>("kind")?, state)? })
    }

    async fn save_trip_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, t: &Trip) -> Result<(), DbError> {
        let (kind, state) = t.parts();
        sqlx::query("INSERT INTO travels (id, party_id, kind, state, created) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO UPDATE SET state = ?4 WHERE kind = ?3")
            .bind(&t.id)
            .bind(&t.party_id)
            .bind(kind)
            .bind(state.to_string())
            .bind(&t.created)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    pub async fn save_trip(&self, t: &Trip) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_trip_in(&mut tx, t).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn agree_trip(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Trip>, &Trip)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Travel, id, host, agreed).await?;
        if let Some((was, now)) = now {
            Self::still(was, self.trip(id).await)?;
            Self::save_trip_in(&mut tx, now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // ------------------------------------------------------ extended tests

    pub async fn trial_ids(&self, party_id: &str) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar("SELECT uid FROM extended_tests WHERE party_id = ?1 AND uid IS NOT NULL ORDER BY id").bind(party_id).fetch_all(self.pool()).await?)
    }

    /// By its `uid`. Who works on it: those who are in the party.
    pub async fn trial(&self, uid: &str) -> Result<Trial, DbError> {
        let id: Option<i64> = sqlx::query_scalar("SELECT id FROM extended_tests WHERE uid = ?1").bind(uid).fetch_optional(self.pool()).await?;
        let mut test = self.extended_test(id.ok_or_else(|| DbError::NotFound("that extended test is gone".into()))?).await?;
        let here: Vec<String> = sqlx::query_scalar("SELECT id FROM characters WHERE party_id = ?1").bind(&test.party_id).fetch_all(self.pool()).await?;
        test.participants.retain(|p| here.contains(p));
        let mut attempts = self.test_attempts(test.id).await?;
        attempts.reverse();
        Ok(Trial { test, attempts })
    }

    async fn save_trial_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, t: &Trial) -> Result<(), DbError> {
        sqlx::query("INSERT INTO extended_tests (uid, party_id, name, created) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (uid) DO NOTHING")
            .bind(&t.test.uid)
            .bind(&t.test.party_id)
            .bind(t.test.name.trim())
            .bind(&t.test.created)
            .execute(&mut **tx)
            .await?;
        let id: i64 = sqlx::query_scalar("SELECT id FROM extended_tests WHERE uid = ?1").bind(&t.test.uid).fetch_one(&mut **tx).await?;
        Self::save_extended_test_in(tx, &ExtendedTest { id, ..t.test.clone() }).await?;
        sqlx::query("DELETE FROM extended_test_attempts WHERE test_id = ?1").bind(id).execute(&mut **tx).await?;
        for a in &t.attempts {
            Self::save_attempt_in(tx, id, a, Some(&a.created)).await?;
        }
        Ok(())
    }

    pub async fn save_trial(&self, t: &Trial) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_trial_in(&mut tx, t).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn agree_trial(&self, uid: &str, host: &str, agreed: &str, now: Option<(Option<&Trial>, &Trial)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Test, uid, host, agreed).await?;
        if let Some((was, now)) = now {
            // (by what's in it: the numbers are only this database's)
            let text = |t: &Trial| trial_text(t);
            Self::still(was.map(text).as_ref(), self.trial(uid).await.map(|t| text(&t)))?;
            Self::save_trial_in(&mut tx, now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_trial(&self, uid: &str) -> Result<(), DbError> {
        let id: Option<i64> = sqlx::query_scalar("SELECT id FROM extended_tests WHERE uid = ?1").bind(uid).fetch_optional(self.pool()).await?;
        match id {
            Some(id) => self.delete_extended_test(id).await,
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_core::vehicle::{Owned, Vehicle};

    #[test]
    fn hits_and_fuel_add_up() {
        let model = Vehicle { name: "Buggy".into(), health: 20, max_fuel: 10, ..Vehicle::blank() };
        let v = PartyVehicle { id: "v".into(), party_id: "p".into(), owner_id: None, name: "Betsy".into(), visible: true, state: Owned::new(model) };
        let was = Car { trunk: Store { id: "v".into(), visible: false, ..Store::new("p", "Betsy", StoreKind::General, StoreSize::Merchant) }, v };
        assert_eq!(car_from_text(&car_text(&was)).unwrap(), was);
        let (mut here, mut there) = (was.clone(), was.clone());
        (here.v.state.health, here.v.name) = (15, "Old Betsy".into());
        (there.v.state.health, there.v.state.fuel) = (18, 7);
        there.v.state.injuries.push("Engine".into());
        let now = with_rides(&here, &was, &there).v;
        assert_eq!((now.state.health, now.state.fuel, now.name.as_str(), now.state.injuries.len()), (13, 7, "Old Betsy", 1));
        // repaired on both: not better than new
        let hurt = Car { v: PartyVehicle { state: Owned { health: 12, ..was.v.state.clone() }, ..was.v.clone() }, ..was.clone() };
        assert_eq!(with_rides(&was, &hurt, &was).v.state.health, 20);
        let other = Car { trunk: Store { id: "x".into(), ..was.trunk.clone() }, ..was };
        assert!(car_from_text(&car_text(&other)).is_err() && car_from_text("{}").is_err());
    }

    #[test]
    fn one_journey_or_the_other() {
        let trip = |done| Trip { id: "t".into(), party_id: "p".into(), created: "now".into(), state: OnTheRoad::Journey(Journey { to: "Rivet City".into(), done, ..Default::default() }) };
        assert_eq!(trip_from_text(&trip_text(&trip(5))).unwrap(), trip(5));
        assert_eq!(with_miles(&trip(0), &trip(0), &trip(5)), trip(5));
        assert_eq!(with_miles(&trip(3), &trip(0), &trip(5)), trip(3));
        let camp = Trip { state: OnTheRoad::Camp(Camp::default()), ..trip(0) };
        assert_eq!((trip_from_text(&trip_text(&camp)).unwrap().name(), trip(0).name()), ("a camp", "Rivet City"));
        assert!(trip_from_text(&trip_text(&camp).replace("\"camp\"", "\"picnic\"")).is_err());
    }

    #[test]
    fn attempts_on_both_sides() {
        let tried = |who: &str, damage| Attempt { who: who.into(), damage, ..Default::default() };
        let was = Trial { test: ExtendedTest { uid: "u".into(), id: 7, ..ExtendedTest::example("p") }, attempts: vec![tried("Nora", 1)] };
        let (mut here, mut there) = (was.clone(), was.clone());
        here.test.resolve(true, 7, 10);
        here.attempts.push(tried("Nate", 5));
        there.test.resolve(true, 5, 10);
        there.attempts.push(tried("Piper", 3));
        let now = with_attempts(&here, &was, &there);
        assert_eq!((now.test.id, now.test.effort_left, now.test.achieved, now.test.minutes_used), (7, 12, 1, 20));
        assert_eq!(now.attempts.iter().map(|a| a.who.as_str()).collect::<Vec<_>>(), ["Nora", "Nate", "Piper"]);
        let back = trial_from_text(&trial_text(&now)).unwrap();
        assert!(back.test.id == 0 && trial_text(&back) == trial_text(&now) && trial_from_text("{}").is_err());
    }
}
