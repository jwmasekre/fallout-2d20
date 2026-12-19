//! The state and rules of the origin page of character creation.

use crate::derived::xp_for_level;
use crate::ids;
use crate::origin_traits::{TraitOptions, TraitSelectionError};

/// What the player has entered on the origin page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginDraft {
    pub name: String,
    pub level: u32,
    origin_id: Option<i64>,
    is_ghoul: bool,
    picks: Vec<i64>,
}

impl Default for OriginDraft {
    fn default() -> Self {
        OriginDraft {
            name: String::new(),
            level: 1,
            origin_id: None,
            is_ghoul: false,
            picks: Vec::new(),
        }
    }
}

impl OriginDraft {
    pub fn origin_id(&self) -> Option<i64> {
        self.origin_id
    }

    /// The state of the ghoul checkbox.
    pub fn ghoul_checked(&self) -> bool {
        self.is_ghoul
    }

    /// True for the ghoul checkbox or the Ghoul origin itself.
    pub fn is_ghoul(&self) -> bool {
        self.is_ghoul || self.origin_id == Some(ids::origin::GHOUL)
    }

    pub fn picks(&self) -> &[i64] {
        &self.picks
    }

    pub fn is_picked(&self, trait_id: i64) -> bool {
        self.picks.contains(&trait_id)
    }

    /// Choosing a different origin clears the ghoul checkbox and the picks.
    pub fn select_origin(&mut self, origin_id: i64) {
        if self.origin_id != Some(origin_id) {
            self.origin_id = Some(origin_id);
            self.is_ghoul = false;
            self.picks.clear();
        }
    }

    /// Ticks or unticks the ghoul checkbox (ignored for origins that cannot
    /// be ghouls). The ghoul trait replaces the picks, so they are cleared.
    pub fn set_ghoul(&mut self, checked: bool, origin_can_ghoul: bool) {
        let checked = checked && origin_can_ghoul;
        if checked != self.is_ghoul {
            self.is_ghoul = checked;
            self.picks.clear();
        }
    }

    pub fn set_level(&mut self, level: u32) {
        self.level = level.max(1);
    }

    /// Picks or drops a trait. Returns false when nothing changed (not an
    /// option, or the pick limit is already reached).
    pub fn toggle_pick(&mut self, trait_id: i64, options: &TraitOptions) -> bool {
        if let Some(pos) = self.picks.iter().position(|t| *t == trait_id) {
            self.picks.remove(pos);
            return true;
        }
        if options.options.contains(&trait_id) && self.picks.len() < options.picks {
            self.picks.push(trait_id);
            return true;
        }
        false
    }

    /// Condition for moving on: an origin, and exactly the required number of
    /// picks (none when the origin grants its trait outright).
    pub fn is_complete(&self, options: &TraitOptions) -> bool {
        self.origin_id.is_some()
            && self.picks.len() == options.picks
            && self.picks.iter().all(|t| options.options.contains(t))
    }

    /// The character's traits: granted ones first, then the picks.
    pub fn final_traits(&self, options: &TraitOptions) -> Result<Vec<i64>, TraitSelectionError> {
        options.finalize(&self.picks)
    }

    pub fn starting_xp(&self) -> u64 {
        xp_for_level(self.level.max(1))
    }
}

/// An origin can be chosen only when its sourcebook is allowed for the party.
pub fn origin_enabled(origin_sourcebook_id: i64, party_sourcebook_ids: &[i64]) -> bool {
    party_sourcebook_ids.contains(&origin_sourcebook_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::origin_traits::{trait_options, OriginTraitRow};

    fn rows(ids: &[i64]) -> Vec<OriginTraitRow> {
        ids.iter()
            .map(|t| OriginTraitRow { trait_id: *t, is_ghoul_trait: Some(0) })
            .collect()
    }

    #[test]
    fn nothing_selected_is_incomplete() {
        let d = OriginDraft::default();
        assert!(!d.is_complete(&trait_options(&rows(&[3]), false)));
        assert_eq!(d.level, 1);
    }

    #[test]
    fn single_trait_origin_is_complete_once_selected() {
        let mut d = OriginDraft::default();
        d.select_origin(3);
        assert!(d.is_complete(&trait_options(&rows(&[3]), false)));
        assert_eq!(d.final_traits(&trait_options(&rows(&[3]), false)), Ok(vec![3]));
    }

    #[test]
    fn two_picks_required_and_no_more() {
        let options = trait_options(&rows(&[5, 6, 7, 8, 9, 10]), false);
        let mut d = OriginDraft::default();
        d.select_origin(5);
        assert!(!d.is_complete(&options));
        assert!(d.toggle_pick(5, &options));
        assert!(!d.is_complete(&options));
        assert!(d.toggle_pick(9, &options));
        assert!(d.is_complete(&options));
        // a third pick is refused until one is dropped
        assert!(!d.toggle_pick(7, &options));
        assert!(d.toggle_pick(5, &options));
        assert!(!d.is_complete(&options));
        assert!(d.toggle_pick(7, &options));
        assert_eq!(d.final_traits(&options), Ok(vec![9, 7]));
    }

    #[test]
    fn picks_must_be_options() {
        let options = trait_options(&rows(&[5, 6, 7]), false);
        let mut d = OriginDraft::default();
        d.select_origin(5);
        assert!(!d.toggle_pick(99, &options));
    }

    #[test]
    fn changing_origin_clears_everything() {
        let options = trait_options(&rows(&[5, 6, 7]), false);
        let mut d = OriginDraft::default();
        d.select_origin(5);
        d.set_ghoul(true, true);
        assert!(d.ghoul_checked());
        d.select_origin(5); // same origin: nothing changes
        assert!(d.ghoul_checked());
        d.set_ghoul(false, true);
        d.toggle_pick(5, &options);
        d.select_origin(8);
        assert!(d.picks().is_empty());
        assert!(!d.ghoul_checked());
    }

    #[test]
    fn ghoul_checkbox_clears_picks_and_completes_without_them() {
        let normal = trait_options(&rows(&[13, 14, 15, 5, 6]), false);
        let ghoul = trait_options(&rows(&[13, 14, 15, 5, 6]), true);
        let mut d = OriginDraft::default();
        d.select_origin(8);
        d.toggle_pick(13, &normal);
        d.set_ghoul(true, true);
        assert!(d.picks().is_empty());
        assert!(d.is_complete(&ghoul));
        assert_eq!(d.final_traits(&ghoul), Ok(vec![ids::traits::GHOUL]));
    }

    #[test]
    fn ghoul_checkbox_ignored_when_origin_cannot_be_a_ghoul() {
        let mut d = OriginDraft::default();
        d.select_origin(3);
        d.set_ghoul(true, false);
        assert!(!d.ghoul_checked());
        assert!(!d.is_ghoul());
    }

    #[test]
    fn the_ghoul_origin_is_always_a_ghoul() {
        let mut d = OriginDraft::default();
        d.select_origin(ids::origin::GHOUL);
        assert!(d.is_ghoul());
        assert!(!d.ghoul_checked());
    }

    #[test]
    fn level_and_xp() {
        let mut d = OriginDraft::default();
        d.set_level(0);
        assert_eq!(d.level, 1);
        assert_eq!(d.starting_xp(), 0);
        d.set_level(5);
        assert_eq!(d.starting_xp(), 1000);
    }

    #[test]
    fn origins_follow_the_party_sourcebooks() {
        assert!(origin_enabled(1, &[1, 3]));
        assert!(!origin_enabled(4, &[1, 3]));
    }
}
