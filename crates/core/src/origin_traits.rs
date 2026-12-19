//! Which traits an origin grants, and how many the player picks.
//!
//! An origin with a single trait row grants it outright. An origin with
//! several rows (Survivor, NCR, Tribal) makes the player pick two of them.
//! A ghoul (the "play as a ghoul" checkbox, or the Ghoul origin itself)
//! gets the ghoul trait *instead of* the origin's own trait(s): nothing is
//! picked.

use crate::ids;

/// Number of traits the player picks when an origin lists several.
pub const PICKS_WHEN_MANY: usize = 2;

/// A row of `origin_traits` for one origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginTraitRow {
    pub trait_id: i64,
    /// `origin_traits.is_ghoul_trait`: `Some(1)` marks the ghoul trait row.
    pub is_ghoul_trait: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TraitOptions {
    /// Traits granted without a choice.
    pub forced: Vec<i64>,
    /// Traits the player picks from (empty when nothing is to be chosen).
    pub options: Vec<i64>,
    /// How many of `options` must be picked.
    pub picks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraitSelectionError {
    WrongCount { expected: usize, got: usize },
    NotAnOption(i64),
    Duplicate(i64),
}

/// Works out forced traits and pick-lists from an origin's rows.
/// `is_ghoul` is true for the Ghoul origin or the ghoul checkbox; it replaces
/// the origin's regular traits with the ghoul trait.
pub fn trait_options(rows: &[OriginTraitRow], is_ghoul: bool) -> TraitOptions {
    if is_ghoul {
        let mut forced: Vec<i64> = Vec::new();
        for row in rows.iter().filter(|r| r.is_ghoul_trait == Some(1)) {
            if !forced.contains(&row.trait_id) {
                forced.push(row.trait_id);
            }
        }
        if forced.is_empty() {
            forced.push(ids::traits::GHOUL);
        }
        return TraitOptions {
            forced,
            options: Vec::new(),
            picks: 0,
        };
    }
    let mut regular: Vec<i64> = Vec::new();
    for row in rows.iter().filter(|r| r.is_ghoul_trait != Some(1)) {
        if !regular.contains(&row.trait_id) {
            regular.push(row.trait_id);
        }
    }
    if regular.len() > 1 {
        TraitOptions {
            forced: Vec::new(),
            options: regular,
            picks: PICKS_WHEN_MANY,
        }
    } else {
        TraitOptions {
            forced: regular,
            options: Vec::new(),
            picks: 0,
        }
    }
}

/// Origins from the later sourcebooks that always grant one particular trait
/// and let the player pick the rest: (origin id, forced trait id).
pub const FORCED_ORIGIN_TRAITS: [(i64, i64); 2] = [(18, 31), (19, 40)];

/// `trait_options` plus the forced traits of the newer origins: the forced
/// trait is granted, and the player picks enough others to make
/// `PICKS_WHEN_MANY` traits in all. When no more than that many others are
/// listed they are all granted and nothing is picked. The ghoul replacement
/// still wins over everything.
pub fn trait_options_for(origin_id: i64, rows: &[OriginTraitRow], is_ghoul: bool) -> TraitOptions {
    let base = trait_options(rows, is_ghoul);
    if is_ghoul {
        return base;
    }
    let Some((_, forced_id)) = FORCED_ORIGIN_TRAITS.iter().find(|(o, _)| *o == origin_id) else {
        return base;
    };
    let mut others: Vec<i64> = base
        .forced
        .iter()
        .chain(base.options.iter())
        .copied()
        .filter(|t| t != forced_id)
        .collect();
    others.dedup();
    let picks = PICKS_WHEN_MANY.saturating_sub(1);
    if others.len() <= picks {
        let mut forced = vec![*forced_id];
        forced.extend(others);
        return TraitOptions { forced, options: Vec::new(), picks: 0 };
    }
    TraitOptions { forced: vec![*forced_id], options: others, picks }
}

impl TraitOptions {
    /// Checks a selection and returns the character's full trait list
    /// (forced traits first, then the picks in the order given).
    pub fn finalize(&self, chosen: &[i64]) -> Result<Vec<i64>, TraitSelectionError> {
        if chosen.len() != self.picks {
            return Err(TraitSelectionError::WrongCount {
                expected: self.picks,
                got: chosen.len(),
            });
        }
        for (i, t) in chosen.iter().enumerate() {
            if !self.options.contains(t) {
                return Err(TraitSelectionError::NotAnOption(*t));
            }
            if chosen[..i].contains(t) {
                return Err(TraitSelectionError::Duplicate(*t));
            }
        }
        let mut all = self.forced.clone();
        all.extend_from_slice(chosen);
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(ids: &[i64]) -> Vec<OriginTraitRow> {
        ids.iter()
            .map(|t| OriginTraitRow { trait_id: *t, is_ghoul_trait: Some(0) })
            .collect()
    }

    #[test]
    fn newer_origins_force_one_trait_and_pick_the_rest() {
        let o = trait_options_for(18, &rows(&[31, 32, 33, 34]), false);
        assert_eq!(o.forced, vec![31]);
        assert_eq!(o.options, vec![32, 33, 34]);
        assert_eq!(o.picks, 1);
        assert_eq!(o.finalize(&[33]), Ok(vec![31, 33]));
        assert_eq!(o.finalize(&[31]), Err(TraitSelectionError::NotAnOption(31)));
        // the forced trait is granted even when the rows leave it out
        let o = trait_options_for(19, &rows(&[41, 42]), false);
        assert_eq!(o.forced, vec![40]);
        assert_eq!(o.picks, 1);
        // only one other trait: both are granted
        let o = trait_options_for(19, &rows(&[40, 41]), false);
        assert_eq!((o.forced.clone(), o.picks), (vec![40, 41], 0));
        // other origins and ghouls are unchanged
        assert_eq!(trait_options_for(5, &rows(&[5, 6, 7]), false), trait_options(&rows(&[5, 6, 7]), false));
        assert_eq!(trait_options_for(18, &rows(&[31, 32, 33]), true), trait_options(&rows(&[31, 32, 33]), true));
    }

    #[test]
    fn single_trait_is_granted() {
        // Super Mutant: Forced Evolution only
        let o = trait_options(&rows(&[3]), false);
        assert_eq!(o.forced, vec![3]);
        assert!(o.options.is_empty());
        assert_eq!(o.picks, 0);
        assert_eq!(o.finalize(&[]), Ok(vec![3]));
    }

    #[test]
    fn survivor_picks_two_of_six() {
        let o = trait_options(&rows(&[5, 6, 7, 8, 9, 10]), false);
        assert!(o.forced.is_empty());
        assert_eq!(o.options.len(), 6);
        assert_eq!(o.picks, 2);
        assert_eq!(o.finalize(&[5, 9]), Ok(vec![5, 9]));
    }

    #[test]
    fn ncr_and_tribal_also_pick_two() {
        let ncr = trait_options(&rows(&[13, 14, 15, 16, 17, 5, 6, 7, 8, 9, 10]), false);
        assert_eq!((ncr.options.len(), ncr.picks), (11, 2));
        let tribal = trait_options(
            &rows(&[26, 27, 28, 29, 13, 14, 15, 16, 17, 5, 6, 7, 8, 9, 10]),
            false,
        );
        assert_eq!((tribal.options.len(), tribal.picks), (15, 2));
    }

    #[test]
    fn selection_errors() {
        let o = trait_options(&rows(&[5, 6, 7]), false);
        assert_eq!(
            o.finalize(&[5]),
            Err(TraitSelectionError::WrongCount { expected: 2, got: 1 })
        );
        assert_eq!(o.finalize(&[5, 99]), Err(TraitSelectionError::NotAnOption(99)));
        assert_eq!(o.finalize(&[5, 5]), Err(TraitSelectionError::Duplicate(5)));
    }

    #[test]
    fn ghoul_origin_gets_its_ghoul_trait() {
        // Ghoul origin: trait 2 with is_ghoul_trait = 1
        let r = [OriginTraitRow { trait_id: 2, is_ghoul_trait: Some(1) }];
        let o = trait_options(&r, true);
        assert_eq!(o.forced, vec![2]);
        assert_eq!(o.picks, 0);
    }

    #[test]
    fn ghoul_checkbox_replaces_the_origin_traits() {
        // NCR ghoul: no picks, just Necrotic Post-Human
        let o = trait_options(&rows(&[13, 14, 15, 5, 6]), true);
        assert_eq!(o.forced, vec![ids::traits::GHOUL]);
        assert!(o.options.is_empty());
        assert_eq!(o.picks, 0);
        assert_eq!(o.finalize(&[]), Ok(vec![ids::traits::GHOUL]));
    }

    #[test]
    fn ghoul_rows_ignored_for_non_ghouls() {
        let r = [OriginTraitRow { trait_id: 2, is_ghoul_trait: Some(1) }];
        let o = trait_options(&r, false);
        assert!(o.forced.is_empty());
        assert_eq!(o.picks, 0);
    }

    #[test]
    fn null_ghoul_flag_counts_as_regular() {
        // Brotherhood Initiate's row has is_ghoul_trait = NULL
        let r = [OriginTraitRow { trait_id: 1, is_ghoul_trait: None }];
        let o = trait_options(&r, false);
        assert_eq!(o.forced, vec![1]);
    }
}
