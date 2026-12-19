//! Choosing what a new character wears: the combination of apparel that
//! gives the best physical resistance, then energy, then radiation, within
//! the layering rules.

use std::collections::BTreeMap;

use crate::facts::{Limb, OriginKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApparelKind {
    Clothing,
    Outfit,
    Headgear,
    Armor,
    PowerArmor,
    RobotArmor,
}

impl ApparelKind {
    /// From `apparel_types.id`.
    pub fn from_type_id(id: i64) -> Option<ApparelKind> {
        match id {
            1 => Some(ApparelKind::Clothing),
            2 => Some(ApparelKind::Outfit),
            3 => Some(ApparelKind::Headgear),
            4 => Some(ApparelKind::Armor),
            5 => Some(ApparelKind::PowerArmor),
            6 => Some(ApparelKind::RobotArmor),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ApparelKind::Clothing => "clothing",
            ApparelKind::Outfit => "outfit",
            ApparelKind::Headgear => "headgear",
            ApparelKind::Armor => "armor",
            ApparelKind::PowerArmor => "power armor",
            ApparelKind::RobotArmor => "robot armor",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApparelPiece {
    pub id: i64,
    pub name: String,
    pub kind: ApparelKind,
    /// Dog armor is for companions, never worn by the character.
    pub dog: bool,
    pub physical: i32,
    pub energy: i32,
    pub radiation: i32,
    pub covers: Vec<Limb>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Resistance {
    pub physical: i32,
    pub energy: i32,
    pub radiation: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loadout {
    /// Indexes into the pieces that were offered.
    pub equipped: Vec<usize>,
    /// Resistance on each of the character's limbs.
    pub limbs: BTreeMap<Limb, Resistance>,
}

/// Can this character use this piece at all? Robots wear robot armor only
/// (they may put on hats, but a hat does nothing for them, so it is not
/// worth wearing); everyone else avoids robot armor. Power armor is a
/// separate system and dog armor is for the dog.
fn usable(piece: &ApparelPiece, kind: OriginKind) -> bool {
    if piece.dog || piece.kind == ApparelKind::PowerArmor {
        return false;
    }
    if kind.is_robot() {
        piece.kind == ApparelKind::RobotArmor
    } else {
        piece.kind != ApparelKind::RobotArmor
    }
}

/// A limb takes one outfit, or one clothing piece plus one armor piece, and
/// one piece of headgear. Never two of the same layer.
fn layers_ok(selected: &[&ApparelPiece], limbs: &[Limb]) -> bool {
    for limb in limbs {
        let mut counts = [0u8; 5]; // clothing, outfit, headgear, armor, robot armor
        for piece in selected.iter().filter(|p| p.covers.contains(limb)) {
            let slot = match piece.kind {
                ApparelKind::Clothing => 0,
                ApparelKind::Outfit => 1,
                ApparelKind::Headgear => 2,
                ApparelKind::Armor => 3,
                ApparelKind::RobotArmor => 4,
                ApparelKind::PowerArmor => continue,
            };
            counts[slot] += 1;
            if counts[slot] > 1 {
                return false;
            }
        }
        if counts[1] == 1 && (counts[0] > 0 || counts[3] > 0) {
            return false;
        }
    }
    true
}

fn resistances(selected: &[&ApparelPiece], limbs: &[Limb]) -> BTreeMap<Limb, Resistance> {
    let mut out = BTreeMap::new();
    for limb in limbs {
        let mut total = Resistance::default();
        for piece in selected.iter().filter(|p| p.covers.contains(limb)) {
            total.physical += piece.physical;
            total.energy += piece.energy;
            total.radiation += piece.radiation;
        }
        out.insert(*limb, total);
    }
    out
}

const EXHAUSTIVE_LIMIT: usize = 16;

/// The best allowed combination of `pieces` for this kind of character.
pub fn best_loadout(pieces: &[ApparelPiece], kind: OriginKind) -> Loadout {
    let limbs = Limb::active_for(kind);
    // only pieces that are usable and cover at least one of the limbs
    let candidates: Vec<usize> = pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| usable(p, kind) && p.covers.iter().any(|l| limbs.contains(l)))
        .map(|(i, _)| i)
        .collect();

    let score = |chosen: &[usize]| -> Option<(i32, i32, i32, i32)> {
        let selected: Vec<&ApparelPiece> = chosen.iter().map(|i| &pieces[*i]).collect();
        if !layers_ok(&selected, &limbs) {
            return None;
        }
        let per_limb = resistances(&selected, &limbs);
        let sum = |f: fn(&Resistance) -> i32| per_limb.values().map(f).sum::<i32>();
        Some((
            sum(|r| r.physical),
            sum(|r| r.energy),
            sum(|r| r.radiation),
            -(chosen.len() as i32),
        ))
    };

    let mut best: Vec<usize> = Vec::new();
    if candidates.len() <= EXHAUSTIVE_LIMIT {
        let mut best_score = score(&[]).unwrap_or((0, 0, 0, 0));
        for mask in 1u32..(1u32 << candidates.len()) {
            let chosen: Vec<usize> = candidates
                .iter()
                .enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .map(|(_, i)| *i)
                .collect();
            if let Some(s) = score(&chosen) {
                if s > best_score {
                    best_score = s;
                    best = chosen;
                }
            }
        }
    } else {
        // too many to try every combination: add the strongest that fit
        let mut order = candidates.clone();
        order.sort_by_key(|i| {
            let p = &pieces[*i];
            std::cmp::Reverse((p.physical, p.energy, p.radiation))
        });
        for i in order {
            let mut trial = best.clone();
            trial.push(i);
            if score(&trial).is_some() {
                best = trial;
            }
        }
    }

    best.sort_unstable();
    let selected: Vec<&ApparelPiece> = best.iter().map(|i| &pieces[*i]).collect();
    Loadout {
        limbs: resistances(&selected, &limbs),
        equipped: best,
    }
}

/// Why a piece cannot be put on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipBlock {
    /// Dog armor, power armor, or armor of the wrong kind for this character.
    NotWearable,
    /// Something already worn covers the same layer on a limb.
    Layer(String),
}

impl EquipBlock {
    pub fn message(&self) -> String {
        match self {
            EquipBlock::NotWearable => "this character cannot wear that".to_string(),
            EquipBlock::Layer(other) => format!("that clashes with the {other} already worn"),
        }
    }
}

/// Can `candidate` be put on over what is already `worn`?
pub fn can_equip(worn: &[ApparelPiece], candidate: &ApparelPiece, kind: OriginKind) -> Result<(), EquipBlock> {
    // robots may put on a hat, so wearability is judged by `usable`, except
    // that a hat is allowed here even though it does nothing for them
    let hat_on_robot = kind.is_robot() && candidate.kind == ApparelKind::Headgear && !candidate.dog;
    if !usable(candidate, kind) && !hat_on_robot {
        return Err(EquipBlock::NotWearable);
    }
    let limbs = Limb::active_for(kind);
    let mut all: Vec<&ApparelPiece> = worn.iter().collect();
    all.push(candidate);
    if layers_ok(&all, &limbs) {
        return Ok(());
    }
    // name the first worn piece that shares a limb and layer
    let clash = worn
        .iter()
        .find(|p| {
            p.covers.iter().any(|l| candidate.covers.contains(l))
                && (p.kind == candidate.kind
                    || (p.kind == ApparelKind::Outfit && matches!(candidate.kind, ApparelKind::Clothing | ApparelKind::Armor))
                    || (candidate.kind == ApparelKind::Outfit && matches!(p.kind, ApparelKind::Clothing | ApparelKind::Armor)))
        })
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "apparel".to_string());
    Err(EquipBlock::Layer(clash))
}

/// Can this character get in power armor? Robots can't, and neither can
/// super mutants or nightkin (their apparel has to be made for them).
pub fn can_wear_power_armor(kind: OriginKind) -> Result<(), EquipBlock> {
    match kind {
        OriginKind::Robot(_) | OriginKind::SuperMutant | OriginKind::Nightkin => Err(EquipBlock::NotWearable),
        _ => Ok(()),
    }
}

/// What exactly these worn pieces add up to on each limb (no optimizing).
pub fn loadout_of(worn: &[ApparelPiece], kind: OriginKind) -> Loadout {
    let limbs = Limb::active_for(kind);
    let selected: Vec<&ApparelPiece> = worn.iter().collect();
    Loadout {
        limbs: resistances(&selected, &limbs),
        equipped: (0..worn.len()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::RobotType;

    const HUMAN_LIMBS: [Limb; 5] = [Limb::Torso, Limb::LeftArm, Limb::RightArm, Limb::LeftLeg, Limb::RightLeg];

    fn piece(id: i64, kind: ApparelKind, dr: (i32, i32, i32), covers: &[Limb]) -> ApparelPiece {
        ApparelPiece {
            id,
            name: format!("piece {id}"),
            kind,
            dog: false,
            physical: dr.0,
            energy: dr.1,
            radiation: dr.2,
            covers: covers.to_vec(),
        }
    }

    fn ids(pieces: &[ApparelPiece], loadout: &Loadout) -> Vec<i64> {
        loadout.equipped.iter().map(|i| pieces[*i].id).collect()
    }

    #[test]
    fn nothing_to_wear_gives_an_empty_loadout() {
        let l = best_loadout(&[], OriginKind::Human);
        assert!(l.equipped.is_empty());
        assert_eq!(l.limbs.len(), 6);
        assert!(l.limbs.values().all(|r| *r == Resistance::default()));
    }

    #[test]
    fn clothing_and_armor_stack_but_an_outfit_replaces_both() {
        let pieces = vec![
            piece(1, ApparelKind::Clothing, (1, 1, 0), &HUMAN_LIMBS),
            piece(2, ApparelKind::Armor, (2, 2, 0), &[Limb::Torso]),
            piece(3, ApparelKind::Outfit, (1, 1, 0), &HUMAN_LIMBS),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        // clothing + torso armor (7 physical in all) beats the outfit (5)
        assert_eq!(ids(&pieces, &l), vec![1, 2]);
        assert_eq!(l.limbs[&Limb::Torso].physical, 3);
        assert_eq!(l.limbs[&Limb::LeftArm].physical, 1);
    }

    #[test]
    fn an_outfit_wins_when_it_is_better() {
        let pieces = vec![
            piece(1, ApparelKind::Clothing, (1, 0, 0), &HUMAN_LIMBS),
            piece(3, ApparelKind::Outfit, (3, 0, 0), &HUMAN_LIMBS),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(ids(&pieces, &l), vec![3]);
    }

    #[test]
    fn two_pieces_of_one_layer_cannot_cover_the_same_limb() {
        let pieces = vec![
            piece(1, ApparelKind::Armor, (2, 0, 0), &[Limb::Torso]),
            piece(2, ApparelKind::Armor, (3, 0, 0), &[Limb::Torso]),
            piece(3, ApparelKind::Armor, (1, 0, 0), &[Limb::LeftArm]),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(ids(&pieces, &l), vec![2, 3]);
    }

    #[test]
    fn leather_armor_pieces_for_different_limbs_all_fit() {
        let pieces = vec![
            piece(56, ApparelKind::Armor, (1, 2, 0), &[Limb::Torso]),
            piece(59, ApparelKind::Armor, (1, 2, 0), &[Limb::LeftArm]),
            piece(57, ApparelKind::Armor, (1, 2, 0), &[Limb::LeftLeg]),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(ids(&pieces, &l), vec![56, 59, 57]);
    }

    #[test]
    fn energy_breaks_a_physical_tie_and_radiation_the_next() {
        let pieces = vec![
            piece(1, ApparelKind::Outfit, (2, 1, 0), &HUMAN_LIMBS),
            piece(2, ApparelKind::Outfit, (2, 2, 0), &HUMAN_LIMBS),
            piece(3, ApparelKind::Outfit, (2, 2, 1), &HUMAN_LIMBS),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(ids(&pieces, &l), vec![3]);
    }

    #[test]
    fn headgear_stacks_with_an_outfit() {
        let pieces = vec![
            piece(1, ApparelKind::Outfit, (1, 0, 0), &HUMAN_LIMBS),
            piece(2, ApparelKind::Headgear, (1, 0, 0), &[Limb::Head]),
        ];
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(ids(&pieces, &l), vec![1, 2]);
        assert_eq!(l.limbs[&Limb::Head].physical, 1);
    }

    #[test]
    fn robots_wear_robot_armor_only() {
        let kind = OriginKind::Robot(RobotType::Protectron);
        let pieces = vec![
            piece(1, ApparelKind::Armor, (5, 5, 5), &[Limb::Body]),
            piece(2, ApparelKind::Headgear, (3, 3, 3), &[Limb::Head]),
            piece(3, ApparelKind::RobotArmor, (1, 1, 0), &[Limb::Body]),
            piece(4, ApparelKind::RobotArmor, (2, 0, 0), &[Limb::Head]),
        ];
        let l = best_loadout(&pieces, kind);
        assert_eq!(ids(&pieces, &l), vec![3, 4]);
        // and people never wear robot armor
        let human = best_loadout(&pieces, OriginKind::Human);
        assert!(!ids(&pieces, &human).contains(&3));
    }

    #[test]
    fn dog_and_power_armor_are_never_worn() {
        let mut dog = piece(1, ApparelKind::Armor, (9, 9, 9), &[Limb::Torso]);
        dog.dog = true;
        let power = piece(2, ApparelKind::PowerArmor, (9, 9, 9), &[Limb::Torso]);
        let l = best_loadout(&[dog, power], OriginKind::Human);
        assert!(l.equipped.is_empty());
    }

    #[test]
    fn pieces_covering_no_active_limb_are_ignored() {
        // a torso piece means nothing to a robot with a body
        let kind = OriginKind::Robot(RobotType::Securitron);
        let pieces = vec![piece(1, ApparelKind::RobotArmor, (4, 4, 4), &[Limb::Torso])];
        assert!(best_loadout(&pieces, kind).equipped.is_empty());
    }

    #[test]
    fn a_big_wardrobe_still_gets_a_valid_answer() {
        let mut pieces = Vec::new();
        for i in 0..20 {
            pieces.push(piece(i, ApparelKind::Armor, (1 + (i % 3) as i32, 0, 0), &[Limb::Torso]));
        }
        let l = best_loadout(&pieces, OriginKind::Human);
        assert_eq!(l.equipped.len(), 1); // one armor piece per limb
        assert_eq!(l.limbs[&Limb::Torso].physical, 3);
    }

    #[test]
    fn apparel_type_ids() {
        assert_eq!(ApparelKind::from_type_id(2), Some(ApparelKind::Outfit));
        assert_eq!(ApparelKind::from_type_id(6), Some(ApparelKind::RobotArmor));
        assert_eq!(ApparelKind::from_type_id(9), None);
    }

    fn mk(id: i64, kind: ApparelKind, covers: Vec<Limb>, physical: i32) -> ApparelPiece {
        ApparelPiece { id, name: format!("p{id}"), kind, dog: false, physical, energy: 0, radiation: 0, covers }
    }

    #[test]
    fn layering_decides_what_can_be_put_on() {
        let human = OriginKind::Human;
        let torso = vec![Limb::Torso];
        let clothing = mk(1, ApparelKind::Clothing, torso.clone(), 0);
        let armor = mk(2, ApparelKind::Armor, torso.clone(), 2);
        let armor2 = mk(3, ApparelKind::Armor, torso.clone(), 1);
        let outfit = mk(4, ApparelKind::Outfit, torso.clone(), 1);
        let hat = mk(5, ApparelKind::Headgear, vec![Limb::Head], 1);
        assert!(can_equip(&[clothing.clone()], &armor, human).is_ok());
        assert_eq!(
            can_equip(&[clothing.clone(), armor.clone()], &armor2, human),
            Err(EquipBlock::Layer("p2".to_string()))
        );
        assert!(can_equip(&[clothing.clone()], &outfit, human).is_err());
        assert!(can_equip(&[armor.clone()], &hat, human).is_ok());
        // robot armor is for robots, and a hat is allowed on a robot
        let robot_armor = mk(6, ApparelKind::RobotArmor, torso, 2);
        assert_eq!(can_equip(&[], &robot_armor, human), Err(EquipBlock::NotWearable));
    }

    #[test]
    fn a_loadout_of_worn_pieces_adds_them_up() {
        let a = mk(1, ApparelKind::Clothing, vec![Limb::Torso], 1);
        let b = mk(2, ApparelKind::Armor, vec![Limb::Torso, Limb::LeftArm], 2);
        let l = loadout_of(&[a, b], OriginKind::Human);
        assert_eq!(l.limbs[&Limb::Torso].physical, 3);
        assert_eq!(l.limbs[&Limb::LeftArm].physical, 2);
        assert_eq!(l.equipped, vec![0, 1]);
    }

    #[test]
    fn people_get_in_power_armor_robots_and_mutants_do_not() {
        assert!(can_wear_power_armor(OriginKind::Human).is_ok());
        assert!(can_wear_power_armor(OriginKind::Ghoul).is_ok());
        assert!(can_wear_power_armor(OriginKind::Synth).is_ok());
        assert!(can_wear_power_armor(OriginKind::SuperMutant).is_err());
        assert!(can_wear_power_armor(OriginKind::Robot(RobotType::Handy)).is_err());
    }
}
