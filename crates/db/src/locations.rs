//! Places to scavenge (4.2.0): a party's own, and the books' to copy from.

use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Db, DbError};

/// Something lying there, instead of a roll on the table.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lying {
    /// As in `loot_rows.kind`.
    pub kind: String,
    /// The item; one of these when there are several (a piece of armor).
    pub ids: Vec<i64>,
    pub mods: Vec<i64>,
    pub quantity: u32,
    /// Rolled when it's found, instead of `quantity` ("8+4CD"; 7.3.0).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LootLine {
    /// A loot table's id, or "weapons" for any of the three.
    pub table: String,
    pub label: String,
    pub min: u32,
    pub max: u32,
    /// Rolls made so far.
    pub taken: u32,
    /// Instead of the table's own quantity ("5d20" junk).
    pub quantity: String,
    /// What's there, when it isn't rolled for; what's been found is gone.
    pub items: Vec<Lying>,
}

/// NPCs who live there.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Resident {
    /// (kind, id) in the codex: the first, unless the GM picks another.
    pub npcs: Vec<(String, String)>,
    /// See `fallout_core::encounter_tables::HowMany`.
    pub count: String,
    /// The number, once it's settled.
    pub n: Option<u32>,
    pub friendly: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Problem {
    /// inhabitants / obstacle / hazard
    pub kind: String,
    pub title: String,
    pub text: String,
    pub who: Vec<Resident>,
    /// A hazard's combat dice; 0 when the text says it all.
    pub dice: u32,
    /// How often it strikes, in minutes; 0: only now and then.
    pub every: u32,
    pub done: bool,
}

/// Something found, kept until it's handed out (the app's own shape).
pub type Haul = serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Location {
    pub id: String,
    /// `None` for the books'.
    pub party_id: Option<String>,
    pub parent: Option<String>,
    pub sourcebook_id: Option<i64>,
    pub page: Option<i64>,
    /// The page of its map in the same book (7.3.0).
    pub map_page: Option<i64>,
    pub sort: i64,
    pub name: String,
    pub category: String,
    pub scale: usize,
    pub degree: usize,
    pub level: i64,
    pub minutes: Option<u32>,
    pub difficulty: Option<u32>,
    pub complication: u32,
    pub about: String,
    pub lines: Vec<LootLine>,
    pub problems: Vec<Problem>,
    pub searches: u32,
    pub closed: bool,
    pub haul: Haul,
}

impl Location {
    pub fn new(party_id: &str, name: &str) -> Location {
        Location {
            id: uuid::Uuid::now_v7().to_string(),
            party_id: Some(party_id.to_string()),
            name: name.to_string(),
            category: "residential".into(),
            scale: 2,
            degree: 1,
            complication: 20,
            haul: Haul::Array(Vec::new()),
            ..Default::default()
        }
    }

    /// Nothing is left to find.
    pub fn empty(&self) -> bool {
        self.closed || (!self.lines.is_empty() && self.lines.iter().all(|l| l.taken >= l.max))
    }
}

fn json<T: serde::de::DeserializeOwned>(text: &str, what: &str) -> Result<T, DbError> {
    serde_json::from_str(text).map_err(|e| DbError::Invalid(format!("the place's {what} can't be read: {e}")))
}

fn row_to_location(r: &sqlx::sqlite::SqliteRow) -> Result<Location, DbError> {
    let number = |c: &str| Ok::<_, DbError>(r.try_get::<i64, _>(c)?.max(0));
    Ok(Location {
        id: r.try_get("id")?,
        party_id: r.try_get("party_id")?,
        parent: r.try_get("parent")?,
        sourcebook_id: r.try_get("sourcebook_id")?,
        page: r.try_get("page")?,
        map_page: r.try_get("map_page")?,
        sort: r.try_get("sort")?,
        name: r.try_get("name")?,
        category: r.try_get("category")?,
        scale: number("scale")?.min(3) as usize,
        degree: number("degree")?.min(3) as usize,
        level: r.try_get("level")?,
        minutes: r.try_get::<Option<i64>, _>("minutes")?.map(|m| m.max(0) as u32),
        difficulty: r.try_get::<Option<i64>, _>("difficulty")?.map(|m| m.max(0) as u32),
        complication: number("complication")? as u32,
        about: r.try_get("about")?,
        lines: json(&r.try_get::<String, _>("lines")?, "loot")?,
        problems: json(&r.try_get::<String, _>("problems")?, "problems")?,
        searches: number("searches")? as u32,
        closed: number("closed")? != 0,
        haul: json(&r.try_get::<String, _>("haul")?, "finds")?,
    })
}

impl Db {
    pub async fn locations(&self, party_id: &str) -> Result<Vec<Location>, DbError> {
        let rows = sqlx::query("SELECT * FROM locations WHERE party_id = ?1 ORDER BY sort, created, name").bind(party_id).fetch_all(self.pool()).await?;
        rows.iter().map(row_to_location).collect()
    }

    /// The books' places.
    pub async fn book_locations(&self) -> Result<Vec<Location>, DbError> {
        let rows = sqlx::query("SELECT * FROM locations WHERE party_id IS NULL ORDER BY sort").fetch_all(self.pool()).await?;
        rows.iter().map(row_to_location).collect()
    }

    /// Adds or changes a party's place. The books' stay as they are.
    pub async fn save_location(&self, l: &Location) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_location_in(&mut tx, l).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The same as part of something bigger.
    pub(crate) async fn save_location_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, l: &Location) -> Result<(), DbError> {
        if l.party_id.is_none() {
            return Err(DbError::Invalid("the books' places are only for copying".into()));
        }
        let text = |v: Result<String, serde_json::Error>| v.map_err(|e| DbError::Invalid(e.to_string()));
        sqlx::query(
            "INSERT INTO locations (id, party_id, parent, sourcebook_id, page, sort, name, category, scale, degree, level, minutes,
                difficulty, complication, about, lines, problems, searches, closed, haul, map_page)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
             ON CONFLICT (id) DO UPDATE SET parent = excluded.parent, sort = excluded.sort, name = excluded.name,
                category = excluded.category, scale = excluded.scale, degree = excluded.degree, level = excluded.level,
                minutes = excluded.minutes, difficulty = excluded.difficulty, complication = excluded.complication,
                about = excluded.about, lines = excluded.lines, problems = excluded.problems, searches = excluded.searches,
                closed = excluded.closed, haul = excluded.haul
             WHERE locations.party_id IS NOT NULL",
        )
        .bind(&l.id)
        .bind(&l.party_id)
        .bind(&l.parent)
        .bind(l.sourcebook_id)
        .bind(l.page)
        .bind(l.sort)
        .bind(&l.name)
        .bind(&l.category)
        .bind(l.scale as i64)
        .bind(l.degree as i64)
        .bind(l.level)
        .bind(l.minutes)
        .bind(l.difficulty)
        .bind(l.complication)
        .bind(&l.about)
        .bind(text(serde_json::to_string(&l.lines))?)
        .bind(text(serde_json::to_string(&l.problems))?)
        .bind(l.searches)
        .bind(l.closed)
        .bind(l.haul.to_string())
        .bind(l.map_page)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// One of a party's.
    pub async fn location(&self, id: &str) -> Result<Location, DbError> {
        let row = sqlx::query("SELECT * FROM locations WHERE id = ?1 AND party_id IS NOT NULL").bind(id).fetch_optional(self.pool()).await?;
        row_to_location(&row.ok_or_else(|| DbError::NotFound("that place is gone".into()))?)
    }

    /// Deletes a party's place by itself; what was inside it stays.
    pub async fn delete_location_only(&self, id: &str) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("UPDATE locations SET parent = NULL WHERE parent = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM locations WHERE id = ?1 AND party_id IS NOT NULL").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Deletes a party's place, and what's inside it.
    pub async fn delete_location(&self, id: &str) -> Result<(), DbError> {
        sqlx::query(
            "WITH RECURSIVE inside (id) AS (SELECT id FROM locations WHERE id = ?1 AND party_id IS NOT NULL
                UNION SELECT l.id FROM locations l JOIN inside i ON l.parent = i.id)
             DELETE FROM locations WHERE party_id IS NOT NULL AND id IN (SELECT id FROM inside)",
        )
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

/// Each after the one it's inside.
pub fn outer_first(places: Vec<Location>) -> Vec<Location> {
    let (mut out, mut rest) = (Vec::new(), places);
    loop {
        let (inner, now): (Vec<Location>, Vec<Location>) = rest.iter().cloned().partition(|l| rest.iter().any(|p| Some(&p.id) == l.parent.as_ref()));
        // (one inside itself, or in a circle: as it is)
        if now.is_empty() {
            out.extend(inner);
            return out;
        }
        out.extend(now);
        rest = inner;
    }
}

/// A place and everything inside it, as new ones for a party. `from` is the
/// list it's in; the first of the result is the place itself.
pub fn copy_location(from: &[Location], id: &str, party_id: &str) -> Vec<Location> {
    let mut out: Vec<Location> = Vec::new();
    let mut todo = vec![(id.to_string(), None::<String>)];
    while let Some((old, parent)) = todo.pop() {
        let Some(l) = from.iter().find(|l| l.id == old) else { continue };
        let mut new = l.clone();
        new.id = uuid::Uuid::now_v7().to_string();
        new.party_id = Some(party_id.to_string());
        new.parent = parent;
        new.searches = 0;
        new.haul = Haul::Array(Vec::new());
        for c in from.iter().rev().filter(|c| c.parent.as_deref() == Some(old.as_str())) {
            todo.push((c.id.clone(), Some(new.id.clone())));
        }
        out.push(new);
    }
    out
}
