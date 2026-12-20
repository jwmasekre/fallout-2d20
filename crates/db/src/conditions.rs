//! Addictions and diseases: the reference data and a character's own
//! (`character_addictions`, `character_diseases`; migration 0022 adds the
//! kinds of addiction).

use std::collections::HashMap;

use sqlx::Row;

use crate::{Db, DbError};

/// A kind of addiction (Mentat Addiction covers all four Mentats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddictionType {
    pub id: i64,
    pub name: String,
    /// Empty when the book's text isn't entered yet.
    pub effect: String,
    /// Cannot be cured (Ultra Jet).
    pub permanent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disease {
    pub id: i64,
    pub name: String,
    pub effect: String,
    pub duration: String,
    pub sourcebook_id: Option<i64>,
}

/// Reference data for the addiction and disease windows.
#[derive(Debug, Clone, Default)]
pub struct Conditions {
    pub addiction_types: HashMap<i64, AddictionType>,
    /// consumable id -> addiction kind
    pub addiction_of: HashMap<i64, i64>,
    /// in id order
    pub diseases: Vec<Disease>,
}

impl Conditions {
    /// The kind of addiction a consumable causes, if it is addictive.
    pub fn addiction_type_of(&self, consumable_id: i64) -> Option<&AddictionType> {
        self.addiction_of.get(&consumable_id).and_then(|t| self.addiction_types.get(t))
    }

    /// The core book's disease table, which a d20 picks from (roll 1 is the
    /// first disease).
    pub fn core_diseases(&self) -> Vec<&Disease> {
        self.diseases.iter().filter(|d| d.sourcebook_id == Some(1)).collect()
    }
}

/// A character's addictions grouped by kind: (kind id, the consumables that
/// caused it). Consumables with no kind are their own group (id 0).
pub fn addictions_by_type(conditions: &Conditions, addictions: &[i64]) -> Vec<(i64, Vec<i64>)> {
    let mut groups: Vec<(i64, Vec<i64>)> = Vec::new();
    for c in addictions {
        let kind = conditions.addiction_of.get(c).copied().unwrap_or(0);
        match groups.iter_mut().find(|(k, list)| *k == kind && (kind != 0 || list.contains(c))) {
            Some((_, list)) => {
                if !list.contains(c) {
                    list.push(*c);
                }
            }
            None => groups.push((kind, vec![*c])),
        }
    }
    groups
}

impl Db {
    pub async fn load_conditions(&self) -> Result<Conditions, DbError> {
        let mut out = Conditions::default();
        for r in &sqlx::query("SELECT id, name, eff, permanent FROM addiction_types").fetch_all(&self.pool).await? {
            let id: i64 = r.try_get("id")?;
            out.addiction_types.insert(
                id,
                AddictionType {
                    id,
                    name: r.try_get::<Option<String>, _>("name")?.unwrap_or_default(),
                    effect: r.try_get::<Option<String>, _>("eff")?.unwrap_or_default(),
                    permanent: r.try_get::<Option<i64>, _>("permanent")?.unwrap_or(0) != 0,
                },
            );
        }
        for r in &sqlx::query("SELECT id, addiction_type FROM consumables WHERE addiction_type IS NOT NULL")
            .fetch_all(&self.pool)
            .await?
        {
            out.addiction_of.insert(r.try_get("id")?, r.try_get("addiction_type")?);
        }
        for r in &sqlx::query("SELECT id, name, eff, duration, sourcebook_id FROM diseases ORDER BY id")
            .fetch_all(&self.pool)
            .await?
        {
            out.diseases.push(Disease {
                id: r.try_get("id")?,
                name: r.try_get::<Option<String>, _>("name")?.unwrap_or_default(),
                effect: r.try_get::<Option<String>, _>("eff")?.unwrap_or_default(),
                duration: r.try_get::<Option<String>, _>("duration")?.unwrap_or_default(),
                sourcebook_id: r.try_get("sourcebook_id")?,
            });
        }
        Ok(out)
    }

    /// Records an addiction caused by `consumable_id` (nothing if the
    /// character already has it from that consumable).
    pub async fn add_addiction(&self, id: &str, consumable_id: i64) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO character_addictions (character_id, consumable_id) SELECT ?1, ?2 \
             WHERE NOT EXISTS (SELECT 1 FROM character_addictions WHERE character_id = ?1 AND consumable_id = ?2)",
        )
        .bind(id)
        .bind(consumable_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Cures the addictions caused by these consumables.
    pub async fn remove_addictions(&self, id: &str, consumable_ids: &[i64]) -> Result<(), DbError> {
        for c in consumable_ids {
            sqlx::query("DELETE FROM character_addictions WHERE character_id = ?1 AND consumable_id = ?2")
                .bind(id)
                .bind(*c)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    /// Gives the character a disease (nothing if they already have it).
    pub async fn add_disease(&self, id: &str, disease_id: i64) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO character_diseases (character_id, disease_id) SELECT ?1, ?2 \
             WHERE NOT EXISTS (SELECT 1 FROM character_diseases WHERE character_id = ?1 AND disease_id = ?2)",
        )
            .bind(id)
            .bind(disease_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Removes the `index`th disease (load order).
    pub async fn remove_disease(&self, id: &str, index: usize) -> Result<(), DbError> {
        let done = sqlx::query(
            "DELETE FROM character_diseases WHERE id = \
             (SELECT id FROM character_diseases WHERE character_id = ?1 ORDER BY id LIMIT 1 OFFSET ?2)",
        )
        .bind(id)
        .bind(index as i64)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("disease {index} of {id}")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addictions_group_by_kind() {
        let mut c = Conditions::default();
        c.addiction_of.insert(160, 1); // Berry Mentats
        c.addiction_of.insert(173, 1); // Mentats
        c.addiction_of.insert(170, 7); // Jet
        let groups = addictions_by_type(&c, &[160, 170, 173, 999, 998]);
        assert_eq!(groups, vec![(1, vec![160, 173]), (7, vec![170]), (0, vec![999]), (0, vec![998])]);
    }
}
