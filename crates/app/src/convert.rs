//! An npc from a character, and what a new character can take from an npc
//! (4.5.3). The npc is a draft for the builder; the character goes through
//! creation with these as a start.

use fallout_core::{defenses, derive, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, Limb, OriginKind, Perk, Skill, SkillPlan};
use fallout_db::{Db, DbError, ItemDetails, ItemNames, NamedText, NpcAttack, NpcDraft, NpcKind, TraitRow, IMMUNE};
use tokio::runtime::Runtime;

use crate::review_page::weapon_rows;

/// `character_types` id for a Major character, the nearest to a player's.
const MAJOR: i64 = 3;

/// A saved character as an npc.
pub fn npc_of(runtime: &Runtime, db: &Db, character: &str) -> Result<NpcDraft, DbError> {
    let (record, perks, traits, details, names, origins, backgrounds) = runtime.block_on(async {
        Ok::<_, DbError>((
            db.load_character(character).await?,
            db.load_perks().await?,
            db.load_traits().await?,
            db.load_item_details().await?,
            db.load_item_names().await?,
            db.load_origins().await?,
            db.load_backgrounds().await?,
        ))
    })?;
    let facts = record.facts(|id| perks.iter().find(|p| p.id == id).map(|p| p.name.clone())).map(|f| details.geared(f, &record));
    let (Some(facts), Some(plan)) = (facts, record.plan()) else {
        return Err(DbError::Invalid(format!("{} isn't finished yet", record.name)));
    };
    let mut from: Vec<String> = origins.iter().filter(|o| o.id == record.origin_id).map(|o| o.name.clone()).collect();
    from.extend(backgrounds.iter().filter(|b| Some(b.id) == record.background_id).map(|b| b.name.clone()));
    let worn = details.worn_set(&record.apparel);
    let mut d = draft_of(&record, &facts, &plan, &worn, &details, &names);
    d.description = (!from.is_empty()).then(|| format!("Once a player's character: {}.", from.join(", ")));
    d.abilities = abilities(&record, &perks, &traits);
    Ok(d)
}

/// Traits and perks, with what they do at their rank.
fn abilities(r: &CharacterRecord, perks: &[Perk], traits: &[TraitRow]) -> Vec<NamedText> {
    let traits = r.trait_ids.iter().filter_map(|id| traits.iter().find(|t| t.id == *id)).map(|t| (t.name.clone(), t.description.clone()));
    let perks = r.perks.iter().filter_map(|(id, rank)| Some((perks.iter().find(|p| p.id == *id)?, *rank))).map(|(p, rank)| {
        let name = if p.ranks > 1 { format!("{} {rank}", p.name) } else { p.name.clone() };
        (name, fallout_core::render_description(&p.description, rank as u32))
    });
    traits.chain(perks).map(|(name, text)| NamedText { name: Some(name), text }).collect()
}

fn keyword(facts: &CharacterFacts) -> &'static str {
    match facts.kind() {
        OriginKind::Human => "Human",
        OriginKind::Ghoul => "Ghoul",
        OriginKind::SuperMutant | OriginKind::Nightkin => "Super Mutant",
        OriginKind::Synth => "Synth",
        OriginKind::Robot(_) => "Robot",
    }
}

/// "Vicious,\nPiercing 1" as the table wraps it, back to a list.
fn listed(text: &str) -> Vec<String> {
    text.replace('\n', " ").split(',').map(str::trim).filter(|s| !s.is_empty() && *s != "-").map(String::from).collect()
}

fn draft_of(r: &CharacterRecord, facts: &CharacterFacts, plan: &SkillPlan, worn: &[ApparelPiece], details: &ItemDetails, names: &ItemNames) -> NpcDraft {
    let stats = derive(facts);
    let mut d = NpcDraft::new(NpcKind::Character);
    d.name = r.name.trim().to_string();
    d.level = i64::from(r.level);
    d.npc_type = MAJOR;
    d.keywords = vec![keyword(facts).to_string()];
    d.special = Attribute::ALL.map(|a| i64::from(facts.special[a]));
    for s in Skill::ALL {
        let at = (s.id() - 1) as usize;
        d.skills[at] = i64::from(plan.effective(s));
        d.tags[at] = plan.is_tagged(s);
    }
    d.apply_derived();
    // what the character really has, perks and all
    d.health = Some(i64::from(fallout_core::derived::full_health(facts)));
    d.initiative = Some(i64::from(stats.initiative));
    d.defense = Some(i64::from(stats.defense));
    d.carry_weight = Some(i64::from(stats.max_carry_weight));
    d.melee_bonus = Some(i64::from(stats.melee_damage.base)).filter(|n| *n > 0);
    d.luck_points = Some(i64::from(stats.max_luck_points));

    // resistances, worn things included; a robot's parts go by where they are
    let dr = defenses(facts, worn);
    let shown = |n: i32| if n >= fallout_core::derived::IMMUNE { IMMUNE } else { i64::from(n) };
    let places: [&[Limb]; 6] = [
        &[Limb::Head, Limb::Optics],
        &[Limb::LeftArm, Limb::Arm1],
        &[Limb::RightArm, Limb::Arm3, Limb::Arm2],
        &[Limb::Torso, Limb::Body],
        &[Limb::LeftLeg, Limb::Thruster, Limb::Wheel],
        &[Limb::RightLeg, Limb::Thruster, Limb::Wheel],
    ];
    let active = Limb::active_for(facts.kind());
    let at = |of: &dyn Fn(&fallout_core::Resistance) -> i32| {
        places.map(|p| p.iter().find(|l| active.contains(l)).map(|l| shown(dr.limbs.get(l).map(of).unwrap_or(0))))
    };
    let set = |by: [Option<i64>; 6]| {
        // the same everywhere: one number will do
        let same = by.iter().flatten().all(|v| Some(*v) == by[3]);
        (by[3], if same { [None; 6] } else { by })
    };
    (d.phys_dr, d.phys_loc) = set(at(&|x| x.physical));
    (d.enrg_dr, d.enrg_loc) = set(at(&|x| x.energy));
    (d.rads_dr, d.rads_loc) = set(at(&|x| x.radiation));
    d.pois_dr = Some(shown(dr.poison));

    for row in weapon_rows(&r.weapons, facts, plan, details, names) {
        let Some(skill) = row.skill_kind else { continue };
        let melee = matches!(skill, Skill::MeleeWeapons | Skill::Unarmed);
        d.attacks.push(NpcAttack {
            name: row.name.clone(),
            attribute: Some(skill.attribute().abbreviation().to_string()),
            skill: Some(skill.name().to_string()),
            tn: row.tn.trim().parse().ok(),
            damage: row.damage.trim().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0),
            dtype: if row.damage_type.is_empty() { "Ph".into() } else { row.damage_type.clone() },
            effects: listed(&row.effects),
            qualities: listed(&row.qualities),
            rate: row.rate.trim().parse().ok().filter(|_| !melee),
            range: Some(row.range.trim().to_string()).filter(|x| !melee && !x.is_empty() && x != "-"),
            note: row.against_text(),
        });
        // fists weigh nothing and aren't carried
        if row.weight.trim() != "0" || row.ammo.trim() != "-" {
            d.items.push(row.name);
        }
    }
    let name = |map: &std::collections::HashMap<i64, String>, id: i64| map.get(&id).cloned().unwrap_or_else(|| format!("item {id}"));
    d.items.extend(r.apparel.iter().map(|a| name(&names.apparel, a.apparel_id)));
    d.items.extend(r.modules.iter().map(|m| name(&names.robot_modules, m.module_id)));
    for (map, list) in [(&names.consumables, &r.consumables), (&names.gear, &r.gear), (&names.ammo, &r.ammo)] {
        // the same thing can be there twice (found, and from another book)
        let mut stacks: Vec<(String, u32)> = Vec::new();
        for (id, n) in list.iter().filter(|(_, n)| *n > 0) {
            let what = name(map, *id);
            match stacks.iter_mut().find(|(w, _)| *w == what) {
                Some((_, have)) => *have += n,
                None => stacks.push((what, *n)),
            }
        }
        d.items.extend(stacks.into_iter().map(|(what, n)| if n == 1 { what } else { format!("{what} x{n}") }));
    }
    d.items.extend(r.misc.iter().cloned());
    if r.caps > 0 {
        d.items.push(format!("{} caps", r.caps));
    }
    d
}

/// The name of the origin an npc would most likely have; the player can pick
/// another.
pub fn origin_for(d: &NpcDraft) -> Option<&'static str> {
    let has = |word: &str| {
        let word = word.to_lowercase();
        d.keywords.iter().map(String::as_str).chain(d.family.as_deref()).chain([d.name.as_str()]).any(|t| t.to_lowercase().contains(&word))
    };
    // what they are before whom they're with
    const LIST: [(&str, &str); 18] = [
        ("Nightkin", "Nightkin"),
        ("Super Mutant", "Super Mutant"),
        ("Ghoul", "Ghoul"),
        ("Synth", "Generation 3 Synth"),
        ("Mister Handy", "Mister Handy"),
        ("Protectron", "Protectron"),
        ("Robobrain", "Robobrain"),
        ("Securitron", "Securitron"),
        ("Assaultron", "Assaultron"),
        ("Brotherhood of Steel", "Brotherhood of Steel Initiate"),
        ("Minutem", "Commonwealth Minuteman"),
        ("NCR", "New California Republic"),
        ("Children of Atom", "Child of Atom"),
        ("Three Families", "Three Families"),
        ("Tribes", "Tribal"),
        ("Enclave", "Enclave Remnant"),
        ("Vault Dweller", "Vault Dweller"),
        ("Human", "Survivor"),
    ];
    LIST.iter().find(|(word, _)| has(word)).map(|(_, origin)| *origin)
}

/// What goes in the new character's notes: what creation has no place for.
pub fn notes_for(d: &NpcDraft) -> String {
    let mut out = format!("From the npc {} (level {}).", d.name, d.level);
    if let Some(text) = d.description.as_deref().filter(|t| !t.trim().is_empty()) {
        out.push_str(&format!("\n\n{}", text.trim()));
    }
    let abilities: Vec<&str> = d.abilities.iter().filter_map(|a| a.name.as_deref()).collect();
    if !abilities.is_empty() {
        out.push_str(&format!("\n\nAbilities: {}", abilities.join(", ")));
    }
    if !d.items.is_empty() {
        out.push_str(&format!("\n\nHad: {}", d.items.join(", ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_are_guessed() {
        let npc = |name: &str, keywords: &[&str], family: Option<&str>| {
            let mut d = NpcDraft::new(NpcKind::Character);
            d.name = name.into();
            d.keywords = keywords.iter().map(|k| k.to_string()).collect();
            d.family = family.map(String::from);
            origin_for(&d)
        };
        assert_eq!(npc("Alice", &["Human"], Some("Caravans and Traders")), Some("Survivor"));
        assert_eq!(npc("Knight", &["Human"], Some("Brotherhood of Steel")), Some("Brotherhood of Steel Initiate"));
        assert_eq!(npc("Hancock", &["Ghoul"], Some("Companions")), Some("Ghoul"));
        assert_eq!(npc("Minuteman", &["Human"], Some("Minutemen")), Some("Commonwealth Minuteman"));
        assert_eq!(npc("Yao Guai", &["Mutated", "Mammal"], None), None);
    }

    #[test]
    fn wrapped_lists_read_back() {
        assert_eq!(listed("Close Quarters,\nReliable"), ["Close Quarters", "Reliable"]);
        assert!(listed("").is_empty());
    }
}
