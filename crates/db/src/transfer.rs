//! Character files: a `CharacterRecord` as JSON, and back.
//!
//! Items, perks, traits and so on are stored by their database ids, so a
//! file only imports cleanly into a database with the same catalog. Player
//! and party are not carried over: an imported character belongs to the
//! default "no player" and "no party" until moved.

use fallout_core::{
    Attribute, CarriedMod, CharacterRecord, NewEffect, OwnedApparel, OwnedModule, Skill, SkillSet, SkilledChoice, Special,
    TagSource, WeaponItem, INJURY_SLOTS,
};
use serde_json::{json, Map, Value};

use crate::{new_id, DbError, NIL_ID};

pub const FORMAT_NAME: &str = "fallout_2d20_character";
const FORMAT_VERSION: i64 = 1;

fn bad(msg: impl Into<String>) -> DbError {
    DbError::Invalid(msg.into())
}

// ------------------------------------------------------------------ export

fn pairs(items: &[(i64, u32)]) -> Value {
    Value::Array(items.iter().map(|(id, n)| json!([id, n])).collect())
}

/// The file contents for a character. `player` and `party` are names, kept
/// for people reading the file.
pub fn export_character(r: &CharacterRecord, player: &str, party: &str) -> String {
    let special = r.special.map(|s| Attribute::ALL.iter().map(|a| s[*a]).collect::<Vec<i32>>());
    let ranks = r.skill_ranks.map(|set| {
        let mut m = Map::new();
        for (skill, n) in set.iter() {
            m.insert(skill.id().to_string(), json!(n));
        }
        Value::Object(m)
    });
    let tags: Vec<Value> = r
        .tags
        .iter()
        .map(|(skill, source)| {
            let (kind, id) = match source {
                TagSource::Base => ("base", 0),
                TagSource::Trait(id) => ("trait", *id),
                TagSource::Perk(id) => ("perk", *id),
            };
            json!({"skill": skill.id(), "source": kind, "id": id})
        })
        .collect();
    let skilled: Vec<Value> = r
        .skilled
        .iter()
        .map(|c| match c {
            SkilledChoice::One(a) => json!([a.id()]),
            SkilledChoice::Two(a, b) => json!([a.id(), b.id()]),
        })
        .collect();
    let mut doc = json!({
        "format": FORMAT_NAME,
        "format_version": FORMAT_VERSION,
        "app_version": env!("CARGO_PKG_VERSION"),
        "character": {
            "name": r.name,
            "player": player,
            "party": party,
            "xp": r.xp,
            "level": r.level,
            "origin_id": r.origin_id,
            "background_id": r.background_id,
            "accepted": r.accepted,
            "traits": r.trait_ids,
            "special": special,
            "gifted": r.gifted.iter().map(|a| a.id()).collect::<Vec<_>>(),
            "trained": r.trained.iter().map(|a| a.id()).collect::<Vec<_>>(),
            "skill_ranks": ranks,
            "tags": tags,
            "skilled": skilled,
            "perks": pairs(&r.perks),
            "flagged": r.flagged,
            "perk_choices": r.perk_choices.iter().map(|(id, s)| json!([id, s])).collect::<Vec<_>>(),
            "weapons": r.weapons.iter().map(|w| json!({"id": w.weapon_id, "mods": w.mod_ids, "legendary": w.legendary_id, "ammo": w.ammo_id})).collect::<Vec<_>>(),
            "apparel": r.apparel.iter().map(|a| json!({"id": a.apparel_id, "equipped": a.equipped, "legendary": a.legendary, "mods": a.mod_ids, "frame": a.on_frame, "legendary_id": a.legendary_id, "health_lost": a.health_lost})).collect::<Vec<_>>(),
            "modules": r.modules.iter().map(|m| json!({"id": m.module_id, "equipped": m.equipped})).collect::<Vec<_>>(),
            "consumables": pairs(&r.consumables),
            "gear": pairs(&r.gear),
            "ammo": pairs(&r.ammo),
            "weapon_mods": carried(&r.weapon_mods),
            "apparel_mods": carried(&r.apparel_mods),
            "addictions": r.addictions,
            "diseases": r.diseases,
            "recipes": r.recipes,
            "caps": r.caps,
            "misc": r.misc,
            "junk": r.junk,
            "materials": r.materials.iter().map(|(m, n)| json!([m.name(), n])).collect::<Vec<_>>(),
            "notes": r.notes,
            "luck_points": r.luck_points,
            "current_health": r.current_health,
            "rad_points": r.rad_points,
            "injuries": r.injuries,
            "needs": [r.needs.states[0], r.needs.states[1], r.needs.states[2], r.needs.exposure],
            "fatigue": r.needs.fatigue,
            "dehydration": r.needs.symptoms,
        }
    });
    // (characters who have read nothing stay as they were in older files)
    if !r.reading.is_empty() {
        doc["character"]["reading"] = r.reading.iter().map(|(perk, level)| json!([perk, level])).collect();
    }
    if let Some(effects) = &r.effects {
        doc["character"]["effects"] = effects
            .iter()
            .map(|e| json!({"consumable": e.consumable_id, "name": e.name, "effects": e.effects, "duration": e.duration}))
            .collect();
    }
    serde_json::to_string_pretty(&doc).unwrap_or_default()
}

fn carried(items: &[CarriedMod]) -> Vec<Value> {
    items
        .iter()
        .map(|m| json!({"id": m.mod_id, "for": m.for_id, "quantity": m.quantity}))
        .collect()
}

// ------------------------------------------------------------------ import

fn carried_list(c: &Value, key: &str) -> Result<Vec<CarriedMod>, DbError> {
    let Some(items) = c.get(key) else {
        return Ok(Vec::new());
    };
    let items = items.as_array().ok_or_else(|| bad(format!("\"{key}\" should be a list")))?;
    let mut out = Vec::new();
    for m in items {
        out.push(CarriedMod {
            mod_id: int(field(m, "id")?, "mod id")?,
            for_id: m.get("for").and_then(Value::as_i64),
            quantity: int(field(m, "quantity")?, "mod quantity")?.max(0) as u32,
        });
    }
    Ok(out)
}

fn field<'a>(obj: &'a Value, key: &str) -> Result<&'a Value, DbError> {
    obj.get(key).ok_or_else(|| bad(format!("the file has no \"{key}\"")))
}

fn int(v: &Value, what: &str) -> Result<i64, DbError> {
    v.as_i64().ok_or_else(|| bad(format!("{what} should be a whole number")))
}

fn list<'a>(obj: &'a Value, key: &str) -> Result<&'a Vec<Value>, DbError> {
    field(obj, key)?.as_array().ok_or_else(|| bad(format!("\"{key}\" should be a list")))
}

fn ints(obj: &Value, key: &str) -> Result<Vec<i64>, DbError> {
    list(obj, key)?.iter().map(|v| int(v, key)).collect()
}

fn pair_list(obj: &Value, key: &str) -> Result<Vec<(i64, u32)>, DbError> {
    list(obj, key)?
        .iter()
        .map(|v| {
            let a = v.as_array().filter(|a| a.len() == 2).ok_or_else(|| bad(format!("\"{key}\" has a bad entry")))?;
            let n = int(&a[1], key)?;
            if n < 0 {
                return Err(bad(format!("\"{key}\" has a negative quantity")));
            }
            Ok((int(&a[0], key)?, n as u32))
        })
        .collect()
}

fn attribute(id: i64) -> Result<Attribute, DbError> {
    Attribute::from_id(id).ok_or_else(|| bad(format!("unknown attribute {id}")))
}

fn skill(id: i64) -> Result<Skill, DbError> {
    Skill::from_id(id).ok_or_else(|| bad(format!("unknown skill {id}")))
}

fn fixed<const N: usize>(obj: &Value, key: &str) -> Result<[i64; N], DbError> {
    let values = ints(obj, key)?;
    <[i64; N]>::try_from(values).map_err(|_| bad(format!("\"{key}\" should have {N} numbers")))
}

/// Reads a character file. The result has a new id and belongs to the
/// default player and party; the caller inserts it.
pub fn import_character(text: &str) -> Result<CharacterRecord, DbError> {
    let doc: Value = serde_json::from_str(text).map_err(|e| bad(format!("not a valid JSON file: {e}")))?;
    if doc.get("format").and_then(Value::as_str) != Some(FORMAT_NAME) {
        return Err(bad("this is not a fallout_2d20 character file"));
    }
    let file_version = doc.get("format_version").and_then(Value::as_i64).unwrap_or(0);
    if file_version != FORMAT_VERSION {
        return Err(bad(format!("unsupported file version {file_version}")));
    }
    let c = field(&doc, "character")?;

    let origin_id = int(field(c, "origin_id")?, "origin_id")?;
    let mut r = CharacterRecord::new(new_id(), NIL_ID.to_string(), NIL_ID.to_string(), origin_id);
    r.name = field(c, "name")?.as_str().unwrap_or_default().to_string();
    r.xp = int(field(c, "xp")?, "xp")?.max(0) as u64;
    r.level = int(field(c, "level")?, "level")?.max(1) as u32;
    r.background_id = field(c, "background_id")?.as_i64();
    r.accepted = field(c, "accepted")?.as_bool().unwrap_or(false);
    r.trait_ids = ints(c, "traits")?;

    r.special = match field(c, "special")? {
        Value::Null => None,
        v => {
            let values: Vec<i32> = v
                .as_array()
                .ok_or_else(|| bad("\"special\" should be a list"))?
                .iter()
                .map(|n| int(n, "special").map(|n| n as i32))
                .collect::<Result<_, _>>()?;
            let values = <[i32; 7]>::try_from(values).map_err(|_| bad("\"special\" should have 7 numbers"))?;
            Some(Special::new(values))
        }
    };
    r.gifted = ints(c, "gifted")?.into_iter().map(attribute).collect::<Result<_, _>>()?;
    r.trained = ints(c, "trained")?.into_iter().map(attribute).collect::<Result<_, _>>()?;

    r.skill_ranks = match field(c, "skill_ranks")? {
        Value::Null => None,
        Value::Object(map) => {
            let mut set = SkillSet::new();
            for (key, value) in map {
                let id: i64 = key.parse().map_err(|_| bad("bad skill id in \"skill_ranks\""))?;
                set[skill(id)?] = int(value, "skill rank")? as i32;
            }
            Some(set)
        }
        _ => return Err(bad("\"skill_ranks\" should be an object")),
    };
    for t in list(c, "tags")? {
        let s = skill(int(field(t, "skill")?, "tag skill")?)?;
        let id = int(field(t, "id")?, "tag id")?;
        let source = match field(t, "source")?.as_str() {
            Some("base") => TagSource::Base,
            Some("trait") => TagSource::Trait(id),
            Some("perk") => TagSource::Perk(id),
            _ => return Err(bad("bad tag source")),
        };
        r.tags.push((s, source));
    }
    for entry in list(c, "skilled")? {
        let ids: Vec<i64> = entry
            .as_array()
            .ok_or_else(|| bad("bad \"skilled\" entry"))?
            .iter()
            .map(|v| int(v, "skilled"))
            .collect::<Result<_, _>>()?;
        r.skilled.push(match ids.as_slice() {
            [a] => SkilledChoice::One(skill(*a)?),
            [a, b] => SkilledChoice::Two(skill(*a)?, skill(*b)?),
            _ => return Err(bad("bad \"skilled\" entry")),
        });
    }

    r.perks = pair_list(c, "perks")?;
    r.flagged = ints(c, "flagged")?;
    for entry in list(c, "perk_choices")? {
        let a = entry.as_array().filter(|a| a.len() == 2).ok_or_else(|| bad("bad \"perk_choices\" entry"))?;
        r.perk_choices.push((int(&a[0], "perk choice")?, a[1].as_str().unwrap_or_default().to_string()));
    }
    for w in list(c, "weapons")? {
        r.weapons.push(WeaponItem {
            weapon_id: int(field(w, "id")?, "weapon id")?,
            mod_ids: ints(w, "mods")?,
            legendary_id: w.get("legendary").and_then(Value::as_i64),
            ammo_id: w.get("ammo").and_then(Value::as_i64),
        });
    }
    for a in list(c, "apparel")? {
        r.apparel.push(OwnedApparel {
            apparel_id: int(field(a, "id")?, "apparel id")?,
            equipped: field(a, "equipped")?.as_bool().unwrap_or(false),
            legendary: field(a, "legendary")?.as_bool().unwrap_or(false),
            // apparel mods arrived in 1.7.0; older files have none
            mod_ids: if a.get("mods").is_some() { ints(a, "mods")? } else { Vec::new() },
            // frames and legendary effects arrived in 1.8.0
            on_frame: a.get("frame").and_then(Value::as_u64).map(|i| i as usize),
            legendary_id: a.get("legendary_id").and_then(Value::as_i64),
            health_lost: a.get("health_lost").and_then(Value::as_i64).unwrap_or(0).max(0),
        });
    }
    for m in list(c, "modules")? {
        r.modules.push(OwnedModule {
            module_id: int(field(m, "id")?, "module id")?,
            equipped: field(m, "equipped")?.as_bool().unwrap_or(false),
        });
    }
    // a piece can only sit on a frame the file has
    let count = r.apparel.len();
    for a in &mut r.apparel {
        if a.on_frame.is_some_and(|f| f >= count) {
            a.on_frame = None;
        }
    }
    r.consumables = pair_list(c, "consumables")?;
    r.gear = pair_list(c, "gear")?;
    r.ammo = pair_list(c, "ammo")?;
    // carried mods arrived in 1.6.0; older files have none
    r.weapon_mods = carried_list(c, "weapon_mods")?;
    r.apparel_mods = carried_list(c, "apparel_mods")?;
    // addictions and diseases arrived in 1.8.0
    r.addictions = if c.get("addictions").is_some() { ints(c, "addictions")? } else { Vec::new() };
    r.diseases = if c.get("diseases").is_some() { ints(c, "diseases")? } else { Vec::new() };
    // found recipes arrived in 3.5.0
    r.recipes = if c.get("recipes").is_some() { ints(c, "recipes")? } else { Vec::new() };

    // what they've read arrived in 8.4.0
    if c.get("reading").is_some() {
        r.reading = pair_list(c, "reading")?;
    }

    // active effects arrived in 8.0.0; older files don't say
    if c.get("effects").is_some() {
        let mut effects = Vec::new();
        for e in list(c, "effects")? {
            let text = |key: &str| e.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            effects.push(NewEffect {
                consumable_id: e.get("consumable").and_then(Value::as_i64).unwrap_or(0),
                name: text("name"),
                effects: list(e, "effects")?.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
                duration: text("duration"),
            });
        }
        r.effects = Some(effects);
    }

    r.caps = int(field(c, "caps")?, "caps")?;
    r.misc = list(c, "misc")?.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    r.junk = fixed::<3>(c, "junk")?;
    // specific junk arrived in 5.3.0
    for v in c.get("materials").and_then(Value::as_array).into_iter().flatten() {
        let m = v.get(0).and_then(Value::as_str).and_then(fallout_core::junk::Material::named);
        if let (Some(m), Some(n)) = (m, v.get(1).and_then(Value::as_u64)) {
            r.materials.insert(m, n.min(u64::from(u32::MAX)) as u32);
        }
    }
    // never more than the totals
    for slot in 0..3 {
        let over = i64::from(fallout_core::junk::known(&r.materials, slot)) - r.junk[slot].max(0);
        fallout_core::junk::trim(&mut r.materials, slot, over.max(0) as u32);
    }
    r.notes = field(c, "notes")?.as_str().unwrap_or_default().to_string();
    r.luck_points = int(field(c, "luck_points")?, "luck_points")?;
    r.current_health = int(field(c, "current_health")?, "current_health")?;
    r.rad_points = int(field(c, "rad_points")?, "rad_points")?;
    r.injuries = fixed::<INJURY_SLOTS>(c, "injuries")?;
    let needs = fixed::<4>(c, "needs")?;
    for (i, need) in fallout_core::Need::ALL.iter().enumerate() {
        r.needs.states[i] = need.clamp(needs[i]);
    }
    r.needs.exposure = needs[3].max(0);
    // Fatigue per track arrived in 1.8.0; older files have none
    if c.get("fatigue").is_some() {
        r.needs.fatigue = fixed::<3>(c, "fatigue")?;
    }
    r.needs.symptoms = c.get("dehydration").and_then(Value::as_u64).unwrap_or(0).min(0x3ff) as u16;

    let mut parts = doc
        .get("app_version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .split('.')
        .map(|p| p.parse::<i64>().unwrap_or(0));
    r.version = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CharacterRecord {
        let mut r = CharacterRecord::new("x".into(), "p".into(), "g".into(), 6);
        r.name = "Test \"Quote\"".into();
        r.xp = 100;
        r.level = 2;
        r.background_id = Some(3);
        r.accepted = true;
        r.trait_ids = vec![7, 11];
        r.special = Some(Special::new([5, 6, 7, 8, 9, 4, 3]));
        r.gifted = vec![Attribute::Luck];
        r.trained = vec![Attribute::Strength];
        let mut ranks = SkillSet::new();
        ranks[Skill::Barter] = 2;
        ranks[Skill::Sneak] = 1;
        r.skill_ranks = Some(ranks);
        r.tags = vec![(Skill::Barter, TagSource::Base), (Skill::Sneak, TagSource::Trait(11))];
        r.skilled = vec![SkilledChoice::One(Skill::Sneak), SkilledChoice::Two(Skill::Barter, Skill::Speech)];
        r.perks = vec![(45, 2), (12, 1)];
        r.flagged = vec![12];
        r.perk_choices = vec![(45, "x".into())];
        r.weapons = vec![WeaponItem { weapon_id: 5, mod_ids: vec![1, 2], legendary_id: Some(3), ammo_id: Some(21) }];
        r.weapon_mods = vec![CarriedMod { mod_id: 3, for_id: Some(5), quantity: 2 }];
        r.apparel_mods = vec![CarriedMod { mod_id: 9, for_id: None, quantity: 1 }];
        r.addictions = vec![173, 170];
        r.diseases = vec![3, 3];
        r.apparel = vec![
            OwnedApparel { apparel_id: 127, equipped: true, legendary: false, mod_ids: vec![], on_frame: None, legendary_id: None, health_lost: 0 },
            OwnedApparel { apparel_id: 197, equipped: false, legendary: true, mod_ids: vec![4, 30], on_frame: Some(0), legendary_id: Some(2), health_lost: 3 },
        ];
        r.modules = vec![OwnedModule { module_id: 2, equipped: false }];
        r.consumables = vec![(4, 3)];
        r.gear = vec![(8, 1)];
        r.ammo = vec![(2, 12)];
        r.effects = Some(vec![NewEffect { consumable_id: 9, name: "Buffout".into(), effects: vec!["+2 HP".into()], duration: "S".into() }]);
        r.caps = 77;
        r.misc = vec!["a note".into()];
        r.junk = [1, 2, 3];
        r.materials = [(fallout_core::junk::Material::named("Acid").unwrap(), 2)].into();
        r.recipes = vec![4, 9];
        r.reading = vec![(205, 2), (177, 1)];
        r.notes = "line one\nline two".into();
        r.luck_points = 4;
        r.current_health = 11;
        r.injuries[3] = 1;
        r.needs = fallout_core::Needs { states: [0, 1, 4], fatigue: [0, 0, 2], exposure: 1, symptoms: 5, ..Default::default() };
        r
    }

    #[test]
    fn a_character_survives_export_and_import() {
        let original = sample();
        let text = export_character(&original, "someone", "a party");
        let mut back = import_character(&text).unwrap();
        // the importer gives its own id and the default player and party
        assert_ne!(back.id, original.id);
        assert_eq!(back.player_id, NIL_ID);
        back.id = original.id.clone();
        back.player_id = original.player_id.clone();
        back.party_id = original.party_id.clone();
        back.version = original.version;
        assert_eq!(back, original);
    }

    #[test]
    fn files_from_before_carried_mods_still_import() {
        let mut doc: Value = serde_json::from_str(&export_character(&sample(), "", "")).unwrap();
        let c = doc["character"].as_object_mut().unwrap();
        c.remove("weapon_mods");
        c.remove("apparel_mods");
        let back = import_character(&doc.to_string()).unwrap();
        assert!(back.weapon_mods.is_empty() && back.apparel_mods.is_empty());
        assert_eq!(back.weapons.len(), 1);
    }

    #[test]
    fn files_from_before_effects_say_nothing_about_them() {
        let mut doc: Value = serde_json::from_str(&export_character(&sample(), "", "")).unwrap();
        doc["character"].as_object_mut().unwrap().remove("effects");
        assert_eq!(import_character(&doc.to_string()).unwrap().effects, None);
    }

    #[test]
    fn a_character_without_special_or_skills_round_trips() {
        let mut r = CharacterRecord::new("x".into(), "p".into(), "g".into(), 6);
        r.name = "Early".into();
        let back = import_character(&export_character(&r, "", "")).unwrap();
        assert!(back.special.is_none() && back.skill_ranks.is_none());
        assert!(!back.accepted);
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        assert!(import_character("not json").is_err());
        assert!(import_character("{}").is_err());
        let text = export_character(&sample(), "", "").replace("\"format_version\": 1", "\"format_version\": 9");
        assert!(import_character(&text).unwrap_err().to_string().contains("version"));
        let text = export_character(&sample(), "", "").replace("\"gifted\": [\n      7\n    ]", "\"gifted\": [\n      99\n    ]");
        let _ = import_character(&text); // must not panic
    }
}
