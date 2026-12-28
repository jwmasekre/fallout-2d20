//! Vehicles (5.1.0): the books' and the player's own.

use fallout_core::store::{StoreKind, StoreSize};
use fallout_core::vehicle::{Mod, Owned, Vehicle};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Combatant, Db, DbError, Store, CUSTOM_BOOK};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleRecord {
    pub id: String,
    pub sourcebook_id: i64,
    pub sourcebook: String,
    pub page: Option<i64>,
    pub vehicle: Vehicle,
}

impl VehicleRecord {
    /// A new one of the player's own.
    pub fn custom(vehicle: Vehicle) -> VehicleRecord {
        VehicleRecord { id: uuid::Uuid::now_v7().to_string(), sourcebook_id: CUSTOM_BOOK, sourcebook: "Custom".into(), page: None, vehicle }
    }

    pub fn is_custom(&self) -> bool {
        self.sourcebook_id == CUSTOM_BOOK
    }
}

impl Db {
    pub async fn vehicles(&self) -> Result<Vec<VehicleRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT v.*, s.name AS book FROM vehicles v JOIN sourcebooks s ON s.id = v.sourcebook_id \
             ORDER BY v.sourcebook_id = 2, v.sort, v.name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let name: String = r.try_get("name")?;
                Ok(VehicleRecord {
                    id: r.try_get("id")?,
                    sourcebook_id: r.try_get("sourcebook_id")?,
                    sourcebook: r.try_get("book")?,
                    page: r.try_get("page")?,
                    vehicle: serde_json::from_str(&r.try_get::<String, _>("data")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
                })
            })
            .collect()
    }

    /// Saves one of the player's own; the books' stay as they are.
    pub async fn save_vehicle(&self, v: &VehicleRecord) -> Result<(), DbError> {
        if let Some(why) = v.vehicle.problem() {
            return Err(DbError::Invalid(why));
        }
        let data = serde_json::to_string(&v.vehicle).map_err(|e| DbError::Invalid(e.to_string()))?;
        let done = sqlx::query(
            "INSERT INTO vehicles (id, sourcebook_id, name, data) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, data = ?4 WHERE sourcebook_id = ?2",
        )
        .bind(&v.id)
        .bind(CUSTOM_BOOK)
        .bind(v.vehicle.name.trim())
        .bind(data)
        .execute(self.pool())
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("a book's vehicle can't be changed: copy it".into()));
        }
        Ok(())
    }

    pub async fn delete_vehicle(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM vehicles WHERE id = ?1 AND sourcebook_id = ?2").bind(id).bind(CUSTOM_BOOK).execute(self.pool()).await?;
        Ok(())
    }
}

// ------------------------------------------------------------- mods (5.2.0)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleMod {
    pub id: String,
    pub sourcebook_id: i64,
    pub sourcebook: String,
    pub page: Option<i64>,
    pub data: Mod,
}

impl VehicleMod {
    pub fn custom(data: Mod) -> VehicleMod {
        VehicleMod { id: uuid::Uuid::now_v7().to_string(), sourcebook_id: CUSTOM_BOOK, sourcebook: "Custom".into(), page: None, data }
    }

    pub fn is_custom(&self) -> bool {
        self.sourcebook_id == CUSTOM_BOOK
    }
}

/// A vehicle of the party's, or of one of its characters. Its trunk is a
/// store with the same id, left out of the storefronts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyVehicle {
    pub id: String,
    pub party_id: String,
    /// A character's; none for the party's.
    pub owner_id: Option<String>,
    pub name: String,
    pub visible: bool,
    pub state: Owned,
}

const PARTY_VEHICLES: &str = "SELECT * FROM party_vehicles WHERE ";

fn row_to_owned(r: &sqlx::sqlite::SqliteRow) -> Result<PartyVehicle, DbError> {
    let name: String = r.try_get("name")?;
    Ok(PartyVehicle {
        id: r.try_get("id")?,
        party_id: r.try_get("party_id")?,
        owner_id: r.try_get("owner_id")?,
        visible: r.try_get::<i64, _>("visible")? != 0,
        state: serde_json::from_str(&r.try_get::<String, _>("state")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
        name,
    })
}

impl Db {
    pub async fn vehicle_mods(&self) -> Result<Vec<VehicleMod>, DbError> {
        let rows = sqlx::query(
            "SELECT m.*, s.name AS book FROM vehicle_mods m JOIN sourcebooks s ON s.id = m.sourcebook_id \
             ORDER BY m.sourcebook_id = 2, m.sort, m.name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let name: String = r.try_get("name")?;
                Ok(VehicleMod {
                    id: r.try_get("id")?,
                    sourcebook_id: r.try_get("sourcebook_id")?,
                    sourcebook: r.try_get("book")?,
                    page: r.try_get("page")?,
                    data: serde_json::from_str(&r.try_get::<String, _>("data")?).map_err(|e| DbError::Invalid(format!("{name} can't be read: {e}")))?,
                })
            })
            .collect()
    }

    /// Saves one of the player's own; vehicles that have it keep theirs.
    pub async fn save_vehicle_mod(&self, m: &VehicleMod) -> Result<(), DbError> {
        if m.data.name.trim().is_empty() {
            return Err(DbError::Invalid("it needs a name".into()));
        }
        if m.data.weapon.as_ref().is_some_and(|w| w.name.trim().is_empty()) {
            return Err(DbError::Invalid("its gun needs a name".into()));
        }
        let data = serde_json::to_string(&m.data).map_err(|e| DbError::Invalid(e.to_string()))?;
        let done = sqlx::query(
            "INSERT INTO vehicle_mods (id, sourcebook_id, name, data) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (id) DO UPDATE SET name = ?3, data = ?4 WHERE sourcebook_id = ?2",
        )
        .bind(&m.id)
        .bind(CUSTOM_BOOK)
        .bind(m.data.name.trim())
        .bind(data)
        .execute(self.pool())
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("a book's mod can't be changed: copy it".into()));
        }
        Ok(())
    }

    pub async fn delete_vehicle_mod(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM vehicle_mods WHERE id = ?1 AND sourcebook_id = ?2").bind(id).bind(CUSTOM_BOOK).execute(self.pool()).await?;
        Ok(())
    }

    // ----------------------------------------------------- the party's own

    pub async fn party_vehicles(&self, party_id: &str) -> Result<Vec<PartyVehicle>, DbError> {
        let sql = format!("{PARTY_VEHICLES} party_id = ?1 ORDER BY name COLLATE NOCASE, created");
        sqlx::query(&sql).bind(party_id).fetch_all(self.pool()).await?.iter().map(row_to_owned).collect()
    }

    /// One of them, if it's still there.
    pub async fn party_vehicle(&self, id: &str) -> Result<Option<PartyVehicle>, DbError> {
        sqlx::query(&format!("{PARTY_VEHICLES} id = ?1")).bind(id).fetch_optional(self.pool()).await?.as_ref().map(row_to_owned).transpose()
    }

    /// A new one of the party's, in working order, with an empty trunk.
    pub async fn create_party_vehicle(&self, party_id: &str, name: &str, vehicle: Vehicle) -> Result<PartyVehicle, DbError> {
        let v = PartyVehicle { id: uuid::Uuid::now_v7().to_string(), party_id: party_id.into(), owner_id: None, name: name.into(), visible: true, state: Owned::new(vehicle) };
        self.save_party_vehicle(&v).await?;
        self.save_store(&Store { id: v.id.clone(), ..Store::new(party_id, name, StoreKind::General, StoreSize::Merchant) }).await?;
        Ok(v)
    }

    pub async fn save_party_vehicle(&self, v: &PartyVehicle) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_party_vehicle_in(&mut tx, v).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_party_vehicle_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, v: &PartyVehicle) -> Result<(), DbError> {
        let state = serde_json::to_string(&v.state).map_err(|e| DbError::Invalid(e.to_string()))?;
        sqlx::query(
            "INSERT INTO party_vehicles (id, party_id, owner_id, name, visible, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT (id) DO UPDATE SET owner_id = ?3, name = ?4, visible = ?5, state = ?6",
        )
        .bind(&v.id)
        .bind(&v.party_id)
        .bind(&v.owner_id)
        .bind(&v.name)
        .bind(v.visible)
        .bind(state)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Deletes it, trunk and all.
    pub async fn delete_party_vehicle(&self, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        for table in ["party_vehicles", "stores"] {
            sqlx::query(&format!("DELETE FROM {table} WHERE id = ?1")).bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// A fight's copy of an owned vehicle, brought up to date: its condition
    /// is kept with the vehicle, like a character's HP.
    pub async fn refresh_owned(&self, c: &mut Combatant) -> Result<(), DbError> {
        let Some(id) = c.driven.as_ref().and_then(|d| d.owned.clone()) else { return Ok(()) };
        let Some(v) = self.party_vehicle(&id).await? else { return Ok(()) };
        let built = v.state.built();
        (c.current_health, c.max_health, c.dead) = (v.state.health, built.health, v.state.wrecked);
        c.injuries = v.state.injuries;
        if let Some(d) = c.driven.as_mut() {
            d.fuel = v.state.fuel;
            d.vehicle = built;
            // guns may have come off
            let guns = d.vehicle.weapons.len();
            d.crew.iter_mut().filter(|a| a.gun.is_some_and(|g| g >= guns)).for_each(|a| a.gun = None);
        }
        Ok(())
    }

    /// And the other way, when the fight changed it.
    pub async fn store_owned(&self, c: &Combatant) -> Result<(), DbError> {
        let Some(d) = &c.driven else { return Ok(()) };
        let Some(id) = &d.owned else { return Ok(()) };
        let Some(mut v) = self.party_vehicle(id).await? else { return Ok(()) };
        let now = Owned { health: c.current_health, injuries: c.injuries.clone(), wrecked: c.dead, fuel: d.fuel, ..v.state.clone() };
        if now != v.state {
            v.state = now;
            self.save_party_vehicle(&v).await?;
        }
        Ok(())
    }
}
