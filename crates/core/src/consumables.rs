//! Using a consumable: healing, radiation, and the effects that stay on the
//! character until they are ended.
//!
//! Most consumable effects are rules text ("+2 Radiation damage
//! resistance", "RR1d20 STR&END"), so they are not applied to the numbers;
//! they are listed as active effects the player ends when they run out.
//! Healing and radiation are applied. A plain "+N HP" effect counts as
//! healing.

/// A consumable as the database describes it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConsumableInfo {
    pub id: i64,
    pub name: String,
    /// Hit points healed.
    pub heals: i64,
    /// Radiation taken.
    pub rads: i64,
    pub effects: Vec<String>,
    /// Duration code: "I" instant, "B" brief, "L" lasting, "0" none given.
    pub duration: String,
    /// Addiction rating (used from 1.5.0).
    pub addiction: i64,
}

/// What the duration code means, for showing.
pub fn duration_label(code: &str) -> &'static str {
    match code.trim() {
        "I" | "i" => "instant",
        "B" | "b" => "brief",
        "L" | "l" => "lasting",
        _ => "until ended",
    }
}

/// An effect that stays until ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEffect {
    pub consumable_id: i64,
    pub name: String,
    pub effects: Vec<String>,
    pub duration: String,
}

/// The result of using one consumable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseOutcome {
    pub health: i64,
    pub rads: i64,
    /// Effects to list until ended.
    pub lasting: Option<NewEffect>,
    /// Instant effects that are rules text, to tell the player once.
    pub notes: Vec<String>,
}

/// "+2HP" or "+2 HP" -> 2. "+3MaxHP" is not healing.
fn plain_heal(effect: &str) -> Option<i64> {
    let t = effect.trim();
    let rest = t.strip_prefix('+')?;
    let number = rest.strip_suffix("HP").or_else(|| rest.strip_suffix("hp"))?.trim();
    number.parse().ok()
}

pub fn use_consumable(info: &ConsumableInfo, health: i64, max_health: i64, rads: i64) -> UseOutcome {
    let mut heal = info.heals.max(0);
    let mut rest: Vec<String> = Vec::new();
    for effect in &info.effects {
        match plain_heal(effect) {
            Some(n) => heal += n.max(0),
            None => rest.push(effect.clone()),
        }
    }
    let new_health = (health + heal).min(max_health.max(health)).max(0);
    let new_rads = (rads + info.rads.max(0)).max(0);
    let instant = matches!(info.duration.trim(), "I" | "i");
    let (lasting, notes) = if rest.is_empty() {
        (None, Vec::new())
    } else if instant {
        (None, rest)
    } else {
        (
            Some(NewEffect {
                consumable_id: info.id,
                name: info.name.clone(),
                effects: rest,
                duration: info.duration.trim().to_string(),
            }),
            Vec::new(),
        )
    };
    UseOutcome { health: new_health, rads: new_rads, lasting, notes }
}

/// An addiction roll: one combat die per dose taken this session; the
/// character is addicted when the Effects rolled reach the consumable's
/// addiction rating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddictionRoll {
    /// Face index of each die (0..6; see `combat_face_label`).
    pub faces: Vec<usize>,
    pub effects: u32,
    pub rating: i64,
    pub addicted: bool,
}

pub fn roll_addiction(rng: &mut crate::Rng, doses: u32, rating: i64) -> AddictionRoll {
    let faces: Vec<usize> = (0..doses.max(1)).map(|_| rng.below(6) as usize).collect();
    addiction_result(faces, rating)
}

/// What a set of faces means for an addiction rating.
pub fn addiction_result(faces: Vec<usize>, rating: i64) -> AddictionRoll {
    let effects = faces.iter().filter(|f| combat_face_is_effect(**f)).count() as u32;
    AddictionRoll { addicted: rating > 0 && effects as i64 >= rating, faces, effects, rating }
}

/// Combat die faces: 1, 2, blank, blank, 1 with an Effect, 1 with an Effect.
pub fn combat_face_is_effect(face: usize) -> bool {
    face >= 4
}

pub fn combat_face_label(face: usize) -> &'static str {
    match face {
        0 => "1",
        1 => "2",
        2 | 3 => "0",
        _ => "1E",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(heals: i64, rads: i64, effects: &[&str], duration: &str) -> ConsumableInfo {
        ConsumableInfo {
            id: 1,
            name: "Thing".into(),
            heals,
            rads,
            effects: effects.iter().map(|s| s.to_string()).collect(),
            duration: duration.into(),
            addiction: 0,
        }
    }

    #[test]
    fn food_heals_and_irradiates() {
        let out = use_consumable(&item(4, 1, &[], "0"), 5, 12, 2);
        assert_eq!((out.health, out.rads), (9, 3));
        assert!(out.lasting.is_none() && out.notes.is_empty());
        // never past the maximum, never lowers health already above it
        assert_eq!(use_consumable(&item(10, 0, &[], "0"), 8, 12, 0).health, 12);
        assert_eq!(use_consumable(&item(1, 0, &[], "0"), 14, 12, 0).health, 14);
    }

    #[test]
    fn plain_hp_effects_count_as_healing() {
        let out = use_consumable(&item(0, 0, &["+2HP"], "I"), 3, 10, 0);
        assert_eq!(out.health, 5);
        assert!(out.notes.is_empty());
        assert_eq!(plain_heal("+3MaxHP"), None);
        assert_eq!(plain_heal("+4 HP"), Some(4));
    }

    #[test]
    fn text_effects_last_or_are_told_once() {
        let out = use_consumable(&item(0, 0, &["RR1d20 STR&END", "+3MaxHP"], "L"), 5, 10, 0);
        let effect = out.lasting.unwrap();
        assert_eq!(effect.effects, vec!["RR1d20 STR&END".to_string(), "+3MaxHP".to_string()]);
        assert_eq!(effect.duration, "L");
        let instant = use_consumable(&item(0, 0, &["Cure Illness"], "I"), 5, 10, 0);
        assert!(instant.lasting.is_none());
        assert_eq!(instant.notes, vec!["Cure Illness".to_string()]);
        // food with an effect and no duration lasts until ended
        assert!(use_consumable(&item(6, 0, &["+2 Radiation damage resistance"], "0"), 5, 10, 0).lasting.is_some());
    }

    #[test]
    fn durations_read_well() {
        assert_eq!(duration_label("L"), "lasting");
        assert_eq!(duration_label("B"), "brief");
        assert_eq!(duration_label("I"), "instant");
        assert_eq!(duration_label("0"), "until ended");
    }

    #[test]
    fn addiction_needs_enough_effects() {
        let r = addiction_result(vec![4, 0, 5], 2);
        assert_eq!(r.effects, 2);
        assert!(r.addicted);
        assert!(!addiction_result(vec![4, 1, 2], 2).addicted);
        assert!(!addiction_result(vec![5, 5], 0).addicted);
        let mut rng = crate::Rng::new(7);
        let r = roll_addiction(&mut rng, 3, 3);
        assert_eq!(r.faces.len(), 3);
        assert_eq!(r.addicted, r.effects >= 3);
        assert_eq!(combat_face_label(5), "1E");
    }
}
