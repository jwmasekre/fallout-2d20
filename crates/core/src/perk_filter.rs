//! The filter boxes at the top of the perk page.

use crate::attribute::Attribute;
use crate::perks::Perk;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerkFilter {
    /// Include perks already taken (on by default).
    pub show_taken: bool,
    /// Only perks already taken. Switching it on switches `show_taken` on.
    pub only_taken: bool,
    /// Only perks the character could take a rank of right now.
    pub only_eligible: bool,
    /// Only perks flagged for this character.
    pub only_flagged: bool,
    /// One box per attribute: off hides perks with a requirement in it.
    pub attributes: [bool; 7],
    /// The `X` box: perks without any attribute requirement.
    pub no_requirement: bool,
    /// Include perks from magazines they haven't read. There are many.
    pub unread_magazines: bool,
    /// Only perks they can take now because they read a book or magazine.
    pub only_publications: bool,
}

impl Default for PerkFilter {
    fn default() -> Self {
        PerkFilter {
            show_taken: true,
            only_taken: false,
            only_eligible: false,
            only_flagged: false,
            attributes: [true; 7],
            no_requirement: true,
            unread_magazines: false,
            only_publications: false,
        }
    }
}

impl PerkFilter {
    pub fn set_show_taken(&mut self, on: bool) {
        self.show_taken = on;
        if !on {
            self.only_taken = false;
        }
    }

    pub fn set_only_taken(&mut self, on: bool) {
        self.only_taken = on;
        if on {
            self.show_taken = true;
        }
    }

    /// The publications box is only there while there's one to take (`any`).
    /// Without it, it can't stay on.
    pub fn offer_publications(&mut self, any: bool) {
        self.only_publications &= any;
    }

    pub fn attribute(&self, a: Attribute) -> bool {
        self.attributes[a.index()]
    }

    pub fn set_attribute(&mut self, a: Attribute, on: bool) {
        self.attributes[a.index()] = on;
    }

    /// Does the perk pass every filter? `eligible` means a further rank
    /// could be taken now.
    pub fn matches(&self, perk: &Perk, taken_ranks: u32, eligible: bool, flagged: bool) -> bool {
        if !self.show_taken && taken_ranks > 0 {
            return false;
        }
        if self.only_taken && taken_ranks == 0 {
            return false;
        }
        if self.only_eligible && !eligible {
            return false;
        }
        if self.only_flagged && !flagged {
            return false;
        }
        if self.only_publications && !(eligible && perk.is_read()) {
            return false;
        }
        if !self.unread_magazines && perk.from_magazine() && !eligible && taken_ranks == 0 && !flagged {
            return false;
        }
        let required = perk.required_attributes();
        if required.is_empty() {
            self.no_requirement
        } else {
            required.iter().all(|a| self.attribute(*a))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perks::PerkRow;

    fn perk(reqs: &str) -> Perk {
        Perk::from_row(PerkRow {
            id: 1,
            name: "p".to_string(),
            ranks: 1,
            level_req: 1,
            reqs: reqs.to_string(),
            limits: "[]".to_string(),
            sourcebook_id: 1,
            ..PerkRow::default()
        })
    }

    #[test]
    fn unread_magazines_are_out_of_the_way() {
        let (mut f, p) = (PerkFilter::default(), perk("[\"Magazine\"]"));
        assert!(!f.matches(&p, 0, false, false));
        assert!(f.matches(&p, 0, true, false) && f.matches(&p, 1, false, false) && f.matches(&p, 0, false, true));
        assert!(f.matches(&perk("[Book]"), 0, false, false));
        f.unread_magazines = true;
        assert!(f.matches(&p, 0, false, false));
    }

    #[test]
    fn only_what_they_read() {
        let mut f = PerkFilter { only_publications: true, ..PerkFilter::default() };
        for read in ["[\"Magazine\"]", "[Book]"] {
            assert!(f.matches(&perk(read), 0, true, false));
            assert!(!f.matches(&perk(read), 0, false, true) && !f.matches(&perk(read), 1, false, false));
        }
        assert!(!f.matches(&perk("[]"), 0, true, true));
        f.offer_publications(true);
        assert!(f.only_publications);
        // the last one is taken: the box goes, and everything is back
        f.offer_publications(false);
        assert!(!f.only_publications && f.matches(&perk("[]"), 0, true, false));
    }

    #[test]
    fn defaults_show_everything_including_taken() {
        let f = PerkFilter::default();
        assert!(f.matches(&perk("[]"), 0, false, false));
        assert!(f.matches(&perk("[\"luck: 7\"]"), 1, true, false));
    }

    #[test]
    fn taken_boxes_are_linked() {
        let mut f = PerkFilter::default();
        f.set_only_taken(true);
        assert!(f.show_taken);
        assert!(!f.matches(&perk("[]"), 0, true, false));
        assert!(f.matches(&perk("[]"), 2, true, false));
        f.set_show_taken(false);
        assert!(!f.only_taken); // unchecking the first clears the second
        assert!(!f.matches(&perk("[]"), 1, true, false));
        assert!(f.matches(&perk("[]"), 0, true, false));
    }

    #[test]
    fn eligible_and_flagged_boxes() {
        let mut f = PerkFilter::default();
        f.only_eligible = true;
        assert!(!f.matches(&perk("[]"), 0, false, false));
        assert!(f.matches(&perk("[]"), 0, true, false));
        f.only_eligible = false;
        f.only_flagged = true;
        assert!(!f.matches(&perk("[]"), 0, true, false));
        assert!(f.matches(&perk("[]"), 0, true, true));
    }

    #[test]
    fn attribute_boxes_hide_perks_that_require_them() {
        let mut f = PerkFilter::default();
        f.set_attribute(Attribute::Luck, false);
        assert!(!f.matches(&perk("[\"luck: 7\"]"), 0, true, false));
        // any one switched-off attribute hides a multi-requirement perk
        assert!(!f.matches(&perk("[\"strength: 6\",\"luck: 7\"]"), 0, true, false));
        assert!(f.matches(&perk("[\"strength: 6\"]"), 0, true, false));
        assert!(f.matches(&perk("[]"), 0, true, false));
    }

    #[test]
    fn the_x_box_covers_perks_without_requirements() {
        let mut f = PerkFilter::default();
        f.no_requirement = false;
        assert!(!f.matches(&perk("[]"), 0, true, false));
        assert!(!f.matches(&perk("[Book]"), 0, true, false));
        assert!(f.matches(&perk("[\"luck: 7\"]"), 0, true, false));
    }
}
