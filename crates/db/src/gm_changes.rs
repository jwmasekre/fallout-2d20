//! Vehicle models and mods of the GM's own, and the rules a party plays with,
//! changed in a browser (8.22.0); and players and parties (8.24.0, `web_owners`). As in `table_changes`, each change is a step
//! that the desktop app does as well.

use fallout_core::vehicle::{Mod, Vehicle};
use serde::{Deserialize, Serialize};

use crate::{Db, DbError, PartyCard, VehicleMod, VehicleRecord, CUSTOM_BOOK};

/// More than any vehicle has of anything.
const MOST: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnModel {
    Vehicle { id: String, vehicle: Vehicle },
    Mod { id: String, data: Mod },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyRule {
    /// Royal Flush's thirst.
    Parched,
    SpecificJunk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GmStep {
    /// Without `was` it's a new one, without `now` it was deleted.
    Model { was: Option<OwnModel>, now: Option<OwnModel> },
    Rule { party: String, rule: PartyRule, on: bool },
    /// The same, by name.
    Player { id: String, was: Option<String>, now: Option<String> },
    Party { id: String, was: Option<PartyCard>, now: Option<PartyCard> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GmChange {
    #[serde(default)]
    pub id: i64,
    pub step: GmStep,
}

/// What's still as it was in `here` becomes what it is `there`.
macro_rules! over {
    ($here:expr, $was:expr, $there:expr; $($field:ident),+) => {{
        let mut out = $here.clone();
        $(if $here.$field == $was.$field {
            out.$field = $there.$field.clone();
        })+
        out
    }};
}

impl OwnModel {
    pub fn id(&self) -> &str {
        match self {
            OwnModel::Vehicle { id, .. } | OwnModel::Mod { id, .. } => id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            OwnModel::Vehicle { vehicle, .. } => vehicle.name.trim(),
            OwnModel::Mod { data, .. } => data.name.trim(),
        }
    }

    /// In addresses.
    pub fn kind(&self) -> &'static str {
        match self {
            OwnModel::Vehicle { .. } => "vehicle",
            OwnModel::Mod { .. } => "mod",
        }
    }

    fn is(&self, other: &OwnModel) -> bool {
        self.kind() == other.kind() && self.id() == other.id()
    }

    /// `self`, with what became of `was` in `there`. Changed on both sides,
    /// `self`'s counts.
    pub fn over(&self, was: &OwnModel, there: &OwnModel) -> OwnModel {
        match (self, was, there) {
            (OwnModel::Vehicle { id, vehicle: a }, OwnModel::Vehicle { vehicle: b, .. }, OwnModel::Vehicle { vehicle: c, .. }) => {
                let mut vehicle = over!(a, b, c; name, about, scale, health, cover, speed, mph, passengers, passengers_note, impact, max_fuel, qualities);
                // (a gun is at one of the places)
                if (&a.places, &a.weapons) == (&b.places, &b.weapons) {
                    (vehicle.places, vehicle.weapons) = (c.places.clone(), c.weapons.clone());
                }
                OwnModel::Vehicle { id: id.clone(), vehicle }
            }
            (OwnModel::Mod { id, data: a }, OwnModel::Mod { data: b, .. }, OwnModel::Mod { data: c, .. }) => {
                OwnModel::Mod { id: id.clone(), data: over!(a, b, c; name, about, effects, weapon, cost) }
            }
            _ => self.clone(),
        }
    }

    /// Numbers that no page would give. (The rest is looked at when it's saved.)
    pub fn problem(&self) -> Option<&'static str> {
        let fine = |n: &i64| (0..=MOST).contains(n);
        let all = match self {
            OwnModel::Vehicle { vehicle: v, .. } => [v.scale, v.health, v.cover, v.speed, v.mph, v.passengers, v.impact, v.max_fuel].iter().all(fine),
            OwnModel::Mod { data, .. } => fine(&data.cost),
        };
        (!all).then_some("a number is too big, or less than nothing")
    }
}

impl GmStep {
    /// The model it's about.
    pub fn model(&self) -> Option<&OwnModel> {
        match self {
            GmStep::Model { was, now } => now.as_ref().or(was.as_ref()),
            _ => None,
        }
    }

    /// The player or party that it makes.
    pub fn makes(&self) -> Option<&str> {
        match self {
            GmStep::Player { id, was: None, now: Some(_) } | GmStep::Party { id, was: None, now: Some(_) } => Some(id),
            _ => None,
        }
    }
}

impl Db {
    /// All of the GM's own.
    pub async fn own_models(&self) -> Result<Vec<OwnModel>, DbError> {
        let vehicles = self.vehicles().await?.into_iter().filter(|v| v.is_custom()).map(|v| OwnModel::Vehicle { id: v.id, vehicle: v.vehicle });
        let mods = self.vehicle_mods().await?.into_iter().filter(|m| m.is_custom()).map(|m| OwnModel::Mod { id: m.id, data: m.data });
        Ok(vehicles.chain(mods).collect())
    }

    /// The one of that kind and id.
    pub async fn own_model(&self, like: &OwnModel) -> Result<Option<OwnModel>, DbError> {
        Ok(self.own_models().await?.into_iter().find(|m| m.is(like)))
    }

    pub async fn put_model(&self, m: &OwnModel) -> Result<(), DbError> {
        if let Some(why) = m.problem() {
            return Err(DbError::Invalid(why.into()));
        }
        let (sourcebook_id, sourcebook, page) = (CUSTOM_BOOK, String::new(), None);
        match m.clone() {
            OwnModel::Vehicle { id, vehicle } => self.save_vehicle(&VehicleRecord { id, sourcebook_id, sourcebook, page, vehicle }).await,
            OwnModel::Mod { id, data } => self.save_vehicle_mod(&VehicleMod { id, sourcebook_id, sourcebook, page, data }).await,
        }
    }

    /// The parties' vehicles are copies, and stay as they are.
    pub async fn delete_model(&self, m: &OwnModel) -> Result<(), DbError> {
        match m {
            OwnModel::Vehicle { id, .. } => self.delete_vehicle(id).await,
            OwnModel::Mod { id, .. } => self.delete_vehicle_mod(id).await,
        }
    }

    /// Saves one that was `was` when it was opened: what changed on it since
    /// then somewhere else stays.
    pub async fn save_model_over(&self, m: &OwnModel, was: Option<&OwnModel>) -> Result<(), DbError> {
        if let Some(was) = was {
            if let Some(now) = self.own_model(m).await? {
                return self.put_model(&m.over(was, &now)).await;
            }
        }
        self.put_model(m).await
    }

    pub async fn party_rule(&self, party: &str, rule: PartyRule) -> Result<bool, DbError> {
        match rule {
            PartyRule::Parched => self.parched(party).await,
            PartyRule::SpecificJunk => self.specific_junk(party).await,
        }
    }

    pub async fn set_party_rule(&self, party: &str, rule: PartyRule, on: bool) -> Result<(), DbError> {
        match rule {
            PartyRule::Parched => self.set_parched(party, on).await,
            PartyRule::SpecificJunk => self.set_specific_junk(party, on).await,
        }
    }

    /// Does here what was done somewhere else. Done twice, it's the same as
    /// once. Why it stayed as it was, if it did.
    pub async fn take_gm_change(&self, c: &GmChange) -> Result<Option<String>, DbError> {
        let (was, now) = match &c.step {
            GmStep::Rule { party, rule, on } => return self.set_party_rule(party, *rule, *on).await.map(|_| None),
            GmStep::Player { id, was, now } => return self.take_player(id, was.as_deref(), now.as_deref()).await,
            GmStep::Party { id, was, now } => return self.take_party(id, was.as_ref(), now.as_ref()).await,
            GmStep::Model { was, now } => (was, now),
        };
        let Some(m) = c.step.model() else { return Ok(None) };
        let done = match (now, self.own_model(m).await?, was) {
            (Some(now), Some(here), Some(was)) => match here.over(was, now) {
                both if both == here => return Ok(None),
                both => self.put_model(&both).await,
            },
            // (new there, and here already)
            (Some(_), Some(_), None) | (None, None, _) => return Ok(None),
            (Some(now), None, _) => self.put_model(now).await,
            (None, Some(here), Some(was)) if here != *was => return Ok(Some(format!("{} was deleted on the web, but changed here: it stays", here.name()))),
            (None, Some(here), _) => self.delete_model(&here).await,
        };
        match done {
            // (it would be refused every time)
            Err(DbError::Invalid(why)) => Ok(Some(format!("{}: {why}", m.name()))),
            done => done.map(|_| None),
        }
    }

    /// A browser's models: the GM's own as they are on the server. True when
    /// something changed.
    pub async fn take_models(&self, models: &[OwnModel]) -> Result<bool, DbError> {
        let here = self.own_models().await?;
        let mut changed = false;
        for m in models.iter().filter(|m| !here.contains(m)) {
            self.put_model(m).await?;
            changed = true;
        }
        for m in here.iter().filter(|h| !models.iter().any(|m| m.is(h))) {
            self.delete_model(m).await?;
            changed = true;
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_changes_to_a_vehicle_stay() {
        let was = Vehicle { name: "Van".into(), speed: 2, ..Vehicle::blank() };
        let (mut a, mut b) = (was.clone(), was.clone());
        (a.name, a.speed) = ("Camper".into(), 3);
        (b.name, b.about) = ("Bus".into(), "yellow".into());
        b.places[0].physical += 1;
        let of = |v: &Vehicle| OwnModel::Vehicle { id: "x".into(), vehicle: v.clone() };
        let now = of(&a).over(&of(&was), &of(&b));
        assert_eq!(now, of(&Vehicle { about: "yellow".into(), places: b.places.clone(), ..a.clone() }));
        assert_eq!(now.over(&of(&was), &of(&b)), now);
        assert_eq!(of(&was).over(&of(&was), &of(&b)), of(&b));
        assert!(now.problem().is_none() && of(&Vehicle { mph: i64::MAX, ..was }).problem().is_some());
        let part = |cost| OwnModel::Mod { id: "m".into(), data: Mod { name: "Horn".into(), cost, ..Default::default() } };
        assert_eq!(part(1).over(&part(1), &part(5)), part(5));
        assert!(!part(1).is(&OwnModel::Vehicle { id: "m".into(), vehicle: a }) && part(-1).problem().is_some());
    }
}
