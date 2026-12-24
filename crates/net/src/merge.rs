//! Two people changed a character at once: put both changes together.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// What only makes sense together, with a name for it. Anything else goes key
/// by key.
const GROUPS: [(&str, &[&str]); 5] = [
    (
        "the build (level, SPECIAL, skills and perks)",
        &[
            "level", "origin_id", "background_id", "accepted", "traits", "special", "gifted", "trained", "skill_ranks",
            "tags", "skilled", "perks", "flagged", "perk_choices",
        ],
    ),
    // a mod is either on the item or carried
    ("weapons", &["weapons", "weapon_mods"]),
    ("apparel", &["apparel", "apparel_mods"]),
    ("junk", &["junk", "materials"]),
    ("hunger, thirst and sleep", &["needs", "fatigue", "dehydration"]),
];

/// The character itself, out of a character file.
pub fn content(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(text).ok()?.get_mut("character")?.take() {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// Equal revisions, same character, whichever version of the app wrote it.
pub fn rev(text: &str) -> String {
    let content = content(text).map(|m| Value::Object(m).to_string()).unwrap_or_default();
    URL_SAFE_NO_PAD.encode(Sha256::digest(content.as_bytes()))[..22].to_string()
}

fn same(a: &Map<String, Value>, b: &Map<String, Value>, keys: &[&str]) -> bool {
    keys.iter().all(|k| a.get(*k) == b.get(*k))
}

/// Everything in the characters, in the groups that go together.
fn parts<'a>(maps: &[&'a Map<String, Value>]) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = GROUPS.iter().map(|(name, keys)| (*name, keys.to_vec())).collect();
    for key in maps.iter().flat_map(|m| m.keys()) {
        if !out.iter().any(|(_, keys)| keys.contains(&key.as_str())) {
            out.push((key, vec![key]));
        }
    }
    out
}

/// Was the last change to `keys`, over these versions, made by a GM? The
/// first version is the one both sides started from.
fn gm_last(versions: &[(Map<String, Value>, bool)], keys: &[&str]) -> bool {
    versions.windows(2).rev().find(|w| !same(&w[0].0, &w[1].0, keys)).is_some_and(|w| w[1].1)
}

pub struct Merged {
    pub text: String,
    /// Changed on both sides, and the stored one was kept.
    pub kept_theirs: Vec<String>,
}

/// `incoming` was made from the first of `versions` (each with whether a GM
/// wrote it); the last is what's stored now. A change made on one side only is
/// kept. Where both changed the same thing the GM's wins, and between two
/// others the later.
pub fn merge(versions: &[(Map<String, Value>, bool)], incoming: &str, by_gm: bool) -> Option<Merged> {
    let mut doc: Value = serde_json::from_str(incoming).ok()?;
    let new = doc.get("character")?.as_object()?.clone();
    let (base, current) = (&versions.first()?.0, &versions.last()?.0);
    let mut out = new.clone();
    let mut kept_theirs = Vec::new();
    for (name, keys) in parts(&[base, current, &new]) {
        if same(base, current, &keys) || same(current, &new, &keys) {
            continue;
        }
        let both = !same(base, &new, &keys);
        if both && (by_gm || !gm_last(versions, &keys)) {
            continue;
        }
        for k in &keys {
            match current.get(*k) {
                Some(v) => out.insert(k.to_string(), v.clone()),
                None => out.remove(*k),
            };
        }
        if both {
            kept_theirs.push(name.replace('_', " "));
        }
    }
    doc["character"] = Value::Object(out);
    Some(Merged { text: doc.to_string(), kept_theirs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(v: Value) -> String {
        json!({"format": "x", "app_version": "1", "character": v}).to_string()
    }

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn changes_to_different_things_are_both_kept() {
        let versions = [(map(json!({"caps": 1, "xp": 0, "notes": ""})), false), (map(json!({"caps": 1, "xp": 100, "notes": ""})), true)];
        let m = merge(&versions, &file(json!({"caps": 9, "xp": 0, "notes": "hi"})), false).unwrap();
        assert_eq!(content(&m.text).unwrap(), map(json!({"caps": 9, "xp": 100, "notes": "hi"})));
        assert!(m.kept_theirs.is_empty());
    }

    #[test]
    fn the_gm_wins_whoever_was_first() {
        let base = (map(json!({"current_health": 10})), false);
        let gm_stored = [base.clone(), (map(json!({"current_health": 3})), true)];
        let m = merge(&gm_stored, &file(json!({"current_health": 8})), false).unwrap();
        assert_eq!(content(&m.text).unwrap()["current_health"], 3);
        assert_eq!(m.kept_theirs, ["current health"]);
        let player_stored = [base, (map(json!({"current_health": 8})), false)];
        let m = merge(&player_stored, &file(json!({"current_health": 3})), true).unwrap();
        assert_eq!(content(&m.text).unwrap()["current_health"], 3);
        // a player's two devices: the later one
        let m = merge(&player_stored, &file(json!({"current_health": 5})), false).unwrap();
        assert_eq!(content(&m.text).unwrap()["current_health"], 5);
        assert!(m.kept_theirs.is_empty());
    }

    #[test]
    fn whose_change_it_was_is_known_through_several_saves() {
        // the GM set the caps, then the player's phone changed the notes
        let versions = [
            (map(json!({"caps": 1, "notes": ""})), false),
            (map(json!({"caps": 50, "notes": ""})), true),
            (map(json!({"caps": 50, "notes": "a"})), false),
        ];
        let m = merge(&versions, &file(json!({"caps": 2, "notes": "b"})), false).unwrap();
        assert_eq!(content(&m.text).unwrap(), map(json!({"caps": 50, "notes": "b"})));
        assert_eq!(m.kept_theirs, ["caps"]);
    }

    #[test]
    fn a_build_is_never_mixed() {
        let versions = [
            (map(json!({"level": 1, "perks": [], "special": [5]})), false),
            (map(json!({"level": 1, "perks": [], "special": [6]})), true),
        ];
        let m = merge(&versions, &file(json!({"level": 2, "perks": [[1, 1]], "special": [5]})), false).unwrap();
        assert_eq!(content(&m.text).unwrap(), map(json!({"level": 1, "perks": [], "special": [6]})));
        assert_eq!(m.kept_theirs.len(), 1);
    }

    #[test]
    fn revisions_ignore_who_wrote_the_file() {
        let a = json!({"app_version": "1", "character": {"caps": 1}}).to_string();
        let b = json!({"app_version": "2", "character": {"caps": 1}}).to_string();
        assert_eq!(rev(&a), rev(&b));
        assert_ne!(rev(&a), rev(&a.replace(":1}", ":2}")));
    }
}
