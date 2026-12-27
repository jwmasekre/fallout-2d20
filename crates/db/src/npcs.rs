//! NPC stat blocks for the codex: creatures (`npc_creatures`) and
//! characters (`npc_characters` with their SPECIAL and skills). Attacks,
//! abilities and notes are stored as JSON (see db-notes, 0026-0029).

use fallout_core::combat::HitTable;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{Db, DbError};

/// DR stored for "Immune".
pub const IMMUNE: i64 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NpcKind {
    Creature,
    Character,
}

/// One row of the codex list.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcSummary {
    pub kind: NpcKind,
    /// The creature's integer id as text, or the character's uuid.
    pub id: String,
    pub name: String,
    pub level: i64,
    /// "Normal Creature", "Notable Character", ...
    pub rank: String,
    pub keywords: Vec<String>,
    pub family: Option<String>,
    pub sourcebook_id: i64,
    pub sourcebook: String,
    pub xp: i64,
}

impl NpcSummary {
    /// Does the search text match the name, keywords or family?
    pub fn matches(&self, search: &str) -> bool {
        let s = search.trim().to_lowercase();
        if s.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(&s)
            || self.keywords.iter().any(|k| k.to_lowercase().contains(&s))
            || self.family.as_deref().is_some_and(|f| f.to_lowercase().contains(&s))
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NpcAttack {
    pub name: String,
    #[serde(default)]
    pub attribute: Option<String>,
    #[serde(default)]
    pub skill: Option<String>,
    #[serde(default)]
    pub tn: Option<i64>,
    pub damage: i64,
    /// Ph / En / Rad / Poi
    #[serde(rename = "type")]
    pub dtype: String,
    #[serde(default)]
    pub effects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub qualities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl NpcAttack {
    /// "BODY + Melee (TN 9)", or the note when there is no test.
    pub fn test(&self) -> String {
        match (&self.attribute, &self.skill, self.tn) {
            (Some(a), Some(s), Some(tn)) => format!("{} + {s} (TN {tn})", a.to_uppercase()),
            _ => self.note.clone().map(|n| format!("({n})")).unwrap_or_default(),
        }
    }

    /// "6CD Piercing 1 Physical damage, Range M, Fire Rate 2, Two-Handed"
    pub fn damage_line(&self) -> String {
        let mut words = vec![format!("{}CD", self.damage)];
        words.extend(self.effects.iter().cloned());
        words.push(format!("{} damage", damage_type_name(&self.dtype)));
        let mut parts = vec![words.join(" ")];
        if let Some(r) = &self.range {
            parts.push(format!("Range {r}"));
        }
        if let Some(rate) = self.rate {
            parts.push(format!("Fire Rate {rate}"));
        }
        parts.extend(self.qualities.iter().cloned());
        if self.tn.is_some() {
            if let Some(n) = &self.note {
                parts.push(n.clone());
            }
        }
        parts.join(", ")
    }
}

pub fn damage_type_name(code: &str) -> &str {
    match code {
        "Ph" => "Physical",
        "En" => "Energy",
        "Rad" => "Radiation",
        "Poi" => "Poison",
        "Ph/En" => "Physical/Energy",
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NamedText {
    #[serde(default)]
    pub name: Option<String>,
    pub text: String,
}

/// A character's DR at each location (head, left arm, right arm, torso,
/// left leg, right leg), set only when the book gives DR by location.
pub type LocationDr = [Option<i64>; 6];

#[derive(Debug, Clone, PartialEq)]
pub enum NpcStats {
    Creature {
        body: i64,
        mind: i64,
        melee: Option<i64>,
        guns: Option<i64>,
        other: Option<i64>,
    },
    Character {
        /// S, P, E, C, I, A, L
        special: [i64; 7],
        special_note: Option<String>,
        /// (skill name, rank, tagged), ranks above 0 only, in book order
        skills: Vec<(String, i64, bool)>,
        carry_weight: Option<i64>,
        melee_bonus: Option<i64>,
        luck_points: Option<i64>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NpcBlock {
    pub summary: NpcSummary,
    pub xp: Option<i64>,
    pub description: Option<String>,
    pub family_text: Option<String>,
    pub stats: NpcStats,
    pub health: Option<i64>,
    pub health_note: Option<String>,
    pub initiative: Option<i64>,
    pub defense: Option<i64>,
    pub defense_note: Option<String>,
    pub phys_dr: Option<i64>,
    pub enrg_dr: Option<i64>,
    pub rads_dr: Option<i64>,
    pub pois_dr: Option<i64>,
    pub phys_by_location: LocationDr,
    pub enrg_by_location: LocationDr,
    pub rads_by_location: LocationDr,
    pub dr_note: Option<String>,
    /// Where it can be hit.
    pub hits: HitTable,
    pub attacks: Vec<NpcAttack>,
    pub abilities: Vec<NamedText>,
    pub options: Vec<NamedText>,
    pub items: Vec<String>,
    /// Butchery, salvage, scavenging, junk and loot notes, in that order.
    pub loot: Vec<NamedText>,
    pub caps: Option<String>,
}

/// The hit locations of an NPC that doesn't say.
pub(crate) fn guess_hits(name: &str, family: Option<&str>, keywords: &[String], abilities: &[NamedText], creature: bool) -> HitTable {
    let abilities: Vec<String> = abilities.iter().filter_map(|a| a.name.clone()).collect();
    HitTable::guess(&[name, family.unwrap_or_default()], keywords, &abilities, creature)
}

impl NpcSummary {
    fn hits(&self, stored: Option<String>, abilities: &[NamedText]) -> HitTable {
        let guess = || guess_hits(&self.name, self.family.as_deref(), &self.keywords, abilities, self.kind == NpcKind::Creature);
        stored.as_deref().and_then(HitTable::named).unwrap_or_else(guess)
    }
}

impl NpcBlock {
    /// "Level 3, Mutated Mammal, Normal Creature (17 XP)"
    pub fn level_line(&self) -> String {
        let s = &self.summary;
        let mut line = format!("Level {}", s.level);
        if !s.keywords.is_empty() {
            line.push_str(&format!(", {}", s.keywords.join(" ")));
        }
        line.push_str(&format!(", {}", s.rank));
        if let Some(xp) = self.xp {
            line.push_str(&format!(" ({xp} XP)"));
        }
        line
    }
}

/// A DR value for the stat block: "Immune" for 255.
pub fn dr_text(v: i64) -> String {
    if v >= IMMUNE {
        "Immune".to_string()
    } else {
        v.to_string()
    }
}

/// "4 (All)", or by location like the book: "3 (Arms, Legs, Torso); 0 (Head)".
pub fn dr_cell(overall: Option<i64>, by_location: &LocationDr) -> String {
    if by_location.iter().all(Option::is_none) {
        return match overall {
            Some(v) if v >= IMMUNE => "Immune".to_string(),
            Some(v) => format!("{v} (All)"),
            None => "-".to_string(),
        };
    }
    let [head, la, ra, torso, ll, rl] = *by_location;
    let v = |x: Option<i64>| x.or(overall).unwrap_or(0);
    let mut parts: Vec<(String, i64)> = vec![("Head".into(), v(head))];
    if v(la) == v(ra) {
        parts.push(("Arms".into(), v(la)));
    } else {
        parts.push(("Left Arm".into(), v(la)));
        parts.push(("Right Arm".into(), v(ra)));
    }
    if v(ll) == v(rl) {
        parts.push(("Legs".into(), v(ll)));
    } else {
        parts.push(("Left Leg".into(), v(ll)));
        parts.push(("Right Leg".into(), v(rl)));
    }
    parts.push(("Torso".into(), v(torso)));
    if parts.iter().all(|(_, x)| *x == parts[0].1) {
        return format!("{} (All)", dr_text(parts[0].1));
    }
    // group by value, the highest first (the book's usual order)
    let mut values: Vec<i64> = parts.iter().map(|(_, x)| *x).collect();
    values.sort_unstable_by(|a, b| b.cmp(a));
    values.dedup();
    values
        .iter()
        .map(|value| {
            let names: Vec<&str> = parts.iter().filter(|(_, x)| x == value).map(|(n, _)| n.as_str()).collect();
            format!("{} ({})", dr_text(*value), names.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Skill columns of `npc_character_skills` with their names, in book order.
pub const SKILL_COLUMNS: [(&str, &str); 17] = [
    ("athletics", "Athletics"),
    ("barter", "Barter"),
    ("bigGuns", "Big Guns"),
    ("energyWeapons", "Energy Weapons"),
    ("explosives", "Explosives"),
    ("lockpick", "Lockpick"),
    ("medicine", "Medicine"),
    ("meleeWeapons", "Melee Weapons"),
    ("pilot", "Pilot"),
    ("repair", "Repair"),
    ("science", "Science"),
    ("smallGuns", "Small Guns"),
    ("sneak", "Sneak"),
    ("speech", "Speech"),
    ("survival", "Survival"),
    ("throwing", "Throwing"),
    ("unarmed", "Unarmed"),
];

const LOCATIONS: [&str; 6] = ["head", "la", "ra", "torso", "ll", "rl"];

fn json_list<T: for<'de> Deserialize<'de>>(text: Option<String>) -> Vec<T> {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn note(name: &str, text: Option<String>) -> Option<NamedText> {
    text.filter(|t| !t.trim().is_empty()).map(|text| NamedText { name: Some(name.to_string()), text })
}

impl Db {
    /// Every NPC, creatures and characters, sorted by name.
    pub async fn list_npcs(&self) -> Result<Vec<NpcSummary>, DbError> {
        let mut out = Vec::new();
        let rows = sqlx::query(
            "SELECT n.id, n.name, n.lvl, t.name AS rank, n.rank AS rank_override, n.keywords, n.family, n.sourcebook_id, n.xp, s.name AS book
             FROM npc_creatures n
             LEFT JOIN creature_types t ON t.id = n.type
             LEFT JOIN sourcebooks s ON s.id = n.sourcebook_id",
        )
        .fetch_all(self.pool())
        .await?;
        for r in rows {
            out.push(NpcSummary {
                kind: NpcKind::Creature,
                id: r.get::<i64, _>("id").to_string(),
                name: r.get::<Option<String>, _>("name").unwrap_or_default(),
                level: r.get::<Option<i64>, _>("lvl").unwrap_or(0),
                // a few blocks are printed with a character rank (0033)
                rank: r.get::<Option<String>, _>("rank_override").filter(|s| !s.is_empty()).unwrap_or_else(|| {
                    format!("{} Creature", r.get::<Option<String>, _>("rank").unwrap_or_else(|| "Normal".into()))
                }),
                keywords: json_list(r.get("keywords")),
                family: r.get("family"),
                sourcebook_id: r.get::<Option<i64>, _>("sourcebook_id").unwrap_or(0),
                sourcebook: r.get::<Option<String>, _>("book").unwrap_or_default(),
                xp: r.get::<Option<i64>, _>("xp").unwrap_or(0),
            });
        }
        let rows = sqlx::query(
            "SELECT n.id, n.name, n.lvl, t.name AS rank, n.keywords, n.family, n.sourcebook_id, n.xp, s.name AS book
             FROM npc_characters n
             LEFT JOIN character_types t ON t.id = n.type
             LEFT JOIN sourcebooks s ON s.id = n.sourcebook_id",
        )
        .fetch_all(self.pool())
        .await?;
        for r in rows {
            out.push(NpcSummary {
                kind: NpcKind::Character,
                id: r.get("id"),
                name: r.get::<Option<String>, _>("name").unwrap_or_default(),
                level: r.get::<Option<i64>, _>("lvl").unwrap_or(0),
                rank: format!("{} Character", r.get::<Option<String>, _>("rank").unwrap_or_else(|| "Normal".into())),
                keywords: json_list(r.get("keywords")),
                family: r.get("family"),
                sourcebook_id: r.get::<Option<i64>, _>("sourcebook_id").unwrap_or(0),
                sourcebook: r.get::<Option<String>, _>("book").unwrap_or_default(),
                xp: r.get::<Option<i64>, _>("xp").unwrap_or(0),
            });
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.level.cmp(&b.level)));
        Ok(out)
    }

    /// The full stat block of one NPC from [`Db::list_npcs`].
    pub async fn npc_block(&self, summary: &NpcSummary) -> Result<NpcBlock, DbError> {
        match summary.kind {
            NpcKind::Creature => self.creature_block(summary).await,
            NpcKind::Character => self.character_block(summary).await,
        }
    }

    async fn creature_block(&self, summary: &NpcSummary) -> Result<NpcBlock, DbError> {
        let id: i64 = summary.id.parse().unwrap_or(-1);
        let r = sqlx::query("SELECT * FROM npc_creatures WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
        let mut loot: Vec<NamedText> = Vec::new();
        loot.extend(note("Butchery", r.get("butcher")));
        loot.extend(note("Salvage", r.get("salvage")));
        loot.extend(json_list::<NamedText>(r.get("inventory")));
        loot.extend(note("Junk", r.get("junk")));
        Ok(NpcBlock {
            summary: summary.clone(),
            xp: r.get("xp"),
            description: r.get("description"),
            family_text: r.get("family_text"),
            stats: NpcStats::Creature {
                body: r.get::<Option<i64>, _>("body").unwrap_or(0),
                mind: r.get::<Option<i64>, _>("mind").unwrap_or(0),
                melee: r.get("melee"),
                guns: r.get("guns"),
                other: r.get("other"),
            },
            health: r.get("health"),
            health_note: None,
            initiative: r.get("initiative"),
            defense: r.get("defense"),
            defense_note: r.get("defense_note"),
            phys_dr: r.get("phys_dr"),
            enrg_dr: r.get("enrg_dr"),
            rads_dr: r.get("rads_dr"),
            pois_dr: r.get("pois_dr"),
            phys_by_location: [None; 6],
            enrg_by_location: [None; 6],
            rads_by_location: [None; 6],
            dr_note: r.get("dr_note"),
            hits: summary.hits(r.get("hit_table"), &json_list(r.get("abilities"))),
            attacks: json_list(r.get("attacks")),
            abilities: json_list(r.get("abilities")),
            options: json_list(r.get("options")),
            items: json_list(r.get("items")),
            loot,
            caps: r.get("caps"),
        })
    }

    async fn character_block(&self, summary: &NpcSummary) -> Result<NpcBlock, DbError> {
        let r = sqlx::query("SELECT * FROM npc_characters WHERE id = ?1")
            .bind(&summary.id)
            .fetch_one(self.pool())
            .await?;
        let s = sqlx::query("SELECT * FROM npc_character_special WHERE npc_character_id = ?1")
            .bind(&summary.id)
            .fetch_optional(self.pool())
            .await?;
        let mut special = [0i64; 7];
        if let Some(s) = &s {
            for (i, col) in ["strength", "perception", "endurance", "charisma", "intelligence", "agility", "luck"]
                .iter()
                .enumerate()
            {
                special[i] = s.get::<Option<i64>, _>(*col).unwrap_or(0);
            }
        }
        let tags: Vec<String> = json_list(r.get("tag_skills"));
        let k = sqlx::query("SELECT * FROM npc_character_skills WHERE npc_character_id = ?1")
            .bind(&summary.id)
            .fetch_optional(self.pool())
            .await?;
        let mut skills = Vec::new();
        if let Some(k) = &k {
            for (col, name) in SKILL_COLUMNS {
                let rank = k.get::<Option<i64>, _>(col).unwrap_or(0);
                let tagged = tags.iter().any(|t| t == name);
                if rank > 0 || tagged {
                    skills.push((name.to_string(), rank, tagged));
                }
            }
        }
        let locs = |kind: &str| -> LocationDr {
            let mut out = [None; 6];
            for (i, loc) in LOCATIONS.iter().enumerate() {
                out[i] = r.get::<Option<i64>, _>(format!("{loc}_{kind}_dr").as_str());
            }
            out
        };
        let mut loot: Vec<NamedText> = Vec::new();
        loot.extend(note("Salvage", r.get("salvage")));
        loot.extend(note("Loot", r.get("loot_note")));
        Ok(NpcBlock {
            summary: summary.clone(),
            xp: r.get("xp"),
            description: r.get("description"),
            family_text: r.get("family_text"),
            stats: NpcStats::Character {
                special,
                special_note: r.get("special_note"),
                skills,
                carry_weight: r.get("carry_weight"),
                melee_bonus: r.get("melee_bonus"),
                luck_points: r.get("luck_points"),
            },
            health: r.get("health"),
            health_note: r.get("health_note"),
            initiative: r.get("initiative"),
            defense: r.get("defense"),
            defense_note: r.get("defense_note"),
            phys_dr: r.get("phys_dr"),
            enrg_dr: r.get("enrg_dr"),
            rads_dr: r.get("rads_dr"),
            pois_dr: r.get("poison_dr"),
            phys_by_location: locs("phys"),
            enrg_by_location: locs("enrg"),
            rads_by_location: locs("rads"),
            dr_note: r.get("dr_note"),
            hits: summary.hits(r.get("hit_table"), &json_list(r.get("abilities"))),
            attacks: json_list(r.get("attacks")),
            abilities: json_list(r.get("abilities")),
            options: json_list(r.get("options")),
            items: json_list(r.get("inventory")),
            loot,
            caps: r.get("caps"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attack(json: &str) -> NpcAttack {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn attack_lines_read_like_the_book() {
        let a = attack(r#"{"name":"Long Laser Rifle","attribute":"AGI","skill":"Energy Weapons","tn":11,"damage":5,"type":"En","effects":["Piercing 1"],"qualities":["Two-Handed"],"range":"M","rate":2}"#);
        assert_eq!(a.test(), "AGI + Energy Weapons (TN 11)");
        assert_eq!(a.damage_line(), "5CD Piercing 1 Energy damage, Range M, Fire Rate 2, Two-Handed");
        let nuke = attack(r#"{"name":"Modified Mini Nuke","attribute":null,"skill":null,"tn":null,"damage":21,"type":"Ph","effects":["Breaking"],"qualities":["Blast"],"range":"C","note":"See Special Ability"}"#);
        assert_eq!(nuke.test(), "(See Special Ability)");
        assert_eq!(nuke.damage_line(), "21CD Breaking Physical damage, Range C, Blast");
        let minigun = attack(r#"{"name":"Minigun","attribute":"STR","skill":"Big Guns","tn":13,"damage":3,"type":"Ph","note":"OR"}"#);
        assert_eq!(minigun.test(), "STR + Big Guns (TN 13)");
        assert_eq!(minigun.damage_line(), "3CD Physical damage, OR");
        assert_eq!(damage_type_name("Ph/En"), "Physical/Energy");
    }

    #[test]
    fn dr_cells_group_locations() {
        assert_eq!(dr_cell(Some(4), &[None; 6]), "4 (All)");
        assert_eq!(dr_cell(Some(255), &[None; 6]), "Immune");
        assert_eq!(dr_cell(None, &[None; 6]), "-");
        // Raider: 1 on arms and torso, 0 elsewhere
        let raider = [Some(0), Some(1), Some(1), Some(1), Some(0), Some(0)];
        assert_eq!(dr_cell(Some(1), &raider), "1 (Arms, Torso); 0 (Head, Legs)");
        // Paladin physical
        let paladin = [Some(7), Some(6), Some(6), Some(9), Some(6), Some(6)];
        assert_eq!(dr_cell(Some(9), &paladin), "9 (Torso); 7 (Head); 6 (Arms, Legs)");
        let all = [Some(2); 6];
        assert_eq!(dr_cell(Some(2), &all), "2 (All)");
        let uneven = [Some(1), Some(2), Some(3), Some(1), Some(1), Some(1)];
        assert_eq!(dr_cell(None, &uneven), "3 (Right Arm); 2 (Left Arm); 1 (Head, Legs, Torso)");
    }

    #[test]
    fn search_matches_name_keywords_and_family() {
        let s = NpcSummary {
            kind: NpcKind::Character,
            id: "x".into(),
            name: "Raider Boss".into(),
            level: 10,
            rank: "Major Character".into(),
            keywords: vec!["Human".into(), "Raider".into()],
            family: Some("Raiders".into()),
            sourcebook_id: 1,
            sourcebook: "Core".into(),
            xp: 222,
        };
        assert!(s.matches(""));
        assert!(s.matches("boss"));
        assert!(s.matches("HUMAN"));
        assert!(s.matches("raiders"));
        assert!(!s.matches("synth"));
    }
}
