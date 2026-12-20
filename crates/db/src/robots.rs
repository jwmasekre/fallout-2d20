//! Automatron parts and robot armor (Settler's Guide), for the automatron
//! builder (2.3.0).

use sqlx::Row;

use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq)]
pub struct RobotPart {
    pub id: i64,
    /// torso / legs / head / arm / attachment / mod
    pub slot: String,
    pub name: String,
    pub complexity: i64,
    /// e.g. "Robotics Expert 2, Science! 1"
    pub perks: String,
    pub rarity: String,
    pub body: Option<i64>,
    pub carry_weight: Option<i64>,
    pub mind: Option<i64>,
    pub other: Option<i64>,
    pub melee: Option<i64>,
    pub guns: Option<i64>,
    /// Abilities the part gives, or (attachments, mods) the crafting skill.
    pub note: Option<String>,
}

/// One piece of robot armor (plating).
#[derive(Debug, Clone, PartialEq)]
pub struct RobotPlating {
    pub id: i64,
    pub name: String,
    /// Torso, Head, Left Arm, Right Arm, Left Leg, Right Leg
    pub location: String,
    /// "Robot", "Sturdy", "Heavy"
    pub tier: String,
    pub phys_dr: i64,
    pub enrg_dr: i64,
}

impl RobotPart {
    /// The perks it needs, as (name, rank).
    pub fn perk_ranks(&self) -> Vec<(String, i64)> {
        parse_perks(&self.perks)
    }
}

/// "Robotics Expert 2, Science! 1" -> [("Robotics Expert", 2), ("Science!", 1)]
pub fn parse_perks(text: &str) -> Vec<(String, i64)> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| match s.rsplit_once(' ') {
            Some((name, rank)) if rank.parse::<i64>().is_ok() => (name.to_string(), rank.parse().unwrap_or(1)),
            _ => (s.to_string(), 1),
        })
        .collect()
}

impl Db {
    pub async fn robot_parts(&self) -> Result<Vec<RobotPart>, DbError> {
        let rows = sqlx::query("SELECT * FROM robot_parts ORDER BY id").fetch_all(self.pool()).await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(RobotPart {
                id: r.try_get("id")?,
                slot: r.try_get("slot")?,
                name: r.try_get("name")?,
                complexity: r.try_get("complexity")?,
                perks: r.try_get("perks")?,
                rarity: r.try_get("rarity")?,
                body: r.try_get("body")?,
                carry_weight: r.try_get("carry_weight")?,
                mind: r.try_get("mind")?,
                other: r.try_get("other")?,
                melee: r.try_get("melee")?,
                guns: r.try_get("guns")?,
                note: r.try_get("note")?,
            });
        }
        Ok(out)
    }

    /// Robot armor pieces (the "Robot ..." armor of the core rulebook).
    pub async fn robot_plating(&self) -> Result<Vec<RobotPlating>, DbError> {
        let rows = sqlx::query(
            "SELECT id, name, phys_dr, enrg_dr FROM apparel WHERE name LIKE 'Robot %' OR name LIKE 'Robot, %' ORDER BY id",
        )
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::new();
        for r in rows {
            let name: String = r.try_get("name")?;
            let rest = name.trim_start_matches("Robot").trim_start_matches(',').trim();
            let (tier, location) = match rest.split_once(' ') {
                Some((t, loc)) if t == "Sturdy" || t == "Heavy" => (t.to_string(), loc.to_string()),
                _ => ("Robot".to_string(), rest.to_string()),
            };
            out.push(RobotPlating {
                id: r.try_get("id")?,
                name,
                location,
                tier,
                phys_dr: r.try_get::<Option<i64>, _>("phys_dr")?.unwrap_or(0),
                enrg_dr: r.try_get::<Option<i64>, _>("enrg_dr")?.unwrap_or(0),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perk_text_splits() {
        assert_eq!(
            parse_perks("Armorer 1, Robotics Expert 3, Science! 2"),
            vec![("Armorer".into(), 1), ("Robotics Expert".into(), 3), ("Science!".into(), 2)]
        );
    }
}
