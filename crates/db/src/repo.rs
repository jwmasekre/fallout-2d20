//! Loaders (and the first writers) built on `fallout_core` types.

use std::collections::HashMap;

use fallout_core::attribute::Special;
use fallout_core::choices::{resolve_choices, ChoiceRow, ItemKind, ResolvedChoices};
use fallout_core::facts::CharacterFacts;
use fallout_core::ids;
use fallout_core::origin_traits::OriginTraitRow;
use fallout_core::perks::{Perk, PerkRow};
use fallout_core::skills::{Skill, SkillSet};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::{Db, DbError};

/// Which `background_*` table to read choices from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundItems {
    Apparel,
    Weapons,
    Consumables,
    RobotModules,
}

impl BackgroundItems {
    fn table_and_column(self) -> (&'static str, &'static str) {
        match self {
            BackgroundItems::Apparel => ("background_apparel", "apparel_id"),
            BackgroundItems::Weapons => ("background_weapons", "weapon_id"),
            BackgroundItems::Consumables => ("background_consumables", "consumable_id"),
            BackgroundItems::RobotModules => ("background_robot_modules", "robot_module_id"),
        }
    }

    fn kind(self) -> ItemKind {
        match self {
            BackgroundItems::Consumables => ItemKind::Stackable,
            _ => ItemKind::Unique,
        }
    }
}

fn text(row: &SqliteRow, column: &str) -> Result<String, sqlx::Error> {
    Ok(row.try_get::<Option<String>, _>(column)?.unwrap_or_default())
}

fn int(row: &SqliteRow, column: &str) -> Result<i64, sqlx::Error> {
    Ok(row.try_get::<Option<i64>, _>(column)?.unwrap_or(0))
}

impl Db {
    /// All perks, parsed into rules types.
    pub async fn load_perks(&self) -> Result<Vec<Perk>, DbError> {
        let rows = sqlx::query(
            "SELECT id, name, description, ranks, rank_range, level_req, reqs, limits, \
             sourcebook_id FROM perks ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?;
        let perks: Result<Vec<Perk>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(Perk::from_row(PerkRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                    ranks: int(r, "ranks")?,
                    rank_range: int(r, "rank_range")?,
                    level_req: int(r, "level_req")?,
                    reqs: text(r, "reqs")?,
                    limits: text(r, "limits")?,
                    sourcebook_id: int(r, "sourcebook_id")?,
                }))
            })
            .collect();
        Ok(perks?)
    }

    /// The `origin_traits` rows for an origin, ready for
    /// `fallout_core::trait_options`.
    pub async fn load_origin_trait_rows(&self, origin_id: i64) -> Result<Vec<OriginTraitRow>, DbError> {
        let rows = sqlx::query(
            "SELECT trait_id, is_ghoul_trait FROM origin_traits WHERE origin_id = ?1 ORDER BY id",
        )
        .bind(origin_id)
        .fetch_all(&self.pool)
        .await?;
        let out: Result<Vec<OriginTraitRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(OriginTraitRow {
                    trait_id: r.try_get("trait_id")?,
                    is_ghoul_trait: r.try_get("is_ghoul_trait")?,
                })
            })
            .collect();
        Ok(out?)
    }

    /// A background's starting items of one kind, with the either/or choices
    /// resolved into groups.
    pub async fn load_background_choices(
        &self,
        items: BackgroundItems,
        background_id: i64,
    ) -> Result<ResolvedChoices, DbError> {
        let (table, column) = items.table_and_column();
        let sql = format!(
            "SELECT id, {column} AS item_id, alt_id FROM {table} WHERE background_id = ?1 ORDER BY id"
        );
        let rows = sqlx::query(&sql)
            .bind(background_id)
            .fetch_all(&self.pool)
            .await?;
        let parsed: Result<Vec<ChoiceRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(ChoiceRow {
                    row_id: r.try_get("id")?,
                    item_id: r.try_get("item_id")?,
                    alt_id: r.try_get("alt_id")?,
                })
            })
            .collect();
        Ok(resolve_choices(&parsed?, items.kind()))
    }

    /// The snapshot the rules engine works from.
    ///
    /// `is_ghoul` is true when the character has the ghoul trait (the Ghoul
    /// origin and the ghoul checkbox both store it). `has_companion` isn't
    /// stored anywhere yet, and what they've read is with the record.
    pub async fn load_character_facts(&self, character_id: &str) -> Result<CharacterFacts, DbError> {
        let row = sqlx::query("SELECT origin, level FROM characters WHERE id = ?1")
            .bind(character_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| DbError::NotFound(format!("character {character_id}")))?;
        let origin_id = int(&row, "origin")?;
        let level = int(&row, "level")?.max(1) as u32;

        let special = self.load_special(character_id).await?.unwrap_or_default();

        let trait_rows = sqlx::query("SELECT trait_id FROM character_traits WHERE character_id = ?1 ORDER BY id")
            .bind(character_id)
            .fetch_all(&self.pool)
            .await?;
        let mut trait_ids = Vec::new();
        for r in &trait_rows {
            trait_ids.push(int(r, "trait_id")?);
        }

        let perk_rows = sqlx::query(
            "SELECT cp.perk_id AS perk_id, cp.rank AS rank, p.name AS name \
             FROM character_perks cp JOIN perks p ON p.id = cp.perk_id \
             WHERE cp.character_id = ?1",
        )
        .bind(character_id)
        .fetch_all(&self.pool)
        .await?;
        let mut perk_ranks: HashMap<i64, u32> = HashMap::new();
        let mut taken_perk_names = std::collections::HashSet::new();
        for r in &perk_rows {
            let perk_id = int(r, "perk_id")?;
            let rank = int(r, "rank")?.max(0) as u32;
            perk_ranks
                .entry(perk_id)
                .and_modify(|existing| *existing = (*existing).max(rank))
                .or_insert(rank);
            taken_perk_names.insert(text(r, "name")?);
        }

        Ok(CharacterFacts {
            level,
            origin_id,
            is_ghoul: trait_ids.contains(&ids::traits::GHOUL),
            trait_ids,
            special,
            perk_ranks,
            taken_perk_names,
            has_companion: false,
            current_health: None,
            junk: 0,
            junk_pounds: None,
            book_perks_unlocked: Default::default(),
            magazine_perks_unlocked: Default::default(),
            conditions: Default::default(),
            rads: 0,
            power_armor: false,
            encumbered: false,
            full_set: false,
        })
    }

    /// Final SPECIAL (origin bonus, gifted and training already included).
    pub async fn load_special(&self, character_id: &str) -> Result<Option<Special>, DbError> {
        let row = sqlx::query(
            "SELECT strength, perception, endurance, charisma, intelligence, agility, luck \
             FROM character_special WHERE character_id = ?1",
        )
        .bind(character_id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            None => Ok(None),
            Some(r) => Ok(Some(Special::new([
                int(&r, "strength")? as i32,
                int(&r, "perception")? as i32,
                int(&r, "endurance")? as i32,
                int(&r, "charisma")? as i32,
                int(&r, "intelligence")? as i32,
                int(&r, "agility")? as i32,
                int(&r, "luck")? as i32,
            ]))),
        }
    }

    /// Insert or update; never adds a second row.
    pub async fn save_special(&self, character_id: &str, special: &Special) -> Result<(), DbError> {
        let v = |a: fallout_core::Attribute| special[a] as i64;
        use fallout_core::Attribute::*;
        sqlx::query(
            "INSERT INTO character_special \
             (character_id, strength, perception, endurance, charisma, intelligence, agility, luck) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT(character_id) DO UPDATE SET \
             strength = excluded.strength, perception = excluded.perception, \
             endurance = excluded.endurance, charisma = excluded.charisma, \
             intelligence = excluded.intelligence, agility = excluded.agility, \
             luck = excluded.luck",
        )
        .bind(character_id)
        .bind(v(Strength))
        .bind(v(Perception))
        .bind(v(Endurance))
        .bind(v(Charisma))
        .bind(v(Intelligence))
        .bind(v(Agility))
        .bind(v(Luck))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Base skill ranks (without tag bonuses).
    pub async fn load_skill_ranks(&self, character_id: &str) -> Result<SkillSet, DbError> {
        let rows = sqlx::query("SELECT skill_id, ranks FROM character_skills WHERE character_id = ?1")
            .bind(character_id)
            .fetch_all(&self.pool)
            .await?;
        let mut set = SkillSet::new();
        for r in &rows {
            if let Some(skill) = Skill::from_id(int(r, "skill_id")?) {
                set[skill] = int(r, "ranks")? as i32;
            }
        }
        Ok(set)
    }

    /// Insert or update all 17 skills in one transaction.
    pub async fn save_skill_ranks(&self, character_id: &str, ranks: &SkillSet) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        for (skill, value) in ranks.iter() {
            sqlx::query(
                "INSERT INTO character_skills (character_id, skill_id, ranks) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(character_id, skill_id) DO UPDATE SET ranks = excluded.ranks",
            )
            .bind(character_id)
            .bind(skill.id())
            .bind(value as i64)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Tagged skills with the slot that tagged them (`base`, `trait`, `perk`).
    pub async fn load_skill_tags(&self, character_id: &str) -> Result<Vec<(Skill, String)>, DbError> {
        let rows = sqlx::query("SELECT skill_id, source FROM character_skill_tags WHERE character_id = ?1 ORDER BY skill_id")
            .bind(character_id)
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::new();
        for r in &rows {
            if let Some(skill) = Skill::from_id(int(r, "skill_id")?) {
                out.push((skill, text(r, "source")?));
            }
        }
        Ok(out)
    }
}
