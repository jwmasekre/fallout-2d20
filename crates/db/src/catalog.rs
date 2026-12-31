//! Reference data and the first character-creation writes: players, parties,
//! sourcebooks, origins, traits.

use std::collections::HashMap;

use fallout_core::attribute::{Attribute, Special};
use fallout_core::equipment::{ApparelKind, ApparelPiece};
use fallout_core::facts::Limb;
use fallout_core::inventory::Inventory;
use fallout_core::loot::{LootRow, LootTable, LootTables};
use fallout_core::perks::parse_string_list;
use fallout_core::origin_traits::OriginTraitRow;
use fallout_core::skill_plan::SkilledChoice;
use fallout_core::skills::{Skill, SkillSet, TagSource};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::{Db, DbError};

/// The id of the default "no player" and "no party" rows.
pub const NIL_ID: &str = "00000000-0000-0000-0000-000000000000";

/// A fresh time-ordered id (UUID v7, like the ones already in the database).
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcebookRow {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginRow {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub can_ghoul: bool,
    pub sourcebook_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitRow {
    pub id: i64,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRow {
    pub id: String,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyRow {
    pub id: String,
    pub name: String,
    /// Sourcebooks the party may use.
    pub sourcebook_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialRow {
    pub id: i64,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRow {
    pub id: i64,
    pub name: String,
    /// The governing attribute's id (`special.id`).
    pub special_id: i64,
    pub examples: String,
    pub description: String,
}

/// What the skill page of character creation saves.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillStep {
    pub character_id: String,
    /// Ranks bought with points (no tag bonus).
    pub ranks: SkillSet,
    pub tags: Vec<(Skill, TagSource)>,
}

/// What the perk page of character creation saves. Perks reach back into
/// SPECIAL (Intense Training) and the skills (Tag!, Skilled), so this writes
/// all of it in one transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct PerkStep {
    pub character_id: String,
    /// Final SPECIAL including Intense Training.
    pub special: Special,
    pub gifted: Vec<Attribute>,
    /// One entry per rank of Intense Training.
    pub trained: Vec<Attribute>,
    pub ranks: SkillSet,
    pub tags: Vec<(Skill, TagSource)>,
    pub skilled: Vec<SkilledChoice>,
    /// (perk id, ranks taken)
    pub perks: Vec<(i64, u32)>,
    pub flagged: Vec<i64>,
    /// (perk id, chosen option) for the either/or perks.
    pub choices: Vec<(i64, String)>,
}

impl PerkStep {
    /// Those parts of a character. An unfinished one doesn't have them all.
    pub fn of(r: &fallout_core::CharacterRecord) -> Result<PerkStep, DbError> {
        let (Some(special), Some(ranks)) = (r.special, r.skill_ranks) else {
            return Err(DbError::Invalid("this character has no skills or SPECIAL saved".into()));
        };
        Ok(PerkStep {
            character_id: r.id.clone(),
            special,
            gifted: r.gifted.clone(),
            trained: r.trained.clone(),
            ranks,
            tags: r.tags.clone(),
            skilled: r.skilled.clone(),
            perks: r.perks.clone(),
            flagged: r.flagged.clone(),
            choices: r.perk_choices.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundRow {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub origin_id: i64,
    /// Only offered to characters with this trait (the Three Families packs).
    pub trait_id: Option<i64>,
    pub caps: u32,
    pub misc: Vec<String>,
    /// How many rolls the background gets on each table.
    pub trinket: u32,
    pub food: u32,
    pub forage: u32,
    pub beverage: u32,
    pub chem: u32,
    pub ammo: u32,
    pub aid: u32,
    pub odd: u32,
    pub outcast: u32,
    pub junk: u32,
    pub sourcebook_id: i64,
}

/// What comes with a background besides the either/or item rows.
#[derive(Debug, Clone, Default)]
pub struct BackgroundExtras {
    /// `background_weapons.id` -> mod id
    pub weapon_mods: HashMap<i64, i64>,
    /// `background_weapons.id` -> (ammo id, quantity expression)
    pub weapon_ammo: HashMap<i64, Vec<(i64, String)>>,
    pub gear: Vec<i64>,
}

/// Names of the item tables, to show what was found or chosen.
#[derive(Debug, Clone, Default)]
pub struct ItemNames {
    pub weapons: HashMap<i64, String>,
    pub apparel: HashMap<i64, String>,
    pub consumables: HashMap<i64, String>,
    pub gear: HashMap<i64, String>,
    pub robot_modules: HashMap<i64, String>,
    pub ammo: HashMap<i64, String>,
    pub weapon_mods: HashMap<i64, String>,
}

/// What the background page of character creation saves.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundStep {
    pub character_id: String,
    pub background_id: i64,
    pub inventory: Inventory,
}

/// A weapon as the review page shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeaponDetail {
    pub id: i64,
    pub name: String,
    /// The skill used (`skills.id`).
    pub skill_id: i64,
    pub damage: String,
    pub damage_type: String,
    pub rate: i64,
    pub range: String,
    pub weight: i64,
    pub ammo_id: Option<i64>,
    /// (damage effect, value)
    pub effects: Vec<(String, Option<i64>)>,
    /// (quality, value)
    pub qualities: Vec<(String, Option<i64>)>,
    /// Rules text the weapon carries (unique weapons' specials).
    pub special: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModDetail {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub effects: Vec<String>,
    pub weight: i64,
    /// `weapon_slots.id`
    pub slot: Option<i64>,
}

/// An apparel mod, for the mods windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApparelModDetail {
    pub id: i64,
    pub name: String,
    /// `apparel_slots.id`
    pub slot: Option<i64>,
    pub weight: i64,
    pub phys_dr: i64,
    pub enrg_dr: i64,
    pub rads_dr: i64,
    /// Extra health points (power armor).
    pub health: i64,
    pub effects: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AmmoDetail {
    pub name: String,
    /// What it changes about the weapon, as mod effects.
    pub effects: Vec<String>,
    /// One of the player's own.
    pub custom: bool,
    /// A thrown weapon that is its own ammunition.
    pub thrown: bool,
}

/// What a weapon can be loaded with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponAmmo {
    pub usual: i64,
    /// The usual kind, then its variants by name.
    pub fits: Vec<i64>,
    pub loaded: i64,
}

/// Detail rows for the review page.
#[derive(Debug, Clone, Default)]
pub struct ItemDetails {
    pub apparel: HashMap<i64, ApparelPiece>,
    pub apparel_weight: HashMap<i64, i64>,
    pub weapons: HashMap<i64, WeaponDetail>,
    pub mods: HashMap<i64, ModDetail>,
    pub consumable_weight: HashMap<i64, i64>,
    /// Consumables that are chems (what the Take Chem action uses).
    pub chems: std::collections::HashSet<i64>,
    /// What robots use instead.
    pub repair_kits: std::collections::HashSet<i64>,
    pub gear_weight: HashMap<i64, i64>,
    pub ammo_weight: HashMap<i64, i64>,
    pub ammo: HashMap<i64, AmmoDetail>,
    /// Each kind of ammunition's variants (Syringe: Pax, Bleed-Out, ...).
    pub ammo_variants: HashMap<i64, Vec<i64>>,
    /// What a (base, variant) pair changes besides the variant's own effects:
    /// .38 is weaker in a .357, but not in a pipe gun.
    pub ammo_pair_effects: HashMap<(i64, i64), Vec<String>>,
    /// `consumable_types.name` of each consumable.
    pub consumable_type: HashMap<i64, String>,
    pub module_weight: HashMap<i64, i64>,
    /// Damage effect and quality names, for applying weapon mods.
    pub effect_names: fallout_core::EffectNames,
    pub apparel_mods: HashMap<i64, ApparelModDetail>,
    pub weapon_slot_names: HashMap<i64, String>,
    pub apparel_slot_names: HashMap<i64, String>,
    /// Each moddable weapon's slots and the mods that fit them.
    pub weapon_mod_slots: HashMap<i64, Vec<fallout_core::SlotOptions>>,
    /// Each moddable piece of apparel's slots and the mods that fit them.
    pub apparel_mod_slots: HashMap<i64, Vec<fallout_core::SlotOptions>>,
    /// Apparel that is a power armor frame.
    pub frames: std::collections::HashSet<i64>,
    /// Apparel health points (power armor pieces).
    pub apparel_health: HashMap<i64, i64>,
    pub weapon_legendary: Vec<Legendary>,
    pub armor_legendary: Vec<Legendary>,
    /// What only the GM hands out: (table, id).
    pub secret: std::collections::HashSet<(String, i64)>,
    /// What is in one campaign only (8.17.0): (table, id) and the party.
    pub only_in: HashMap<(String, i64), String>,
}

impl ItemDetails {
    /// Whether a party's characters can choose it: it's not of another
    /// campaign.
    pub fn offered(&self, table: &str, id: i64, party: &str) -> bool {
        self.only_in.is_empty() || self.only_in.get(&(table.to_string(), id)).is_none_or(|p| p == party)
    }
}

/// A legendary effect, and which kinds of item it can be on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legendary {
    pub id: i64,
    pub name: String,
    pub effect: String,
    /// Weapons: skills (`skills.id`) it can roll for; apparel: locations
    /// ("head", "arm", "torso", "leg").
    pub fits: Vec<String>,
}

impl ItemDetails {
    /// What a weapon takes, a mod's change of caliber included, and what's in
    /// it. Something that no longer fits (the mod came off) doesn't count.
    pub fn weapon_ammo(&self, w: &fallout_core::WeaponItem) -> Option<WeaponAmmo> {
        let by_mod = w
            .mod_ids
            .iter()
            .filter_map(|m| self.mods.get(m))
            .flat_map(|m| &m.effects)
            .filter_map(|e| match fallout_core::parse_mod_effect(e) {
                fallout_core::ModEffect::SetAmmo(name) => self.ammo.iter().filter(|(_, a)| a.name.trim() == name.trim()).map(|(id, _)| *id).min(),
                _ => None,
            })
            .last();
        let usual = by_mod.or(self.weapons.get(&w.weapon_id)?.ammo_id)?;
        let mut fits = self.ammo_variants.get(&usual).cloned().unwrap_or_default();
        fits.sort_by_key(|id| self.ammo.get(id).map(|a| a.name.to_lowercase()));
        fits.retain(|id| *id != usual);
        fits.insert(0, usual);
        let loaded = w.ammo_id.filter(|id| fits.contains(id)).unwrap_or(usual);
        Some(WeaponAmmo { usual, fits, loaded })
    }

    /// What a kind of ammunition changes in a weapon that usually takes
    /// `usual`.
    pub fn ammo_effects(&self, usual: i64, ammo: i64) -> Vec<String> {
        let pair = self.ammo_pair_effects.get(&(usual, ammo)).into_iter().flatten();
        pair.chain(self.ammo.get(&ammo).into_iter().flat_map(|a| &a.effects)).cloned().collect()
    }

    /// What the character has on, for damage resistance: in power armor,
    /// the pieces on that frame (and nothing else); otherwise the worn
    /// apparel, leaving out frames and pieces sitting on a frame.
    pub fn worn_set(&self, apparel: &[fallout_core::OwnedApparel]) -> Vec<ApparelPiece> {
        if let Some(frame) = self.frame_worn(apparel) {
            return apparel
                .iter()
                .filter(|a| a.on_frame == Some(frame) && !self.piece_broken(a))
                .filter_map(|a| self.worn_piece(a))
                .collect();
        }
        apparel
            .iter()
            .filter(|a| a.equipped && a.on_frame.is_none() && !self.frames.contains(&a.apparel_id))
            .filter_map(|a| self.worn_piece(a))
            .collect()
    }

    /// The frame (index into `apparel`) the character is in, if any.
    pub fn frame_worn(&self, apparel: &[fallout_core::OwnedApparel]) -> Option<usize> {
        apparel.iter().position(|a| a.equipped && self.frames.contains(&a.apparel_id))
    }

    /// A piece's health now: its maximum less the damage it has taken.
    pub fn piece_current_health(&self, owned: &fallout_core::OwnedApparel) -> i64 {
        (self.piece_health(owned) - owned.health_lost).max(0)
    }

    /// A piece of power armor at 0 health is broken: it gives no damage
    /// resistance until repaired.
    pub fn piece_broken(&self, owned: &fallout_core::OwnedApparel) -> bool {
        self.piece_health(owned) > 0 && self.piece_current_health(owned) == 0
    }

    /// A piece's maximum health points with its mods.
    pub fn piece_health(&self, owned: &fallout_core::OwnedApparel) -> i64 {
        let own = self.apparel_health.get(&owned.apparel_id).copied().unwrap_or(0);
        own + owned.mod_ids.iter().filter_map(|m| self.apparel_mods.get(m)).map(|d| d.health).sum::<i64>()
    }

    /// The legendary effects that fit a weapon (by its skill) or a piece of
    /// apparel (by where it goes). Everything when none fit.
    pub fn legendary_options(&self, kind_weapon: bool, item_id: i64) -> Vec<&Legendary> {
        let (list, keys): (&[Legendary], Vec<String>) = if kind_weapon {
            let skill = self.weapons.get(&item_id).map(|w| w.skill_id.to_string()).unwrap_or_default();
            (&self.weapon_legendary, vec![skill])
        } else {
            let covers = self.apparel.get(&item_id).map(|p| p.covers.clone()).unwrap_or_default();
            let keys = covers
                .iter()
                .map(|l| {
                    let n = l.name().to_lowercase();
                    if n.contains("arm") {
                        "arm".to_string()
                    } else if n.contains("leg") {
                        "leg".to_string()
                    } else {
                        n
                    }
                })
                .collect();
            (&self.armor_legendary, keys)
        };
        let fitting: Vec<&Legendary> = list.iter().filter(|l| l.fits.iter().any(|f| keys.contains(f))).collect();
        if fitting.is_empty() { list.iter().collect() } else { fitting }
    }

    /// An owned piece of apparel as worn: its own resistances plus those of
    /// the mods on it.
    pub fn worn_piece(&self, owned: &fallout_core::OwnedApparel) -> Option<ApparelPiece> {
        let mut piece = self.apparel.get(&owned.apparel_id)?.clone();
        for m in &owned.mod_ids {
            if let Some(d) = self.apparel_mods.get(m) {
                piece.physical += d.phys_dr as i32;
                piece.energy += d.enrg_dr as i32;
                piece.radiation += d.rads_dr as i32;
            }
        }
        Some(piece)
    }
}

/// What accepting a character saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptStep {
    pub character_id: String,
    pub luck_points: i64,
    pub max_health: i64,
    /// Apparel ids to wear (a repeated id means two of that item).
    pub equipped_apparel: Vec<i64>,
}

/// What the SPECIAL page of character creation saves.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecialStep {
    pub character_id: String,
    /// Final values: assigned + origin bonus + boosts.
    pub special: Special,
    /// The two attributes picked for the Gifted trait.
    pub gifted: Vec<Attribute>,
}

/// What the origin page of character creation saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginStep {
    pub character_id: String,
    pub player_id: String,
    pub party_id: String,
    pub name: String,
    pub level: u32,
    pub xp: u64,
    pub origin_id: i64,
    pub trait_ids: Vec<i64>,
    /// The app version recorded on a new character (major, minor, patch).
    pub version: (i64, i64, i64),
}

fn text(row: &SqliteRow, column: &str) -> Result<String, sqlx::Error> {
    Ok(row.try_get::<Option<String>, _>(column)?.unwrap_or_default())
}

fn int(row: &SqliteRow, column: &str) -> Result<i64, sqlx::Error> {
    Ok(row.try_get::<Option<i64>, _>(column)?.unwrap_or(0))
}

impl Db {
    pub async fn load_sourcebooks(&self) -> Result<Vec<SourcebookRow>, DbError> {
        let rows = sqlx::query("SELECT id, name FROM sourcebooks ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let out: Result<Vec<SourcebookRow>, sqlx::Error> = rows
            .iter()
            .map(|r| Ok(SourcebookRow { id: int(r, "id")?, name: text(r, "name")? }))
            .collect();
        Ok(out?)
    }

    pub async fn load_origins(&self) -> Result<Vec<OriginRow>, DbError> {
        let rows = sqlx::query(
            "SELECT id, name, description, can_ghoul, sourcebook_id FROM origins ORDER BY sourcebook_id, name",
        )
        .fetch_all(&self.pool)
        .await?;
        let out: Result<Vec<OriginRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(OriginRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                    can_ghoul: int(r, "can_ghoul")? != 0,
                    sourcebook_id: int(r, "sourcebook_id")?,
                })
            })
            .collect();
        Ok(out?)
    }

    pub async fn load_traits(&self) -> Result<Vec<TraitRow>, DbError> {
        let rows = sqlx::query("SELECT id, name, description FROM traits ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let out: Result<Vec<TraitRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(TraitRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                })
            })
            .collect();
        Ok(out?)
    }

    /// `origin_traits` for every origin, keyed by origin id.
    pub async fn load_all_origin_traits(&self) -> Result<HashMap<i64, Vec<OriginTraitRow>>, DbError> {
        let rows = sqlx::query("SELECT origin_id, trait_id, is_ghoul_trait FROM origin_traits ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let mut map: HashMap<i64, Vec<OriginTraitRow>> = HashMap::new();
        for r in &rows {
            map.entry(int(r, "origin_id")?).or_default().push(OriginTraitRow {
                trait_id: int(r, "trait_id")?,
                is_ghoul_trait: r.try_get("is_ghoul_trait")?,
            });
        }
        Ok(map)
    }

    /// All players, the default "no player" row first.
    pub async fn load_players(&self) -> Result<Vec<PlayerRow>, DbError> {
        let rows = sqlx::query("SELECT id, username FROM players ORDER BY (id <> ?1), username")
            .bind(NIL_ID)
            .fetch_all(&self.pool)
            .await?;
        let out: Result<Vec<PlayerRow>, sqlx::Error> = rows
            .iter()
            .map(|r| Ok(PlayerRow { id: text(r, "id")?, username: text(r, "username")? }))
            .collect();
        Ok(out?)
    }

    pub async fn create_player(&self, username: &str) -> Result<String, DbError> {
        let id = new_id();
        sqlx::query("INSERT INTO players (id, username) VALUES (?1, ?2)")
            .bind(&id)
            .bind(username.trim())
            .execute(&self.pool)
            .await?;
        Ok(id)
    }

    /// All parties with their allowed sourcebooks, the default party first.
    pub async fn load_parties(&self) -> Result<Vec<PartyRow>, DbError> {
        let rows = sqlx::query("SELECT id, name FROM parties ORDER BY (id <> ?1), name")
            .bind(NIL_ID)
            .fetch_all(&self.pool)
            .await?;
        let links = sqlx::query("SELECT party_id, sourcebook_id FROM party_sourcebooks ORDER BY sourcebook_id")
            .fetch_all(&self.pool)
            .await?;
        let mut by_party: HashMap<String, Vec<i64>> = HashMap::new();
        for l in &links {
            by_party
                .entry(text(l, "party_id")?)
                .or_default()
                .push(int(l, "sourcebook_id")?);
        }
        let mut out = Vec::new();
        for r in &rows {
            let id = text(r, "id")?;
            out.push(PartyRow {
                sourcebook_ids: by_party.remove(&id).unwrap_or_default(),
                id,
                name: text(r, "name")?,
            });
        }
        Ok(out)
    }

    pub async fn create_party(&self, name: &str, sourcebook_ids: &[i64]) -> Result<String, DbError> {
        let id = new_id();
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT INTO parties (id, name, ap_players, ap_gm) VALUES (?1, ?2, 0, 0)")
            .bind(&id)
            .bind(name.trim())
            .execute(&mut *tx)
            .await?;
        for sourcebook_id in sourcebook_ids {
            sqlx::query("INSERT INTO party_sourcebooks (party_id, sourcebook_id) VALUES (?1, ?2)")
                .bind(&id)
                .bind(*sourcebook_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    /// Creates the character on first use and updates it afterwards, and
    /// replaces its traits. One transaction.
    pub async fn save_origin_step(&self, step: &OriginStep) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO characters \
             (id, player_id, character_name, xp, level, origin, party_id, \
              version_maj, version_min, version_pat) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT(id) DO UPDATE SET \
             player_id = excluded.player_id, character_name = excluded.character_name, \
             xp = excluded.xp, level = excluded.level, origin = excluded.origin, \
             party_id = excluded.party_id",
        )
        .bind(&step.character_id)
        .bind(&step.player_id)
        .bind(&step.name)
        .bind(step.xp as i64)
        .bind(step.level as i64)
        .bind(step.origin_id)
        .bind(&step.party_id)
        .bind(step.version.0)
        .bind(step.version.1)
        .bind(step.version.2)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM character_traits WHERE character_id = ?1")
            .bind(&step.character_id)
            .execute(&mut *tx)
            .await?;
        for trait_id in &step.trait_ids {
            sqlx::query("INSERT INTO character_traits (character_id, trait_id) VALUES (?1, ?2)")
                .bind(&step.character_id)
                .bind(*trait_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Names and descriptions of the seven attributes.
    pub async fn load_special_info(&self) -> Result<Vec<SpecialRow>, DbError> {
        let rows = sqlx::query("SELECT id, name, description FROM special ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let out: Result<Vec<SpecialRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(SpecialRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                })
            })
            .collect();
        Ok(out?)
    }

    /// Saves the final SPECIAL and the gifted picks. Intense training
    /// boosts (`training`) are left alone: the perk page owns them.
    pub async fn save_special_step(&self, step: &SpecialStep) -> Result<(), DbError> {
        let v = |a: Attribute| step.special[a] as i64;
        let mut tx = self.pool.begin().await?;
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
        .bind(&step.character_id)
        .bind(v(Attribute::Strength))
        .bind(v(Attribute::Perception))
        .bind(v(Attribute::Endurance))
        .bind(v(Attribute::Charisma))
        .bind(v(Attribute::Intelligence))
        .bind(v(Attribute::Agility))
        .bind(v(Attribute::Luck))
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE character_special_boosts SET gifted = 0 WHERE character_id = ?1")
            .bind(&step.character_id)
            .execute(&mut *tx)
            .await?;
        for a in &step.gifted {
            sqlx::query(
                "INSERT INTO character_special_boosts (character_id, special_id, gifted, training) \
                 VALUES (?1, ?2, 1, 0) \
                 ON CONFLICT(character_id, special_id) DO UPDATE SET gifted = 1",
            )
            .bind(&step.character_id)
            .bind(a.id())
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "DELETE FROM character_special_boosts \
             WHERE character_id = ?1 AND gifted = 0 AND training = 0",
        )
        .bind(&step.character_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Name, governing attribute, examples and description of each skill.
    pub async fn load_skill_info(&self) -> Result<Vec<SkillRow>, DbError> {
        let rows = sqlx::query("SELECT id, name, special, examples, description FROM skills ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        let out: Result<Vec<SkillRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(SkillRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    special_id: int(r, "special")?,
                    examples: text(r, "examples")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                })
            })
            .collect();
        Ok(out?)
    }

    /// Replaces the character's skill ranks and tagged skills.
    pub async fn save_skill_step(&self, step: &SkillStep) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        for (skill, ranks) in step.ranks.iter() {
            sqlx::query(
                "INSERT INTO character_skills (character_id, skill_id, ranks) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(character_id, skill_id) DO UPDATE SET ranks = excluded.ranks",
            )
            .bind(&step.character_id)
            .bind(skill.id())
            .bind(ranks as i64)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("DELETE FROM character_skill_tags WHERE character_id = ?1")
            .bind(&step.character_id)
            .execute(&mut *tx)
            .await?;
        for (skill, source) in &step.tags {
            let source = match source {
                TagSource::Base => "base",
                TagSource::Trait(_) => "trait",
                TagSource::Perk(_) => "perk",
            };
            sqlx::query("INSERT INTO character_skill_tags (character_id, skill_id, source) VALUES (?1, ?2, ?3)")
                .bind(&step.character_id)
                .bind(skill.id())
                .bind(source)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Saves everything the perk page decided, replacing the character's
    /// perks, flags, choices, boosts, skills, tags and Skilled selections.
    pub async fn save_perk_step(&self, step: &PerkStep) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        Self::write_perk_step(&mut tx, step).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The writes of [`Db::save_perk_step`], inside a transaction the caller
    /// owns (level changes write the level in the same one).
    pub(crate) async fn write_perk_step(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        step: &PerkStep,
    ) -> Result<(), DbError> {
        let id = &step.character_id;
        let v = |a: Attribute| step.special[a] as i64;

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
        .bind(id)
        .bind(v(Attribute::Strength))
        .bind(v(Attribute::Perception))
        .bind(v(Attribute::Endurance))
        .bind(v(Attribute::Charisma))
        .bind(v(Attribute::Intelligence))
        .bind(v(Attribute::Agility))
        .bind(v(Attribute::Luck))
        .execute(&mut **tx)
        .await?;

        sqlx::query("DELETE FROM character_special_boosts WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for a in Attribute::ALL {
            let gifted = step.gifted.contains(&a) as i64;
            let training = step.trained.iter().filter(|t| **t == a).count() as i64;
            if gifted != 0 || training != 0 {
                sqlx::query(
                    "INSERT INTO character_special_boosts (character_id, special_id, gifted, training) \
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .bind(id)
                .bind(a.id())
                .bind(gifted)
                .bind(training)
                .execute(&mut **tx)
                .await?;
            }
        }

        for (skill, ranks) in step.ranks.iter() {
            sqlx::query(
                "INSERT INTO character_skills (character_id, skill_id, ranks) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(character_id, skill_id) DO UPDATE SET ranks = excluded.ranks",
            )
            .bind(id)
            .bind(skill.id())
            .bind(ranks as i64)
            .execute(&mut **tx)
            .await?;
        }
        sqlx::query("DELETE FROM character_skill_tags WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for (skill, source) in &step.tags {
            let source = match source {
                TagSource::Base => "base",
                TagSource::Trait(_) => "trait",
                TagSource::Perk(_) => "perk",
            };
            sqlx::query("INSERT INTO character_skill_tags (character_id, skill_id, source) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(skill.id())
                .bind(source)
                .execute(&mut **tx)
                .await?;
        }

        sqlx::query("DELETE FROM character_skilled_choices WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for choice in &step.skilled {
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
            .execute(&mut **tx)
            .await?;
        }

        sqlx::query("DELETE FROM character_perks WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for (perk_id, rank) in &step.perks {
            sqlx::query("INSERT INTO character_perks (character_id, perk_id, rank) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(*perk_id)
                .bind(*rank as i64)
                .execute(&mut **tx)
                .await?;
        }
        sqlx::query("DELETE FROM flagged_perks WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for perk_id in &step.flagged {
            sqlx::query("INSERT INTO flagged_perks (character_id, perk_id) VALUES (?1, ?2)")
                .bind(id)
                .bind(*perk_id)
                .execute(&mut **tx)
                .await?;
        }
        sqlx::query("DELETE FROM character_perk_choices WHERE character_id = ?1")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        for (perk_id, choice) in &step.choices {
            sqlx::query("INSERT INTO character_perk_choices (character_id, perk_id, choice) VALUES (?1, ?2, ?3)")
                .bind(id)
                .bind(*perk_id)
                .bind(choice)
                .execute(&mut **tx)
                .await?;
        }

        Ok(())
    }

    pub async fn load_backgrounds(&self) -> Result<Vec<BackgroundRow>, DbError> {
        let rows = sqlx::query(
            "SELECT id, name, description, origin_id, trait_id, caps, misc, trinket, food, forage, bev, chem, \
             ammo, aid, odd, outcast, junk, sourcebook_id FROM backgrounds ORDER BY origin_id, name",
        )
        .fetch_all(&self.pool)
        .await?;
        let count = |r: &SqliteRow, c: &str| -> Result<u32, sqlx::Error> { Ok(int(r, c)?.max(0) as u32) };
        let out: Result<Vec<BackgroundRow>, sqlx::Error> = rows
            .iter()
            .map(|r| {
                Ok(BackgroundRow {
                    id: int(r, "id")?,
                    name: text(r, "name")?,
                    description: fallout_core::fix_newlines(&text(r, "description")?),
                    origin_id: int(r, "origin_id")?,
                    trait_id: r.try_get::<Option<i64>, _>("trait_id")?,
                    caps: count(r, "caps")?,
                    misc: parse_string_list(&text(r, "misc")?),
                    trinket: count(r, "trinket")?,
                    food: count(r, "food")?,
                    forage: count(r, "forage")?,
                    beverage: count(r, "bev")?,
                    chem: count(r, "chem")?,
                    ammo: count(r, "ammo")?,
                    aid: count(r, "aid")?,
                    odd: count(r, "odd")?,
                    outcast: count(r, "outcast")?,
                    junk: count(r, "junk")?,
                    sourcebook_id: int(r, "sourcebook_id")?,
                })
            })
            .collect();
        Ok(out?)
    }

    pub async fn load_background_extras(&self, background_id: i64) -> Result<BackgroundExtras, DbError> {
        let mut extras = BackgroundExtras::default();
        let mods = sqlx::query(
            "SELECT id, mod_id FROM background_weapons WHERE background_id = ?1 AND mod_id IS NOT NULL",
        )
        .bind(background_id)
        .fetch_all(&self.pool)
        .await?;
        for r in &mods {
            extras.weapon_mods.insert(int(r, "id")?, int(r, "mod_id")?);
        }
        let ammo = sqlx::query(
            "SELECT ba.bg_weapon_id AS bg_weapon_id, ba.ammo_id AS ammo_id, ba.quantity AS quantity \
             FROM background_ammo ba JOIN background_weapons bw ON bw.id = ba.bg_weapon_id \
             WHERE bw.background_id = ?1 ORDER BY ba.id",
        )
        .bind(background_id)
        .fetch_all(&self.pool)
        .await?;
        for r in &ammo {
            extras
                .weapon_ammo
                .entry(int(r, "bg_weapon_id")?)
                .or_default()
                .push((int(r, "ammo_id")?, text(r, "quantity")?));
        }
        let gear = sqlx::query("SELECT gear_id FROM background_gear WHERE background_id = ?1 ORDER BY id")
            .bind(background_id)
            .fetch_all(&self.pool)
            .await?;
        for r in &gear {
            extras.gear.push(int(r, "gear_id")?);
        }
        Ok(extras)
    }

    pub(crate) async fn names_of(&self, table: &str) -> Result<HashMap<i64, String>, DbError> {
        let rows = sqlx::query(&format!("SELECT id, name FROM {table}"))
            .fetch_all(&self.pool)
            .await?;
        let mut map = HashMap::new();
        for r in &rows {
            map.insert(int(r, "id")?, text(r, "name")?);
        }
        Ok(map)
    }

    pub async fn load_item_names(&self) -> Result<ItemNames, DbError> {
        Ok(ItemNames {
            weapons: self.names_of("weapons").await?,
            apparel: self.names_of("apparel").await?,
            consumables: self.names_of("consumables").await?,
            gear: self.names_of("gear").await?,
            robot_modules: self.names_of("robot_modules").await?,
            ammo: self.names_of("ammo").await?,
            weapon_mods: self.names_of("weapon_mods").await?,
        })
    }

    /// Every loot table with its rows, in the books' order.
    pub async fn loot_tables(&self) -> Result<Vec<LootTable>, DbError> {
        let mut tables: Vec<LootTable> = Vec::new();
        for r in &sqlx::query("SELECT * FROM loot_tables ORDER BY sort, name").fetch_all(&self.pool).await? {
            tables.push(LootTable {
                id: text(r, "id")?,
                name: text(r, "name")?,
                category: text(r, "category")?,
                sourcebook_id: int(r, "sourcebook_id")?,
                page: r.try_get("page")?,
                d20s: text(r, "dice")?.trim_end_matches("d20").parse().unwrap_or(0),
                note: text(r, "note")?,
                rows: Vec::new(),
            });
        }
        for r in &sqlx::query("SELECT * FROM loot_rows ORDER BY low, id").fetch_all(&self.pool).await? {
            let id = text(r, "table_id")?;
            let Some(t) = tables.iter_mut().find(|t| t.id == id) else { continue };
            t.rows.push(LootRow {
                low: int(r, "low")?.max(0) as u32,
                high: int(r, "high")?.max(0) as u32,
                kind: text(r, "kind")?,
                item: r.try_get("item_id")?,
                quantity: text(r, "quantity")?,
                label: text(r, "label")?,
                note: text(r, "note")?,
                mods: serde_json::from_str(&text(r, "mods")?).unwrap_or_default(),
                one_of: int(r, "one_of")? != 0,
                target: r.try_get("target")?,
            });
        }
        Ok(tables)
    }

    /// Saves one of the GM's own loot tables, new or changed (4.5.2); never a
    /// book's.
    pub async fn save_loot_table(&self, t: &LootTable) -> Result<(), DbError> {
        use fallout_core::custom_tables::{CATEGORY, CUSTOM, SORT};
        let mut tx = self.pool.begin().await?;
        let done = sqlx::query(
            "INSERT INTO loot_tables (id, name, category, sourcebook_id, dice, note, sort) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT (id) DO UPDATE SET name = ?2, dice = ?5, note = ?6 WHERE sourcebook_id = ?4",
        )
        .bind(&t.id)
        .bind(t.name.trim())
        .bind(CATEGORY)
        .bind(CUSTOM)
        .bind(format!("{}d20", t.d20s.max(1)))
        .bind(t.note.trim())
        .bind(SORT)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(DbError::Invalid("a book's table can't be changed: copy it first".into()));
        }
        sqlx::query("DELETE FROM loot_rows WHERE table_id = ?1").bind(&t.id).execute(&mut *tx).await?;
        for r in &t.rows {
            sqlx::query(
                "INSERT INTO loot_rows (table_id, low, high, kind, item_id, quantity, label, note, mods, one_of, target) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )
            .bind(&t.id)
            .bind(r.low)
            .bind(r.high)
            .bind(&r.kind)
            .bind(r.item)
            .bind(r.quantity.trim())
            .bind(r.label.trim())
            .bind(r.note.trim())
            .bind(serde_json::to_string(&r.mods).unwrap_or_else(|_| "[]".into()))
            .bind(r.one_of)
            .bind(&r.target)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// The tables and scavenging places that use it.
    pub async fn loot_table_users(&self, id: &str) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar(
            "SELECT DISTINCT t.name FROM loot_rows r JOIN loot_tables t ON t.id = r.table_id WHERE r.target = ?1 AND r.table_id <> ?1 \
             UNION SELECT name FROM locations WHERE instr(lines, ?1) > 0",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Deletes one of the GM's own, unless something still uses it.
    pub async fn delete_loot_table(&self, id: &str) -> Result<(), DbError> {
        let used = self.loot_table_users(id).await?;
        if !used.is_empty() {
            return Err(DbError::Invalid(format!("not deleted: {} uses it", used.join(", "))));
        }
        self.drop_loot_table(id).await
    }

    pub(crate) async fn drop_loot_table(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM loot_rows WHERE table_id = (SELECT id FROM loot_tables WHERE id = ?1 AND sourcebook_id = 2)").bind(id).execute(&self.pool).await?;
        sqlx::query("DELETE FROM loot_tables WHERE id = ?1 AND sourcebook_id = 2").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    /// The same by id, for rolling.
    pub async fn load_loot_tables(&self) -> Result<LootTables, DbError> {
        Ok(LootTables { tables: self.loot_tables().await?.into_iter().map(|t| (t.id.clone(), t)).collect() })
    }

    /// Saves the background and replaces the character's starting items,
    /// caps and loose items. Nothing is equipped yet.
    pub async fn save_background_step(&self, step: &BackgroundStep) -> Result<(), DbError> {
        let inv = &step.inventory;
        let id = &step.character_id;
        let misc = serde_json::to_string(&inv.misc).unwrap_or_else(|_| "[]".to_string());
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE characters SET background = ?1, caps = ?2, misc = ?3, junk_c = ?4 WHERE id = ?5")
            .bind(step.background_id)
            .bind(inv.caps as i64)
            .bind(misc)
            .bind(inv.junk as i64)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for table in [
            "character_weapons",
            "character_apparel",
            "character_consumables",
            "character_gear",
            "character_ammo",
            "character_robot_modules",
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE character_id = ?1"))
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        for weapon in &inv.weapons {
            let result = sqlx::query("INSERT INTO character_weapons (weapon_id, character_id) VALUES (?1, ?2)")
                .bind(weapon.weapon_id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            let character_weapon_id = result.last_insert_rowid();
            for mod_id in &weapon.mod_ids {
                sqlx::query("INSERT INTO character_weapon_mods (character_weapon_id, mod_id) VALUES (?1, ?2)")
                    .bind(character_weapon_id)
                    .bind(*mod_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        for apparel_id in &inv.apparel {
            sqlx::query(
                "INSERT INTO character_apparel (apparel_id, character_id, equipped, legendary) VALUES (?1, ?2, 0, 0)",
            )
            .bind(*apparel_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        for (consumable_id, quantity) in &inv.consumables {
            sqlx::query("INSERT INTO character_consumables (consumable_id, quantity, character_id) VALUES (?1, ?2, ?3)")
                .bind(*consumable_id)
                .bind(*quantity as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        for (gear_id, quantity) in &inv.gear {
            sqlx::query("INSERT INTO character_gear (gear_id, quantity, character_id) VALUES (?1, ?2, ?3)")
                .bind(*gear_id)
                .bind(*quantity as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        for (ammo_id, quantity) in &inv.ammo {
            sqlx::query("INSERT INTO character_ammo (ammo_id, quantity, character_id) VALUES (?1, ?2, ?3)")
                .bind(*ammo_id)
                .bind(*quantity as i64)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        for module_id in &inv.robot_modules {
            sqlx::query("INSERT INTO character_robot_modules (module_id, character_id, equipped) VALUES (?1, ?2, 0)")
                .bind(*module_id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn weights_of(&self, table: &str) -> Result<HashMap<i64, i64>, DbError> {
        let rows = sqlx::query(&format!("SELECT id, wgt FROM {table}"))
            .fetch_all(&self.pool)
            .await?;
        let mut map = HashMap::new();
        for r in &rows {
            map.insert(int(r, "id")?, int(r, "wgt")?);
        }
        Ok(map)
    }

    /// Stats, coverage, effects, qualities and weights of every item.
    pub async fn load_item_details(&self) -> Result<ItemDetails, DbError> {
        let mut details = ItemDetails {
            consumable_weight: self.weights_of("consumables").await?,
            gear_weight: self.weights_of("gear").await?,
            ammo_weight: self.weights_of("ammo").await?,
            module_weight: self.weights_of("robot_modules").await?,
            apparel_weight: self.weights_of("apparel").await?,
            secret: self.secret_items().await?,
            only_in: self.items_of_one_party().await?,
            ..ItemDetails::default()
        };
        for r in &sqlx::query("SELECT id, name, type FROM consumables").fetch_all(&self.pool).await? {
            if int(r, "type")? == 1 {
                details.chems.insert(int(r, "id")?);
            } else if text(r, "name")?.contains("Repair Kit") {
                details.repair_kits.insert(int(r, "id")?);
            }
        }
        for r in &sqlx::query("SELECT c.id, t.name FROM consumables c JOIN consumable_types t ON t.id = c.type").fetch_all(&self.pool).await? {
            details.consumable_type.insert(int(r, "id")?, text(r, "name")?);
        }
        for r in &sqlx::query("SELECT a.id, a.name, a.effects, a.sourcebook_id = 2 AS custom, EXISTS (SELECT 1 FROM weapons w WHERE w.ammo = a.id AND w.name = a.name) AS thrown FROM ammo a")
            .fetch_all(&self.pool)
            .await?
        {
            details.ammo.insert(
                int(r, "id")?,
                AmmoDetail {
                    name: text(r, "name")?,
                    effects: parse_string_list(&text(r, "effects")?),
                    custom: r.try_get::<Option<i64>, _>("custom")?.unwrap_or(0) != 0,
                    thrown: int(r, "thrown")? != 0,
                },
            );
        }
        for r in &sqlx::query("SELECT base, variant, MAX(effects) AS effects FROM ammo_variants WHERE base IS NOT NULL AND variant IS NOT NULL GROUP BY base, variant").fetch_all(&self.pool).await? {
            let (base, variant) = (int(r, "base")?, int(r, "variant")?);
            details.ammo_variants.entry(base).or_default().push(variant);
            let effects = parse_string_list(&text(r, "effects")?);
            if !effects.is_empty() {
                details.ammo_pair_effects.insert((base, variant), effects);
            }
        }
        for r in &sqlx::query("SELECT name FROM dam_effects ORDER BY id").fetch_all(&self.pool).await? {
            details.effect_names.effects.push(text(r, "name")?);
        }
        for r in &sqlx::query("SELECT name FROM qualities ORDER BY id").fetch_all(&self.pool).await? {
            details.effect_names.qualities.push(text(r, "name")?);
        }

        // apparel and the limbs it covers
        let mut covers: HashMap<i64, Vec<Limb>> = HashMap::new();
        for r in &sqlx::query("SELECT apparel_id, location_id FROM apparel_covers")
            .fetch_all(&self.pool)
            .await?
        {
            let limb = match int(r, "location_id")? {
                1 => Limb::Head,
                2 => Limb::LeftArm,
                3 => Limb::RightArm,
                4 => Limb::Torso,
                5 => Limb::LeftLeg,
                6 => Limb::RightLeg,
                7 => Limb::Optics,
                8 => Limb::Arm1,
                9 => Limb::Arm2,
                10 => Limb::Arm3,
                11 => Limb::Body,
                12 => Limb::Thruster,
                13 => Limb::Wheel,
                _ => continue,
            };
            covers.entry(int(r, "apparel_id")?).or_default().push(limb);
        }
        for r in &sqlx::query("SELECT id, name, type, dog, phys_dr, enrg_dr, rads_dr FROM apparel")
            .fetch_all(&self.pool)
            .await?
        {
            let id = int(r, "id")?;
            if let Some(kind) = ApparelKind::from_type_id(int(r, "type")?) {
                details.apparel.insert(
                    id,
                    ApparelPiece {
                        id,
                        name: text(r, "name")?,
                        kind,
                        dog: int(r, "dog")? != 0,
                        physical: int(r, "phys_dr")? as i32,
                        energy: int(r, "enrg_dr")? as i32,
                        radiation: int(r, "rads_dr")? as i32,
                        covers: covers.remove(&id).unwrap_or_default(),
                    },
                );
            }
        }

        // weapons, their damage effects and qualities
        let mut effects: HashMap<i64, Vec<(String, Option<i64>)>> = HashMap::new();
        for r in &sqlx::query(
            "SELECT we.weapon_id AS weapon_id, d.name AS name, we.effect_val AS val \
             FROM weapon_effects we JOIN dam_effects d ON d.id = we.effect_id ORDER BY we.id",
        )
        .fetch_all(&self.pool)
        .await?
        {
            effects
                .entry(int(r, "weapon_id")?)
                .or_default()
                .push((text(r, "name")?, r.try_get("val")?));
        }
        let mut qualities: HashMap<i64, Vec<(String, Option<i64>)>> = HashMap::new();
        for r in &sqlx::query(
            "SELECT wq.weapon_id AS weapon_id, q.name AS name, wq.qual_val AS val \
             FROM weapon_quals wq JOIN qualities q ON q.id = wq.qual_id ORDER BY wq.id",
        )
        .fetch_all(&self.pool)
        .await?
        {
            qualities
                .entry(int(r, "weapon_id")?)
                .or_default()
                .push((text(r, "name")?, r.try_get("val")?));
        }
        for r in &sqlx::query("SELECT id, name, type, dam, dtype, rate, range, wgt, ammo, eff FROM weapons")
            .fetch_all(&self.pool)
            .await?
        {
            let id = int(r, "id")?;
            details.weapons.insert(
                id,
                WeaponDetail {
                    id,
                    name: text(r, "name")?,
                    skill_id: int(r, "type")?,
                    damage: text(r, "dam")?,
                    damage_type: text(r, "dtype")?,
                    rate: int(r, "rate")?,
                    range: text(r, "range")?,
                    weight: int(r, "wgt")?,
                    ammo_id: r.try_get("ammo")?,
                    effects: effects.remove(&id).unwrap_or_default(),
                    qualities: qualities.remove(&id).unwrap_or_default(),
                    special: parse_string_list(&r.try_get::<Option<String>, _>("eff")?.unwrap_or_default())
                        .iter()
                        .map(|s| fallout_core::fix_newlines(s))
                        .collect(),
                },
            );
        }
        for r in &sqlx::query("SELECT id, name, prefix, effects, wgt, slot FROM weapon_mods")
            .fetch_all(&self.pool)
            .await?
        {
            let id = int(r, "id")?;
            details.mods.insert(
                id,
                ModDetail {
                    id,
                    name: text(r, "name")?,
                    prefix: text(r, "prefix")?,
                    effects: parse_string_list(&text(r, "effects")?),
                    weight: int(r, "wgt")?,
                    slot: r.try_get("slot")?,
                },
            );
        }
        for r in &sqlx::query(
            "SELECT id, name, slot, wgt, phys_dr, enrg_dr, rads_dr, health, effects FROM apparel_mods",
        )
        .fetch_all(&self.pool)
        .await?
        {
            let id = int(r, "id")?;
            let number = |col: &str| -> Result<i64, DbError> { Ok(r.try_get::<Option<i64>, _>(col)?.unwrap_or(0)) };
            details.apparel_mods.insert(
                id,
                ApparelModDetail {
                    id,
                    name: text(r, "name")?,
                    slot: r.try_get("slot")?,
                    weight: number("wgt")?,
                    phys_dr: number("phys_dr")?,
                    enrg_dr: number("enrg_dr")?,
                    rads_dr: number("rads_dr")?,
                    health: number("health")?,
                    effects: parse_string_list(&r.try_get::<Option<String>, _>("effects")?.unwrap_or_default())
                        .iter()
                        .map(|s| fallout_core::fix_newlines(s))
                        .collect(),
                },
            );
        }
        for r in &sqlx::query("SELECT id, base_health, is_frame FROM apparel").fetch_all(&self.pool).await? {
            let id = int(r, "id")?;
            details.apparel_health.insert(id, r.try_get::<Option<i64>, _>("base_health")?.unwrap_or(0));
            if r.try_get::<Option<i64>, _>("is_frame")?.unwrap_or(0) != 0 {
                details.frames.insert(id);
            }
        }
        // weapon legendary effects fit by skill
        for r in &sqlx::query("SELECT id, name, eff, sg_roll, ew_roll, bg_roll, mw_roll, u_roll FROM weapon_legendary ORDER BY id")
            .fetch_all(&self.pool)
            .await?
        {
            let mut fits = Vec::new();
            use fallout_core::Skill;
            for (col, skill) in [
                ("sg_roll", Skill::SmallGuns.id()),
                ("ew_roll", Skill::EnergyWeapons.id()),
                ("bg_roll", Skill::BigGuns.id()),
                ("mw_roll", Skill::MeleeWeapons.id()),
                ("u_roll", Skill::Unarmed.id()),
            ] {
                if r.try_get::<Option<i64>, _>(col)?.unwrap_or(0) > 0 {
                    fits.push(skill.to_string());
                }
            }
            details.weapon_legendary.push(Legendary {
                id: int(r, "id")?,
                name: text(r, "name")?,
                effect: text(r, "eff")?,
                fits,
            });
        }
        for r in &sqlx::query("SELECT id, name, eff, head_roll, arm_roll, torso_roll, leg_roll FROM armor_legendary ORDER BY id")
            .fetch_all(&self.pool)
            .await?
        {
            let mut fits = Vec::new();
            for (col, place) in [("head_roll", "head"), ("arm_roll", "arm"), ("torso_roll", "torso"), ("leg_roll", "leg")] {
                if r.try_get::<Option<i64>, _>(col)?.unwrap_or(0) > 0 {
                    fits.push(place.to_string());
                }
            }
            details.armor_legendary.push(Legendary {
                id: int(r, "id")?,
                name: text(r, "name")?,
                effect: text(r, "eff")?,
                fits,
            });
        }
        details.weapon_slot_names = self.names_of("weapon_slots").await?;
        details.apparel_slot_names = self.names_of("apparel_slots").await?;
        details.weapon_mod_slots = self
            .mod_slots("weapon_slot_available", "weapon_id", "weapon_mod_available", "weapon_mods")
            .await?;
        details.apparel_mod_slots = self
            .mod_slots("apparel_slot_available", "apparel_id", "apparel_mod_available", "apparel_mods")
            .await?;
        Ok(details)
    }

    /// Every item's slots and the mods that fit them, from the item's listed
    /// slots and the slots of the mods available to it.
    async fn mod_slots(
        &self,
        slot_table: &'static str,
        item_column: &'static str,
        available_table: &'static str,
        mod_table: &'static str,
    ) -> Result<HashMap<i64, Vec<fallout_core::SlotOptions>>, DbError> {
        let mut listed: HashMap<i64, Vec<i64>> = HashMap::new();
        for r in &sqlx::query(&format!("SELECT {item_column} AS item, slot_id FROM {slot_table}"))
            .fetch_all(&self.pool)
            .await?
        {
            let (Some(item), Some(slot)) = (r.try_get::<Option<i64>, _>("item")?, r.try_get::<Option<i64>, _>("slot_id")?) else {
                continue;
            };
            listed.entry(item).or_default().push(slot);
        }
        let mut available: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
        for r in &sqlx::query(&format!(
            "SELECT a.{item_column} AS item, a.mod_id AS mod_id, m.slot AS slot \
             FROM {available_table} a JOIN {mod_table} m ON m.id = a.mod_id"
        ))
        .fetch_all(&self.pool)
        .await?
        {
            let (Some(item), Some(slot)) = (r.try_get::<Option<i64>, _>("item")?, r.try_get::<Option<i64>, _>("slot")?) else {
                continue;
            };
            available.entry(item).or_default().push((int(r, "mod_id")?, slot));
        }
        let mut out = HashMap::new();
        let items: std::collections::BTreeSet<i64> = available.keys().copied().collect();
        for item in items {
            let slots = fallout_core::build_slots(
                listed.get(&item).map(Vec::as_slice).unwrap_or(&[]),
                available.get(&item).map(Vec::as_slice).unwrap_or(&[]),
            );
            out.insert(item, slots);
        }
        Ok(out)
    }

    /// Finishes character creation: starting luck points and health, the
    /// apparel worn, and the `accepted` flag, in one transaction.
    pub async fn accept_character(&self, step: &AcceptStep) -> Result<(), DbError> {
        let id = &step.character_id;
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE character_apparel SET equipped = 0 WHERE character_id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for apparel_id in &step.equipped_apparel {
            sqlx::query(
                "UPDATE character_apparel SET equipped = 1 WHERE id = ( \
                   SELECT id FROM character_apparel \
                   WHERE character_id = ?1 AND apparel_id = ?2 AND equipped = 0 LIMIT 1)",
            )
            .bind(id)
            .bind(*apparel_id)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "UPDATE characters SET luck_points = ?1, current_health = ?2, accepted = 1 WHERE id = ?3",
        )
        .bind(step.luck_points)
        .bind(step.max_health)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
