//! Custom NPCs: an editable copy of a stat block (`NpcDraft`), loading any
//! NPC as a draft, saving drafts as Custom NPCs (sourcebook 2), deleting
//! them, the rules checks the builder shows, and export / import files.

use std::collections::BTreeSet;

use fallout_core::combat::HitTable;
use fallout_core::npc_rules::{self as rules, NpcType};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::npcs::{guess_hits, LocationDr, NamedText, NpcAttack, NpcBlock, NpcKind, NpcStats, NpcSummary, SKILL_COLUMNS};
use crate::{Db, DbError};

/// The Custom sourcebook.
pub const CUSTOM_BOOK: i64 = 2;
const LOCATIONS: [&str; 6] = ["head", "la", "ra", "torso", "ll", "rl"];
pub const SPECIAL_NAMES: [&str; 7] = ["STR", "PER", "END", "CHA", "INT", "AGI", "LCK"];
const SPECIAL_COLUMNS: [&str; 7] = ["strength", "perception", "endurance", "charisma", "intelligence", "agility", "luck"];

/// One NPC as the builder edits it. Values the rules derive (HP, initiative,
/// ...) are stored as they are, so book NPCs keep their printed numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcDraft {
    pub kind: NpcKind,
    /// The saved NPC's id (creature id as text, or character uuid); None for
    /// a new NPC or a copy.
    #[serde(default, skip_serializing)]
    pub id: Option<String>,
    pub name: String,
    pub level: i64,
    /// creature_types / character_types id
    pub npc_type: i64,
    #[serde(default)]
    pub rank_override: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub family_text: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    // creatures
    #[serde(default)]
    pub body: i64,
    #[serde(default)]
    pub mind: i64,
    #[serde(default)]
    pub melee: Option<i64>,
    #[serde(default)]
    pub guns: Option<i64>,
    #[serde(default)]
    pub other: Option<i64>,
    // characters
    #[serde(default)]
    pub special: [i64; 7],
    #[serde(default)]
    pub special_note: Option<String>,
    /// Ranks in SKILL_COLUMNS order.
    #[serde(default)]
    pub skills: [i64; 17],
    /// Tagged skills in SKILL_COLUMNS order.
    #[serde(default)]
    pub tags: [bool; 17],
    #[serde(default)]
    pub carry_weight: Option<i64>,
    #[serde(default)]
    pub melee_bonus: Option<i64>,
    #[serde(default)]
    pub luck_points: Option<i64>,
    // both
    #[serde(default)]
    pub health: Option<i64>,
    #[serde(default)]
    pub health_note: Option<String>,
    #[serde(default)]
    pub initiative: Option<i64>,
    #[serde(default)]
    pub defense: Option<i64>,
    #[serde(default)]
    pub defense_note: Option<String>,
    #[serde(default)]
    pub xp: Option<i64>,
    #[serde(default)]
    pub phys_dr: Option<i64>,
    #[serde(default)]
    pub enrg_dr: Option<i64>,
    #[serde(default)]
    pub rads_dr: Option<i64>,
    #[serde(default)]
    pub pois_dr: Option<i64>,
    /// Characters only: DR by location (head, left arm, right arm, torso,
    /// left leg, right leg); all None = the overall values everywhere.
    #[serde(default)]
    pub phys_loc: LocationDr,
    #[serde(default)]
    pub enrg_loc: LocationDr,
    #[serde(default)]
    pub rads_loc: LocationDr,
    #[serde(default)]
    pub dr_note: Option<String>,
    /// Its body, for hit locations (`HitTable::name`); None is a guess.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_table: Option<String>,
    #[serde(default)]
    pub attacks: Vec<NpcAttack>,
    #[serde(default)]
    pub abilities: Vec<NamedText>,
    #[serde(default)]
    pub options: Vec<NamedText>,
    #[serde(default)]
    pub items: Vec<String>,
    /// Creatures: named inventory notes (scavenging, ...).
    #[serde(default)]
    pub inventory_notes: Vec<NamedText>,
    #[serde(default)]
    pub butcher: Option<String>,
    #[serde(default)]
    pub salvage: Option<String>,
    #[serde(default)]
    pub junk: Option<String>,
    #[serde(default)]
    pub loot_note: Option<String>,
    #[serde(default)]
    pub caps: Option<String>,
    /// Templates and conversions applied (`Template::id`); some change the
    /// building limits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<String>,
}

impl NpcDraft {
    /// For haggling: CHA + Barter (a creature's Mind + Other), the highest
    /// roll that's a critical, and whether they're a Master Trader.
    pub fn haggling(&self) -> (i64, i64, bool) {
        let master = self.abilities.iter().any(|a| a.name.as_deref().is_some_and(|n| n.trim().eq_ignore_ascii_case("Master Trader")));
        let (target, critical) = match self.kind {
            NpcKind::Creature => (self.mind + self.other.unwrap_or(0), 1),
            NpcKind::Character => {
                let at = SKILL_COLUMNS.iter().position(|(_, n)| *n == "Barter").unwrap_or(1);
                (self.special[3] + self.skills[at], if self.tags[at] { self.skills[at] } else { 1 })
            }
        };
        (target.clamp(0, 20), critical.clamp(1, 20), master)
    }

    pub fn new(kind: NpcKind) -> NpcDraft {
        let creature = kind == NpcKind::Creature;
        let mut d = NpcDraft {
            kind,
            id: None,
            name: String::new(),
            level: 1,
            npc_type: 1,
            rank_override: None,
            keywords: vec![if creature { "Mutated".into() } else { "Human".into() }],
            family: None,
            family_text: None,
            description: None,
            body: 5,
            mind: 4,
            melee: Some(1),
            guns: None,
            other: Some(1),
            special: [5; 7],
            special_note: None,
            skills: [0; 17],
            tags: [false; 17],
            carry_weight: None,
            melee_bonus: None,
            luck_points: None,
            health: None,
            health_note: None,
            initiative: None,
            defense: None,
            defense_note: None,
            xp: None,
            phys_dr: Some(0),
            enrg_dr: Some(0),
            rads_dr: Some(0),
            pois_dr: Some(0),
            phys_loc: [None; 6],
            enrg_loc: [None; 6],
            rads_loc: [None; 6],
            dr_note: None,
            hit_table: None,
            attacks: Vec::new(),
            abilities: Vec::new(),
            options: Vec::new(),
            items: Vec::new(),
            inventory_notes: Vec::new(),
            butcher: None,
            salvage: None,
            junk: None,
            loot_note: None,
            caps: None,
            templates: Vec::new(),
        };
        if !creature {
            d.special = [5, 5, 5, 5, 5, 5, 5];
        }
        d.apply_derived();
        d
    }

    pub fn is_creature(&self) -> bool {
        self.kind == NpcKind::Creature
    }

    /// Where it can be hit.
    pub fn hits(&self) -> HitTable {
        self.hit_table.as_deref().and_then(HitTable::named).unwrap_or_else(|| self.guessed_hits())
    }

    pub fn guessed_hits(&self) -> HitTable {
        guess_hits(&self.name, self.family.as_deref(), &self.keywords, &self.abilities, self.is_creature())
    }

    pub fn npc_type(&self) -> NpcType {
        NpcType::from_ids(self.is_creature(), self.npc_type)
    }

    pub fn has_ability(&self, name: &str) -> bool {
        self.abilities.iter().any(|a| a.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name)))
    }

    /// The derived values the rules give for the current attributes.
    pub fn derived(&self) -> Derived {
        let t = self.npc_type();
        if self.is_creature() {
            let big = self.has_ability("Big");
            let stalker = if self.has_ability("Stalker") { 2 } else { 0 };
            let little = self.has_ability("Little");
            Derived {
                health: rules::creature_health(self.body, self.level, t, big, little),
                initiative: rules::creature_initiative(self.body, self.mind) + stalker,
                defense: rules::creature_defense(big, little),
                xp: rules::xp(self.level, t),
                carry_weight: None,
                melee_bonus: None,
                luck_points: None,
            }
        } else {
            let [s, p, e, _c, _i, a, l] = self.special;
            let stalker = if self.has_ability("Stalker") { 2 } else { 0 };
            let scorched = self.has_template(crate::npc_templates::Template::Scorched);
            Derived {
                health: rules::character_health(e, l, self.level, t),
                initiative: rules::character_initiative(p, a, t) + stalker,
                defense: rules::character_defense(a),
                xp: rules::xp(self.level, t),
                carry_weight: Some(rules::character_carry_weight(s)),
                melee_bonus: rules::character_melee_bonus(s),
                luck_points: if scorched { Some(0) } else { rules::character_luck_points(l, t) },
            }
        }
    }

    /// Set every derived value to what the rules give.
    pub fn apply_derived(&mut self) {
        let d = self.derived();
        self.health = Some(d.health);
        self.initiative = Some(d.initiative);
        self.defense = Some(d.defense);
        self.xp = Some(d.xp);
        if !self.is_creature() {
            self.carry_weight = d.carry_weight;
            self.melee_bonus = d.melee_bonus;
            self.luck_points = d.luck_points;
        }
    }

    /// Value of an attack's attribute ("Body", "STR", ...).
    pub fn attribute_value(&self, attribute: &str) -> Option<i64> {
        let a = attribute.to_uppercase();
        match a.as_str() {
            "BODY" => Some(self.body),
            "MIND" => Some(self.mind),
            _ => SPECIAL_NAMES.iter().position(|n| *n == a || (a == "AGL" && *n == "AGI")).map(|i| self.special[i]),
        }
    }

    /// Rank of an attack's skill ("Melee", "Guns", "Small Guns", ...).
    pub fn skill_value(&self, skill: &str) -> Option<i64> {
        match skill {
            "Melee" => self.melee,
            "Guns" => self.guns,
            "Other" => self.other,
            _ => SKILL_COLUMNS.iter().position(|(_, n)| *n == skill).map(|i| self.skills[i]),
        }
    }

    /// The target number the rules give an attack (attribute + skill).
    pub fn attack_tn(&self, attack: &NpcAttack) -> Option<i64> {
        let a = self.attribute_value(attack.attribute.as_deref()?)?;
        let s = self.skill_value(attack.skill.as_deref()?).unwrap_or(0);
        Some(a + s)
    }

    /// Everything that breaks the building rules, as readable lines.
    pub fn limit_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let t = self.npc_type();
        if self.level < 1 {
            out.push("level must be at least 1".into());
        }
        if self.is_creature() {
            let (lo, hi) = rules::CREATURE_ATTRIBUTE_RANGE;
            for (name, v) in [("Body", self.body), ("Mind", self.mind)] {
                if v < lo || v > hi {
                    out.push(format!("{name} {v} is outside {lo}-{hi}"));
                }
            }
            let budget = self.attribute_budget();
            if self.body + self.mind > budget {
                out.push(format!("Body + Mind is {}, over {budget}", self.body + self.mind));
            }
            if self.melee.is_none() {
                out.push("creatures always have Melee".into());
            }
        } else {
            for (i, v) in self.special.iter().enumerate() {
                let (lo, hi) = self.special_range(i);
                if *v < lo || *v > hi {
                    out.push(format!("{} {v} is outside {lo}-{hi}", SPECIAL_NAMES[i]));
                }
            }
            let total: i64 = self.special.iter().sum();
            let budget = self.attribute_budget();
            if total > budget {
                out.push(format!("S.P.E.C.I.A.L. total is {total}, over {budget}"));
            }
            let tags = self.tags.iter().filter(|t| **t).count();
            if tags > rules::tag_count(t) {
                out.push(format!("{tags} tag skills, over {}", rules::tag_count(t)));
            }
            for (i, r) in self.skills.iter().enumerate() {
                if *r > self.skill_max() || *r < 0 {
                    out.push(format!("{} {r} is outside 0-{}", SKILL_COLUMNS[i].1, self.skill_max()));
                }
                if (*r > 0 || self.tags[i]) && !self.skill_allowed(i) {
                    out.push(format!("Scorched characters lose {}", SKILL_COLUMNS[i].1));
                }
                if self.tags[i] && *r < rules::TAG_RANK {
                    out.push(format!("tagged {} is below {}", SKILL_COLUMNS[i].1, rules::TAG_RANK));
                }
            }
            let spent = rules::skill_points_spent(&self.skills, &self.tags);
            let points = rules::skill_points(self.special[4], self.level);
            if spent > points && !self.has_template(crate::npc_templates::Template::Scorched) {
                out.push(format!("{spent} skill points spent, over {points}"));
            }
        }
        let d = self.derived();
        let mut check = |name: &str, have: Option<i64>, want: Option<i64>| {
            if have != want {
                let show = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_else(|| "-".into());
                out.push(format!("{name} is {} (the rules give {})", show(have), show(want)));
            }
        };
        check("HP", self.health, Some(d.health));
        check("Initiative", self.initiative, Some(d.initiative));
        check("Defense", self.defense, Some(d.defense));
        check("XP", self.xp, Some(d.xp));
        if !self.is_creature() {
            check("Carry weight", self.carry_weight, d.carry_weight);
            check("Melee bonus", self.melee_bonus, d.melee_bonus);
            check("Luck points", self.luck_points, d.luck_points);
        }
        for a in &self.attacks {
            if let (Some(tn), Some(want)) = (a.tn, self.attack_tn(a)) {
                if tn != want {
                    out.push(format!("{} TN is {tn} (the rules give {want})", a.name));
                }
            }
        }
        out
    }

    /// Remaining points for the budget lines the builder shows.
    pub fn budgets(&self) -> Budgets {
        let t = self.npc_type();
        if self.is_creature() {
            Budgets {
                attributes: self.attribute_budget() - self.body - self.mind,
                skills: 0,
                tags: 0,
            }
        } else {
            Budgets {
                attributes: if self.has_template(crate::npc_templates::Template::Scorched) {
                    0
                } else {
                    self.attribute_budget() - self.special.iter().sum::<i64>()
                },
                skills: rules::skill_points(self.special[4], self.level)
                    - rules::skill_points_spent(&self.skills, &self.tags),
                tags: rules::tag_count(t) as i64 - self.tags.iter().filter(|t| **t).count() as i64,
            }
        }
    }

    /// Raise the level, following the level-up rules: derived values are
    /// recomputed and +1 Wealth is added per 3 levels for characters. Returns
    /// the choices the GM still has to make.
    pub fn level_up(&mut self, levels: i64) -> rules::LevelUpGains {
        let from = self.level;
        self.level += levels.max(0);
        let gains = rules::level_up_gains(from, self.level, self.is_creature());
        if gains.wealth > 0 {
            add_wealth(&mut self.items, gains.wealth);
        }
        self.apply_derived();
        gains
    }
}

impl NpcDraft {
    /// "Normal Creature", "Major Character", or the rank override.
    pub fn rank_label(&self) -> String {
        if let Some(r) = blank(&self.rank_override) {
            return r.to_string();
        }
        let t = self.npc_type().name();
        if self.is_creature() {
            format!("{t} Creature")
        } else {
            format!("{t} Character")
        }
    }

    /// The draft as the codex shows a stat block (for the builder's preview).
    pub fn to_block(&self, sourcebook: &str) -> NpcBlock {
        let note = |name: &str, text: &Option<String>| {
            blank(text).map(|t| NamedText { name: Some(name.to_string()), text: t.to_string() })
        };
        let mut loot = Vec::new();
        let stats = if self.is_creature() {
            loot.extend(note("Butchery", &self.butcher));
            loot.extend(note("Salvage", &self.salvage));
            loot.extend(self.inventory_notes.iter().cloned());
            loot.extend(note("Junk", &self.junk));
            NpcStats::Creature { body: self.body, mind: self.mind, melee: self.melee, guns: self.guns, other: self.other }
        } else {
            loot.extend(note("Salvage", &self.salvage));
            loot.extend(note("Loot", &self.loot_note));
            NpcStats::Character {
                special: self.special,
                special_note: blank(&self.special_note).map(String::from),
                skills: SKILL_COLUMNS
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| self.skills[*i] > 0 || self.tags[*i])
                    .map(|(i, (_, n))| (n.to_string(), self.skills[i], self.tags[i]))
                    .collect(),
                carry_weight: self.carry_weight,
                melee_bonus: self.melee_bonus,
                luck_points: self.luck_points,
            }
        };
        NpcBlock {
            summary: NpcSummary {
                kind: self.kind,
                id: self.id.clone().unwrap_or_default(),
                name: if self.name.trim().is_empty() { "(unnamed)".into() } else { self.name.trim().to_string() },
                level: self.level,
                rank: self.rank_label(),
                keywords: self.keywords.clone(),
                family: blank(&self.family).map(String::from),
                sourcebook_id: CUSTOM_BOOK,
                sourcebook: sourcebook.to_string(),
                xp: self.xp.unwrap_or(0),
            },
            xp: self.xp,
            description: blank(&self.description).map(String::from),
            family_text: blank(&self.family_text).map(String::from),
            stats,
            health: self.health,
            health_note: blank(&self.health_note).map(String::from),
            initiative: self.initiative,
            defense: self.defense,
            defense_note: blank(&self.defense_note).map(String::from),
            phys_dr: self.phys_dr,
            enrg_dr: self.enrg_dr,
            rads_dr: self.rads_dr,
            pois_dr: self.pois_dr,
            phys_by_location: self.phys_loc,
            enrg_by_location: self.enrg_loc,
            rads_by_location: self.rads_loc,
            dr_note: blank(&self.dr_note).map(String::from),
            hits: self.hits(),
            attacks: self.attacks.clone(),
            abilities: self.abilities.clone(),
            options: self.options.clone(),
            items: self.items.clone(),
            loot,
            caps: blank(&self.caps).map(String::from),
        }
    }
}

/// The attribute a weapon skill uses (skills table order), as SPECIAL_NAMES.
pub fn skill_attribute(skill_index: usize) -> &'static str {
    const ATTR: [usize; 17] = [0, 3, 2, 1, 1, 1, 4, 0, 1, 4, 4, 5, 5, 3, 2, 5, 0];
    SPECIAL_NAMES[ATTR.get(skill_index).copied().unwrap_or(0)]
}

/// Bump a "Wealth N" item, or add one.
fn add_wealth(items: &mut Vec<String>, by: i64) {
    for item in items.iter_mut() {
        let lower = item.trim().to_lowercase();
        if let Some(rest) = lower.strip_prefix("wealth") {
            let n: i64 = rest.trim().parse().unwrap_or(1);
            *item = format!("Wealth {}", n + by);
            return;
        }
    }
    items.push(format!("Wealth {by}"));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derived {
    pub health: i64,
    pub initiative: i64,
    pub defense: i64,
    pub xp: i64,
    pub carry_weight: Option<i64>,
    pub melee_bonus: Option<i64>,
    pub luck_points: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budgets {
    pub attributes: i64,
    pub skills: i64,
    pub tags: i64,
}

/// An export file of custom NPCs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcFile {
    pub format: String,
    pub version: u32,
    pub npcs: Vec<NpcDraft>,
}

pub const NPC_FILE_FORMAT: &str = "fallout_2d20 npcs";

pub fn export_npcs(npcs: &[NpcDraft]) -> String {
    let file = NpcFile { format: NPC_FILE_FORMAT.into(), version: 1, npcs: npcs.to_vec() };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

pub fn parse_npc_file(text: &str) -> Result<Vec<NpcDraft>, String> {
    let file: NpcFile = serde_json::from_str(text).map_err(|e| format!("not an npc file: {e}"))?;
    if file.format != NPC_FILE_FORMAT {
        return Err(format!("not an npc file (format \"{}\")", file.format));
    }
    Ok(file.npcs)
}

fn json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

fn templates_json(t: &[String]) -> Option<String> {
    if t.is_empty() {
        None
    } else {
        serde_json::to_string(t).ok()
    }
}

fn json_list<T: for<'de> Deserialize<'de>>(text: Option<String>) -> Vec<T> {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn blank(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl Db {
    /// Any NPC (book or custom) as an editable draft.
    pub async fn npc_draft(&self, kind: NpcKind, id: &str) -> Result<NpcDraft, DbError> {
        let mut d = NpcDraft::new(kind);
        d.id = Some(id.to_string());
        match kind {
            NpcKind::Creature => {
                let r = sqlx::query("SELECT * FROM npc_creatures WHERE id = ?1")
                    .bind(id.parse::<i64>().unwrap_or(-1))
                    .fetch_one(self.pool())
                    .await?;
                d.name = r.get::<Option<String>, _>("name").unwrap_or_default();
                d.level = r.get::<Option<i64>, _>("lvl").unwrap_or(1);
                d.npc_type = r.get::<Option<i64>, _>("type").unwrap_or(1);
                d.rank_override = r.get("rank");
                d.keywords = json_list(r.get("keywords"));
                d.family = r.get("family");
                d.family_text = r.get("family_text");
                d.description = r.get("description");
                d.body = r.get::<Option<i64>, _>("body").unwrap_or(0);
                d.mind = r.get::<Option<i64>, _>("mind").unwrap_or(0);
                d.melee = r.get("melee");
                d.guns = r.get("guns");
                d.other = r.get("other");
                d.health = r.get("health");
                d.initiative = r.get("initiative");
                d.defense = r.get("defense");
                d.defense_note = r.get("defense_note");
                d.xp = r.get("xp");
                d.phys_dr = r.get("phys_dr");
                d.enrg_dr = r.get("enrg_dr");
                d.rads_dr = r.get("rads_dr");
                d.pois_dr = r.get("pois_dr");
                d.dr_note = r.get("dr_note");
                d.hit_table = r.get("hit_table");
                d.attacks = json_list(r.get("attacks"));
                d.abilities = json_list(r.get("abilities"));
                d.options = json_list(r.get("options"));
                d.items = json_list(r.get("items"));
                d.inventory_notes = json_list(r.get("inventory"));
                d.butcher = r.get("butcher");
                d.salvage = r.get("salvage");
                d.junk = r.get("junk");
                d.caps = r.get("caps");
                d.templates = json_list(r.get("templates"));
            }
            NpcKind::Character => {
                let r = sqlx::query("SELECT * FROM npc_characters WHERE id = ?1").bind(id).fetch_one(self.pool()).await?;
                d.name = r.get::<Option<String>, _>("name").unwrap_or_default();
                d.level = r.get::<Option<i64>, _>("lvl").unwrap_or(1);
                d.npc_type = r.get::<Option<i64>, _>("type").unwrap_or(1);
                d.keywords = json_list(r.get("keywords"));
                d.family = r.get("family");
                d.family_text = r.get("family_text");
                d.description = r.get("description");
                d.special_note = r.get("special_note");
                d.carry_weight = r.get("carry_weight");
                d.melee_bonus = r.get("melee_bonus");
                d.luck_points = r.get("luck_points");
                d.health = r.get("health");
                d.health_note = r.get("health_note");
                d.initiative = r.get("initiative");
                d.defense = r.get("defense");
                d.defense_note = r.get("defense_note");
                d.xp = r.get("xp");
                d.phys_dr = r.get("phys_dr");
                d.enrg_dr = r.get("enrg_dr");
                d.rads_dr = r.get("rads_dr");
                d.pois_dr = r.get("poison_dr");
                for (i, loc) in LOCATIONS.iter().enumerate() {
                    d.phys_loc[i] = r.get::<Option<i64>, _>(format!("{loc}_phys_dr").as_str());
                    d.enrg_loc[i] = r.get::<Option<i64>, _>(format!("{loc}_enrg_dr").as_str());
                    d.rads_loc[i] = r.get::<Option<i64>, _>(format!("{loc}_rads_dr").as_str());
                }
                d.dr_note = r.get("dr_note");
                d.hit_table = r.get("hit_table");
                d.attacks = json_list(r.get("attacks"));
                d.abilities = json_list(r.get("abilities"));
                d.options = json_list(r.get("options"));
                d.items = json_list(r.get("inventory"));
                d.salvage = r.get("salvage");
                d.loot_note = r.get("loot_note");
                d.caps = r.get("caps");
                d.templates = json_list(r.get("templates"));
                let tags: Vec<String> = json_list(r.get("tag_skills"));
                if let Some(s) = sqlx::query("SELECT * FROM npc_character_special WHERE npc_character_id = ?1")
                    .bind(id)
                    .fetch_optional(self.pool())
                    .await?
                {
                    for (i, col) in SPECIAL_COLUMNS.iter().enumerate() {
                        d.special[i] = s.get::<Option<i64>, _>(*col).unwrap_or(0);
                    }
                }
                if let Some(k) = sqlx::query("SELECT * FROM npc_character_skills WHERE npc_character_id = ?1")
                    .bind(id)
                    .fetch_optional(self.pool())
                    .await?
                {
                    for (i, (col, name)) in SKILL_COLUMNS.iter().enumerate() {
                        d.skills[i] = k.get::<Option<i64>, _>(*col).unwrap_or(0);
                        d.tags[i] = tags.iter().any(|t| t == name);
                    }
                }
            }
        }
        Ok(d)
    }

    /// Is this NPC a custom one (editable and deletable)?
    pub async fn npc_is_custom(&self, kind: NpcKind, id: &str) -> Result<bool, DbError> {
        let book: Option<i64> = match kind {
            NpcKind::Creature => sqlx::query_scalar("SELECT sourcebook_id FROM npc_creatures WHERE id = ?1")
                .bind(id.parse::<i64>().unwrap_or(-1))
                .fetch_optional(self.pool())
                .await?
                .flatten(),
            NpcKind::Character => sqlx::query_scalar("SELECT sourcebook_id FROM npc_characters WHERE id = ?1")
                .bind(id)
                .fetch_optional(self.pool())
                .await?
                .flatten(),
        };
        Ok(book == Some(CUSTOM_BOOK))
    }

    /// Is there an NPC with that id?
    pub(crate) async fn npc_exists(&self, kind: NpcKind, id: &str) -> Result<bool, DbError> {
        let there: i64 = match kind {
            NpcKind::Creature => sqlx::query_scalar("SELECT COUNT(*) FROM npc_creatures WHERE id = ?1").bind(id.parse::<i64>().unwrap_or(0)).fetch_one(self.pool()).await?,
            NpcKind::Character => sqlx::query_scalar("SELECT COUNT(*) FROM npc_characters WHERE id = ?1").bind(id).fetch_one(self.pool()).await?,
        };
        Ok(there > 0)
    }

    /// Save a draft as a Custom NPC: a new one when it has no id (or its id
    /// is a book NPC's), otherwise the custom NPC it came from. One that isn't
    /// here gets the id it has. Returns the id.
    pub async fn save_npc(&self, draft: &NpcDraft) -> Result<String, DbError> {
        let existing = match &draft.id {
            Some(id) if self.npc_is_custom(draft.kind, id).await? => Some(id.clone()),
            _ => None,
        };
        let new = match &draft.id {
            Some(id) if existing.is_none() && !self.npc_exists(draft.kind, id).await? => Some(id.clone()),
            _ => None,
        };
        let mut tx = self.pool().begin().await?;
        let id = match draft.kind {
            NpcKind::Creature => {
                let sql_cols = "name = ?1, lvl = ?2, type = ?3, keywords = ?4, body = ?5, mind = ?6, melee = ?7, guns = ?8, \
                    other = ?9, defense = ?10, initiative = ?11, health = ?12, phys_dr = ?13, enrg_dr = ?14, rads_dr = ?15, \
                    pois_dr = ?16, attacks = ?17, abilities = ?18, butcher = ?19, salvage = ?20, caps = ?21, junk = ?22, \
                    inventory = ?23, sourcebook_id = ?24, xp = ?25, description = ?26, family = ?27, family_text = ?28, \
                    defense_note = ?29, dr_note = ?30, options = ?31, items = ?32, rank = ?33, templates = ?34, hit_table = ?35";
                let query = match &existing {
                    Some(_) => format!("UPDATE npc_creatures SET {sql_cols} WHERE id = ?36"),
                    None => "INSERT INTO npc_creatures (name, lvl, type, keywords, body, mind, melee, guns, other, defense, \
                        initiative, health, phys_dr, enrg_dr, rads_dr, pois_dr, attacks, abilities, butcher, salvage, caps, junk, \
                        inventory, sourcebook_id, xp, description, family, family_text, defense_note, dr_note, options, items, rank, \
                        templates, hit_table, id) \
                        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, \
                        ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36)"
                        .to_string(),
                };
                let mut q = sqlx::query(&query)
                    .bind(draft.name.trim())
                    .bind(draft.level)
                    .bind(draft.npc_type)
                    .bind(json(&draft.keywords))
                    .bind(draft.body)
                    .bind(draft.mind)
                    .bind(draft.melee)
                    .bind(draft.guns)
                    .bind(draft.other)
                    .bind(draft.defense)
                    .bind(draft.initiative)
                    .bind(draft.health)
                    .bind(draft.phys_dr)
                    .bind(draft.enrg_dr)
                    .bind(draft.rads_dr)
                    .bind(draft.pois_dr)
                    .bind(json(&draft.attacks))
                    .bind(json(&draft.abilities))
                    .bind(blank(&draft.butcher))
                    .bind(blank(&draft.salvage))
                    .bind(blank(&draft.caps))
                    .bind(blank(&draft.junk))
                    .bind(json(&draft.inventory_notes))
                    .bind(CUSTOM_BOOK)
                    .bind(draft.xp)
                    .bind(blank(&draft.description))
                    .bind(blank(&draft.family))
                    .bind(blank(&draft.family_text))
                    .bind(blank(&draft.defense_note))
                    .bind(blank(&draft.dr_note))
                    .bind(json(&draft.options))
                    .bind(json(&draft.items))
                    .bind(blank(&draft.rank_override))
                    .bind(templates_json(&draft.templates))
                    .bind(blank(&draft.hit_table));
                // (without an id it gets the next)
                q = match &existing {
                    Some(id) => q.bind(id.parse::<i64>().unwrap_or(-1)),
                    None => q.bind(new.as_ref().and_then(|id| id.parse::<i64>().ok())),
                };
                let done = q.execute(&mut *tx).await?;
                existing.clone().unwrap_or_else(|| done.last_insert_rowid().to_string())
            }
            NpcKind::Character => {
                let id = existing.clone().or(new).unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
                if existing.is_some() {
                    for table in ["npc_character_special", "npc_character_skills"] {
                        sqlx::query(&format!("DELETE FROM {table} WHERE npc_character_id = ?1"))
                            .bind(&id)
                            .execute(&mut *tx)
                            .await?;
                    }
                    sqlx::query("DELETE FROM npc_characters WHERE id = ?1").bind(&id).execute(&mut *tx).await?;
                }
                let mut cols = vec![
                    "id", "name", "lvl", "type", "keywords", "rads_dr", "poison_dr", "phys_dr", "enrg_dr", "attacks",
                    "abilities", "caps", "inventory", "sourcebook_id", "xp", "description", "family", "family_text", "health",
                    "initiative", "defense", "defense_note", "dr_note", "carry_weight", "melee_bonus", "luck_points",
                    "tag_skills", "salvage", "loot_note", "options", "special_note", "health_note", "templates", "hit_table",
                ]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>();
                for loc in LOCATIONS {
                    for kind in ["phys", "enrg", "rads"] {
                        cols.push(format!("{loc}_{kind}_dr"));
                    }
                }
                let marks = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
                let query = format!("INSERT INTO npc_characters ({}) VALUES ({marks})", cols.join(", "));
                let tags: Vec<&str> =
                    SKILL_COLUMNS.iter().zip(draft.tags).filter(|(_, t)| *t).map(|((_, n), _)| *n).collect();
                let mut q = sqlx::query(&query)
                    .bind(&id)
                    .bind(draft.name.trim())
                    .bind(draft.level)
                    .bind(draft.npc_type)
                    .bind(json(&draft.keywords))
                    .bind(draft.rads_dr)
                    .bind(draft.pois_dr)
                    .bind(draft.phys_dr)
                    .bind(draft.enrg_dr)
                    .bind(json(&draft.attacks))
                    .bind(json(&draft.abilities))
                    .bind(blank(&draft.caps))
                    .bind(json(&draft.items))
                    .bind(CUSTOM_BOOK)
                    .bind(draft.xp)
                    .bind(blank(&draft.description))
                    .bind(blank(&draft.family))
                    .bind(blank(&draft.family_text))
                    .bind(draft.health)
                    .bind(draft.initiative)
                    .bind(draft.defense)
                    .bind(blank(&draft.defense_note))
                    .bind(blank(&draft.dr_note))
                    .bind(draft.carry_weight)
                    .bind(draft.melee_bonus)
                    .bind(draft.luck_points)
                    .bind(json(&tags))
                    .bind(blank(&draft.salvage))
                    .bind(blank(&draft.loot_note))
                    .bind(json(&draft.options))
                    .bind(blank(&draft.special_note))
                    .bind(blank(&draft.health_note))
                    .bind(templates_json(&draft.templates))
                    .bind(blank(&draft.hit_table));
                for i in 0..6 {
                    q = q.bind(draft.phys_loc[i]).bind(draft.enrg_loc[i]).bind(draft.rads_loc[i]);
                }
                q.execute(&mut *tx).await?;
                let marks = (1..=8).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
                let special_sql = format!(
                    "INSERT INTO npc_character_special (npc_character_id, {}) VALUES ({marks})",
                    SPECIAL_COLUMNS.join(", ")
                );
                let mut q = sqlx::query(&special_sql).bind(&id);
                for v in draft.special {
                    q = q.bind(v);
                }
                q.execute(&mut *tx).await?;
                let marks = (1..=18).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
                let skill_cols: Vec<&str> = SKILL_COLUMNS.iter().map(|(c, _)| *c).collect();
                let skills_sql = format!(
                    "INSERT INTO npc_character_skills (npc_character_id, {}) VALUES ({marks})",
                    skill_cols.join(", ")
                );
                let mut q = sqlx::query(&skills_sql).bind(&id);
                for v in draft.skills {
                    q = q.bind(v);
                }
                q.execute(&mut *tx).await?;
                id
            }
        };
        tx.commit().await?;
        Ok(id)
    }

    /// Delete a custom NPC. Book NPCs are never deleted.
    pub async fn delete_custom_npc(&self, kind: NpcKind, id: &str) -> Result<(), DbError> {
        if !self.npc_is_custom(kind, id).await? {
            return Ok(());
        }
        match kind {
            NpcKind::Creature => {
                sqlx::query("DELETE FROM npc_creatures WHERE id = ?1")
                    .bind(id.parse::<i64>().unwrap_or(-1))
                    .execute(self.pool())
                    .await?;
            }
            NpcKind::Character => {
                let mut tx = self.pool().begin().await?;
                for table in ["npc_character_special", "npc_character_skills"] {
                    sqlx::query(&format!("DELETE FROM {table} WHERE npc_character_id = ?1"))
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                }
                sqlx::query("DELETE FROM npc_characters WHERE id = ?1").bind(id).execute(&mut *tx).await?;
                tx.commit().await?;
            }
        }
        Ok(())
    }

    /// Every custom NPC as drafts, for export.
    pub async fn custom_npc_drafts(&self) -> Result<Vec<NpcDraft>, DbError> {
        let mut out = Vec::new();
        let creatures: Vec<i64> = sqlx::query_scalar("SELECT id FROM npc_creatures WHERE sourcebook_id = ?1 ORDER BY name")
            .bind(CUSTOM_BOOK)
            .fetch_all(self.pool())
            .await?;
        for id in creatures {
            out.push(self.npc_draft(NpcKind::Creature, &id.to_string()).await?);
        }
        let characters: Vec<String> =
            sqlx::query_scalar("SELECT id FROM npc_characters WHERE sourcebook_id = ?1 ORDER BY name")
                .bind(CUSTOM_BOOK)
                .fetch_all(self.pool())
                .await?;
        for id in characters {
            out.push(self.npc_draft(NpcKind::Character, &id).await?);
        }
        Ok(out)
    }

    /// Import drafts as new custom NPCs. A name already used by a custom NPC
    /// of the same kind gets " (imported)" added. Returns how many were added.
    pub async fn import_npcs(&self, drafts: &[NpcDraft]) -> Result<usize, DbError> {
        for d in self.npcs_to_import(drafts).await? {
            self.save_npc(&d).await?;
        }
        Ok(drafts.len())
    }

    /// The drafts as they would be imported.
    pub async fn npcs_to_import(&self, drafts: &[NpcDraft]) -> Result<Vec<NpcDraft>, DbError> {
        let mut out = Vec::new();
        let mut taken: BTreeSet<(bool, String)> = BTreeSet::new();
        for (table, creature) in [("npc_creatures", true), ("npc_characters", false)] {
            let names: Vec<Option<String>> =
                sqlx::query_scalar(&format!("SELECT name FROM {table} WHERE sourcebook_id = ?1"))
                    .bind(CUSTOM_BOOK)
                    .fetch_all(self.pool())
                    .await?;
            for n in names.into_iter().flatten() {
                taken.insert((creature, n.to_lowercase()));
            }
        }
        for d in drafts {
            let mut d = d.clone();
            d.id = None;
            let creature = d.is_creature();
            while taken.contains(&(creature, d.name.to_lowercase())) {
                d.name = format!("{} (imported)", d.name);
            }
            taken.insert((creature, d.name.to_lowercase()));
            out.push(d);
        }
        Ok(out)
    }

    /// Abilities used by any NPC, one per name (the first text found), for
    /// the builder's ability library.
    pub async fn ability_library(&self) -> Result<Vec<NamedText>, DbError> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for table in ["npc_creatures", "npc_characters"] {
            let rows: Vec<Option<String>> =
                sqlx::query_scalar(&format!("SELECT abilities FROM {table} ORDER BY sourcebook_id, id"))
                    .fetch_all(self.pool())
                    .await?;
            for text in rows {
                for a in json_list::<NamedText>(text) {
                    if let Some(name) = a.name.clone() {
                        if seen.insert(name.to_lowercase()) {
                            out.push(a);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// Perks as abilities (special abilities "can include copies of perks"),
    /// without the many from magazines.
    pub async fn perk_library(&self) -> Result<Vec<NamedText>, DbError> {
        let rows = sqlx::query("SELECT name, description FROM perks WHERE id NOT IN (SELECT m.perk_id FROM publication_perks m JOIN consumables c ON c.id = m.consumable_id WHERE c.sourcebook_id = 1) ORDER BY name").fetch_all(self.pool()).await?;
        Ok(rows
            .iter()
            .map(|r| NamedText { name: r.get("name"), text: r.get::<Option<String>, _>("description").unwrap_or_default() })
            .collect())
    }

    /// Group names used by NPCs (Raiders, Ghouls, ...) with their intro text.
    pub async fn npc_families(&self) -> Result<Vec<(String, Option<String>)>, DbError> {
        let rows = sqlx::query(
            "SELECT family, MAX(family_text) AS text FROM (SELECT family, family_text FROM npc_creatures
             UNION ALL SELECT family, family_text FROM npc_characters) WHERE family IS NOT NULL GROUP BY family ORDER BY family",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows.iter().map(|r| (r.get("family"), r.get("text"))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_draft_follows_the_rules() {
        for kind in [NpcKind::Creature, NpcKind::Character] {
            let d = NpcDraft::new(kind);
            assert!(d.limit_problems().is_empty(), "{kind:?}: {:?}", d.limit_problems());
        }
    }

    #[test]
    fn problems_name_what_breaks_the_rules() {
        let mut d = NpcDraft::new(NpcKind::Character);
        d.special[0] = 11;
        d.health = Some(99);
        let p = d.limit_problems();
        assert!(p.iter().any(|l| l.starts_with("STR 11")));
        assert!(p.iter().any(|l| l.contains("total")));
        assert!(p.iter().any(|l| l.starts_with("HP is 99")));
        d.special[0] = 5;
        d.apply_derived();
        assert!(d.limit_problems().is_empty());
    }

    #[test]
    fn budgets_count_what_is_left() {
        let mut d = NpcDraft::new(NpcKind::Character);
        // level 1 Normal: 36 SPECIAL, 35 spent
        assert_eq!(d.budgets().attributes, 1);
        d.tags[7] = true;
        d.skills[7] = 3;
        assert_eq!(d.budgets().tags, 1);
        assert_eq!(d.budgets().skills, 5 + 1 - 1);
    }

    #[test]
    fn level_up_adds_wealth_and_rederives() {
        let mut d = NpcDraft::new(NpcKind::Character);
        d.items = vec!["Road Leathers".into(), "Wealth 1".into()];
        let g = d.level_up(3);
        assert_eq!(d.level, 4);
        assert_eq!(g.wealth, 1);
        assert_eq!(d.items[1], "Wealth 2");
        assert_eq!(d.health, Some(5 + 4));
        assert_eq!(d.budgets().attributes, 1 + g.attributes);
    }

    #[test]
    fn attack_tns_use_attribute_and_skill() {
        let mut d = NpcDraft::new(NpcKind::Creature);
        d.body = 7;
        d.melee = Some(3);
        let a = NpcAttack { name: "Bite".into(), attribute: Some("Body".into()), skill: Some("Melee".into()), tn: Some(10), ..Default::default() };
        assert_eq!(d.attack_tn(&a), Some(10));
        let mut c = NpcDraft::new(NpcKind::Character);
        c.special[5] = 7;
        c.skills[11] = 3;
        let b = NpcAttack { attribute: Some("AGI".into()), skill: Some("Small Guns".into()), ..Default::default() };
        assert_eq!(c.attack_tn(&b), Some(10));
    }

    #[test]
    fn files_round_trip() {
        let mut d = NpcDraft::new(NpcKind::Creature);
        d.name = "Glowing Mole Rat".into();
        d.id = Some("5".into());
        let text = export_npcs(&[d.clone()]);
        let back = parse_npc_file(&text).unwrap();
        d.id = None;
        assert_eq!(back, vec![d]);
        assert!(parse_npc_file("{\"format\":\"x\",\"version\":1,\"npcs\":[]}").is_err());
    }
}
