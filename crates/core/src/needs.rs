//! Hunger, thirst, sleep and exposure, and the Fatigue they cause.
//!
//! Hunger, thirst and sleep are each a track of states, best first. Moving
//! into some states gains 1 Fatigue (hungry -> starving, thirsty ->
//! dehydrated, tired -> weary, weary -> exhausted), and the worst states are
//! sources of Fatigue. Each track keeps the Fatigue it caused; exposure is
//! only a Fatigue count. The character's Fatigue is the sum.

use crate::Rng;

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
    /// The party uses the optional thirst rules (6.3.0, Royal Flush p. 42):
    /// three states, each a step down every four hours. Kept with the party.
    pub parched: bool,
    /// What dehydration does to them under those rules: a bit for each row
    /// of `DEHYDRATION`.
    pub symptoms: u16,
}

/// The dehydration table (Royal Flush p. 43): two results of a d20 each.
pub const DEHYDRATION: [(&str, &str); 10] = [
    ("Dry mouth", "+1 difficulty on Speech tests; eating takes END + Survival, difficulty 1, or the food does nothing"),
    ("Can't sweat", "Fatigue from heat is doubled"),
    ("Extreme thirst", "on first coming to water: INT + Survival, difficulty 2, or drink all they can of it, safe or not"),
    ("Dizziness", "+1 difficulty on AGI tests; Sprint: 1 CD, and on an Effect they fall prone instead"),
    ("Swollen feet", "every two hours of heavy travel on foot: END + Athletics, difficulty 1, or 1 Fatigue"),
    ("Weakness", "+1 difficulty on STR tests; -50 carry weight"),
    ("Confusion", "+1 difficulty on INT tests; Interact is a major action"),
    ("Headache", "+1 difficulty on PER tests; Initiative is 2 lower"),
    ("Racing heart", "+1 difficulty on END tests; 1 Fatigue after every fight"),
    ("Fainting", "on gaining Fatigue: END + Survival, difficulty their Fatigue (5 at most), or fall unconscious for that many rounds"),
];

/// How hot or cold it is, for hunger and thirst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Climate {
    #[default]
    Mild,
    Cold,
    SevereCold,
    Hot,
    SevereHeat,
}

impl Climate {
    pub const ALL: [Climate; 5] = [Climate::Mild, Climate::Cold, Climate::SevereCold, Climate::Hot, Climate::SevereHeat];

    pub fn label(self) -> &'static str {
        match self {
            Climate::Mild => "mild",
            Climate::Cold => "cold (below 40 F)",
            Climate::SevereCold => "severe cold (below 0 F)",
            Climate::Hot => "hot (above 90 F)",
            Climate::SevereHeat => "severe heat (above 110 F)",
        }
    }

    pub fn is_cold(self) -> bool {
        matches!(self, Climate::Cold | Climate::SevereCold)
    }

    pub fn is_hot(self) -> bool {
        matches!(self, Climate::Hot | Climate::SevereHeat)
    }

    /// Fatigue from being out in it with no protection (core rulebook
    /// p. 192): 1 each time as many hours pass as they have Survival ranks
    /// (at least one), or 10 minutes per rank when it's severe.
    pub fn fatigue(self, survival: i64, minutes: i64) -> i64 {
        let ranks = survival.max(1);
        match self {
            Climate::Mild => 0,
            Climate::Cold | Climate::Hot => minutes / (ranks * 60),
            Climate::SevereCold | Climate::SevereHeat => minutes / (ranks * 10),
        }
    }
}

impl Default for Needs {
    fn default() -> Needs {
        Needs {
            states: [Need::Hunger.default_state(), Need::Thirst.default_state(), Need::Sleep.default_state()],
            fatigue: [0; 3],
            exposure: 0,
            parched: false,
            symptoms: 0,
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
        if need == Need::Thirst && self.parched {
            let to = (self.states[i] + delta.signum()).clamp(1, 3);
            // dehydrated and still going without: it all happens again
            if delta > 0 && to >= 2 {
                self.fatigue[i] += 1;
            }
            if to < 3 {
                self.symptoms = 0;
            }
            self.states[i] = to;
            return;
        }
        let to = need.clamp(self.states[i] + delta.signum());
        if to > self.states[i] && need.step_gains_fatigue(to) {
            self.fatigue[i] += 1;
        }
        self.states[i] = to;
    }

    /// The best state a track can be in: with the optional rules nobody is
    /// quenched.
    pub fn best(&self, need: Need) -> i64 {
        i64::from(need == Need::Thirst && self.parched)
    }

    /// Whether it can get worse: under the optional rules dehydration keeps
    /// adding to itself.
    pub fn can_worsen(&self, need: Need) -> bool {
        self.state(need) < need.worst() || (need == Need::Thirst && self.parched)
    }

    /// What happens in the state a track is in.
    pub fn rule(&self, need: Need) -> &'static str {
        match (need, self.parched, self.state(need)) {
            (Need::Thirst, true, 0 | 1) => "1 AP when they become hydrated; after four hours, thirsty",
            (Need::Thirst, true, 2) => "1 Fatigue on becoming thirsty; after four hours, dehydrated",
            (Need::Thirst, true, _) => "1 Fatigue and a roll on the dehydration table, and again every four hours; no Fatigue goes away",
            (_, _, state) => need.state_rule(state),
        }
    }

    /// Going a step worse into dehydration (or staying there) rolls on the
    /// dehydration table.
    pub fn rolls_symptom(&self, need: Need, delta: i64) -> bool {
        need == Need::Thirst && self.parched && delta > 0 && self.state(need) >= 2
    }

    /// One more symptom they don't have yet; `None` when they have them all,
    /// which drops them to 0 HP.
    pub fn add_symptom(&mut self, rng: &mut Rng) -> Option<usize> {
        let left: Vec<usize> = (0..DEHYDRATION.len()).filter(|k| self.symptoms & (1 << k) == 0).collect();
        let k = *left.get(rng.below(left.len().max(1) as u32) as usize)?;
        self.symptoms |= 1 << k;
        Some(k)
    }

    /// A step worse or better, with the dehydration roll it may need.
    pub fn go(&mut self, need: Need, delta: i64, rng: &mut Rng) {
        let rolls = self.rolls_symptom(need, delta);
        self.step(need, delta);
        if rolls {
            self.add_symptom(rng);
        }
    }

    pub fn symptom_list(&self) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
        let bits = self.symptoms;
        DEHYDRATION.iter().enumerate().filter(move |(k, _)| bits & (1 << k) != 0).map(|(_, s)| s)
    }

    /// How long until the next step down, in minutes, and whether the last
    /// state goes on costing Fatigue.
    fn lasts(&self, need: Need, climate: Climate, asleep: bool, rejuvenated: bool) -> i64 {
        let state = self.state(need) as usize;
        let hours: i64 = match need {
            Need::Hunger => [1, 4, 8, 16, 24][state.min(4)],
            Need::Thirst if self.parched => 4,
            Need::Thirst => [1, 2, 4, 8][state.min(3)],
            Need::Sleep => [8, 8, 8, 8, 4][state.min(4)],
        };
        let mut minutes = hours * 60;
        if (need == Need::Hunger && climate.is_cold()) || (need == Need::Thirst && climate.is_hot()) {
            minutes /= 2;
        }
        if need == Need::Thirst && self.parched && asleep {
            minutes *= 2;
        }
        if rejuvenated && state == 0 && need != Need::Sleep {
            minutes *= 2;
        }
        minutes
    }

    /// Time goes by. The meals or drinks had on the way are spread over it,
    /// each a step better. Each track starts at the beginning of its state.
    fn wear(&mut self, need: Need, minutes: i64, helped: u32, climate: Climate, asleep: bool, rejuvenated: bool, rng: &mut Rng) {
        let parts = i64::from(helped) + 1;
        let mut since = 0;
        for k in 0..parts {
            since += minutes * (k + 1) / parts - minutes * k / parts;
            loop {
                let lasts = self.lasts(need, climate, asleep, rejuvenated);
                if since < lasts {
                    break;
                }
                since -= lasts;
                if self.state(need) == need.worst() && !(need == Need::Thirst && self.parched) {
                    self.fatigue[need.index()] += 1;
                } else {
                    self.go(need, 1, rng);
                }
            }
            if k + 1 < parts {
                self.go(need, -1, rng);
                since = 0;
            }
        }
    }

    /// Hours on the road or in camp: hunger and thirst go on, and so does
    /// tiredness while awake. `slept` is for afterwards, with `sleep`.
    /// `rejuvenated`: the perk; being full or quenched lasts twice as long.
    #[allow(clippy::too_many_arguments)]
    pub fn pass(&mut self, minutes: i64, meals: u32, drinks: u32, climate: Climate, asleep: bool, rejuvenated: bool, rng: &mut Rng) {
        self.wear(Need::Hunger, minutes, meals, climate, asleep, rejuvenated, rng);
        self.wear(Need::Thirst, minutes, drinks, climate, asleep, rejuvenated, rng);
        if !asleep {
            self.wear(Need::Sleep, minutes, 0, climate, asleep, rejuvenated, rng);
        }
    }

    /// Switches between the core and the optional thirst rules.
    pub fn use_parched(&mut self, on: bool) {
        self.parched = on;
        if on {
            self.states[1] = self.states[1].max(1);
        } else {
            self.symptoms = 0;
        }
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
    /// Hunger is at its best.
    pub full: bool,
}

/// Mods from the needs (well rested: +2 maximum HP) and from the effect
/// text of each condition the character has ("-10 Carry Weight", "Gain 1
/// Fatigue", "+2 maximum HP"). Text the rules can't use is left alone.
pub fn condition_mods(needs: &Needs, effects: &[&str]) -> ConditionMods {
    let mut out = ConditionMods { full: needs.state(Need::Hunger) == 0, ..ConditionMods::default() };
    if needs.state(Need::Sleep) == 0 {
        out.max_health += 2;
    }
    if needs.parched && needs.symptom_list().any(|(n, _)| *n == "Weakness") {
        out.carry_weight -= 50;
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
        let mut n = Needs { states: [4, 1, 3], fatigue: [1, 0, 1], ..Default::default() };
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
        assert_eq!(m, ConditionMods { max_health: 2, carry_weight: 0, fatigue: 1, full: false });
    }

    #[test]
    fn hours_go_by() {
        let mut rng = Rng::new(5);
        // 4 h sated, 8 h peckish, 16 h hungry; thirst 2 + 4 + 8 h
        let mut n = Needs::default();
        n.pass(13 * 60, 0, 0, Climate::Mild, false, false, &mut rng);
        assert_eq!(n.states, [3, 3, 2]);
        assert_eq!(n.fatigue, [0, 1, 0]);
        // cold makes them hungry twice as fast, heat thirsty
        let mut n = Needs::default();
        n.pass(6 * 60, 0, 0, Climate::Cold, false, false, &mut rng);
        assert_eq!(n.state(Need::Hunger), 3);
        let mut n = Needs::default();
        n.pass(3 * 60, 0, 0, Climate::Hot, false, false, &mut rng);
        assert_eq!((n.state(Need::Thirst), n.fatigue_from(Need::Thirst)), (3, 1));
        // a drink every two hours keeps thirst away
        let mut n = Needs::default();
        n.pass(8 * 60, 1, 4, Climate::Mild, false, false, &mut rng);
        assert!(n.state(Need::Thirst) <= 2 && n.fatigue_from(Need::Thirst) == 0);
        // asleep, nobody gets tired
        n.pass(8 * 60, 0, 0, Climate::Mild, true, false, &mut rng);
        assert_eq!(n.state(Need::Sleep), 2);
        assert_eq!([Climate::Cold.fatigue(3, 420), Climate::SevereHeat.fatigue(0, 35), Climate::Mild.fatigue(1, 999)], [2, 3, 0]);
    }

    #[test]
    fn the_optional_thirst_rules() {
        let mut rng = Rng::new(9);
        let mut n = Needs::default();
        n.use_parched(true);
        n.pass(8 * 60, 0, 0, Climate::Mild, false, false, &mut rng);
        assert_eq!((n.state(Need::Thirst), n.fatigue_from(Need::Thirst), n.symptoms.count_ones()), (3, 2, 1));
        // it keeps happening
        n.go(Need::Thirst, 1, &mut rng);
        assert_eq!((n.state(Need::Thirst), n.fatigue_from(Need::Thirst), n.symptoms.count_ones()), (3, 3, 2));
        n.symptoms = 1 << 5;
        assert_eq!(condition_mods(&n, &[]).carry_weight, -50);
        n.go(Need::Thirst, -1, &mut rng);
        assert_eq!((n.state(Need::Thirst), n.symptoms), (2, 0));
        n.go(Need::Thirst, -1, &mut rng);
        n.go(Need::Thirst, -1, &mut rng);
        assert_eq!(n.state(Need::Thirst), 1, "nobody is quenched");
        // a night's sleep: thirsty, not dehydrated
        n.pass(8 * 60, 0, 0, Climate::Mild, true, false, &mut rng);
        assert_eq!(n.state(Need::Thirst), 2);
        n.symptoms = 0x3ff;
        assert_eq!(n.add_symptom(&mut rng), None);
    }
}
