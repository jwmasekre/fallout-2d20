//! Hunger, thirst, sleep and exposure, and the Fatigue they cause.
//!
//! Hunger, thirst and sleep are each a track of states, best first. Moving
//! into some states gains 1 Fatigue (hungry -> starving, thirsty ->
//! dehydrated, tired -> weary, weary -> exhausted), and the worst states are
//! sources of Fatigue. Each track keeps the Fatigue it caused; exposure is
//! only a Fatigue count. The character's Fatigue is the sum.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Hunger,
    Thirst,
    Sleep,
}

impl Need {
    pub const ALL: [Need; 3] = [Need::Hunger, Need::Thirst, Need::Sleep];

    pub fn name(self) -> &'static str {
        match self {
            Need::Hunger => "hunger",
            Need::Thirst => "thirst",
            Need::Sleep => "sleep",
        }
    }

    /// The track's states, best first.
    pub fn states(self) -> &'static [&'static str] {
        match self {
            Need::Hunger => &["full", "sated", "peckish", "hungry", "starving"],
            Need::Thirst => &["quenched", "hydrated", "thirsty", "dehydrated"],
            Need::Sleep => &["well rested", "rested", "tired", "weary", "exhausted"],
        }
    }

    /// Where a character starts: sated, hydrated, rested.
    pub fn default_state(self) -> i64 {
        1
    }

    /// What the book says happens in each state.
    pub fn state_rule(self, state: i64) -> &'static str {
        match (self, state) {
            (Need::Hunger, 0) => "can't eat any more food while full; after an hour, sated",
            (Need::Hunger, 1) => "after four hours, peckish",
            (Need::Hunger, 2) => "after eight hours, hungry",
            (Need::Hunger, 3) => "after sixteen hours, gain 1 Fatigue and become starving",
            (Need::Hunger, _) => "gain 1 Fatigue every day; hunger is a source of Fatigue",
            (Need::Thirst, 0) => "more drinks have no effect; after an hour, hydrated",
            (Need::Thirst, 1) => "after two hours, thirsty",
            (Need::Thirst, 2) => "after four hours, gain 1 Fatigue and become dehydrated",
            (Need::Thirst, _) => "gain 1 Fatigue every eight hours; thirst is a source of Fatigue",
            (Need::Sleep, 0) => "+2 maximum HP until you next sleep; after eight hours, tired",
            (Need::Sleep, 1) => "after eight hours, tired",
            (Need::Sleep, 2) => "after eight hours, gain 1 Fatigue and become weary",
            (Need::Sleep, 3) => "after eight hours, gain 1 Fatigue and become exhausted; sleep is a source of Fatigue",
            (Need::Sleep, _) => "gain 1 Fatigue every four hours; sleep is a source of Fatigue",
        }
    }

    fn worst(self) -> i64 {
        self.states().len() as i64 - 1
    }

    /// A state in range.
    pub fn clamp(self, state: i64) -> i64 {
        state.clamp(0, self.worst())
    }

    /// Moving down into `state` gains 1 Fatigue.
    pub fn step_gains_fatigue(self, state: i64) -> bool {
        match self {
            Need::Hunger => state == 4,
            Need::Thirst => state == 3,
            Need::Sleep => state == 3 || state == 4,
        }
    }

    /// The state makes this track a source of Fatigue (starving,
    /// dehydrated, weary or exhausted).
    pub fn is_source(self, state: i64) -> bool {
        match self {
            Need::Hunger => state >= 4,
            Need::Thirst => state >= 3,
            Need::Sleep => state >= 3,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The character's needs: states for hunger, thirst and sleep, the Fatigue
/// each caused, and Fatigue from exposure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    /// hunger, thirst, sleep
    pub states: [i64; 3],
    /// Fatigue from hunger, thirst, sleep
    pub fatigue: [i64; 3],
    pub exposure: i64,
}

impl Default for Needs {
    fn default() -> Needs {
        Needs {
            states: [Need::Hunger.default_state(), Need::Thirst.default_state(), Need::Sleep.default_state()],
            fatigue: [0; 3],
            exposure: 0,
        }
    }
}

impl Needs {
    pub fn state(&self, need: Need) -> i64 {
        self.states[need.index()]
    }

    pub fn fatigue_from(&self, need: Need) -> i64 {
        self.fatigue[need.index()]
    }

    /// All Fatigue, from every source.
    pub fn total_fatigue(&self) -> i64 {
        self.fatigue.iter().sum::<i64>() + self.exposure
    }

    /// One step worse (+1) or better (-1). Getting worse into a state that
    /// gains Fatigue adds 1 to that track's Fatigue; getting better never
    /// removes Fatigue (that takes rest).
    pub fn step(&mut self, need: Need, delta: i64) {
        let i = need.index();
        let to = need.clamp(self.states[i] + delta.signum());
        if to > self.states[i] && need.step_gains_fatigue(to) {
            self.fatigue[i] += 1;
        }
        self.states[i] = to;
    }

    /// Fatigue from one track up or down (never below 0).
    pub fn adjust_fatigue(&mut self, need: Need, delta: i64) {
        let i = need.index();
        self.fatigue[i] = (self.fatigue[i] + delta).max(0);
    }

    pub fn adjust_exposure(&mut self, delta: i64) {
        self.exposure = (self.exposure + delta).max(0);
    }

    /// Any track is a source of Fatigue right now (exposure counts while it
    /// has Fatigue, since the character is still exposed until sheltered).
    pub fn has_source(&self) -> bool {
        Need::ALL.iter().any(|n| n.is_source(self.state(*n)))
    }

    /// End of a non-combat scene: with no source of Fatigue, remove 1
    /// (from exposure first, then the tracks in order). `false` when it
    /// couldn't (a source remains, or no Fatigue).
    pub fn end_of_scene(&mut self) -> bool {
        if self.has_source() || self.total_fatigue() == 0 {
            return false;
        }
        if self.exposure > 0 {
            self.exposure -= 1;
        } else if let Some(f) = self.fatigue.iter_mut().find(|f| **f > 0) {
            *f -= 1;
        }
        true
    }

    /// Six or more hours of sleep: rested (well rested with `safe`, for
    /// eight hours somewhere safe). Sleep's own Fatigue goes; all Fatigue
    /// goes if nothing else was a source.
    pub fn sleep(&mut self, safe: bool) {
        let other_source = [Need::Hunger, Need::Thirst].iter().any(|n| n.is_source(self.state(*n)));
        self.states[Need::Sleep.index()] = if safe { 0 } else { 1 };
        self.fatigue[Need::Sleep.index()] = 0;
        if !other_source {
            self.fatigue = [0; 3];
            self.exposure = 0;
        }
    }
}

/// What the character's conditions change: maximum HP, carry weight, and
/// Fatigue they cause while they last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConditionMods {
    pub max_health: i32,
    pub carry_weight: i32,
    pub fatigue: i64,
}

/// Mods from the needs (well rested: +2 maximum HP) and from the effect
/// text of each condition the character has ("-10 Carry Weight", "Gain 1
/// Fatigue", "+2 maximum HP"). Text the rules can't use is left alone.
pub fn condition_mods(needs: &Needs, effects: &[&str]) -> ConditionMods {
    let mut out = ConditionMods::default();
    if needs.state(Need::Sleep) == 0 {
        out.max_health += 2;
    }
    for text in effects {
        for part in text.split([';', '.', ',']) {
            // "+10 Carry Weight this scene" lasts while the effect does
            let part = part.trim();
            let part = part.strip_suffix(" this scene").unwrap_or(part).trim();
            let lower = part.to_lowercase();
            let number = signed_number(part);
            if lower.ends_with("carry weight") {
                if let Some(n) = number {
                    out.carry_weight += n as i32;
                }
            } else if lower.ends_with("maximum hp") || lower.ends_with("max hp") {
                if let Some(n) = number {
                    out.max_health += n as i32;
                }
            } else if let Some(rest) = lower.strip_prefix("gain ") {
                if let Some(n) = rest.strip_suffix(" fatigue").and_then(|n| n.trim().parse::<i64>().ok()) {
                    out.fatigue += n;
                }
            }
        }
    }
    out
}

/// The leading "+2" / "-10" of a phrase.
fn signed_number(part: &str) -> Option<i64> {
    let word = part.split_whitespace().next()?;
    word.parse::<i64>().ok()
}

/// HP lost at the start of a scene: 1 for every 2 Fatigue, not reduced by
/// damage resistance.
pub fn fatigue_hp_loss(fatigue: i64) -> i64 {
    fatigue.max(0) / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getting_worse_gains_fatigue_at_the_right_steps() {
        let mut n = Needs::default();
        for _ in 0..3 {
            n.step(Need::Hunger, 1);
        }
        // sated -> peckish -> hungry -> starving: only the last gains
        assert_eq!(n.state(Need::Hunger), 4);
        assert_eq!(n.fatigue_from(Need::Hunger), 1);
        n.step(Need::Hunger, 1); // already the worst
        assert_eq!(n.fatigue_from(Need::Hunger), 1);

        n.step(Need::Sleep, 1); // tired
        n.step(Need::Sleep, 1); // weary +1
        n.step(Need::Sleep, 1); // exhausted +1
        assert_eq!(n.fatigue_from(Need::Sleep), 2);

        n.step(Need::Thirst, 1);
        n.step(Need::Thirst, 1); // dehydrated +1
        n.adjust_exposure(2);
        assert_eq!(n.total_fatigue(), 1 + 2 + 1 + 2);
        assert_eq!(fatigue_hp_loss(n.total_fatigue()), 3);
    }

    #[test]
    fn eating_does_not_remove_fatigue() {
        let mut n = Needs::default();
        n.step(Need::Hunger, 1);
        n.step(Need::Hunger, 1);
        n.step(Need::Hunger, 1);
        n.step(Need::Hunger, -1);
        assert_eq!(n.state(Need::Hunger), 3);
        assert_eq!(n.fatigue_from(Need::Hunger), 1);
        n.adjust_fatigue(Need::Hunger, -5);
        assert_eq!(n.fatigue_from(Need::Hunger), 0);
    }

    #[test]
    fn rest_removes_fatigue_only_without_sources() {
        let mut n = Needs::default();
        n.adjust_exposure(1);
        n.adjust_fatigue(Need::Thirst, 1);
        n.states[1] = 3; // dehydrated: a source
        assert!(!n.end_of_scene());
        n.states[1] = 1;
        assert!(n.end_of_scene());
        assert_eq!(n.total_fatigue(), 1);

        // sleeping while starving clears sleep's Fatigue only
        let mut n = Needs { states: [4, 1, 3], fatigue: [1, 0, 1], exposure: 0 };
        n.sleep(false);
        assert_eq!(n.states, [4, 1, 1]);
        assert_eq!(n.total_fatigue(), 1);
        n.states[0] = 2;
        n.sleep(true);
        assert_eq!(n.state(Need::Sleep), 0);
        assert_eq!(n.total_fatigue(), 0);
    }

    #[test]
    fn conditions_change_hp_carry_weight_and_fatigue() {
        let rested = Needs::default();
        let mut well = Needs::default();
        well.sleep(true);
        assert_eq!(condition_mods(&rested, &[]), ConditionMods::default());
        assert_eq!(condition_mods(&well, &[]).max_health, 2);
        let m = condition_mods(
            &rested,
            &[
                "-10 Carry Weight",
                "Gain 1 Fatigue; you can only save AP into group pool if there are 3 or fewer AP saved",
                "INT tests suffer +1 difficulty",
                "+2 max HP",
                "+10 Carry Weight this scene",
            ],
        );
        assert_eq!(m, ConditionMods { max_health: 2, carry_weight: 0, fatigue: 1 });
    }
}
