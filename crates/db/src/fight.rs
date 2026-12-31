//! What a fight goes by, the same in the desktop app and on the web (8.11.0):
//! who acts when, what everyone attacks with, how hard that is and what a hit
//! does. Nothing here is saved; `encounters.rs` has what is.

use fallout_core::attack::{Attack, Hurt};
use fallout_core::combat::{injuries_from_hit, injury_effect, resolve_hit, roll_variable_initiative, HitTable, InjuryKind, RangeBand};
use fallout_core::dice::Rng;
use fallout_core::npc_rules::NpcType;
use fallout_core::{defenses, derive, effective_facts, ApparelPiece, Attribute, CharacterFacts, CharacterRecord, Limb, Skill, SkillPlan};

use crate::encounters::{group_of, ties, turn_order, Combatant, Encounter};
use crate::rows::{total_weight, weapon_rows};
use crate::{ItemDetails, ItemNames, NpcDraft, NpcRole, PartyNpc, IMMUNE};

/// The damage types: as stat blocks have them, and in full.
pub const DAMAGE_TYPES: [(&str, &str); 4] = [("Ph", "Physical"), ("En", "Energy"), ("Rad", "Radiation"), ("Poi", "Poison")];

/// The most that act as one (core rulebook p. 335).
pub const GROUP: usize = 5;

/// NPC character locations, in `LocationDr` order.
const NPC_LOCATIONS: [&str; 6] = ["Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg"];

fn find<'a>(list: &'a [Combatant], id: &str) -> Option<&'a Combatant> {
    list.iter().find(|c| c.id == id)
}

// ------------------------------------------------------------------ turns

/// Whoever takes turns, in order; the others act with one of them.
pub fn leaders(list: &[Combatant]) -> Vec<String> {
    turn_order(list)
        .into_iter()
        .filter(|id| {
            let c = find(list, id).expect("in the list");
            !c.follows.as_deref().is_some_and(|f| f != c.id && find(list, f).is_some())
        })
        .collect()
}

/// The first of these who can act. `out`: dead or defeated. A group goes on as
/// long as one of them stands.
pub fn first_in(list: &[Combatant], ids: &[String], out: &dyn Fn(&Combatant) -> bool) -> Option<String> {
    let stands = |id: &String| {
        let Some(c) = find(list, id).filter(|c| !c.is_vehicle()) else { return false };
        !out(c) || group_of(list, id).iter().filter_map(|x| find(list, x)).any(|x| !out(x))
    };
    ids.iter().find(|id| stands(id)).cloned()
}

/// On to the next turn, and the next round after the last.
pub fn pass_turn(enc: &mut Encounter, list: &[Combatant], out: &dyn Fn(&Combatant) -> bool) {
    let leaders = leaders(list);
    if enc.round == 0 {
        enc.round = 1;
        enc.current = first_in(list, &leaders, out);
        return;
    }
    let at = enc.current.as_deref().and_then(|cur| leaders.iter().position(|x| x == cur));
    match at.and_then(|p| first_in(list, &leaders[p + 1..], out)) {
        Some(id) => enc.current = Some(id),
        None => {
            enc.round += 1;
            enc.current = first_in(list, &leaders, out);
        }
    }
}

/// Starts it: whoever began the fight takes a turn before the first round.
pub fn start(enc: &mut Encounter, list: &[Combatant], first: Option<String>, out: &dyn Fn(&Combatant) -> bool) {
    enc.ended = false;
    enc.round = i64::from(first.is_none());
    enc.current = first.clone().or_else(|| first_in(list, &leaders(list), out));
    enc.initiator = first;
}

/// Combat dice equal to each one's Initiative, for all or for those without a
/// roll yet.
pub fn roll_initiative(list: &mut [Combatant], advantage: Option<&str>, everyone: bool, rng: &mut Rng) {
    for id in leaders(list) {
        let c = find(list, &id).expect("in the list");
        if !everyone && c.roll.is_some() {
            continue;
        }
        let ahead = match advantage {
            Some("party") => c.is_party(),
            Some("enemies") => !c.is_party(),
            _ => false,
        };
        let roll = roll_variable_initiative(rng, c.initiative, ahead);
        update(list, &id, |c| c.roll = Some(roll));
    }
}

// ---------------------------------------------------------- who's with whom

pub fn vehicle_of<'a>(list: &'a [Combatant], id: &str) -> Option<&'a Combatant> {
    list.iter().find(|c| c.driven.as_ref().is_some_and(|d| d.aboard(id).is_some()))
}

/// The party's side; a vehicle is on it with one of them aboard.
pub fn party_side(list: &[Combatant], c: &Combatant) -> bool {
    match &c.driven {
        Some(d) => d.owned.is_some() || d.crew.iter().any(|a| find(list, &a.id).is_some_and(|c| c.is_party())),
        None => c.is_party(),
    }
}

/// Changes one. Its followers keep its initiative and zone.
pub fn update(list: &mut [Combatant], id: &str, f: impl FnOnce(&mut Combatant)) {
    let Some(at) = list.iter().position(|c| c.id == id) else { return };
    f(&mut list[at]);
    let (initiative, zone, roll) = (list[at].initiative, list[at].zone.clone(), list[at].roll);
    let aboard: Vec<bool> = list.iter().map(|c| c.is_vehicle() || vehicle_of(list, &c.id).is_some()).collect();
    for (k, c) in list.iter_mut().enumerate().filter(|(k, c)| *k != at && c.follows.as_deref() == Some(id)) {
        (c.initiative, c.roll) = (initiative, roll);
        // a vehicle and whoever is in it move by themselves
        if !aboard[k] {
            c.zone = zone.clone();
        }
    }
}

/// Into another zone, with the vehicle they're in and everyone aboard.
pub fn move_to(list: &mut [Combatant], id: &str, zone: Option<String>) {
    let vehicle = vehicle_of(list, id).map_or(id, |v| &v.id).to_string();
    let crew: Vec<String> = find(list, &vehicle).and_then(|c| c.driven.as_ref()).map(|d| d.crew.iter().map(|a| a.id.clone()).collect()).unwrap_or_default();
    for id in std::iter::once(&vehicle).chain(&crew) {
        update(list, id, |c| c.zone = zone.clone());
    }
}

/// One place up (-1) or down (1) among those with the same initiative.
pub fn untie(list: &mut [Combatant], id: &str, by: i64) {
    let Some(mut g) = ties(list).into_iter().find(|g| g.iter().any(|x| x == id)) else { return };
    let at = g.iter().position(|x| x == id).unwrap_or(0);
    let to = (at as i64).saturating_add(by).clamp(0, g.len() as i64 - 1) as usize;
    g.swap(at, to);
    for (k, id) in g.iter().enumerate() {
        update(list, id, |c| c.tiebreak = k as i64);
    }
}

/// These act as one with the first.
pub fn group(enc: &mut Encounter, list: &mut [Combatant], ids: &[String]) {
    let Some(first) = ids.first().and_then(|id| find(list, id)).cloned() else { return };
    for id in ids.iter().skip(1).take(GROUP - 1) {
        update(list, id, |c| {
            c.follows = Some(first.id.clone());
            c.grouped = true;
            c.initiative = first.initiative;
            c.roll = first.roll;
            c.zone = first.zone.clone();
        });
        // whoever's turn it was is acting with the group now
        if enc.current.as_ref() == Some(id) {
            enc.current = Some(first.id.clone());
        }
    }
}

/// Everyone in the group acts alone again.
pub fn ungroup(list: &mut [Combatant], id: &str) {
    for id in group_of(list, id) {
        update(list, &id, |c| {
            if c.grouped {
                (c.follows, c.grouped) = (None, false);
            }
        });
    }
}

/// Others like this one that aren't in a group or out of the fight.
pub fn alike(list: &[Combatant], c: &Combatant) -> Vec<String> {
    let nameless = |d: &NpcDraft| NpcDraft { name: String::new(), ..d.clone() };
    let Some(d) = c.draft.as_ref().map(nameless) else { return Vec::new() };
    list.iter()
        .filter(|o| o.id != c.id && !o.dead && o.current_health > 0 && o.draft.as_ref().is_some_and(|o| nameless(o) == d))
        .filter(|o| group_of(list, &o.id).len() < 2 && vehicle_of(list, &o.id).is_none())
        .map(|o| o.id.clone())
        .collect()
}

/// A party NPC joins: a companion or ally acts on its owner's turn.
pub fn party_npc_joins(enc: &str, list: &[Combatant], n: &PartyNpc) -> Combatant {
    let owner = n.owner_id.as_deref().filter(|_| n.role != NpcRole::Npc).and_then(|o| list.iter().find(|c| c.character() == Some(o)));
    let mut c = Combatant::for_party_npc(enc, &n.id, n.name(), n.draft.initiative.unwrap_or(0));
    if let Some(o) = owner {
        c.follows = Some(o.id.clone());
        (c.initiative, c.zone, c.roll) = (o.initiative, o.zone.clone(), o.roll);
    }
    c
}

/// Names for `count` more of an NPC, numbered when there's more than one
/// (carrying on from any already in the fight).
pub fn names_for(list: &[Combatant], name: &str, count: i64) -> Vec<String> {
    let name = if name.trim().is_empty() { "NPC" } else { name.trim() };
    let there = list.iter().filter(|c| c.name == name || c.name.strip_prefix(name).is_some_and(|r| r.trim().parse::<i64>().is_ok())).count() as i64;
    if count < 2 && there == 0 {
        return vec![name.to_string()];
    }
    (0..count).map(|k| format!("{name} {}", there + k + 1)).collect()
}

// ---------------------------------------------------------------- defending

/// Where a character is hit.
pub fn character_hits(f: &CharacterFacts) -> HitTable {
    if Limb::active_for(f.kind()).contains(&Limb::Optics) { HitTable::MisterHandy } else { HitTable::Human }
}

/// A character's damage resistance at a location: (value, immune).
pub fn character_resistance(f: &CharacterFacts, worn: &[ApparelPiece], dtype: &str, location: &str) -> (i64, bool) {
    let d = defenses(f, worn);
    let immune = fallout_core::derived::IMMUNE;
    if dtype == "Poi" {
        return (d.poison as i64, d.poison >= immune);
    }
    let limb = Limb::active_for(f.kind()).into_iter().find(|l| l.name() == location);
    let r = limb.and_then(|l| d.limbs.get(&l).copied()).unwrap_or_default();
    let v = match dtype {
        "En" => r.energy,
        "Rad" => r.radiation,
        _ => r.physical,
    };
    (v as i64, v >= immune)
}

/// A creature's resistance where the book gives it by location, which is in its
/// note: "Torso, Legs, Arms: 4 Phys. DR, 4 Poison DR. Face: 1 Phys. DR, 2 Poison
/// DR." or "Phys. DR: 5 (Torso, Legs, Arms), 2 (Face)." (8.25.2). `None` for
/// what it doesn't say.
fn noted_resistance(note: &str, dtype: &str, location: &str) -> Option<i64> {
    let kind = InjuryKind::of(location);
    let here = |places: &str| {
        places.split(',').map(|p| p.trim().to_lowercase()).any(|p| InjuryKind::of(&p) == kind && (kind != InjuryKind::Torso || p == "torso"))
    };
    let note = note.replace("Phys. DR", "Ph").replace("Energy DR", "En").replace("Poison DR", "Poi").replace("Radiation DR", "Rad");
    note.split(['.', ';']).filter_map(|part| part.split_once(':')).find_map(|(of, says)| {
        if of.trim() == dtype {
            let mut each = says.split(')').filter_map(|s| s.split_once('('));
            each.find_map(|(v, places)| here(places).then(|| v.trim_matches([' ', ',']).parse().ok()).flatten())
        } else if here(of) {
            says.split(',').filter_map(|s| s.trim().split_once(' ')).find_map(|(v, t)| (t == dtype).then(|| v.parse().ok()).flatten())
        } else {
            None
        }
    })
}

/// An NPC's; `armor` is what a dog wears there (physical, energy).
pub fn npc_resistance(d: &NpcDraft, armor: (i64, i64), dtype: &str, location: &str) -> (i64, bool) {
    let loc = NPC_LOCATIONS.iter().position(|l| *l == location);
    let by_loc = |arr: &[Option<i64>; 6]| loc.and_then(|i| arr[i]);
    let v = noted_resistance(d.dr_note.as_deref().unwrap_or_default(), dtype, location).or(match dtype {
        "En" => by_loc(&d.enrg_loc).or(d.enrg_dr),
        "Rad" => by_loc(&d.rads_loc).or(d.rads_dr),
        "Poi" => d.pois_dr,
        _ => by_loc(&d.phys_loc).or(d.phys_dr),
    })
    .unwrap_or(0);
    if v >= IMMUNE {
        return (v, true);
    }
    let worn = match dtype {
        "En" => armor.1,
        "Rad" | "Poi" => 0,
        _ => armor.0,
    };
    (v + worn, false)
}

/// Damage about to be taken.
#[derive(Debug, Clone, Copy)]
pub struct Blow<'a> {
    pub name: &'a str,
    /// Characters start dying at 0 HP, and take radiation as rads.
    pub character: bool,
    pub dying: bool,
    pub health: i64,
    pub amount: i64,
    /// "Ph", "En", "Rad", "Poi"
    pub dtype: &'a str,
    pub piercing: i64,
    pub place: &'a str,
    /// (value, immune)
    pub resistance: (i64, bool),
    /// Damage that makes a critical hit on them (`critical_on`).
    pub critical: i64,
}

/// How much damage makes a critical hit on somebody: 5, and more on a
/// character with Adamantium Skeleton.
pub fn critical_on(f: Option<&CharacterFacts>) -> i64 {
    fallout_core::combat::CRITICAL_DAMAGE + f.map_or(0, |f| i64::from(f.perk_rank(fallout_core::ids::perk::ADAMANTIUM_SKELETON)))
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Struck {
    /// HP lost, or rads taken.
    pub damage: i64,
    pub rads: bool,
    pub injuries: i64,
    /// Down to 0 HP by this.
    pub dropped: bool,
    pub text: String,
}

impl Blow<'_> {
    pub fn land(&self) -> Struck {
        let kind = DAMAGE_TYPES.iter().find(|(k, _)| *k == self.dtype).map_or(self.dtype, |(_, n)| n);
        let (dr, immune) = self.resistance;
        let mut hit = resolve_hit(self.amount, dr, immune, self.piercing);
        hit.critical = hit.damage >= self.critical;
        let mut text = format!("{}: {} {kind} to the {}", self.name, hit.damage, self.place);
        if hit.damage < self.amount {
            text.push_str(&format!(" (of {}, DR {})", self.amount, if immune { "immune".to_string() } else { dr.to_string() }));
        }
        if self.character && self.dtype == "Rad" {
            return Struck { damage: hit.damage, rads: true, injuries: 0, dropped: false, text };
        }
        let dropped = self.health > 0 && self.health <= hit.damage;
        let injuries = if self.character { injuries_from_hit(hit.critical, dropped, self.dying, hit.damage) } else { i64::from(hit.critical) };
        if hit.critical {
            text.push_str(&format!(". Critical hit: {}", injury_effect(self.place)));
        }
        if injuries > 0 {
            text.push_str(&format!(". +{injuries} injur{}", if injuries == 1 { "y" } else { "ies" }));
        }
        if dropped {
            text.push_str(if self.character { ". Down to 0 HP: falls prone and is dying" } else { ". Down to 0 HP: defeated" });
        }
        Struck { damage: hit.damage, rads: false, injuries, dropped, text }
    }
}

// ---------------------------------------------------------------- attacking

/// Something to attack with.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    pub attack: Attack,
    /// What it shoots: ammunition id, name, how many are left.
    pub ammo: Option<(i64, String, i64)>,
    /// What makes it harder besides defense and range.
    pub harder: Vec<(i64, String)>,
    pub note: Option<String>,
}

fn listed(text: &str) -> Vec<String> {
    text.replace('\n', " ").split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && t != "-").collect()
}

fn by_hand(skill: &str) -> bool {
    ["Melee", "Melee Weapons", "Unarmed"].iter().any(|s| skill.eq_ignore_ascii_case(s))
}

impl Arm {
    /// "4 CD Ph, Medium, fire rate 2; Piercing 1, Two-Handed"
    pub fn text(&self) -> String {
        let w = &self.attack;
        let range = w.range.map(|r| format!(", {}", r.name())).unwrap_or_default();
        let rate = if w.rate > 0 { format!(", fire rate {}", w.rate) } else { String::new() };
        let has: Vec<&str> = w.effects.iter().chain(&w.qualities).map(String::as_str).collect();
        let has = if has.is_empty() { String::new() } else { format!("; {}", has.join(", ")) };
        format!("{} CD {}{range}{rate}{has}", w.dice, w.dtype)
    }

    /// The difficulty, without the GM's own changes, and what it's made of.
    /// `defense`: the target's, when there is one.
    pub fn difficulty(&self, defense: Option<i64>, range: Option<RangeBand>) -> (i64, Vec<String>) {
        let w = &self.attack;
        let mut why = vec![match defense {
            _ if w.has("Blast") => "2 for a zone".to_string(),
            Some(n) => format!("defense {n}"),
            None => "no target: 1".into(),
        }];
        let far = w.range_penalty(range);
        if far > 0 {
            why.push(format!("+{far} range"));
        }
        why.extend(self.harder.iter().map(|(n, what)| format!("+{n} {what}")));
        (w.difficulty(defense.unwrap_or(1), range) + self.harder.iter().map(|(n, _)| n).sum::<i64>(), why)
    }

    /// "5 damage Ph, 2 Effects, ignores 2 DR: Piercing 1"
    pub fn hurt_text(&self, hurt: &Hurt) -> String {
        let w = &self.attack;
        let mut text = format!("{} damage {}, {} Effect{}", hurt.damage, w.dtype, hurt.effects, if hurt.effects == 1 { "" } else { "s" });
        if hurt.piercing > 0 {
            text.push_str(&format!(", ignores {} DR", hurt.piercing));
        }
        if hurt.effects > 0 && !w.effects.is_empty() {
            text.push_str(&format!(": {}", w.effects.join(", ")));
        }
        text
    }

    /// The first damage type of "Ph/En", into `DAMAGE_TYPES`.
    pub fn first_type(&self) -> usize {
        let first = self.attack.dtype.split('/').next().unwrap_or_default().trim();
        DAMAGE_TYPES.iter().position(|(k, _)| *k == first).unwrap_or(0)
    }
}

/// A character's weapons, as they are right now.
pub fn character_arms(r: &CharacterRecord, facts: &CharacterFacts, plan: &SkillPlan, details: &ItemDetails, names: &ItemNames) -> Vec<Arm> {
    let eff = effective_facts(facts);
    let over = total_weight(r, facts, details) - i64::from(derive(&eff).max_carry_weight);
    let load = fallout_core::options::load_penalty(over);
    let strength = i64::from(eff.special[Attribute::Strength]);
    let one_arm = r.injuries[1] + r.injuries[2] > 0;
    let mut out = Vec::new();
    for (w, row) in r.weapons.iter().zip(weapon_rows(&r.weapons, facts, plan, details, names)) {
        let Some(skill) = row.skill_kind else { continue };
        let hand = matches!(skill, Skill::MeleeWeapons | Skill::Unarmed);
        let attack = Attack {
            name: row.name.clone(),
            target: row.tn.trim().parse().ok(),
            critical: if row.tagged { plan.effective(skill).max(1) as u32 } else { 1 },
            dice: row.damage.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0),
            dtype: row.damage_type.trim().to_string(),
            rate: row.rate.trim().parse().unwrap_or(0),
            range: if hand { None } else { RangeBand::parse(&row.range) },
            effects: listed(&row.effects),
            qualities: listed(&row.qualities),
        };
        let ammo = details.weapon_ammo(w).filter(|_| !attack.has("Recharger")).map(|a| {
            let left = r.ammo.iter().filter(|(id, _)| *id == a.loaded).map(|(_, q)| i64::from(*q)).sum();
            (a.loaded, names.ammo.get(&a.loaded).cloned().unwrap_or_else(|| format!("ammo {}", a.loaded)), left)
        });
        let mut harder = Vec::new();
        if load > 0 && matches!(skill.attribute(), Attribute::Strength | Attribute::Agility) {
            harder.push((load, "carrying too much".to_string()));
        }
        if one_arm && attack.has("Two-Handed") {
            harder.push((2, "one arm".to_string()));
        }
        if attack.too_strong_for(strength) {
            harder.push((1, "recoil".to_string()));
        }
        out.push(Arm { ammo, harder, note: row.against_text(), attack });
    }
    out
}

/// The attacks of an NPC's stat block.
pub fn npc_arms(d: &NpcDraft) -> Vec<Arm> {
    let arm = |a: &crate::NpcAttack| {
        let skill = a.skill.clone().unwrap_or_default();
        let at = Skill::from_name(&skill).map(|s| (s.id() - 1) as usize).filter(|_| !d.is_creature());
        let attack = Attack {
            name: a.name.clone(),
            target: a.tn.or_else(|| d.attack_tn(a)).map(|n| n.max(0) as u32),
            critical: at.filter(|i| d.tags[*i]).map_or(1, |i| d.skills[i].max(1) as u32),
            dice: a.damage.max(0) as u32,
            dtype: a.dtype.clone(),
            rate: a.rate.unwrap_or(0),
            range: a.range.as_deref().and_then(RangeBand::parse).filter(|_| !by_hand(&skill)),
            effects: a.effects.clone(),
            qualities: a.qualities.clone(),
        };
        let recoil = !d.is_creature() && attack.too_strong_for(d.special[0]);
        Arm { ammo: None, harder: if recoil { vec![(1, "recoil".to_string())] } else { Vec::new() }, note: a.note.clone(), attack }
    };
    d.attacks.iter().map(arm).collect()
}

/// How `standing` of these attack as one: a line for each attack, then what
/// goes for all of them.
pub fn group_lines(d: &NpcDraft, standing: usize) -> Vec<String> {
    let more = (standing as i64 - 1).max(0);
    let minions = d.npc_type() == NpcType::Minion;
    let mut out: Vec<String> = d
        .attacks
        .iter()
        .map(|a| {
            let kind = DAMAGE_TYPES.iter().find(|(k, _)| *k == a.dtype).map(|(_, n)| *n).unwrap_or("");
            let damage = if minions { format!("{} (+{more})", a.damage + more) } else { format!("{} CD (+{more})", a.damage + more) };
            let effects = if a.effects.is_empty() { String::new() } else { format!("{} ", a.effects.join(", ")) };
            format!("{}: {}, {}d20 (+{more}), {damage} {effects}{kind}", a.name, a.test(), 2 + more)
        })
        .collect();
    out.push(format!(
        "One of them makes the test and the others add {more}d20, on top of any dice bought. They're hit one at a time, and damage left over doesn't carry on to the next. \
         For 2 AP the group attacks again, +1 difficulty for each attack it has made this turn."
    ));
    out
}

/// An NPC's target number for any test.
pub fn npc_target(d: &NpcDraft, attribute: Attribute, skill: Skill) -> Option<i64> {
    if d.is_creature() {
        let shoots = matches!(skill, Skill::SmallGuns | Skill::BigGuns | Skill::EnergyWeapons | Skill::Explosives);
        return Some(d.body + if shoots { d.guns } else { d.other }.unwrap_or(0));
    }
    let at = Attribute::ALL.iter().position(|a| *a == attribute)?;
    Some(d.special[at] + d.skills[(skill.id() - 1) as usize])
}

/// The gun someone is on in a vehicle. `aim` is how well they'd shoot it with
/// this skill: (target number, critical up to).
pub fn mounted_arm(list: &[Combatant], id: &str, aim: impl Fn(Skill) -> (Option<i64>, i64)) -> Option<Arm> {
    let v = vehicle_of(list, id)?;
    let d = v.driven.as_ref()?;
    let gun = d.aboard(id)?.gun?;
    let w = d.vehicle.weapons.get(gun).filter(|_| v.current_health > 0 && !d.weapon_out(gun, &v.injuries))?;
    let (target, critical) = aim(Skill::from_name(&w.skill).unwrap_or(Skill::BigGuns));
    Some(Arm {
        attack: Attack {
            name: format!("{} ({})", w.name, v.name),
            target: target.map(|n| n.max(0) as u32),
            critical: critical.max(1) as u32,
            dice: w.damage.max(0) as u32,
            dtype: w.dtype.clone(),
            rate: w.rate,
            range: RangeBand::parse(&w.range),
            effects: w.effects.clone(),
            qualities: w.qualities.clone(),
        },
        ammo: None,
        harder: d.gunner_penalties(id).into_iter().map(|(n, why)| (n, why.to_string())).collect(),
        note: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NpcKind, RangeMode};

    fn npc(name: &str, initiative: i64, sort: i64) -> Combatant {
        let mut d = NpcDraft::new(NpcKind::Creature);
        (d.name, d.initiative, d.health) = (name.into(), Some(initiative), Some(5));
        let mut c = Combatant::for_npc("e", d, name);
        (c.id, c.sort) = (name.into(), sort);
        c
    }

    fn enc() -> Encounter {
        Encounter {
            id: "e".into(),
            party_id: "p".into(),
            name: "fight".into(),
            round: 0,
            current: None,
            initiator: None,
            range_mode: RangeMode::Zones,
            ended: false,
            notes: String::new(),
            created: String::new(),
            variable_initiative: false,
            advantage: None,
            haul: Default::default(),
        }
    }

    #[test]
    fn resistance_by_place_from_the_note() {
        let mirelurk = "Torso, Legs, Arms: 4 Phys. DR, 4 Poison DR. Face: 1 Phys. DR, 2 Poison DR.";
        let queen = "Phys. DR: 5 (Torso, Legs, Arms), 2 (Face).";
        let gigapede = "Phys. DR: 7 (Arms, Legs, Torso), 5 (Head). Energy DR: 5 (Arms, Legs, Torso), 3 (Head).";
        for (note, dtype, place, dr) in [
            (mirelurk, "Ph", "Face", Some(1)),
            (mirelurk, "Poi", "Face", Some(2)),
            (mirelurk, "En", "Face", None),
            (mirelurk, "Ph", "Left Claw", Some(4)),
            (mirelurk, "Ph", "Torso", Some(4)),
            (queen, "Ph", "Face", Some(2)),
            (queen, "Ph", "Right Leg", Some(5)),
            (queen, "Poi", "Face", None),
            (gigapede, "En", "Head", Some(3)),
            (gigapede, "Ph", "Torso", Some(7)),
            ("plating (Physical/Energy): 3/2; wearing a collar (+1 physical, +0 energy, head)", "Ph", "Torso", None),
            ("", "Ph", "Head", None),
        ] {
            assert_eq!(noted_resistance(note, dtype, place), dr, "{note} {dtype} {place}");
        }
        let mut d = NpcDraft { phys_dr: Some(4), pois_dr: Some(4), enrg_dr: Some(2), dr_note: Some(mirelurk.into()), ..NpcDraft::new(crate::NpcKind::Creature) };
        assert_eq!((npc_resistance(&d, (0, 0), "Ph", "Face"), npc_resistance(&d, (1, 0), "Ph", "Right Claw"), npc_resistance(&d, (0, 0), "En", "Face")), ((1, false), (5, false), (2, false)));
        d.dr_note = None;
        assert_eq!(npc_resistance(&d, (0, 0), "Ph", "Face"), (4, false));
    }

    #[test]
    fn turns_go_round() {
        let out = |c: &Combatant| c.dead || c.current_health <= 0;
        let mut list = vec![npc("a", 9, 0), npc("b", 7, 1), npc("c", 5, 2), npc("d", 3, 3)];
        let mut e = enc();
        let now = |e: &Encounter| (e.round, e.current.clone().unwrap_or_default());
        start(&mut e, &list, Some("c".into()), &out);
        assert_eq!(now(&e), (0, "c".into()));
        pass_turn(&mut e, &list, &out);
        assert_eq!(now(&e), (1, "a".into()));
        // the dead are passed over
        list[1].dead = true;
        pass_turn(&mut e, &list, &out);
        assert_eq!(now(&e), (1, "c".into()));
        // a group goes on while one of them stands
        group(&mut e, &mut list, &["d".into(), "c".into()]);
        assert_eq!((now(&e), list[2].initiative, leaders(&list)), ((1, "d".into()), 3, vec!["a".to_string(), "b".into(), "d".into()]));
        list[3].current_health = 0;
        pass_turn(&mut e, &list, &out);
        pass_turn(&mut e, &list, &out);
        assert_eq!(now(&e), (2, "d".into()));
        ungroup(&mut list, "c");
        assert_eq!(leaders(&list).len(), 4);
        // nobody left: it doesn't go on for ever
        list.iter_mut().for_each(|c| c.dead = true);
        pass_turn(&mut e, &list, &out);
        assert_eq!(e.current, None);
    }

    #[test]
    fn a_hit() {
        let blow = Blow { name: "Rat", character: false, dying: false, health: 6, amount: 7, dtype: "Ph", piercing: 1, place: "Head", resistance: (2, false), critical: 5 };
        let s = blow.land();
        assert_eq!((s.damage, s.injuries, s.dropped, s.rads), (6, 1, true, false));
        assert!(s.text.contains("(of 7, DR 2)") && s.text.contains("defeated"), "{}", s.text);
        // a character takes radiation as rads, whatever they have left
        let s = Blow { character: true, dtype: "Rad", ..blow }.land();
        assert_eq!((s.damage, s.injuries, s.dropped, s.rads), (6, 0, false, true));
        // Adamantium Skeleton
        let mut tough = CharacterFacts::default();
        tough.perk_ranks.insert(fallout_core::ids::perk::ADAMANTIUM_SKELETON, 3);
        let hits = |f| Blow { character: true, health: 30, amount: 7, resistance: (0, false), critical: critical_on(f), ..blow }.land().injuries;
        assert_eq!((hits(None), hits(Some(&tough))), (1, 0));
        let s = Blow { resistance: (IMMUNE, true), ..blow }.land();
        assert_eq!((s.damage, s.dropped), (0, false));
    }

    #[test]
    fn names_go_on() {
        let list = vec![npc("Rat 1", 1, 0), npc("Rat 2", 1, 1), npc("Rat King", 1, 2)];
        assert_eq!(names_for(&list, "Rat", 2), ["Rat 3", "Rat 4"]);
        assert_eq!(names_for(&list, "Ant", 1), ["Ant"]);
        assert_eq!(names_for(&[], " ", 2), ["NPC 1", "NPC 2"]);
        assert_eq!(alike(&list, &list[0]), ["Rat 2", "Rat King"]);
    }
}
