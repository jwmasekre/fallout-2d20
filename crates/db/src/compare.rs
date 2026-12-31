//! What's different between two versions of a character, in words: what the GM
//! reads before accepting changes a player made offline (8.25.3).

use std::collections::{BTreeMap, HashMap};

use fallout_core::needs::{Need, DEHYDRATION};
use fallout_core::{Attribute, CharacterRecord, OwnedApparel};
use serde_json::Value;

use crate::rows::INJURY_SLOT_NAMES;
use crate::{sync_text, Db, DbError};

/// One part of the character, with a line for each thing that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub part: &'static str,
    pub lines: Vec<String>,
}

type Names = HashMap<i64, String>;

fn name(names: &Names, id: i64) -> String {
    match names.get(&id) {
        Some(n) if !n.trim().is_empty() => n.clone(),
        _ => format!("something this app doesn't know (number {id})"),
    }
}

fn number(lines: &mut Vec<String>, what: &str, old: i64, new: i64) {
    if old != new {
        lines.push(format!("{what}: {old} -> {new}"));
    }
}

fn words(lines: &mut Vec<String>, what: &str, old: &str, new: &str) {
    if old != new {
        let shown = |s: &str| if s.trim().is_empty() { "none".to_string() } else { s.to_string() };
        lines.push(format!("{what}: {} -> {}", shown(old), shown(new)));
    }
}

/// How many there were of each and how many there are now, by name.
fn counts(lines: &mut Vec<String>, old: impl Iterator<Item = (String, i64)>, new: impl Iterator<Item = (String, i64)>) {
    let mut all: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    old.for_each(|(what, n)| all.entry(what).or_default().0 += n);
    new.for_each(|(what, n)| all.entry(what).or_default().1 += n);
    for (what, (was, is)) in all {
        number(lines, &what, was, is);
    }
}

/// Things there may be several of, that came or went.
fn came_and_went(lines: &mut Vec<String>, old: &[String], new: &[String]) {
    let (gone, come) = apart(old, new);
    lines.extend(gone.iter().map(|x| format!("- {x}")));
    lines.extend(come.iter().map(|x| format!("+ {x}")));
}

/// What's only in the one, and what's only in the other.
fn apart<T: PartialEq + Clone>(old: &[T], new: &[T]) -> (Vec<T>, Vec<T>) {
    let mut come = new.to_vec();
    let mut gone = Vec::new();
    for x in old {
        match come.iter().position(|y| y == x) {
            Some(i) => {
                come.remove(i);
            }
            None => gone.push(x.clone()),
        }
    }
    (gone, come)
}

/// Items as (id, how it is): one that's only been changed is one line.
fn items(lines: &mut Vec<String>, old: &[(i64, String)], new: &[(i64, String)]) {
    let (gone, mut come) = apart(old, new);
    for (id, was) in gone {
        match come.iter().position(|(i, _)| *i == id) {
            Some(i) => lines.push(format!("{was} -> {}", come.remove(i).1)),
            None => lines.push(format!("- {was}")),
        }
    }
    lines.extend(come.iter().map(|(_, x)| format!("+ {x}")));
}

fn with(name: String, extras: Vec<String>) -> String {
    if extras.is_empty() { name } else { format!("{name} ({})", extras.join(", ")) }
}

fn lines_of(text: &str) -> Vec<String> {
    text.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

impl Db {
    /// What `new` would change about `old`. Never empty when anything the
    /// character file holds is different.
    pub async fn character_changes(&self, old: &CharacterRecord, new: &CharacterRecord) -> Result<Vec<Change>, DbError> {
        let n = self.load_item_names().await?;
        let (origins, traits, backgrounds, perks) =
            (self.names_of("origins").await?, self.names_of("traits").await?, self.names_of("backgrounds").await?, self.names_of("perks").await?);
        let (diseases, recipes, apparel_mods) =
            (self.names_of("diseases").await?, self.names_of("recipes").await?, self.names_of("apparel_mods").await?);
        let (weapon_legends, armor_legends) = (self.names_of("weapon_legendary").await?, self.names_of("armor_legendary").await?);

        // each part, with the keys of the character file it speaks for
        let mut parts: Vec<(&'static str, &[&str], Vec<String>)> = Vec::new();

        let mut l = Vec::new();
        words(&mut l, "name", &old.name, &new.name);
        words(&mut l, "origin", &name(&origins, old.origin_id), &name(&origins, new.origin_id));
        let background = |r: &CharacterRecord| r.background_id.map(|b| name(&backgrounds, b)).unwrap_or_default();
        words(&mut l, "background", &background(old), &background(new));
        if old.accepted != new.accepted {
            l.push(if new.accepted { "finished being created" } else { "back to being created" }.into());
        }
        let list = |names: &Names, ids: &[i64]| ids.iter().map(|id| name(names, *id)).collect::<Vec<_>>();
        came_and_went(&mut l, &list(&traits, &old.trait_ids), &list(&traits, &new.trait_ids));
        parts.push(("who they are", &["name", "origin_id", "background_id", "accepted", "traits"], l));

        let mut l = Vec::new();
        number(&mut l, "level", old.level.into(), new.level.into());
        number(&mut l, "xp", old.xp as i64, new.xp as i64);
        parts.push(("level", &["level", "xp"], l));

        let mut l = Vec::new();
        for a in Attribute::ALL {
            number(&mut l, a.name(), old.special.map_or(0, |s| s[a].into()), new.special.map_or(0, |s| s[a].into()));
        }
        let attributes = |list: &[Attribute], what: &str| list.iter().map(|a| format!("{what}: {}", a.name())).collect::<Vec<_>>();
        came_and_went(&mut l, &attributes(&old.gifted, "Gifted"), &attributes(&new.gifted, "Gifted"));
        came_and_went(&mut l, &attributes(&old.trained, "Intense Training"), &attributes(&new.trained, "Intense Training"));
        parts.push(("S.P.E.C.I.A.L.", &["special", "gifted", "trained"], l));

        let mut l = Vec::new();
        let ranks = |r: &CharacterRecord| r.skill_ranks.iter().flat_map(|s| s.iter().map(|(s, n)| (s.name().to_string(), n.into())).collect::<Vec<_>>()).collect::<Vec<_>>();
        counts(&mut l, ranks(old).into_iter(), ranks(new).into_iter());
        let tags = |r: &CharacterRecord| r.tags.iter().map(|(s, _)| format!("tag: {}", s.name())).collect::<Vec<_>>();
        came_and_went(&mut l, &tags(old), &tags(new));
        let skilled = |r: &CharacterRecord| r.skilled.iter().map(|c| format!("Skilled: {}", c.label())).collect::<Vec<_>>();
        came_and_went(&mut l, &skilled(old), &skilled(new));
        parts.push(("skills", &["skill_ranks", "tags", "skilled"], l));

        let mut l = Vec::new();
        let taken = |r: &CharacterRecord| r.perks.iter().map(|(id, n)| (format!("{}, ranks", name(&perks, *id)), i64::from(*n))).collect::<Vec<_>>();
        counts(&mut l, taken(old).into_iter(), taken(new).into_iter());
        let choices = |r: &CharacterRecord| r.perk_choices.iter().map(|(id, what)| format!("{}: {what}", name(&perks, *id))).collect::<Vec<_>>();
        came_and_went(&mut l, &choices(old), &choices(new));
        let reading = |r: &CharacterRecord| r.reading.iter().map(|(id, level)| format!("read about {} at level {level}", name(&perks, *id))).collect::<Vec<_>>();
        came_and_went(&mut l, &reading(old), &reading(new));
        parts.push(("perks", &["perks", "perk_choices", "flagged", "reading"], l));

        let mut l = Vec::new();
        let weapons = |r: &CharacterRecord| {
            let one = |w: &fallout_core::WeaponItem| {
                let mut extras: Vec<String> = w.legendary_id.iter().map(|x| format!("legendary: {}", name(&weapon_legends, *x))).collect();
                extras.extend(w.mod_ids.iter().map(|m| name(&n.weapon_mods, *m)));
                extras.extend(w.ammo_id.iter().map(|a| format!("loaded with {}", name(&n.ammo, *a))));
                (w.weapon_id, with(name(&n.weapons, w.weapon_id), extras))
            };
            r.weapons.iter().map(one).collect::<Vec<_>>()
        };
        items(&mut l, &weapons(old), &weapons(new));
        parts.push(("weapons", &["weapons"], l));

        let mut l = Vec::new();
        let apparel = |r: &CharacterRecord| {
            let one = |a: &OwnedApparel| {
                let mut extras: Vec<String> = Vec::new();
                if a.equipped {
                    extras.push("worn".into());
                }
                match a.legendary_id {
                    Some(x) => extras.push(format!("legendary: {}", name(&armor_legends, x))),
                    None if a.legendary => extras.push("legendary".into()),
                    None => {}
                }
                extras.extend(a.mod_ids.iter().map(|m| name(&apparel_mods, *m)));
                if let Some(frame) = a.on_frame.and_then(|i| r.apparel.get(i)) {
                    extras.push(format!("on the {}", name(&n.apparel, frame.apparel_id)));
                }
                if a.health_lost != 0 {
                    extras.push(format!("{} damage", a.health_lost));
                }
                (a.apparel_id, with(name(&n.apparel, a.apparel_id), extras))
            };
            r.apparel.iter().map(one).collect::<Vec<_>>()
        };
        items(&mut l, &apparel(old), &apparel(new));
        let modules = |r: &CharacterRecord| {
            let one = |m: &fallout_core::OwnedModule| {
                (m.module_id, with(name(&n.robot_modules, m.module_id), if m.equipped { vec!["installed".into()] } else { Vec::new() }))
            };
            r.modules.iter().map(one).collect::<Vec<_>>()
        };
        items(&mut l, &modules(old), &modules(new));
        parts.push(("apparel", &["apparel", "modules"], l));

        let mut l = Vec::new();
        number(&mut l, "caps", old.caps, new.caps);
        for (names, was, is) in [(&n.ammo, &old.ammo, &new.ammo), (&n.consumables, &old.consumables, &new.consumables), (&n.gear, &old.gear, &new.gear)] {
            let named = |list: &[(i64, u32)]| list.iter().map(|(id, q)| (name(names, *id), i64::from(*q))).collect::<Vec<_>>();
            counts(&mut l, named(was).into_iter(), named(is).into_iter());
        }
        for (names, was, is) in [(&n.weapon_mods, &old.weapon_mods, &new.weapon_mods), (&apparel_mods, &old.apparel_mods, &new.apparel_mods)] {
            let named = |list: &[fallout_core::CarriedMod]| list.iter().map(|m| (format!("loose mod {}", name(names, m.mod_id)), i64::from(m.quantity))).collect::<Vec<_>>();
            counts(&mut l, named(was).into_iter(), named(is).into_iter());
        }
        for (i, what) in ["common junk", "uncommon junk", "rare junk"].into_iter().enumerate() {
            number(&mut l, what, old.junk[i], new.junk[i]);
        }
        let materials = |r: &CharacterRecord| r.materials.iter().map(|(m, q)| (format!("junk known to be {}", m.name()), i64::from(*q))).collect::<Vec<_>>();
        counts(&mut l, materials(old).into_iter(), materials(new).into_iter());
        came_and_went(&mut l, &old.misc, &new.misc);
        let known = |r: &CharacterRecord| list(&recipes, &r.recipes).into_iter().map(|x| format!("recipe: {x}")).collect::<Vec<_>>();
        came_and_went(&mut l, &known(old), &known(new));
        parts.push((
            "carried",
            &["caps", "ammo", "consumables", "gear", "weapon_mods", "apparel_mods", "junk", "materials", "misc", "recipes"],
            l,
        ));

        let mut l = Vec::new();
        number(&mut l, "HP", old.current_health, new.current_health);
        number(&mut l, "luck points", old.luck_points, new.luck_points);
        number(&mut l, "radiation", old.rad_points, new.rad_points);
        for (i, place) in INJURY_SLOT_NAMES.iter().enumerate() {
            number(&mut l, &format!("injuries, {place}"), old.injuries[i], new.injuries[i]);
        }
        for (i, need) in Need::ALL.into_iter().enumerate() {
            let state = |r: &CharacterRecord| need.states()[need.clamp(r.needs.states[i]) as usize];
            words(&mut l, need.name(), state(old), state(new));
            number(&mut l, &format!("fatigue from {}", need.name()), old.needs.fatigue[i], new.needs.fatigue[i]);
        }
        number(&mut l, "fatigue from exposure", old.needs.exposure, new.needs.exposure);
        let symptoms = |r: &CharacterRecord| {
            let has = |(i, _): &(usize, &(&str, &str))| r.needs.symptoms & (1 << *i) != 0;
            DEHYDRATION.iter().enumerate().filter(has).map(|(_, (what, _))| format!("dehydration: {what}")).collect::<Vec<_>>()
        };
        came_and_went(&mut l, &symptoms(old), &symptoms(new));
        let addicted = |r: &CharacterRecord| list(&n.consumables, &r.addictions).into_iter().map(|x| format!("addiction: {x}")).collect::<Vec<_>>();
        came_and_went(&mut l, &addicted(old), &addicted(new));
        let ill = |r: &CharacterRecord| list(&diseases, &r.diseases).into_iter().map(|x| format!("disease: {x}")).collect::<Vec<_>>();
        came_and_went(&mut l, &ill(old), &ill(new));
        // (a file that says nothing about effects leaves them alone)
        if let Some(is) = &new.effects {
            let was = old.effects.as_deref().unwrap_or_default();
            let told = |list: &[fallout_core::NewEffect]| list.iter().map(|e| with(format!("effect: {}", e.name), e.effects.clone())).collect::<Vec<_>>();
            came_and_went(&mut l, &told(was), &told(is));
        }
        parts.push((
            "condition",
            &["current_health", "luck_points", "rad_points", "injuries", "needs", "fatigue", "dehydration", "addictions", "diseases", "effects"],
            l,
        ));

        let mut l = Vec::new();
        came_and_went(&mut l, &lines_of(&old.notes), &lines_of(&new.notes));
        parts.push(("notes", &["notes"], l));

        // whatever the words above don't cover is at least mentioned
        let file = |r: &CharacterRecord| serde_json::from_str::<Value>(&sync_text(r)).map(|v| v["character"].clone()).unwrap_or_default();
        let (was, mut is) = (file(old), file(new));
        if new.effects.is_none() {
            is["effects"] = was["effects"].clone();
        }
        for (part, keys, lines) in &mut parts {
            if lines.is_empty() && keys.iter().any(|k| was[*k] != is[*k]) {
                lines.push(format!("small differences in {part}, such as the order"));
            }
        }
        let keys = |v: &Value| v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let mut others: Vec<String> = keys(&was).into_iter().chain(keys(&is)).filter(|k| was[k.as_str()] != is[k.as_str()]).collect();
        others.retain(|k| !parts.iter().any(|(_, keys, _)| keys.contains(&k.as_str())));
        others.sort();
        others.dedup();
        parts.push(("other", &[], others));

        Ok(parts.into_iter().filter(|(_, _, lines)| !lines.is_empty()).map(|(part, _, lines)| Change { part, lines }).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_item_is_one_line() {
        let had = [(1, "Pipe Gun".to_string()), (1, "Pipe Gun".to_string()), (2, "Knife".to_string())];
        let has = [(1, "Pipe Gun".to_string()), (1, "Pipe Gun (Scope)".to_string()), (3, "Bat".to_string())];
        let mut lines = Vec::new();
        items(&mut lines, &had, &has);
        assert_eq!(lines, ["Pipe Gun -> Pipe Gun (Scope)", "- Knife", "+ Bat"]);
    }

    #[test]
    fn counts_go_by_name() {
        let one = |n: i64| [("Stimpak".to_string(), n)].into_iter();
        let mut lines = Vec::new();
        counts(&mut lines, one(3), one(1));
        counts(&mut lines, one(2), one(2));
        assert_eq!(lines, ["Stimpak: 3 -> 1"]);
    }
}
