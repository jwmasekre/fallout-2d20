//! Whole characters: list, load, insert (for duplicates and imports) and
//! delete. The shape is `fallout_core::CharacterRecord`.

use fallout_core::perks::parse_string_list;
use fallout_core::{
    Attribute, CarriedMod, CharacterRecord, OwnedApparel, OwnedModule, Skill, SkillSet, SkilledChoice, Special,
    TagSource, WeaponItem, INJURY_SLOTS,
};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::{new_id, ActiveEffect, Db, DbError, PerkStep};

pub const INJURY_COLUMNS: [&str; INJURY_SLOTS] = [
    "head_inj", "la_inj", "ra_inj", "torso_inj", "ll_inj", "rl_inj", "optic_inj", "body_inj",
    "a1_inj", "a2_inj", "a3_inj", "thrust_inj", "lt_inj", "rt_inj", "wheel_inj",
];
/// Tables holding what a `CharacterRecord` carries, by `character_id`.
const CHILD_TABLES: [&str; 22] = [
    "character_traits", "character_special", "character_special_boosts", "character_skills", "character_skill_tags",
    "character_skilled_choices", "character_perks", "flagged_perks", "character_perk_choices", "character_weapons",
    "character_apparel", "character_robot_modules", "character_consumables", "character_gear", "character_ammo",
    "character_carried_weapon_mods", "character_carried_apparel_mods", "character_addictions", "character_diseases",
    "character_recipes", "character_reading", "character_materials",
];
const NEED_COLUMNS: [&str; 8] =
    ["hunger", "thirst", "sleep", "exposure", "hunger_fatigue", "thirst_fatigue", "sleep_fatigue", "dehydration"];

/// The needs in `NEED_COLUMNS` order.
fn need_values(n: &fallout_core::Needs) -> [i64; 8] {
    [n.states[0], n.states[1], n.states[2], n.exposure, n.fatigue[0], n.fatigue[1], n.fatigue[2], i64::from(n.symptoms)]
}

/// One line of the manage characters list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSummary {
    pub id: String,
    pub name: String,
    pub player: String,
    pub party: String,
    pub player_id: String,
    pub party_id: String,
    pub origin: String,
    pub level: u32,
    pub xp: u64,
    pub accepted: bool,
}

impl CharacterSummary {
    /// "Gwen (Nightkin)": two of the same name are told apart by it.
    pub fn title(&self) -> String {
        titled(&self.name, &self.origin)
    }
}

/// A character's name with their origin, when it's known.
pub fn titled(name: &str, origin: &str) -> String {
    let name = if name.trim().is_empty() { "(unnamed)" } else { name.trim() };
    if origin.is_empty() { name.to_string() } else { format!("{name} ({origin})") }
}

fn text(row: &SqliteRow, column: &str) -> Result<String, sqlx::Error> {
    Ok(row.try_get::<Option<String>, _>(column)?.unwrap_or_default())
}

fn int(row: &SqliteRow, column: &str) -> Result<i64, sqlx::Error> {
    Ok(row.try_get::<Option<i64>, _>(column)?.unwrap_or(0))
}

impl Db {
    pub async fn list_characters(&self) -> Result<Vec<CharacterSummary>, DbError> {
        let rows = sqlx::query(
            "SELECT c.id AS id, c.character_name AS name, p.username AS player, g.name AS party, \
                    c.player_id AS player_id, c.party_id AS party_id, \
                    o.name AS origin, c.level AS level, c.xp AS xp, c.accepted AS accepted \
             FROM characters c \
             LEFT JOIN players p ON p.id = c.player_id \
             LEFT JOIN parties g ON g.id = c.party_id \
             LEFT JOIN origins o ON o.id = c.origin \
             ORDER BY c.character_name COLLATE NOCASE, c.id",
        )
        .fetch_all(&self.pool)
        .await?;
        let out: Result<Vec<CharacterSummary>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(CharacterSummary {
                    id: text(r, "id")?,
                    name: text(r, "name")?,
                    player: text(r, "player")?,
                    party: text(r, "party")?,
                    player_id: text(r, "player_id")?,
                    party_id: text(r, "party_id")?,
                    origin: text(r, "origin")?,
                    level: int(r, "level")?.max(1) as u32,
                    xp: int(r, "xp")?.max(0) as u64,
                    accepted: int(r, "accepted")? != 0,
                })
            })
            .collect();
        Ok(out?)
    }

    /// Everything stored about one character.
    pub async fn load_character(&self, id: &str) -> Result<CharacterRecord, DbError> {
        let row = sqlx::query("SELECT * FROM characters WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| DbError::NotFound(format!("character {id}")))?;

        let mut record = CharacterRecord::new(
            id.to_string(),
            text(&row, "player_id")?,
            text(&row, "party_id")?,
            int(&row, "origin")?,
        );
        record.name = text(&row, "character_name")?;
        record.xp = int(&row, "xp")?.max(0) as u64;
        record.level = int(&row, "level")?.max(1) as u32;
        record.background_id = row.try_get::<Option<i64>, _>("background")?;
        record.accepted = int(&row, "accepted")? != 0;
        record.luck_points = int(&row, "luck_points")?;
        record.current_health = int(&row, "current_health")?;
        record.rad_points = int(&row, "rad_points")?;
        record.caps = int(&row, "caps")?;
        let misc = text(&row, "misc")?;
        record.misc = serde_json::from_str::<Vec<String>>(&misc).unwrap_or_else(|_| parse_string_list(&misc));
        record.junk = [int(&row, "junk_c")?, int(&row, "junk_u")?, int(&row, "junk_r")?];
        record.notes = text(&row, "notes")?;
        for (slot, column) in INJURY_COLUMNS.iter().enumerate() {
            record.injuries[slot] = int(&row, column)?;
        }
        // needs never set read as the starting states
        for (slot, column) in ["hunger", "thirst", "sleep"].iter().enumerate() {
            if let Some(state) = row.try_get::<Option<i64>, _>(*column)? {
                record.needs.states[slot] = fallout_core::Need::ALL[slot].clamp(state);
            }
        }
        for (slot, column) in ["hunger_fatigue", "thirst_fatigue", "sleep_fatigue"].iter().enumerate() {
            record.needs.fatigue[slot] = int(&row, column)?.max(0);
        }
        record.needs.exposure = int(&row, "exposure")?.max(0);
        record.needs.symptoms = int(&row, "dehydration")?.clamp(0, 0x3ff) as u16;
        record.version = (int(&row, "version_maj")?, int(&row, "version_min")?, int(&row, "version_pat")?);
        record.prerelease = match row.try_get::<Option<String>, _>("prerelease")? {
            Some(label) if !label.is_empty() => Some((label, int(&row, "prerelease_ver")?)),
            _ => None,
        };

        // traits
        for r in &sqlx::query("SELECT trait_id FROM character_traits WHERE character_id = ?1 ORDER BY id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.trait_ids.push(int(r, "trait_id")?);
        }

        // SPECIAL and its boosts
        if let Some(r) = sqlx::query(
            "SELECT strength, perception, endurance, charisma, intelligence, agility, luck \
             FROM character_special WHERE character_id = ?1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        {
            record.special = Some(Special::new([
                int(&r, "strength")? as i32,
                int(&r, "perception")? as i32,
                int(&r, "endurance")? as i32,
                int(&r, "charisma")? as i32,
                int(&r, "intelligence")? as i32,
                int(&r, "agility")? as i32,
                int(&r, "luck")? as i32,
            ]));
        }
        for r in &sqlx::query(
            "SELECT special_id, gifted, training FROM character_special_boosts \
             WHERE character_id = ?1 ORDER BY special_id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        {
            if let Some(a) = Attribute::from_id(int(r, "special_id")?) {
                if int(r, "gifted")? != 0 {
                    record.gifted.push(a);
                }
                for _ in 0..int(r, "training")?.max(0) {
                    record.trained.push(a);
                }
            }
        }

        // skills
        let skill_rows = sqlx::query("SELECT skill_id, ranks FROM character_skills WHERE character_id = ?1")
            .bind(id)
            .fetch_all(&self.pool)
            .await?;
        if !skill_rows.is_empty() {
            let mut ranks = SkillSet::new();
            for r in &skill_rows {
                if let Some(skill) = Skill::from_id(int(r, "skill_id")?) {
                    ranks[skill] = int(r, "ranks")? as i32;
                }
            }
            record.skill_ranks = Some(ranks);
        }
        for r in &sqlx::query(
            "SELECT skill_id, source FROM character_skill_tags WHERE character_id = ?1 ORDER BY skill_id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        {
            if let Some(skill) = Skill::from_id(int(r, "skill_id")?) {
                let source = match text(r, "source")?.as_str() {
                    "trait" => TagSource::Trait(0),
                    "perk" => TagSource::Perk(fallout_core::ids::perk::TAG),
                    _ => TagSource::Base,
                };
                record.tags.push((skill, source));
            }
        }
        for r in &sqlx::query(
            "SELECT first_skill, second_skill FROM character_skilled_choices \
             WHERE character_id = ?1 ORDER BY id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        {
            let first = Skill::from_id(int(r, "first_skill")?);
            let second = r
                .try_get::<Option<i64>, _>("second_skill")?
                .and_then(Skill::from_id);
            match (first, second) {
                (Some(a), Some(b)) => record.skilled.push(SkilledChoice::Two(a, b)),
                (Some(a), None) => record.skilled.push(SkilledChoice::One(a)),
                _ => {}
            }
        }

        // perks
        for r in &sqlx::query("SELECT perk_id, rank FROM character_perks WHERE character_id = ?1 ORDER BY perk_id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            let perk_id = int(r, "perk_id")?;
            let rank = int(r, "rank")?.max(0) as u32;
            match record.perks.iter().position(|(p, _)| *p == perk_id) {
                Some(pos) => record.perks[pos].1 = record.perks[pos].1.max(rank),
                None => record.perks.push((perk_id, rank)),
            }
        }
        for r in &sqlx::query("SELECT perk_id FROM flagged_perks WHERE character_id = ?1 ORDER BY perk_id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.flagged.push(int(r, "perk_id")?);
        }
        for r in &sqlx::query("SELECT perk_id, choice FROM character_perk_choices WHERE character_id = ?1")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.perk_choices.push((int(r, "perk_id")?, text(r, "choice")?));
        }

        // inventory
        for r in &sqlx::query("SELECT id, weapon_id, ammo_id FROM character_weapons WHERE character_id = ?1 ORDER BY id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            let row_id = int(r, "id")?;
            let mut mod_ids = Vec::new();
            for m in &sqlx::query(
                "SELECT mod_id FROM character_weapon_mods WHERE character_weapon_id = ?1 ORDER BY rowid",
            )
            .bind(row_id)
            .fetch_all(&self.pool)
            .await?
            {
                mod_ids.push(int(m, "mod_id")?);
            }
            let legendary_id: Option<i64> = sqlx::query_scalar(
                "SELECT legendary_id FROM character_weapon_legendary WHERE character_weapon_id = ?1 ORDER BY id DESC LIMIT 1",
            )
            .bind(row_id)
            .fetch_optional(&self.pool)
            .await?;
            record.weapons.push(WeaponItem {
                weapon_id: int(r, "weapon_id")?,
                mod_ids,
                legendary_id,
                ammo_id: r.try_get("ammo_id")?,
            });
        }
        let apparel_rows = sqlx::query(
            "SELECT id, apparel_id, equipped, legendary, frame_id, health_lost FROM character_apparel WHERE character_id = ?1 ORDER BY id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let row_ids: Vec<i64> = apparel_rows.iter().map(|r| int(r, "id")).collect::<Result<_, _>>()?;
        for r in &apparel_rows {
            let mut mod_ids = Vec::new();
            for m in &sqlx::query("SELECT mod_id FROM character_apparel_mods WHERE character_apparel_id = ?1 ORDER BY id")
                .bind(int(r, "id")?)
                .fetch_all(&self.pool)
                .await?
            {
                mod_ids.push(int(m, "mod_id")?);
            }
            let legendary_id: Option<i64> = sqlx::query_scalar(
                "SELECT legendary_id FROM character_armor_legendary WHERE character_apparel_id = ?1 ORDER BY id DESC LIMIT 1",
            )
            .bind(int(r, "id")?)
            .fetch_optional(&self.pool)
            .await?;
            let frame: Option<i64> = r.try_get("frame_id")?;
            record.apparel.push(OwnedApparel {
                apparel_id: int(r, "apparel_id")?,
                equipped: int(r, "equipped")? != 0,
                legendary: int(r, "legendary")? != 0 || legendary_id.is_some(),
                mod_ids,
                on_frame: frame.and_then(|f| row_ids.iter().position(|x| *x == f)),
                legendary_id,
                health_lost: int(r, "health_lost")?.max(0),
            });
        }
        for r in &sqlx::query("SELECT module_id, equipped FROM character_robot_modules WHERE character_id = ?1 ORDER BY id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.modules.push(OwnedModule {
                module_id: int(r, "module_id")?,
                equipped: int(r, "equipped")? != 0,
            });
        }
        for (table, column, target) in [
            ("character_consumables", "consumable_id", 0),
            ("character_gear", "gear_id", 1),
            ("character_ammo", "ammo_id", 2),
        ] {
            let rows = sqlx::query(&format!(
                "SELECT {column} AS item, quantity FROM {table} WHERE character_id = ?1 ORDER BY id"
            ))
            .bind(id)
            .fetch_all(&self.pool)
            .await?;
            for r in &rows {
                let entry = (int(r, "item")?, int(r, "quantity")?.max(0) as u32);
                match target {
                    0 => record.consumables.push(entry),
                    1 => record.gear.push(entry),
                    _ => record.ammo.push(entry),
                }
            }
        }
        for kind in [ModKind::Weapon, ModKind::Apparel] {
            let (table, column) = kind.carried_table();
            let rows = sqlx::query(&format!(
                "SELECT mod_id, {column} AS for_id, quantity FROM {table} WHERE character_id = ?1 ORDER BY id"
            ))
            .bind(id)
            .fetch_all(&self.pool)
            .await?;
            for r in &rows {
                let carried = CarriedMod {
                    mod_id: int(r, "mod_id")?,
                    for_id: r.try_get("for_id")?,
                    quantity: int(r, "quantity")?.max(0) as u32,
                };
                match kind {
                    ModKind::Weapon => record.weapon_mods.push(carried),
                    ModKind::Apparel => record.apparel_mods.push(carried),
                }
            }
        }
        for r in &sqlx::query("SELECT consumable_id FROM character_addictions WHERE character_id = ?1 ORDER BY id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.addictions.push(int(r, "consumable_id")?);
        }
        for r in &sqlx::query("SELECT disease_id FROM character_diseases WHERE character_id = ?1 ORDER BY id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.diseases.push(int(r, "disease_id")?);
        }
        for r in &sqlx::query("SELECT recipe_id FROM character_recipes WHERE character_id = ?1 ORDER BY recipe_id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.recipes.push(int(r, "recipe_id")?);
        }
        for r in &sqlx::query("SELECT perk_id, level FROM character_reading WHERE character_id = ?1 ORDER BY perk_id")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
        {
            record.reading.push((int(r, "perk_id")?, int(r, "level")?.max(0) as u32));
        }
        // what their diseases and active effects say: some change maximum HP
        let said: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT d.eff FROM character_diseases c JOIN diseases d ON d.id = c.disease_id WHERE c.character_id = ?1",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        record.condition_texts = said.into_iter().flatten().collect();
        let effects = self.load_effects(id).await?;
        record.condition_texts.extend(effects.iter().flat_map(|e| e.effects.clone()));
        record.effects = Some(effects.into_iter().map(ActiveEffect::kept).collect());
        let mut tx = self.pool.begin().await?;
        record.materials = Self::materials_in(&mut tx, id).await?;
        tx.commit().await?;
        record.specific_junk = self.specific_junk(&record.party_id).await?;
        let parched = self.parched(&record.party_id).await?;
        record.needs.use_parched(parched);
        // rads hold the maximum down, whatever was saved before (6.4.1)
        if let Some(f) = record.facts(|_| None) {
            let full = i64::from(fallout_core::derived::full_health(&f));
            record.current_health = fallout_core::derived::health_with_rads(full, record.rad_points, record.current_health);
        }
        Ok(record)
    }

    /// Writes a character that does not exist yet (a duplicate or an import):
    /// the player and party must already exist. One transaction.
    pub async fn insert_character(&self, record: &CharacterRecord) -> Result<(), DbError> {
        self.write_character(record, false).await
    }

    /// Overwrites a character in place, keeping its id (2.6.0, syncing with a
    /// hosted game). Its row is updated rather than deleted, so what refers
    /// to it (encounters, party NPCs, reputation, effects) stays; what the
    /// record holds (SPECIAL, skills, perks, inventory, ...) is rewritten.
    /// Inserts it when it isn't there yet.
    pub async fn replace_character(&self, record: &CharacterRecord) -> Result<(), DbError> {
        self.write_character(record, true).await
    }

    async fn write_character(&self, record: &CharacterRecord, replace: bool) -> Result<(), DbError> {
        let id = &record.id;
        let mut columns = vec![
            "id", "player_id", "character_name", "xp", "level", "origin", "background",
            "luck_points", "current_health", "rad_points", "caps", "party_id", "misc", "junk_c",
            "junk_u", "junk_r", "notes", "version_maj", "version_min", "version_pat",
            "prerelease", "prerelease_ver", "accepted",
        ];
        columns.extend(INJURY_COLUMNS);
        columns.extend(NEED_COLUMNS);
        let placeholders: Vec<String> = (1..=columns.len()).map(|i| format!("?{i}")).collect();
        let mut sql = format!(
            "INSERT INTO characters ({}) VALUES ({})",
            columns.join(", "),
            placeholders.join(", ")
        );
        if replace {
            let sets: Vec<String> = columns.iter().skip(1).map(|c| format!("{c} = excluded.{c}")).collect();
            sql.push_str(&format!(" ON CONFLICT (id) DO UPDATE SET {}", sets.join(", ")));
        }
        // (left alone when they're the same: an open sheet knows them by id)
        let effects = match &record.effects {
            Some(new) if !replace => Some(new),
            Some(new) => {
                let old: Vec<_> = self.load_effects(id).await?.into_iter().map(ActiveEffect::kept).collect();
                (old != *new).then_some(new)
            }
            None => None,
        };
        let misc = serde_json::to_string(&record.misc).unwrap_or_else(|_| "[]".to_string());

        let mut tx = self.pool.begin().await?;
        let mut query = sqlx::query(&sql)
            .bind(id)
            .bind(&record.player_id)
            .bind(&record.name)
            .bind(record.xp as i64)
            .bind(record.level as i64)
            .bind(record.origin_id)
            .bind(record.background_id)
            .bind(record.luck_points)
            .bind(record.current_health)
            .bind(record.rad_points)
            .bind(record.caps)
            .bind(&record.party_id)
            .bind(misc)
            .bind(record.junk[0])
            .bind(record.junk[1])
            .bind(record.junk[2])
            .bind(&record.notes)
            .bind(record.version.0)
            .bind(record.version.1)
            .bind(record.version.2)
            .bind(record.prerelease.as_ref().map(|(label, _)| label.clone()))
            .bind(record.prerelease.as_ref().map(|(_, n)| *n))
            .bind(record.accepted as i64);
        for value in record.injuries {
            query = query.bind(value);
        }
        for value in need_values(&record.needs) {
            query = query.bind(value);
        }
        query.execute(&mut *tx).await?;
        if replace {
            for sql in [
                "DELETE FROM character_weapon_mods WHERE character_weapon_id IN (SELECT id FROM character_weapons WHERE character_id = ?1)",
                "DELETE FROM character_weapon_legendary WHERE character_weapon_id IN (SELECT id FROM character_weapons WHERE character_id = ?1)",
                "DELETE FROM character_apparel_mods WHERE character_apparel_id IN (SELECT id FROM character_apparel WHERE character_id = ?1)",
                "DELETE FROM character_armor_legendary WHERE character_apparel_id IN (SELECT id FROM character_apparel WHERE character_id = ?1)",
                "UPDATE character_apparel SET frame_id = NULL WHERE character_id = ?1",
            ] {
                sqlx::query(sql).bind(id).execute(&mut *tx).await?;
            }
            for table in CHILD_TABLES {
                sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1")).bind(id).execute(&mut *tx).await?;
            }
        }

        for trait_id in &record.trait_ids {
            sqlx::query("INSERT INTO character_traits (character_id, trait_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*trait_id)
                .execute(&mut *tx)
                .await?;
        }
        if let Some(special) = &record.special {
            let v = |a: Attribute| special[a] as i64;
            sqlx::query(
                "INSERT INTO character_special \
                 (character_id, strength, perception, endurance, charisma, intelligence, agility, luck) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .bind(id)
            .bind(v(Attribute::Strength))
            .bind(v(Attribute::Perception))
            .bind(v(Attribute::Endurance))
            .bind(v(Attribute::Charisma))
            .bind(v(Attribute::Intelligence))
            .bind(v(Attribute::Agility))
            .bind(v(Attribute::Luck))
            .execute(&mut *tx)
            .await?;
        }
        for a in Attribute::ALL {
            let gifted = record.gifted.contains(&a) as i64;
            let training = record.trained.iter().filter(|t| **t == a).count() as i64;
            if gifted != 0 || training != 0 {
                sqlx::query(
                    "INSERT INTO character_special_boosts (character_id, special_id, gifted, training) \
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .bind(id)
                .bind(a.id())
                .bind(gifted)
                .bind(training)
                .execute(&mut *tx)
                .await?;
            }
        }
        if let Some(ranks) = &record.skill_ranks {
            for (skill, value) in ranks.iter() {
                sqlx::query("INSERT INTO character_skills (character_id, skill_id, ranks) VALUES (?1, ?2, ?3)")
                    .bind(id)
                    .bind(skill.id())
                    .bind(value as i64)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        for (skill, source) in &record.tags {
            let source = match source {
                TagSource::Base => "base",
                TagSource::Trait(_) => "trait",
                TagSource::Perk(_) => "perk",
            };
            sqlx::query("INSERT INTO character_skill_tags (character_id, skill_id, source) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(skill.id())
                .bind(source)
                .execute(&mut *tx)
                .await?;
        }
        for choice in &record.skilled {
            let parts = choice.parts();
            let (first_skill, first_amount) = parts[0];
            let second = parts.get(1).copied();
            sqlx::query(
                "INSERT INTO character_skilled_choices \
                 (character_id, first_skill, first_amount, second_skill, second_amount) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(id)
            .bind(first_skill.id())
            .bind(first_amount as i64)
            .bind(second.map(|(s, _)| s.id()))
            .bind(second.map(|(_, a)| a as i64))
            .execute(&mut *tx)
            .await?;
        }
        for (perk_id, rank) in &record.perks {
            sqlx::query("INSERT INTO character_perks (character_id, perk_id, rank) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(*perk_id)
                .bind(*rank as i64)
                .execute(&mut *tx)
                .await?;
        }
        for perk_id in &record.flagged {
            sqlx::query("INSERT INTO flagged_perks (character_id, perk_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*perk_id)
                .execute(&mut *tx)
                .await?;
        }
        for (perk_id, choice) in &record.perk_choices {
            sqlx::query("INSERT INTO character_perk_choices (character_id, perk_id, choice) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(*perk_id)
                .bind(choice)
                .execute(&mut *tx)
                .await?;
        }
        for weapon in &record.weapons {
            let result = sqlx::query("INSERT INTO character_weapons (weapon_id, character_id, ammo_id) VALUES (?1, ?2, ?3)")
                .bind(weapon.weapon_id)
                .bind(id)
                .bind(weapon.ammo_id)
                .execute(&mut *tx)
                .await?;
            let row_id = result.last_insert_rowid();
            for mod_id in &weapon.mod_ids {
                sqlx::query("INSERT INTO character_weapon_mods (character_weapon_id, mod_id) VALUES (?1, ?2)")
                    .bind(row_id)
                    .bind(*mod_id)
                    .execute(&mut *tx)
                    .await?;
            }
            if let Some(l) = weapon.legendary_id {
                sqlx::query("INSERT INTO character_weapon_legendary (character_weapon_id, legendary_id) VALUES (?1, ?2)")
                    .bind(row_id)
                    .bind(l)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        let mut apparel_rows: Vec<i64> = Vec::new();
        for item in &record.apparel {
            let result = sqlx::query(
                "INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary, health_lost) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(item.apparel_id)
            .bind(id)
            .bind(item.equipped as i64)
            .bind(item.legendary as i64)
            .bind(item.health_lost)
            .execute(&mut *tx)
            .await?;
            let row_id = result.last_insert_rowid();
            apparel_rows.push(row_id);
            for mod_id in &item.mod_ids {
                sqlx::query("INSERT INTO character_apparel_mods (character_apparel_id, mod_id) VALUES (?1, ?2)")
                    .bind(row_id)
                    .bind(*mod_id)
                    .execute(&mut *tx)
                    .await?;
            }
            if let Some(l) = item.legendary_id {
                sqlx::query("INSERT INTO character_armor_legendary (character_apparel_id, legendary_id) VALUES (?1, ?2)")
                    .bind(row_id)
                    .bind(l)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        // pieces onto their frames, now every row has its id
        for (i, item) in record.apparel.iter().enumerate() {
            if let Some(frame) = item.on_frame.and_then(|f| apparel_rows.get(f)) {
                sqlx::query("UPDATE character_apparel SET frame_id = ?1 WHERE id = ?2")
                    .bind(*frame)
                    .bind(apparel_rows[i])
                    .execute(&mut *tx)
                    .await?;
            }
        }
        for item in &record.modules {
            sqlx::query("INSERT INTO character_robot_modules (module_id, character_id, equipped) VALUES (?1, ?2, ?3)")
                .bind(item.module_id)
                .bind(id)
                .bind(item.equipped as i64)
                .execute(&mut *tx)
                .await?;
        }
        for (table, column, items) in [
            ("character_consumables", "consumable_id", &record.consumables),
            ("character_gear", "gear_id", &record.gear),
            ("character_ammo", "ammo_id", &record.ammo),
        ] {
            for (item_id, quantity) in items {
                sqlx::query(&format!(
                    "INSERT INTO {table} ({column}, quantity, character_id) VALUES (?1, ?2, ?3)"
                ))
                .bind(*item_id)
                .bind(*quantity as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
        }
        for (kind, items) in [(ModKind::Weapon, &record.weapon_mods), (ModKind::Apparel, &record.apparel_mods)] {
            let (table, column) = kind.carried_table();
            for m in items.iter().filter(|m| m.quantity > 0) {
                sqlx::query(&format!(
                    "INSERT INTO {table} (character_id, mod_id, {column}, quantity) VALUES (?1, ?2, ?3, ?4)"
                ))
                .bind(id)
                .bind(m.mod_id)
                .bind(m.for_id)
                .bind(m.quantity as i64)
                .execute(&mut *tx)
                .await?;
            }
        }
        for c in &record.addictions {
            sqlx::query("INSERT INTO character_addictions (character_id, consumable_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*c)
                .execute(&mut *tx)
                .await?;
        }
        for d in &record.diseases {
            sqlx::query("INSERT INTO character_diseases (character_id, disease_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*d)
                .execute(&mut *tx)
                .await?;
        }
        for recipe in &record.recipes {
            // a newer version may know recipes this one doesn't
            sqlx::query("INSERT OR IGNORE INTO character_recipes (character_id, recipe_id) SELECT ?1, id FROM recipes WHERE id = ?2")
                .bind(id)
                .bind(*recipe)
                .execute(&mut *tx)
                .await?;
        }
        for (perk, level) in &record.reading {
            sqlx::query("INSERT OR REPLACE INTO character_reading (character_id, perk_id, level) SELECT ?1, id, ?3 FROM perks WHERE id = ?2")
                .bind(id)
                .bind(*perk)
                .bind(i64::from(*level))
                .execute(&mut *tx)
                .await?;
        }
        if let Some(effects) = effects {
            sqlx::query("DELETE FROM character_effects WHERE character_id = ?1").bind(id).execute(&mut *tx).await?;
            for e in effects {
                sqlx::query(
                    "INSERT INTO character_effects (character_id, consumable_id, name, effects, duration) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .bind(id)
                .bind((e.consumable_id != 0).then_some(e.consumable_id))
                .bind(&e.name)
                .bind(serde_json::to_string(&e.effects).unwrap_or_else(|_| "[]".to_string()))
                .bind(&e.duration)
                .execute(&mut *tx)
                .await?;
            }
        }
        Self::save_materials(&mut tx, id, &record.materials).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Copies a character under a new id; returns the new id.
    pub async fn duplicate_character(&self, id: &str) -> Result<String, DbError> {
        let mut record = self.load_character(id).await?;
        record.id = new_id();
        record.name = if record.name.trim().is_empty() {
            "(copy)".to_string()
        } else {
            format!("{} (copy)", record.name.trim())
        };
        self.insert_character(&record).await?;
        Ok(record.id)
    }

    /// Deletes a character and everything it owns.
    pub async fn delete_character(&self, id: &str) -> Result<(), DbError> {
        // effects first, in case foreign keys are not enforced on this connection
        sqlx::query("DELETE FROM character_effects WHERE character_id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM characters WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// What a character has from sourcebooks a party doesn't use: their
    /// origin, background and perks, each with its book. Nothing for no
    /// party. (Things they carry can come from anywhere.)
    pub async fn outside_books(&self, record: &CharacterRecord, party_id: &str) -> Result<Vec<String>, DbError> {
        if party_id.is_empty() || party_id == crate::NIL_ID {
            return Ok(Vec::new());
        }
        let books = self.party_sourcebooks(party_id).await?;
        let names = self.load_sourcebooks().await?;
        let mut out = Vec::new();
        let mut check = |name: &str, book: i64| {
            if !books.contains(&book) {
                let book = names.iter().find(|b| b.id == book).map(|b| b.name.as_str()).unwrap_or("another book");
                out.push(format!("{name} ({book})"));
            }
        };
        if let Some(o) = self.load_origins().await?.iter().find(|o| o.id == record.origin_id) {
            check(&o.name, o.sourcebook_id);
        }
        if let Some(b) = self.load_backgrounds().await?.iter().find(|b| Some(b.id) == record.background_id) {
            check(&b.name, b.sourcebook_id);
        }
        for p in self.load_perks().await?.iter().filter(|p| record.perks.iter().any(|(id, _)| *id == p.id)) {
            check(&p.name, p.sourcebook_id);
        }
        Ok(out)
    }

    /// Moves a character to another player and party. Both must exist
    /// (the default "no player" and "no party" rows do).
    pub async fn set_character_owner(&self, id: &str, player_id: &str, party_id: &str) -> Result<(), DbError> {
        let done = sqlx::query("UPDATE characters SET player_id = ?1, party_id = ?2 WHERE id = ?3")
            .bind(player_id)
            .bind(party_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("character {id}")));
        }
        Ok(())
    }

    /// Writes one whole-number column of a character. Only the columns the
    /// sheet edits are allowed.
    async fn set_number(&self, id: &str, column: &'static str, value: i64) -> Result<(), DbError> {
        debug_assert!(matches!(column, "luck_points" | "current_health" | "xp" | "caps"));
        let done = sqlx::query(&format!("UPDATE characters SET {column} = ?1 WHERE id = ?2"))
            .bind(value)
            .bind(id)
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("character {id}")));
        }
        Ok(())
    }

    pub async fn set_luck_points(&self, id: &str, value: i64) -> Result<(), DbError> {
        self.set_number(id, "luck_points", value).await
    }

    pub async fn set_current_health(&self, id: &str, value: i64) -> Result<(), DbError> {
        self.set_number(id, "current_health", value).await
    }

    /// Their rads, and the current HP those leave them with.
    pub async fn set_rads(&self, id: &str, rads: i64, health: i64) -> Result<(), DbError> {
        let done = sqlx::query("UPDATE characters SET rad_points = ?1, current_health = ?2 WHERE id = ?3")
            .bind(rads.max(0))
            .bind(health.max(0))
            .bind(id)
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("character {id}")));
        }
        Ok(())
    }

    pub async fn set_xp(&self, id: &str, value: i64) -> Result<(), DbError> {
        self.set_number(id, "xp", value.max(0)).await
    }

    pub async fn set_caps(&self, id: &str, value: i64) -> Result<(), DbError> {
        self.set_number(id, "caps", value.max(0)).await
    }

    pub async fn set_notes(&self, id: &str, notes: &str) -> Result<(), DbError> {
        sqlx::query("UPDATE characters SET notes = ?1 WHERE id = ?2")
            .bind(notes)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Wears or takes off the `index`th apparel item (in the order the
    /// character loads them, which is the order they were added).
    pub async fn set_apparel_equipped(&self, id: &str, index: usize, equipped: bool) -> Result<(), DbError> {
        let done = sqlx::query(
            "UPDATE character_apparel SET equipped = ?1 WHERE id = \
             (SELECT id FROM character_apparel WHERE character_id = ?2 ORDER BY id LIMIT 1 OFFSET ?3)",
        )
        .bind(equipped as i64)
        .bind(id)
        .bind(index as i64)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("apparel {index} of {id}")));
        }
        Ok(())
    }

    pub async fn set_module_equipped(&self, id: &str, index: usize, equipped: bool) -> Result<(), DbError> {
        let done = sqlx::query(
            "UPDATE character_robot_modules SET equipped = ?1 WHERE id = \
             (SELECT id FROM character_robot_modules WHERE character_id = ?2 ORDER BY id LIMIT 1 OFFSET ?3)",
        )
        .bind(equipped as i64)
        .bind(id)
        .bind(index as i64)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("module {index} of {id}")));
        }
        Ok(())
    }

    /// Level up or down: writes the new skills and perks and the new level in
    /// one transaction, so a failure leaves the character as it was.
    pub async fn save_level_change(&self, step: &PerkStep, new_level: u32) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        Self::write_perk_step(&mut tx, step).await?;
        let done = sqlx::query("UPDATE characters SET level = ?1 WHERE id = ?2")
            .bind(new_level as i64)
            .bind(&step.character_id)
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("character {}", step.character_id)));
        }
        tx.commit().await?;
        Ok(())
    }

    // ------------------------------------------------------------- items

    /// Sets how many of a stackable item the character has (0 removes it).
    /// Any duplicate rows for the item are merged into one.
    pub async fn set_stack(&self, id: &str, kind: StackKind, item_id: i64, quantity: u32) -> Result<(), DbError> {
        let (table, column) = kind.table();
        let mut tx = self.pool.begin().await?;
        sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1 AND {column} = ?2"))
            .bind(id)
            .bind(item_id)
            .execute(&mut *tx)
            .await?;
        if quantity > 0 {
            sqlx::query(&format!("INSERT INTO {table} ({column}, quantity, character_id) VALUES (?1, ?2, ?3)"))
                .bind(item_id)
                .bind(quantity as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn add_apparel(&self, id: &str, apparel_id: i64) -> Result<(), DbError> {
        sqlx::query("INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary) VALUES (?1, ?2, 0, 0)")
            .bind(apparel_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Removes the `index`th apparel item (load order). Its mods go back
    /// into the inventory (made for that piece).
    pub async fn remove_apparel(&self, id: &str, index: usize) -> Result<(), DbError> {
        self.remove_moddable(ModKind::Apparel, id, index).await
    }

    pub async fn add_module(&self, id: &str, module_id: i64) -> Result<(), DbError> {
        sqlx::query("INSERT INTO character_robot_modules (module_id, character_id, equipped) VALUES (?1, ?2, 0)")
            .bind(module_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn remove_module(&self, id: &str, index: usize) -> Result<(), DbError> {
        self.remove_nth("character_robot_modules", id, index).await
    }

    /// Adds a weapon with no mods.
    pub async fn add_weapon(&self, id: &str, weapon_id: i64) -> Result<(), DbError> {
        sqlx::query("INSERT INTO character_weapons (weapon_id, character_id) VALUES (?1, ?2)")
            .bind(weapon_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Removes the `index`th weapon. Its mods go back into the inventory
    /// (made for that weapon), to sell or hand to someone else.
    pub async fn remove_weapon(&self, id: &str, index: usize) -> Result<(), DbError> {
        self.remove_moddable(ModKind::Weapon, id, index).await
    }

    async fn remove_moddable(&self, kind: ModKind, id: &str, index: usize) -> Result<(), DbError> {
        let t = kind.tables();
        let mut tx = self.pool.begin().await?;
        let (row_id, item_id) = Self::owned_row(&mut tx, kind, id, index).await?;
        let mods = sqlx::query(&format!("SELECT mod_id FROM {} WHERE {} = ?1 ORDER BY id", t.attached, t.attached_owner))
            .bind(row_id)
            .fetch_all(&mut *tx)
            .await?;
        for m in &mods {
            Self::carry_mod(&mut tx, kind, id, int(m, "mod_id")?, Some(item_id)).await?;
        }
        sqlx::query(&format!("DELETE FROM {} WHERE {} = ?1", t.attached, t.attached_owner))
            .bind(row_id)
            .execute(&mut *tx)
            .await?;
        if kind == ModKind::Apparel {
            // pieces on a frame that goes stay in the inventory, off it
            sqlx::query("UPDATE character_apparel SET frame_id = NULL WHERE frame_id = ?1")
                .bind(row_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM character_armor_legendary WHERE character_apparel_id = ?1")
                .bind(row_id)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("DELETE FROM character_weapon_legendary WHERE character_weapon_id = ?1")
                .bind(row_id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(&format!("DELETE FROM {} WHERE id = ?1", t.owned))
            .bind(row_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn remove_nth(&self, table: &'static str, id: &str, index: usize) -> Result<(), DbError> {
        debug_assert!(matches!(table, "character_apparel" | "character_robot_modules" | "character_weapons"));
        let done = sqlx::query(&format!(
            "DELETE FROM {table} WHERE id = \
             (SELECT id FROM {table} WHERE character_id = ?1 ORDER BY id LIMIT 1 OFFSET ?2)"
        ))
        .bind(id)
        .bind(index as i64)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("{table} item {index} of {id}")));
        }
        Ok(())
    }

    // -------------------------------------------------------------- mods

    /// Sets how many of a carried mod (picked for `for_id`) the character
    /// has; 0 removes it. Duplicate rows for the same mod and item merge.
    pub async fn set_carried_mod(
        &self,
        id: &str,
        kind: ModKind,
        mod_id: i64,
        for_id: Option<i64>,
        quantity: u32,
    ) -> Result<(), DbError> {
        let (table, column) = kind.carried_table();
        let mut tx = self.pool.begin().await?;
        sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1 AND mod_id = ?2 AND {column} IS ?3"))
            .bind(id)
            .bind(mod_id)
            .bind(for_id)
            .execute(&mut *tx)
            .await?;
        if quantity > 0 {
            sqlx::query(&format!(
                "INSERT INTO {table} (character_id, mod_id, {column}, quantity) VALUES (?1, ?2, ?3, ?4)"
            ))
            .bind(id)
            .bind(mod_id)
            .bind(for_id)
            .bind(quantity as i64)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// One more of a carried mod, inside a transaction.
    pub(crate) async fn carry_mod(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        kind: ModKind,
        id: &str,
        mod_id: i64,
        for_id: Option<i64>,
    ) -> Result<(), DbError> {
        let (table, column) = kind.carried_table();
        let done = sqlx::query(&format!(
            "UPDATE {table} SET quantity = quantity + 1 \
             WHERE id = (SELECT id FROM {table} \
                         WHERE character_id = ?1 AND mod_id = ?2 AND {column} IS ?3 ORDER BY id LIMIT 1)"
        ))
        .bind(id)
        .bind(mod_id)
        .bind(for_id)
        .execute(&mut **tx)
        .await?;
        if done.rows_affected() == 0 {
            sqlx::query(&format!(
                "INSERT INTO {table} (character_id, mod_id, {column}, quantity) VALUES (?1, ?2, ?3, 1)"
            ))
            .bind(id)
            .bind(mod_id)
            .bind(for_id)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    /// The owned row id and item id of the character's `index`th weapon or
    /// piece of apparel.
    async fn owned_row(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        kind: ModKind,
        id: &str,
        index: usize,
    ) -> Result<(i64, i64), DbError> {
        let t = kind.tables();
        let row = sqlx::query(&format!(
            "SELECT id, {} AS item FROM {} WHERE character_id = ?1 ORDER BY id LIMIT 1 OFFSET ?2",
            t.owned_item, t.owned
        ))
        .bind(id)
        .bind(index as i64)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| DbError::NotFound(format!("{} {index} of {id}", t.owned)))?;
        Ok((int(&row, "id")?, int(&row, "item")?))
    }

    /// Puts a carried mod on the `index`th weapon. Whatever was in the same
    /// slot comes off and goes back into the inventory. One transaction.
    pub async fn attach_weapon_mod(
        &self,
        id: &str,
        index: usize,
        mod_id: i64,
        carried_for: Option<i64>,
    ) -> Result<(), DbError> {
        self.attach_mod(ModKind::Weapon, id, index, mod_id, carried_for).await
    }

    /// Takes a mod off the `index`th weapon and puts it in the inventory.
    pub async fn detach_weapon_mod(&self, id: &str, index: usize, mod_id: i64) -> Result<(), DbError> {
        self.detach_mod(ModKind::Weapon, id, index, mod_id).await
    }

    /// Puts a carried mod on the `index`th weapon or piece of apparel (load
    /// order). A mod only goes on the item it was made for; whatever was in
    /// the same slot comes off into the inventory. One transaction.
    pub async fn attach_mod(
        &self,
        kind: ModKind,
        id: &str,
        index: usize,
        mod_id: i64,
        carried_for: Option<i64>,
    ) -> Result<(), DbError> {
        let t = kind.tables();
        let (carried, carried_column) = kind.carried_table();
        let mut tx = self.pool.begin().await?;
        let (row_id, item_id) = Self::owned_row(&mut tx, kind, id, index).await?;
        if carried_for.is_some_and(|f| f != item_id) {
            return Err(DbError::NotFound(format!("mod {mod_id} made for item {item_id}")));
        }
        // take one from the inventory
        let done = sqlx::query(&format!(
            "UPDATE {carried} SET quantity = quantity - 1 \
             WHERE id = (SELECT id FROM {carried} \
                         WHERE character_id = ?1 AND mod_id = ?2 AND {carried_column} IS ?3 AND quantity > 0 \
                         ORDER BY id LIMIT 1)"
        ))
        .bind(id)
        .bind(mod_id)
        .bind(carried_for)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("carried mod {mod_id}")));
        }
        sqlx::query(&format!("DELETE FROM {carried} WHERE character_id = ?1 AND quantity <= 0"))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        // the mod already in that slot comes off
        let replaced = sqlx::query(&format!(
            "SELECT x.id AS id, x.mod_id AS mod_id FROM {attached} x \
             JOIN {mods} m ON m.id = x.mod_id \
             WHERE x.{owner} = ?1 AND m.slot IS (SELECT slot FROM {mods} WHERE id = ?2)",
            attached = t.attached,
            mods = t.mods,
            owner = t.attached_owner,
        ))
        .bind(row_id)
        .bind(mod_id)
        .fetch_all(&mut *tx)
        .await?;
        for r in &replaced {
            sqlx::query(&format!("DELETE FROM {} WHERE id = ?1", t.attached))
                .bind(int(r, "id")?)
                .execute(&mut *tx)
                .await?;
            Self::carry_mod(&mut tx, kind, id, int(r, "mod_id")?, Some(item_id)).await?;
        }
        sqlx::query(&format!("INSERT INTO {} ({}, mod_id) VALUES (?1, ?2)", t.attached, t.attached_owner))
            .bind(row_id)
            .bind(mod_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes a mod off the `index`th weapon or piece of apparel and puts it
    /// in the inventory (made for that item).
    pub async fn detach_mod(&self, kind: ModKind, id: &str, index: usize, mod_id: i64) -> Result<(), DbError> {
        let t = kind.tables();
        let mut tx = self.pool.begin().await?;
        let (row_id, item_id) = Self::owned_row(&mut tx, kind, id, index).await?;
        let done = sqlx::query(&format!(
            "DELETE FROM {attached} WHERE id = \
             (SELECT id FROM {attached} WHERE {owner} = ?1 AND mod_id = ?2 LIMIT 1)",
            attached = t.attached,
            owner = t.attached_owner,
        ))
        .bind(row_id)
        .bind(mod_id)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("mod {mod_id} on {} {index}", t.owned)));
        }
        Self::carry_mod(&mut tx, kind, id, mod_id, Some(item_id)).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Attaches or detaches a mod on the `index`th piece of apparel; returns
    /// the piece's index afterwards (apparel mods bring nothing with them).
    pub async fn change_apparel_mod(&self, id: &str, index: usize, change: ModChange) -> Result<usize, DbError> {
        match change {
            ModChange::Attach { mod_id, for_id } => self.attach_mod(ModKind::Apparel, id, index, mod_id, for_id).await?,
            ModChange::Detach(mod_id) => self.detach_mod(ModKind::Apparel, id, index, mod_id).await?,
        }
        Ok(index)
    }

    /// Attaches or detaches a mod on the `index`th weapon along with what
    /// follows from it, and returns the weapon's index afterwards:
    /// - whatever sat in the slot comes off into the inventory (attach);
    /// - mods in a slot that is now closed (a muzzle whose bracketed barrel
    ///   came off) come off into the inventory too;
    /// - a mod that brings a weapon (a bayonet) adds it, and the weapon goes
    ///   again when that mod comes off (the plainest copy; its own mods go to
    ///   the inventory). Removing a weapon before this one moves its index.
    pub async fn change_weapon_mod(
        &self,
        id: &str,
        index: usize,
        change: ModChange,
        details: &crate::ItemDetails,
    ) -> Result<usize, DbError> {
        let mut index = index;
        let record = self.load_character(id).await?;
        let weapon = record
            .weapons
            .get(index)
            .ok_or_else(|| DbError::NotFound(format!("weapon {index} of {id}")))?;
        let weapon_id = weapon.weapon_id;
        let slot_of = |m: i64| details.mods.get(&m).and_then(|d| d.slot);
        let mut off: Vec<i64> = Vec::new();
        let mut on: Option<i64> = None;
        match change {
            ModChange::Attach { mod_id, for_id } => {
                let slot = slot_of(mod_id);
                off.extend(weapon.mod_ids.iter().copied().filter(|m| slot.is_some() && slot_of(*m) == slot));
                self.attach_weapon_mod(id, index, mod_id, for_id).await?;
                on = Some(mod_id);
            }
            ModChange::Detach(mod_id) => {
                self.detach_weapon_mod(id, index, mod_id).await?;
                off.push(mod_id);
            }
        }
        // mods left in a slot that just closed
        let now = self.load_character(id).await?;
        let attached = now.weapons.get(index).map(|w| w.mod_ids.clone()).unwrap_or_default();
        let slots: &[fallout_core::SlotOptions] =
            details.weapon_mod_slots.get(&weapon_id).map(Vec::as_slice).unwrap_or(&[]);
        let closed = fallout_core::closed_slots(
            slots,
            &attached,
            |m| details.mods.get(&m).map(|d| d.effects.as_slice()).unwrap_or(&[]),
            |s| details.weapon_slot_names.get(&s).cloned(),
        );
        for m in attached.iter().copied().filter(|m| slot_of(*m).is_some_and(|s| closed.contains(&s))) {
            self.detach_weapon_mod(id, index, m).await?;
            off.push(m);
        }
        // weapons the mods bring along
        let added_by = |m: i64| {
            let name = fallout_core::weapon_added_by(&details.mods.get(&m)?.effects)?;
            details
                .weapons
                .values()
                .filter(|w| w.name.eq_ignore_ascii_case(name.trim()))
                .map(|w| w.id)
                .min()
        };
        for m in off {
            let Some(extra) = added_by(m) else {
                continue;
            };
            let now = self.load_character(id).await?;
            let pick = now
                .weapons
                .iter()
                .enumerate()
                .rev()
                .filter(|(i, w)| w.weapon_id == extra && *i != index)
                .min_by_key(|(_, w)| w.mod_ids.len())
                .map(|(i, _)| i);
            if let Some(i) = pick {
                self.remove_weapon(id, i).await?;
                if i < index {
                    index -= 1;
                }
            }
        }
        if let Some(extra) = on.and_then(added_by) {
            self.add_weapon(id, extra).await?;
        }
        Ok(index)
    }

    // -------------------------------------------------------- power armor

    /// Puts the `piece`th apparel item on the `frame`th (both load order).
    /// A piece already in that location on the frame comes off; the piece
    /// is no longer worn on its own.
    pub async fn attach_to_frame(&self, id: &str, piece: usize, frame: usize, replacing: Option<usize>) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (piece_row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, piece).await?;
        let (frame_row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, frame).await?;
        if let Some(old) = replacing {
            let (old_row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, old).await?;
            sqlx::query("UPDATE character_apparel SET frame_id = NULL WHERE id = ?1 AND frame_id = ?2")
                .bind(old_row)
                .bind(frame_row)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE character_apparel SET frame_id = ?1, equipped = 0 WHERE id = ?2")
            .bind(frame_row)
            .bind(piece_row)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes the `piece`th apparel item off its frame.
    pub async fn detach_from_frame(&self, id: &str, piece: usize) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (piece_row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, piece).await?;
        sqlx::query("UPDATE character_apparel SET frame_id = NULL WHERE id = ?1")
            .bind(piece_row)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Gets in (or out of) the `frame`th apparel item. Getting in one frame
    /// gets out of any other.
    pub async fn set_in_frame(&self, id: &str, frame: usize, inside: bool) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (frame_row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, frame).await?;
        if inside {
            sqlx::query(
                "UPDATE character_apparel SET equipped = 0 WHERE character_id = ?1 AND id != ?2 \
                 AND apparel_id IN (SELECT id FROM apparel WHERE is_frame = 1)",
            )
            .bind(id)
            .bind(frame_row)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE character_apparel SET equipped = ?1 WHERE id = ?2")
            .bind(inside as i64)
            .bind(frame_row)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Loads the `index`th weapon with a kind of ammunition; `None` for its
    /// usual kind.
    pub async fn set_weapon_ammo(&self, id: &str, index: usize, ammo: Option<i64>) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (row, _) = Self::owned_row(&mut tx, ModKind::Weapon, id, index).await?;
        sqlx::query("UPDATE character_weapons SET ammo_id = ?1 WHERE id = ?2").bind(ammo).bind(row).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// What a kind of ammunition does, for the player's own (Custom) kinds.
    pub async fn set_ammo_effects(&self, ammo: i64, effects: &[String]) -> Result<(), DbError> {
        let text = serde_json::to_string(effects).map_err(|e| DbError::Invalid(e.to_string()))?;
        let done = sqlx::query("UPDATE ammo SET effects = ?1 WHERE id = ?2 AND sourcebook_id = 2").bind(text).bind(ammo).execute(&self.pool).await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("only custom ammunition can be changed".into()));
        }
        Ok(())
    }

    /// Sets the damage the `index`th piece of apparel has taken.
    pub async fn set_apparel_damage(&self, id: &str, index: usize, lost: i64) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        let (row, _) = Self::owned_row(&mut tx, ModKind::Apparel, id, index).await?;
        sqlx::query("UPDATE character_apparel SET health_lost = ?1 WHERE id = ?2")
            .bind(lost.max(0))
            .bind(row)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    // ---------------------------------------------------------- legendary

    /// Sets (or clears) the one legendary effect on the `index`th weapon or
    /// piece of apparel.
    pub async fn set_legendary(&self, kind: ModKind, id: &str, index: usize, legendary: Option<i64>) -> Result<(), DbError> {
        let (table, owner) = match kind {
            ModKind::Weapon => ("character_weapon_legendary", "character_weapon_id"),
            ModKind::Apparel => ("character_armor_legendary", "character_apparel_id"),
        };
        let mut tx = self.pool.begin().await?;
        let (row_id, _) = Self::owned_row(&mut tx, kind, id, index).await?;
        sqlx::query(&format!("DELETE FROM {table} WHERE {owner} = ?1"))
            .bind(row_id)
            .execute(&mut *tx)
            .await?;
        if let Some(l) = legendary {
            sqlx::query(&format!("INSERT INTO {table} ({owner}, legendary_id) VALUES (?1, ?2)"))
                .bind(row_id)
                .bind(l)
                .execute(&mut *tx)
                .await?;
        }
        if kind == ModKind::Apparel {
            sqlx::query("UPDATE character_apparel SET legendary = ?1 WHERE id = ?2")
                .bind(legendary.is_some() as i64)
                .bind(row_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Flags (or unflags) a perk for a character.
    pub async fn set_flagged(&self, id: &str, perk_id: i64, on: bool) -> Result<(), DbError> {
        sqlx::query("DELETE FROM flagged_perks WHERE character_id = ?1 AND perk_id = ?2")
            .bind(id)
            .bind(perk_id)
            .execute(&self.pool)
            .await?;
        if on {
            sqlx::query("INSERT INTO flagged_perks (character_id, perk_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(perk_id)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    /// They read what teaches this perk, at this level; `None` when they didn't.
    pub async fn set_read(&self, id: &str, perk_id: i64, level: Option<u32>) -> Result<(), DbError> {
        match level {
            Some(level) => {
                sqlx::query("INSERT OR REPLACE INTO character_reading (character_id, perk_id, level) VALUES (?1, ?2, ?3)")
                    .bind(id)
                    .bind(perk_id)
                    .bind(i64::from(level))
                    .execute(&self.pool)
                    .await?
            }
            None => {
                sqlx::query("DELETE FROM character_reading WHERE character_id = ?1 AND perk_id = ?2").bind(id).bind(perk_id).execute(&self.pool).await?
            }
        };
        Ok(())
    }

    /// Saves hunger, thirst, sleep, exposure and their Fatigue.
    pub async fn set_needs(&self, id: &str, needs: &fallout_core::Needs) -> Result<(), DbError> {
        let sets: Vec<String> = NEED_COLUMNS.iter().enumerate().map(|(i, c)| format!("{c} = ?{}", i + 1)).collect();
        let sql = format!("UPDATE characters SET {} WHERE id = ?{}", sets.join(", "), NEED_COLUMNS.len() + 1);
        let mut query = sqlx::query(&sql);
        for v in need_values(needs) {
            query = query.bind(v);
        }
        let done = query.bind(id).execute(&self.pool).await?;
        if done.rows_affected() == 0 {
            return Err(DbError::NotFound(format!("character {id}")));
        }
        Ok(())
    }

    /// Replaces the list of custom items.
    pub async fn set_misc(&self, id: &str, misc: &[String]) -> Result<(), DbError> {
        let text = serde_json::to_string(misc).unwrap_or_else(|_| "[]".to_string());
        sqlx::query("UPDATE characters SET misc = ?1 WHERE id = ?2")
            .bind(text)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// The stackable kinds of item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackKind {
    Consumable,
    Gear,
    Ammo,
}

impl StackKind {
    pub(crate) fn table(self) -> (&'static str, &'static str) {
        match self {
            StackKind::Consumable => ("character_consumables", "consumable_id"),
            StackKind::Gear => ("character_gear", "gear_id"),
            StackKind::Ammo => ("character_ammo", "ammo_id"),
        }
    }
}

/// A change made in the mods window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModChange {
    /// Put on a carried mod (the stack made for `for_id`).
    Attach { mod_id: i64, for_id: Option<i64> },
    /// Take a mod off into the inventory.
    Detach(i64),
}

/// Weapon mods or apparel mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    Weapon,
    Apparel,
}

/// The tables behind one kind of moddable item.
struct ModTables {
    /// character_weapons / character_apparel, and its item column
    owned: &'static str,
    owned_item: &'static str,
    /// character_weapon_mods / character_apparel_mods, and its owner column
    attached: &'static str,
    attached_owner: &'static str,
    /// weapon_mods / apparel_mods
    mods: &'static str,
}

impl ModKind {
    fn tables(self) -> ModTables {
        match self {
            ModKind::Weapon => ModTables {
                owned: "character_weapons",
                owned_item: "weapon_id",
                attached: "character_weapon_mods",
                attached_owner: "character_weapon_id",
                mods: "weapon_mods",
            },
            ModKind::Apparel => ModTables {
                owned: "character_apparel",
                owned_item: "apparel_id",
                attached: "character_apparel_mods",
                attached_owner: "character_apparel_id",
                mods: "apparel_mods",
            },
        }
    }

    /// The carried-mods table and its "picked for" column.
    fn carried_table(self) -> (&'static str, &'static str) {
        match self {
            ModKind::Weapon => ("character_carried_weapon_mods", "weapon_id"),
            ModKind::Apparel => ("character_carried_apparel_mods", "apparel_id"),
        }
    }
}
