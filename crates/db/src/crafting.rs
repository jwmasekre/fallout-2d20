//! Recipes, and crafting with them (3.5.0): ingredients out and the result in,
//! in one transaction.

use std::collections::HashMap;

use fallout_core::crafting::{ammosmith, take_misc, Ingredient, Need, Recipe, Station};
use fallout_core::junk::{Known, Material};
use fallout_core::Skill;
use sqlx::Row;

use crate::materials::First;
use crate::records::StackKind;
use crate::{Db, DbError, Gift};

fn stack(kind: StackKind, item: i64) -> (&'static str, &'static str, i64) {
    let (table, column) = kind.table();
    (table, column, item)
}

impl Db {
    /// Every recipe, in the books' order, then one for each kind of
    /// ammunition the Ammosmith perk can make.
    pub async fn load_recipes(&self) -> Result<Vec<Recipe>, DbError> {
        let mut perks: HashMap<i64, Vec<(i64, u32)>> = HashMap::new();
        for r in &sqlx::query("SELECT recipe_id, perk_id, rank FROM recipe_perks ORDER BY rowid").fetch_all(&self.pool).await? {
            perks.entry(r.try_get("recipe_id")?).or_default().push((r.try_get("perk_id")?, r.try_get("rank")?));
        }
        let mut needs: HashMap<i64, Vec<Ingredient>> = HashMap::new();
        for r in &sqlx::query("SELECT recipe_id, kind, item_id, label, quantity FROM recipe_ingredients ORDER BY id")
            .fetch_all(&self.pool)
            .await?
        {
            let kind: String = r.try_get("kind")?;
            let item = r.try_get::<Option<i64>, _>("item_id")?.unwrap_or(0);
            let need = match kind.as_str() {
                "common" => Need::Material(0),
                "uncommon" => Need::Material(1),
                "rare" => Need::Material(2),
                "consumables" => Need::Consumable(item),
                "ammo" => Need::Ammo(item),
                _ => Need::Named(r.try_get("label")?),
            };
            needs.entry(r.try_get("recipe_id")?).or_default().push(Ingredient { need, quantity: r.try_get("quantity")? });
        }
        let mut named: HashMap<i64, Known> = HashMap::new();
        for r in &sqlx::query("SELECT recipe_id, material, quantity FROM recipe_materials").fetch_all(&self.pool).await? {
            // a typing mistake in the table shouldn't cost anyone their recipes
            if let Some(m) = Material::named(&r.try_get::<String, _>("material")?) {
                named.entry(r.try_get("recipe_id")?).or_default().insert(m, r.try_get("quantity")?);
            }
        }
        let mut out = Vec::new();
        for r in &sqlx::query("SELECT * FROM recipes ORDER BY id").fetch_all(&self.pool).await? {
            let id: i64 = r.try_get("id")?;
            let station: String = r.try_get("station")?;
            let skill: i64 = r.try_get("skill_id")?;
            let book: Option<i64> = r.try_get("sourcebook_id")?;
            let page: Option<i64> = r.try_get("page")?;
            out.push(Recipe {
                id,
                name: r.try_get("name")?,
                station: Station::from_key(&station).ok_or_else(|| DbError::Invalid(format!("recipe {id}: station {station}")))?,
                category: r.try_get("category")?,
                kind: r.try_get("kind")?,
                item: r.try_get("item_id")?,
                complexity: r.try_get("complexity")?,
                skill: Skill::from_id(skill).ok_or_else(|| DbError::Invalid(format!("recipe {id}: skill {skill}")))?,
                rarity: r.try_get("rarity")?,
                taught: r.try_get::<i64, _>("taught")? != 0,
                fits: r.try_get("fits")?,
                perks: perks.remove(&id).unwrap_or_default(),
                ingredients: needs.remove(&id).unwrap_or_default(),
                specific: named.remove(&id).unwrap_or_default(),
                source: book.zip(page),
                note: r.try_get("note")?,
            });
        }
        // thrown weapons are ammunition here too, and syringes have recipes
        for r in &sqlx::query(
            "SELECT id, name, COALESCE(rarity, 0) AS rarity FROM ammo a \
             WHERE NOT EXISTS (SELECT 1 FROM weapons w WHERE w.ammo = a.id AND w.name = a.name) \
             AND NOT EXISTS (SELECT 1 FROM recipes x WHERE x.kind = 'ammo' AND x.item_id = a.id) \
             ORDER BY rarity, name COLLATE NOCASE",
        )
        .fetch_all(&self.pool)
        .await?
        {
            let name: String = r.try_get("name")?;
            let id: i64 = r.try_get("id")?;
            if let Some(mut made) = ammosmith(id, name.trim(), r.try_get::<i64, _>("rarity")?.max(0) as u32) {
                made.specific = named.remove(&made.id).unwrap_or_default();
                out.push(made);
            }
        }
        Ok(out)
    }

    /// Marks a rare recipe as found, or not.
    pub async fn set_recipe_found(&self, character: &str, recipe: i64, found: bool) -> Result<(), DbError> {
        let sql = if found {
            "INSERT OR IGNORE INTO character_recipes (character_id, recipe_id) VALUES (?1, ?2)"
        } else {
            "DELETE FROM character_recipes WHERE character_id = ?1 AND recipe_id = ?2"
        };
        sqlx::query(sql).bind(character).bind(recipe).execute(&self.pool).await?;
        Ok(())
    }

    /// Takes the ingredients and adds what was made, all or nothing.
    pub async fn craft(&self, id: &str, spend: &[Ingredient], gifts: &[Gift]) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        for i in spend {
            let (table, column, item) = match &i.need {
                Need::Material(slot) => {
                    Self::take_junk(&mut tx, id, *slot, i.quantity, First::Known).await?;
                    continue;
                }
                Need::Specific(m) => {
                    Self::change_material(&mut tx, id, *m, -i64::from(i.quantity)).await?;
                    continue;
                }
                Need::Named(name) => {
                    let misc: Option<Option<String>> =
                        sqlx::query_scalar("SELECT misc FROM characters WHERE id = ?1").bind(id).fetch_optional(&mut *tx).await?;
                    let misc: Vec<String> = serde_json::from_str(&misc.flatten().unwrap_or_default()).unwrap_or_default();
                    let left = take_misc(&misc, name, i.quantity).ok_or_else(|| DbError::Invalid(format!("not enough {name}")))?;
                    sqlx::query("UPDATE characters SET misc = ?1 WHERE id = ?2")
                        .bind(serde_json::to_string(&left).unwrap_or_else(|_| "[]".into()))
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                    continue;
                }
                Need::Consumable(item) => stack(StackKind::Consumable, *item),
                Need::Ammo(item) => stack(StackKind::Ammo, *item),
                Need::Gear(item) => stack(StackKind::Gear, *item),
            };
            Self::take_stack(&mut tx, id, table, column, item, i.quantity, "ingredients").await?;
        }
        Self::give_in(&mut tx, id, gifts).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes this many of a stacked item. `what` names it when there isn't
    /// enough.
    pub(crate) async fn take_stack(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        id: &str,
        table: &str,
        column: &str,
        item: i64,
        n: u32,
        what: &str,
    ) -> Result<(), DbError> {
        let have: Option<i64> =
            sqlx::query_scalar(&format!("SELECT SUM(quantity) FROM {table} WHERE character_id = ?1 AND {column} = ?2"))
                .bind(id)
                .bind(item)
                .fetch_one(&mut **tx)
                .await?;
        let left = have.unwrap_or(0) - i64::from(n);
        if left < 0 {
            return Err(DbError::Invalid(format!("not enough {what}")));
        }
        // several rows for one item become one
        let keep: Option<i64> =
            sqlx::query_scalar(&format!("SELECT MIN(id) FROM {table} WHERE character_id = ?1 AND {column} = ?2"))
                .bind(id)
                .bind(item)
                .fetch_one(&mut **tx)
                .await?;
        sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1 AND {column} = ?2 AND (id <> ?3 OR ?4 = 0)"))
            .bind(id)
            .bind(item)
            .bind(keep)
            .bind(left)
            .execute(&mut **tx)
            .await?;
        sqlx::query(&format!("UPDATE {table} SET quantity = ?1 WHERE id = ?2")).bind(left).bind(keep).execute(&mut **tx).await?;
        Ok(())
    }
}
