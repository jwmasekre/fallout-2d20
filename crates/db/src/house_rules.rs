//! The rules reference's database half (3.1.0): house rules, and the texts
//! of weapon qualities and damage effects the core list doesn't cover
//! (supplements and custom ones).

use sqlx::Row;

use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HouseRule {
    /// 0 until saved.
    pub id: i64,
    /// `fallout_core::rules::Section::key`.
    pub section: String,
    /// The key of the official rule it changes, if any.
    pub about: Option<String>,
    pub title: String,
    pub text: String,
}

/// A quality or damage effect described in the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraRule {
    pub name: String,
    pub text: String,
    /// A damage effect; otherwise a quality.
    pub effect: bool,
    /// (sourcebook id, page), when known.
    pub page: Option<(i64, i64)>,
}

impl Db {
    pub async fn house_rules(&self) -> Result<Vec<HouseRule>, DbError> {
        let rows = sqlx::query("SELECT id, section, about, title, text FROM house_rules ORDER BY title COLLATE NOCASE, id")
            .fetch_all(&self.pool)
            .await?;
        rows.iter()
            .map(|r| {
                Ok(HouseRule {
                    id: r.try_get("id")?,
                    section: r.try_get("section")?,
                    about: r.try_get("about")?,
                    title: r.try_get("title")?,
                    text: r.try_get("text")?,
                })
            })
            .collect()
    }

    /// Adds the rule (id 0) or changes it. Returns its id.
    pub async fn save_house_rule(&self, rule: &HouseRule) -> Result<i64, DbError> {
        if rule.id == 0 {
            let done = sqlx::query("INSERT INTO house_rules (section, about, title, text) VALUES (?, ?, ?, ?)")
                .bind(&rule.section)
                .bind(&rule.about)
                .bind(rule.title.trim())
                .bind(rule.text.trim())
                .execute(&self.pool)
                .await?;
            return Ok(done.last_insert_rowid());
        }
        sqlx::query("UPDATE house_rules SET section = ?, about = ?, title = ?, text = ? WHERE id = ?")
            .bind(&rule.section)
            .bind(&rule.about)
            .bind(rule.title.trim())
            .bind(rule.text.trim())
            .bind(rule.id)
            .execute(&self.pool)
            .await?;
        Ok(rule.id)
    }

    pub async fn delete_house_rule(&self, id: i64) -> Result<(), DbError> {
        sqlx::query("DELETE FROM house_rules WHERE id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    /// Qualities and damage effects the core rules list has no entry for.
    pub async fn extra_rules(&self) -> Result<Vec<ExtraRule>, DbError> {
        let rows = sqlx::query(
            "SELECT q.name, q.description, 0 AS effect, p.sourcebook_id, p.page FROM qualities q \
             LEFT JOIN page_refs p ON p.kind = 'qualities' AND p.item_id = CAST(q.id AS TEXT) \
             UNION ALL SELECT d.name, d.description, 1 AS effect, p.sourcebook_id, p.page FROM dam_effects d \
             LEFT JOIN page_refs p ON p.kind = 'dam_effects' AND p.item_id = CAST(d.id AS TEXT) \
             ORDER BY 1 COLLATE NOCASE",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::new();
        for r in &rows {
            let name: String = r.try_get("name")?;
            if fallout_core::rules::RULES.iter().any(|x| x.title.eq_ignore_ascii_case(name.trim())) {
                continue;
            }
            out.push(ExtraRule {
                name,
                text: r.try_get::<Option<String>, _>("description")?.unwrap_or_default(),
                effect: r.try_get::<i64, _>("effect")? != 0,
                page: r.try_get::<Option<i64>, _>("sourcebook_id")?.zip(r.try_get::<Option<i64>, _>("page")?),
            });
        }
        Ok(out)
    }
}
