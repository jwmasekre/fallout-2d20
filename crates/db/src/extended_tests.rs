//! Extended tests (GM's toolkit, 2.5.0): a problem with "health" (effort),
//! worn down by successful skill tests rolling 2 + skill rank combat dice;
//! breakthroughs (5+ damage, or reaching 0) work like critical injuries.
//! Built on the original schema's `extended_tests` /
//! `extended_test_characters` tables.

use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Db, DbError};
use fallout_core::combat::extended;

/// A skill test that can work on the extended test.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TestSkill {
    /// "STR", "PER", ...
    pub attribute: String,
    /// "Repair", "Science", ...
    pub skill: String,
    #[serde(default)]
    pub note: String,
}

impl TestSkill {
    pub fn label(&self) -> String {
        format!("{} + {}", self.attribute, self.skill)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtendedTest {
    /// Only this database's.
    #[serde(skip)]
    pub id: i64,
    /// The same everywhere (8.18.0).
    pub uid: String,
    pub party_id: String,
    pub name: String,
    /// Breakthroughs needed.
    pub required: i64,
    pub effort: i64,
    pub effort_left: i64,
    /// Breakthroughs so far.
    pub achieved: i64,
    pub resistance: i64,
    /// Base test difficulty.
    pub difficulty: i64,
    pub difficulty_reduction: i64,
    pub resistance_reduction: i64,
    /// Challenge Dice Increase: extra combat dice on every roll.
    pub extra_dice: i64,
    /// Minutes; 0 means no time limit.
    pub time_limit: i64,
    pub minutes_per_test: i64,
    pub minutes_used: i64,
    pub extra_test_used: bool,
    pub skills: Vec<TestSkill>,
    pub notes: String,
    pub ended: bool,
    pub created: String,
    /// Characters working on it.
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Attempt {
    #[serde(skip)]
    pub id: i64,
    pub character_id: Option<String>,
    pub who: String,
    pub test: String,
    pub success: bool,
    pub dice: i64,
    pub rolled: i64,
    pub damage: i64,
    pub breakthroughs: i64,
    pub effort_left: i64,
    pub ap_spent: i64,
    pub minutes: i64,
    pub note: String,
    pub created: String,
}

impl ExtendedTest {
    pub fn current_difficulty(&self) -> i64 {
        (self.difficulty - self.difficulty_reduction).max(0)
    }

    pub fn current_resistance(&self) -> i64 {
        (self.resistance - 2 * self.resistance_reduction).max(0)
    }

    pub fn passed(&self) -> bool {
        self.achieved >= self.required
    }

    pub fn timed(&self) -> bool {
        self.time_limit > 0
    }

    pub fn out_of_time(&self) -> bool {
        self.timed() && self.minutes_used >= self.time_limit
    }

    /// Apply one attempt (not saved): a success rolls `rolled` on the
    /// combat dice; resistance comes off, then the effort and any
    /// breakthroughs. Returns (damage, breakthroughs).
    pub fn resolve(&mut self, success: bool, rolled: i64, minutes: i64) -> (i64, i64) {
        self.minutes_used += minutes.max(0);
        if !success {
            return (0, 0);
        }
        let damage = (rolled - self.current_resistance()).max(0);
        let (left, breakthroughs) = extended::apply(self.effort_left, damage);
        self.effort_left = left;
        self.achieved += breakthroughs;
        (damage, breakthroughs)
    }

    /// The GM's toolkit example: scavenging the ruins.
    pub fn example(party_id: &str) -> ExtendedTest {
        let skill = |a: &str, s: &str, note: &str| TestSkill { attribute: a.into(), skill: s.into(), note: note.into() };
        ExtendedTest {
            id: 0,
            uid: String::new(),
            party_id: party_id.into(),
            name: "Scavenging the ruins".into(),
            required: 4,
            effort: 20,
            effort_left: 20,
            achieved: 0,
            resistance: 2,
            difficulty: 2,
            difficulty_reduction: 0,
            resistance_reduction: 0,
            extra_dice: 0,
            time_limit: 0,
            minutes_per_test: 0,
            minutes_used: 0,
            extra_test_used: false,
            skills: vec![
                skill("PER", "Survival", "look through the ruins and recognize scavengeable items"),
                skill("INT", "Science", "use the ruins' computers to deduce where the item might be"),
                skill(
                    "STR",
                    "Repair",
                    "mend some of the ruins to get into inaccessible areas; a breakthrough this way drops the resistance to 0 for its rolls",
                ),
            ],
            notes: "The player characters are looking for a specific component or item hidden in a single location: four \
                    large sections to cover (the breakthroughs), and a mess of glass, brick and concrete (resistance 2)."
                .into(),
            ended: false,
            created: String::new(),
            participants: Vec::new(),
        }
    }
}

fn row_to_test(r: &sqlx::sqlite::SqliteRow) -> Result<ExtendedTest, DbError> {
    let skills: Vec<TestSkill> = r
        .try_get::<Option<String>, _>("skills")?
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    Ok(ExtendedTest {
        id: r.try_get("id")?,
        uid: r.try_get::<Option<String>, _>("uid")?.unwrap_or_default(),
        party_id: r.try_get::<Option<String>, _>("party_id")?.unwrap_or_default(),
        name: r.try_get::<Option<String>, _>("name")?.unwrap_or_default(),
        required: r.try_get::<Option<i64>, _>("breakthroughs")?.unwrap_or(1),
        effort: r.try_get("effort")?,
        effort_left: r.try_get("effort_left")?,
        achieved: r.try_get("achieved")?,
        resistance: r.try_get("resistance")?,
        difficulty: r.try_get("difficulty")?,
        difficulty_reduction: r.try_get("difficulty_reduction")?,
        resistance_reduction: r.try_get("resistance_reduction")?,
        extra_dice: r.try_get("extra_dice")?,
        time_limit: r.try_get("time_limit")?,
        minutes_per_test: r.try_get("minutes_per_test")?,
        minutes_used: r.try_get("minutes_used")?,
        extra_test_used: r.try_get::<i64, _>("extra_test_used")? != 0,
        skills,
        notes: r.try_get::<Option<String>, _>("notes")?.unwrap_or_default(),
        ended: r.try_get::<i64, _>("ended")? != 0,
        created: r.try_get::<Option<String>, _>("created")?.unwrap_or_default(),
        participants: Vec::new(),
    })
}

impl Db {
    pub async fn extended_tests(&self, party_id: &str) -> Result<Vec<ExtendedTest>, DbError> {
        let rows = sqlx::query("SELECT * FROM extended_tests WHERE party_id = ?1 ORDER BY ended, id DESC")
            .bind(party_id)
            .fetch_all(self.pool())
            .await?;
        let mut out = Vec::new();
        for r in rows {
            let mut t = row_to_test(&r)?;
            t.participants = self.test_participants(t.id).await?;
            out.push(t);
        }
        Ok(out)
    }

    pub async fn extended_test(&self, id: i64) -> Result<ExtendedTest, DbError> {
        let r = sqlx::query("SELECT * FROM extended_tests WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
        let mut t = row_to_test(&r)?;
        t.participants = self.test_participants(id).await?;
        Ok(t)
    }

    async fn test_participants(&self, id: i64) -> Result<Vec<String>, DbError> {
        let ids: Vec<Option<String>> =
            sqlx::query_scalar("SELECT character_id FROM extended_test_characters WHERE test_id = ?1 ORDER BY id")
                .bind(id)
                .fetch_all(self.pool())
                .await?;
        Ok(ids.into_iter().flatten().collect())
    }

    /// Insert a new extended test (its `id` is ignored); returns it saved.
    pub async fn create_extended_test(&self, t: &ExtendedTest) -> Result<ExtendedTest, DbError> {
        if t.name.trim().is_empty() {
            return Err(DbError::Invalid("give the extended test a name".into()));
        }
        let done = sqlx::query("INSERT INTO extended_tests (party_id, name, created, uid) VALUES (?1, ?2, datetime('now'), ?3)")
            .bind(&t.party_id)
            .bind(t.name.trim())
            .bind(uuid::Uuid::now_v7().to_string())
            .execute(self.pool())
            .await?;
        let mut saved = t.clone();
        saved.id = done.last_insert_rowid();
        self.save_extended_test(&saved).await?;
        self.extended_test(saved.id).await
    }

    pub async fn save_extended_test(&self, t: &ExtendedTest) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_extended_test_in(&mut tx, t).await?;
        tx.commit().await?;
        Ok(())
    }

    /// (who isn't here can't work on it)
    pub(crate) async fn save_extended_test_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, t: &ExtendedTest) -> Result<(), DbError> {
        sqlx::query(
            "UPDATE extended_tests SET name = ?2, breakthroughs = ?3, effort = ?4, effort_left = ?5, achieved = ?6, \
             resistance = ?7, difficulty = ?8, difficulty_reduction = ?9, resistance_reduction = ?10, extra_dice = ?11, \
             time_limit = ?12, minutes_per_test = ?13, minutes_used = ?14, extra_test_used = ?15, skills = ?16, \
             notes = ?17, ended = ?18 WHERE id = ?1",
        )
        .bind(t.id)
        .bind(t.name.trim())
        .bind(t.required.clamp(1, 5))
        .bind(t.effort.max(1))
        .bind(t.effort_left.max(0))
        .bind(t.achieved.max(0))
        .bind(t.resistance.max(0))
        .bind(t.difficulty.max(0))
        .bind(t.difficulty_reduction.max(0))
        .bind(t.resistance_reduction.max(0))
        .bind(t.extra_dice.max(0))
        .bind(t.time_limit.max(0))
        .bind(t.minutes_per_test.max(0))
        .bind(t.minutes_used.max(0))
        .bind(t.extra_test_used as i64)
        .bind(serde_json::to_string(&t.skills).unwrap_or_else(|_| "[]".into()))
        .bind(if t.notes.trim().is_empty() { None } else { Some(t.notes.as_str()) })
        .bind(t.ended as i64)
        .execute(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM extended_test_characters WHERE test_id = ?1").bind(t.id).execute(&mut **tx).await?;
        for c in &t.participants {
            sqlx::query("INSERT INTO extended_test_characters (test_id, character_id) SELECT ?1, id FROM characters WHERE id = ?2")
                .bind(t.id)
                .bind(c)
                .execute(&mut **tx)
                .await?;
        }
        Ok(())
    }

    pub async fn delete_extended_test(&self, id: i64) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM extended_test_attempts WHERE test_id = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM extended_test_characters WHERE test_id = ?1").bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM extended_tests WHERE id = ?1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The attempts made, newest first.
    pub async fn test_attempts(&self, test_id: i64) -> Result<Vec<Attempt>, DbError> {
        let rows = sqlx::query("SELECT * FROM extended_test_attempts WHERE test_id = ?1 ORDER BY id DESC")
            .bind(test_id)
            .fetch_all(self.pool())
            .await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(Attempt {
                id: r.try_get("id")?,
                character_id: r.try_get("character_id")?,
                who: r.try_get("who")?,
                test: r.try_get("test")?,
                success: r.try_get::<i64, _>("success")? != 0,
                dice: r.try_get("dice")?,
                rolled: r.try_get("rolled")?,
                damage: r.try_get("damage")?,
                breakthroughs: r.try_get("breakthroughs")?,
                effort_left: r.try_get("effort_left")?,
                ap_spent: r.try_get("ap_spent")?,
                minutes: r.try_get("minutes")?,
                note: r.try_get::<Option<String>, _>("note")?.unwrap_or_default(),
                created: r.try_get("created")?,
            });
        }
        Ok(out)
    }

    /// Save the test as changed by an attempt, and log the attempt.
    pub async fn record_attempt(&self, t: &ExtendedTest, a: &Attempt) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_extended_test_in(&mut tx, t).await?;
        Self::save_attempt_in(&mut tx, t.id, &Attempt { effort_left: t.effort_left, ..a.clone() }, None).await?;
        tx.commit().await?;
        Ok(())
    }

    /// `created`: now, without one.
    pub(crate) async fn save_attempt_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, test_id: i64, a: &Attempt, created: Option<&str>) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO extended_test_attempts (test_id, character_id, who, test, success, dice, rolled, damage, \
             breakthroughs, effort_left, ap_spent, minutes, note, created) \
             VALUES (?1, (SELECT id FROM characters WHERE id = ?2), ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, COALESCE(?14, datetime('now')))",
        )
        .bind(test_id)
        .bind(&a.character_id)
        .bind(&a.who)
        .bind(&a.test)
        .bind(a.success as i64)
        .bind(a.dice)
        .bind(a.rolled)
        .bind(a.damage)
        .bind(a.breakthroughs)
        .bind(a.effort_left)
        .bind(a.ap_spent)
        .bind(a.minutes)
        .bind(if a.note.trim().is_empty() { None } else { Some(a.note.as_str()) })
        .bind(created)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempts_wear_the_effort_down() {
        let mut t = ExtendedTest::example("p");
        t.resistance = 0;
        t.required = 3;
        // Nora: 6 damage
        assert_eq!(t.resolve(true, 6, 5), (6, 1));
        assert_eq!((t.effort_left, t.achieved, t.minutes_used), (14, 1, 5));
        // a failure only spends time
        assert_eq!(t.resolve(false, 9, 5), (0, 0));
        assert_eq!(t.effort_left, 14);
        // resistance soaks damage; the benefit lowers it by 2
        t.resistance = 2;
        assert_eq!(t.resolve(true, 4, 0), (2, 0));
        t.resistance_reduction = 1;
        assert_eq!(t.current_resistance(), 0);
        assert_eq!(t.resolve(true, 12, 0), (12, 2));
        assert!(t.passed());
        t.difficulty_reduction = 5;
        assert_eq!(t.current_difficulty(), 0);
        t.time_limit = 10;
        assert!(t.out_of_time());
    }
}
