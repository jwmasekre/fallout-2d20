//! SPECIAL assignment: the three preset arrays, custom point-buy, origin
//! limits (super mutants / nightkin) and the gifted / intense training boosts.

use crate::attribute::{Attribute, Special};
use crate::facts::OriginKind;

pub const CUSTOM_POINTS: i32 = 40;
pub const CUSTOM_START: i32 = 5;
pub const ASSIGN_MIN: i32 = 4;
pub const ASSIGN_MAX: i32 = 10;
/// How many attributes the Gifted trait lets you raise.
pub const GIFTED_PICKS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum SpecialMode {
    Balanced,
    Focused,
    Specialized,
    Custom,
}

impl SpecialMode {
    pub const ALL: [SpecialMode; 4] = [
        SpecialMode::Balanced,
        SpecialMode::Focused,
        SpecialMode::Specialized,
        SpecialMode::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SpecialMode::Balanced => "Balanced",
            SpecialMode::Focused => "Focused",
            SpecialMode::Specialized => "Specialized",
            SpecialMode::Custom => "Custom",
        }
    }

    /// The array of values to hand out, or `None` for custom point-buy.
    pub fn preset(self) -> Option<[i32; 7]> {
        match self {
            SpecialMode::Balanced => Some([6, 6, 6, 6, 6, 5, 5]),
            SpecialMode::Focused => Some([8, 7, 6, 6, 5, 4, 4]),
            SpecialMode::Specialized => Some([9, 8, 5, 5, 5, 4, 4]),
            SpecialMode::Custom => None,
        }
    }
}

/// Per-attribute limits that depend on the origin.
///
/// * `assign_max` - highest value the player may assign during creation
/// * `bonus` - flat amount added after assignment
/// * `final_max` - ceiling for the final value (gifted / training stop here)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributeLimits {
    assign_max: [i32; 7],
    bonus: [i32; 7],
    final_max: [i32; 7],
}

impl AttributeLimits {
    pub fn for_origin(kind: OriginKind) -> Self {
        let mut limits = AttributeLimits {
            assign_max: [ASSIGN_MAX; 7],
            bonus: [0; 7],
            final_max: [ASSIGN_MAX; 7],
        };
        let mutant_mind_cap = match kind {
            OriginKind::SuperMutant => Some(6),
            OriginKind::Nightkin => Some(8),
            _ => None,
        };
        if let Some(cap) = mutant_mind_cap {
            for a in [Attribute::Strength, Attribute::Endurance] {
                limits.bonus[a.index()] = 2;
                limits.final_max[a.index()] = ASSIGN_MAX + 2;
            }
            for a in [Attribute::Intelligence, Attribute::Charisma] {
                limits.assign_max[a.index()] = cap;
                limits.final_max[a.index()] = cap;
            }
        }
        limits
    }

    pub fn assign_max(&self, a: Attribute) -> i32 {
        self.assign_max[a.index()]
    }

    pub fn bonus(&self, a: Attribute) -> i32 {
        self.bonus[a.index()]
    }

    pub fn final_max(&self, a: Attribute) -> i32 {
        self.final_max[a.index()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignError {
    /// That value is not left in the preset array.
    NotAvailable,
    AboveMax,
    BelowMin,
    /// Custom mode only: not enough of the 40 points left.
    NoPointsLeft,
}

/// The state of the SPECIAL assignment screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialAssignment {
    mode: SpecialMode,
    values: [Option<i32>; 7],
    limits: AttributeLimits,
}

impl SpecialAssignment {
    pub fn new(mode: SpecialMode, limits: AttributeLimits) -> Self {
        let values = if mode == SpecialMode::Custom {
            [Some(CUSTOM_START); 7]
        } else {
            [None; 7]
        };
        SpecialAssignment { mode, values, limits }
    }

    pub fn mode(&self) -> SpecialMode {
        self.mode
    }

    /// Switching mode throws away the current assignment.
    pub fn set_mode(&mut self, mode: SpecialMode) {
        *self = SpecialAssignment::new(mode, self.limits);
    }

    pub fn limits(&self) -> &AttributeLimits {
        &self.limits
    }

    pub fn value(&self, a: Attribute) -> Option<i32> {
        self.values[a.index()]
    }

    /// Preset modes: values still available to hand out (a multiset).
    /// Custom mode: always empty.
    pub fn remaining_values(&self) -> Vec<i32> {
        let mut pool: Vec<i32> = self
            .mode
            .preset()
            .map(|p| p.to_vec())
            .unwrap_or_default();
        for v in self.values.iter().flatten() {
            if let Some(pos) = pool.iter().position(|x| x == v) {
                pool.remove(pos);
            }
        }
        pool
    }

    /// What the dropdown for `a` offers: each distinct remaining value once,
    /// highest first, respecting the origin's cap, plus the value `a`
    /// currently holds so it stays selectable.
    pub fn assignable_options(&self, a: Attribute) -> Vec<i32> {
        let cap = self.limits.assign_max(a);
        let mut options: Vec<i32> = self
            .remaining_values()
            .into_iter()
            .filter(|v| *v <= cap)
            .collect();
        if let Some(current) = self.values[a.index()] {
            options.push(current);
        }
        options.sort_unstable_by(|x, y| y.cmp(x));
        options.dedup();
        options
    }

    /// Custom mode: points still to spend out of the 40.
    pub fn points_remaining(&self) -> i32 {
        CUSTOM_POINTS - self.values.iter().flatten().sum::<i32>()
    }

    pub fn assign(&mut self, a: Attribute, value: i32) -> Result<(), AssignError> {
        let cap = self.limits.assign_max(a);
        if value > cap {
            return Err(AssignError::AboveMax);
        }
        let idx = a.index();
        if self.mode == SpecialMode::Custom {
            if value < ASSIGN_MIN {
                return Err(AssignError::BelowMin);
            }
            let old = self.values[idx].unwrap_or(0);
            if self.points_remaining() + old - value < 0 {
                return Err(AssignError::NoPointsLeft);
            }
            self.values[idx] = Some(value);
            return Ok(());
        }
        // preset: the attribute's old value goes back into the pool first
        let old = self.values[idx].take();
        if self.remaining_values().contains(&value) {
            self.values[idx] = Some(value);
            Ok(())
        } else {
            self.values[idx] = old;
            Err(AssignError::NotAvailable)
        }
    }

    /// Restores a finished assignment as custom values (used when a saved
    /// character is reopened: the array it came from is not stored, and any
    /// valid assignment is a valid custom one). Needs 4..=max each and a
    /// total of at most 40.
    pub fn set_custom_values(&mut self, values: [i32; 7]) -> Result<(), AssignError> {
        for a in Attribute::ALL {
            let v = values[a.index()];
            if v < ASSIGN_MIN {
                return Err(AssignError::BelowMin);
            }
            if v > self.limits.assign_max(a) {
                return Err(AssignError::AboveMax);
            }
        }
        if values.iter().sum::<i32>() > CUSTOM_POINTS {
            return Err(AssignError::NoPointsLeft);
        }
        self.mode = SpecialMode::Custom;
        self.values = values.map(Some);
        Ok(())
    }

    /// Custom values as near as creation allows to a final SPECIAL, such as an
    /// npc's, who has more points: what's above the minimum is scaled down
    /// in proportion. Points left over stay to spend.
    pub fn suggest(&mut self, wanted: &Special) {
        let want = Attribute::ALL.map(|a| (wanted[a] - self.limits.bonus(a)).clamp(ASSIGN_MIN, self.limits.assign_max(a)) - ASSIGN_MIN);
        let (total, room) = (want.iter().sum::<i32>(), CUSTOM_POINTS - 7 * ASSIGN_MIN);
        let mut extra = want;
        if total > room {
            extra = want.map(|w| w * room / total);
            // the points lost to rounding go where most was cut off
            let mut order: Vec<usize> = (0..7).collect();
            order.sort_by_key(|i| std::cmp::Reverse(want[*i] * room % total));
            let left = room - extra.iter().sum::<i32>();
            for i in order.into_iter().take(left.max(0) as usize) {
                extra[i] += 1;
            }
        }
        let _ = self.set_custom_values(extra.map(|e| e + ASSIGN_MIN));
    }

    /// Preset modes: put an attribute's value back in the pool.
    pub fn clear(&mut self, a: Attribute) {
        if self.mode != SpecialMode::Custom {
            self.values[a.index()] = None;
        }
    }

    /// Custom mode `[+]` button.
    pub fn increase(&mut self, a: Attribute) -> bool {
        match self.values[a.index()] {
            Some(v) if self.mode == SpecialMode::Custom => self.assign(a, v + 1).is_ok(),
            _ => false,
        }
    }

    /// Custom mode `[-]` button.
    pub fn decrease(&mut self, a: Attribute) -> bool {
        match self.values[a.index()] {
            Some(v) if self.mode == SpecialMode::Custom => self.assign(a, v - 1).is_ok(),
            _ => false,
        }
    }

    /// The condition for moving to the next page.
    pub fn is_complete(&self) -> bool {
        if self.values.iter().any(|v| v.is_none()) {
            return false;
        }
        match self.mode {
            SpecialMode::Custom => self.points_remaining() == 0,
            _ => self.remaining_values().is_empty(),
        }
    }

    /// The assigned values (before origin bonus and boosts), once complete.
    pub fn base_special(&self) -> Option<Special> {
        if !self.is_complete() {
            return None;
        }
        let mut s = Special::default();
        for a in Attribute::ALL {
            s[a] = self.values[a.index()]?;
        }
        Some(s)
    }
}

/// Attribute boosts chosen from traits and perks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpecialModifiers {
    /// Attributes raised by the Gifted trait (up to [`GIFTED_PICKS`]).
    pub gifted: Vec<Attribute>,
    /// One entry per rank of Intense Training, naming the attribute raised.
    pub trained: Vec<Attribute>,
}

/// Final value of one attribute: assigned value + origin bonus, then each
/// boost naming the attribute adds 1 unless it is already at its ceiling.
pub fn final_value(assigned: i32, a: Attribute, limits: &AttributeLimits, mods: &SpecialModifiers) -> i32 {
    let mut value = assigned + limits.bonus(a);
    for boosted in mods.gifted.iter().chain(mods.trained.iter()) {
        if *boosted == a && value < limits.final_max(a) {
            value += 1;
        }
    }
    value
}

/// Final SPECIAL for a complete assignment.
pub fn final_special(base: &Special, limits: &AttributeLimits, mods: &SpecialModifiers) -> Special {
    let mut out = *base;
    for a in Attribute::ALL {
        out[a] = final_value(base[a], a, limits, mods);
    }
    out
}

/// Can this attribute take one more point from a boost right now?
pub fn can_boost(current_final: i32, a: Attribute, limits: &AttributeLimits) -> bool {
    current_final < limits.final_max(a)
}

/// What was saved, to tell later whether the page changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialSaved {
    assignment: SpecialAssignment,
    gifted: Vec<Attribute>,
}

/// The whole step: the assignment, and what the Gifted trait and Intense
/// Training add to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialDraft {
    pub assignment: SpecialAssignment,
    pub gifted: Vec<Attribute>,
    /// Intense Training boosts, one per rank. The perk page manages these.
    trained: Vec<Attribute>,
    kind: OriginKind,
    pub has_gifted: bool,
}

impl SpecialDraft {
    pub fn new(kind: OriginKind, has_gifted: bool) -> SpecialDraft {
        SpecialDraft {
            assignment: SpecialAssignment::new(SpecialMode::Balanced, AttributeLimits::for_origin(kind)),
            gifted: Vec::new(),
            trained: Vec::new(),
            kind,
            has_gifted,
        }
    }

    /// Rebuilds a saved page. The array the values came from is not stored,
    /// so the assignment comes back as custom values (every valid assignment
    /// is a valid custom one). `None` when the saved numbers cannot be
    /// explained (for example a boost that was skipped at a maximum).
    pub fn restored(
        kind: OriginKind,
        has_gifted: bool,
        final_special: &Special,
        gifted: &[Attribute],
        trained: &[Attribute],
    ) -> Option<SpecialDraft> {
        let mut page = SpecialDraft::new(kind, has_gifted);
        let limits = page.limits();
        let mut values = [0i32; 7];
        for a in Attribute::ALL {
            let boosts = gifted.iter().chain(trained.iter()).filter(|x| **x == a).count() as i32;
            values[a.index()] = final_special[a] - limits.bonus(a) - boosts;
        }
        page.assignment.set_custom_values(values).ok()?;
        page.gifted = gifted.to_vec();
        page.trained = trained.to_vec();
        Some(page)
    }

    /// The same assignment under another origin's limits, as near as they
    /// allow. Training belongs to the perks.
    pub fn carried(kind: OriginKind, has_gifted: bool, from: &SpecialDraft) -> SpecialDraft {
        let mut page = SpecialDraft::new(kind, has_gifted);
        if let Some(base) = from.assignment.base_special() {
            let mut wanted = base;
            for a in Attribute::ALL {
                wanted[a] += page.limits().bonus(a);
            }
            page.suggest(&wanted);
        }
        if has_gifted {
            page.gifted = from.gifted.clone();
        }
        page
    }

    /// Starts from someone else's SPECIAL, as near as the rules allow.
    pub fn suggest(&mut self, wanted: &Special) {
        self.assignment.suggest(wanted);
    }

    /// The page was built for this origin kind and trait set. A different
    /// origin means different limits, so it starts over.
    pub fn matches(&self, kind: OriginKind, has_gifted: bool) -> bool {
        self.kind == kind && self.has_gifted == has_gifted
    }

    pub fn limits(&self) -> AttributeLimits {
        *self.assignment.limits()
    }

    pub fn mods(&self) -> SpecialModifiers {
        SpecialModifiers {
            gifted: self.gifted.clone(),
            trained: self.trained.clone(),
        }
    }

    /// Everything assigned, and the gifted picks made when the trait is there.
    pub fn is_complete(&self) -> bool {
        self.assignment.is_complete() && (!self.has_gifted || self.gifted.len() == GIFTED_PICKS)
    }

    pub fn snapshot(&self) -> SpecialSaved {
        SpecialSaved {
            assignment: self.assignment.clone(),
            gifted: self.gifted.clone(),
        }
    }

    pub fn gifted(&self) -> &[Attribute] {
        &self.gifted
    }

    /// One entry per rank of Intense Training.
    pub fn trained(&self) -> &[Attribute] {
        &self.trained
    }

    /// Can one more Intense Training rank go into this attribute?
    pub fn can_train(&self, a: Attribute) -> bool {
        match self.final_special() {
            Some(current) => current[a] < self.limits().final_max(a),
            None => false,
        }
    }

    pub fn add_training(&mut self, a: Attribute) -> bool {
        if self.can_train(a) {
            self.trained.push(a);
            true
        } else {
            false
        }
    }

    /// Takes back one rank of Intense Training from this attribute.
    pub fn remove_training(&mut self, a: Attribute) -> bool {
        match self.trained.iter().position(|x| *x == a) {
            Some(pos) => {
                self.trained.remove(pos);
                true
            }
            None => false,
        }
    }

    pub fn clear_training(&mut self) {
        self.trained.clear();
    }

    /// The final SPECIAL, once complete.
    pub fn final_special(&self) -> Option<Special> {
        if !self.is_complete() {
            return None;
        }
        let base = self.assignment.base_special()?;
        Some(final_special(&base, &self.limits(), &self.mods()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn human() -> AttributeLimits {
        AttributeLimits::for_origin(OriginKind::Human)
    }

    #[test]
    fn an_npcs_numbers_are_scaled_to_fit() {
        let special = |v: [i32; 7]| {
            let mut s = Special::default();
            Attribute::ALL.iter().zip(v).for_each(|(a, n)| s[*a] = n);
            s
        };
        let mut a = SpecialAssignment::new(SpecialMode::Balanced, human());
        // Alice McLafferty, 54 points
        a.suggest(&special([5, 9, 6, 10, 9, 7, 8]));
        assert_eq!(a.base_special(), Some(special([5, 6, 5, 7, 6, 5, 6])));
        // fewer than 40: the rest is left to spend
        a.suggest(&special([5, 5, 5, 5, 5, 5, 5]));
        assert_eq!(a.points_remaining(), 5);
        a.suggest(&special([2, 12, 4, 4, 4, 4, 4]));
        assert_eq!(a.points_remaining(), 6);
        let mut m = SpecialAssignment::new(SpecialMode::Balanced, AttributeLimits::for_origin(OriginKind::SuperMutant));
        m.suggest(&special([12, 6, 11, 9, 8, 6, 4]));
        assert!(m.is_complete());
    }

    #[test]
    fn preset_dropdown_shows_each_value_once() {
        let a = SpecialAssignment::new(SpecialMode::Balanced, human());
        assert_eq!(a.assignable_options(Attribute::Strength), vec![6, 5]);
    }

    #[test]
    fn preset_assignment_consumes_the_pool() {
        let mut a = SpecialAssignment::new(SpecialMode::Specialized, human());
        a.assign(Attribute::Strength, 9).unwrap();
        assert_eq!(a.assign(Attribute::Perception, 9), Err(AssignError::NotAvailable));
        a.assign(Attribute::Perception, 8).unwrap();
        // reassigning gives the old value back
        a.assign(Attribute::Strength, 5).unwrap();
        assert!(a.remaining_values().contains(&9));
        assert!(!a.is_complete());
    }

    #[test]
    fn complete_balanced_array() {
        let mut a = SpecialAssignment::new(SpecialMode::Balanced, human());
        let order = [6, 6, 6, 6, 6, 5, 5];
        for (attr, v) in Attribute::ALL.iter().zip(order) {
            a.assign(*attr, v).unwrap();
        }
        assert!(a.is_complete());
        assert_eq!(a.base_special().unwrap().total(), 40);
    }

    #[test]
    fn custom_points() {
        let mut a = SpecialAssignment::new(SpecialMode::Custom, human());
        assert_eq!(a.points_remaining(), 5); // 40 - 7*5
        assert!(a.increase(Attribute::Luck));
        assert_eq!(a.value(Attribute::Luck), Some(6));
        assert!(a.decrease(Attribute::Agility)); // 5 -> 4
        assert!(!a.decrease(Attribute::Agility)); // minimum is 4
        assert_eq!(a.points_remaining(), 5 - 1 + 1);
        // spend the rest
        while a.increase(Attribute::Strength) {}
        assert_eq!(a.value(Attribute::Strength), Some(10));
        assert!(a.points_remaining() >= 0);
    }

    #[test]
    fn custom_complete_needs_all_40() {
        let mut a = SpecialAssignment::new(SpecialMode::Custom, human());
        assert!(!a.is_complete());
        for _ in 0..5 {
            assert!(a.increase(Attribute::Intelligence));
        }
        assert_eq!(a.points_remaining(), 0);
        assert!(a.is_complete());
    }

    #[test]
    fn super_mutant_limits() {
        let limits = AttributeLimits::for_origin(OriginKind::SuperMutant);
        assert_eq!(limits.bonus(Attribute::Strength), 2);
        assert_eq!(limits.final_max(Attribute::Endurance), 12);
        assert_eq!(limits.assign_max(Attribute::Intelligence), 6);
        let a = SpecialAssignment::new(SpecialMode::Specialized, limits);
        // 9 and 8 are not offered for charisma on a super mutant
        assert_eq!(a.assignable_options(Attribute::Charisma), vec![5, 4]);
        let nk = AttributeLimits::for_origin(OriginKind::Nightkin);
        assert_eq!(nk.assign_max(Attribute::Charisma), 8);
    }

    #[test]
    fn a_saved_assignment_comes_back_as_custom_values() {
        let mut a = SpecialAssignment::new(SpecialMode::Specialized, human());
        a.set_custom_values([9, 8, 5, 5, 5, 4, 4]).unwrap();
        assert_eq!(a.mode(), SpecialMode::Custom);
        assert!(a.is_complete());
        assert_eq!(a.base_special().unwrap().total(), 40);
        assert_eq!(a.set_custom_values([3, 8, 5, 5, 5, 4, 4]), Err(AssignError::BelowMin));
        assert_eq!(a.set_custom_values([11, 8, 5, 5, 5, 4, 4]), Err(AssignError::AboveMax));
        assert_eq!(a.set_custom_values([10, 10, 10, 10, 10, 4, 4]), Err(AssignError::NoPointsLeft));
        let mutant = AttributeLimits::for_origin(OriginKind::SuperMutant);
        let mut m = SpecialAssignment::new(SpecialMode::Balanced, mutant);
        assert_eq!(m.set_custom_values([5, 5, 5, 8, 5, 6, 6]), Err(AssignError::AboveMax)); // CHA over 6
    }

    #[test]
    fn boosts_stop_at_the_ceiling() {
        let limits = human();
        let base = Special::new([10, 5, 5, 5, 5, 5, 5]);
        let mods = SpecialModifiers {
            gifted: vec![Attribute::Strength, Attribute::Luck],
            trained: vec![Attribute::Luck],
        };
        let out = final_special(&base, &limits, &mods);
        assert_eq!(out[Attribute::Strength], 10); // already at max
        assert_eq!(out[Attribute::Luck], 7);
    }

    #[test]
    fn single_attribute_values() {
        let limits = human();
        let mods = SpecialModifiers {
            gifted: vec![Attribute::Luck],
            trained: vec![Attribute::Luck, Attribute::Agility],
        };
        assert_eq!(final_value(5, Attribute::Luck, &limits, &mods), 7);
        assert_eq!(final_value(9, Attribute::Luck, &limits, &mods), 10); // capped
        assert_eq!(final_value(6, Attribute::Agility, &limits, &mods), 7);
        assert_eq!(final_value(6, Attribute::Strength, &limits, &mods), 6);
        let mutant = AttributeLimits::for_origin(OriginKind::SuperMutant);
        assert_eq!(final_value(6, Attribute::Endurance, &mutant, &SpecialModifiers::default()), 8);
    }

    #[test]
    fn mutant_bonus_applies_before_boosts() {
        let limits = AttributeLimits::for_origin(OriginKind::SuperMutant);
        let base = Special::new([10, 5, 10, 4, 4, 5, 5]);
        let out = final_special(&base, &limits, &SpecialModifiers::default());
        assert_eq!(out[Attribute::Strength], 12);
        assert_eq!(out[Attribute::Endurance], 12);
    }

    #[test]
    fn a_saved_special_page_comes_back_with_the_same_numbers() {
        let mut page = SpecialDraft::new(OriginKind::Human, true);
        page.assignment.set_custom_values([9, 8, 5, 5, 5, 4, 4]).unwrap();
        page.gifted = vec![Attribute::Luck, Attribute::Agility];
        page.trained = vec![Attribute::Strength];
        let saved = page.final_special().unwrap();

        let restored = SpecialDraft::restored(
            OriginKind::Human,
            true,
            &saved,
            page.gifted(),
            page.trained(),
        )
        .unwrap();
        assert!(restored.is_complete());
        assert_eq!(restored.final_special(), Some(saved));
    }

    #[test]
    fn super_mutant_bonuses_are_taken_out_before_restoring() {
        let mut page = SpecialDraft::new(OriginKind::SuperMutant, false);
        page.assignment.set_custom_values([6, 6, 6, 5, 5, 6, 6]).unwrap();
        let saved = page.final_special().unwrap();
        let restored = SpecialDraft::restored(OriginKind::SuperMutant, false, &saved, &[], &[]).unwrap();
        assert_eq!(restored.final_special(), Some(saved));
    }

    #[test]
    fn numbers_that_cannot_be_explained_are_not_restored() {
        let bad = Special::new([1, 1, 1, 1, 1, 1, 1]);
        assert!(SpecialDraft::restored(OriginKind::Human, false, &bad, &[], &[]).is_none());
    }
}
