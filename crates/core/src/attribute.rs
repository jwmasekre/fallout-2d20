//! The seven SPECIAL attributes and a container for their values.

use std::ops::{Index, IndexMut};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum Attribute {
    Strength,
    Perception,
    Endurance,
    Charisma,
    Intelligence,
    Agility,
    Luck,
}

impl Attribute {
    pub const ALL: [Attribute; 7] = [
        Attribute::Strength,
        Attribute::Perception,
        Attribute::Endurance,
        Attribute::Charisma,
        Attribute::Intelligence,
        Attribute::Agility,
        Attribute::Luck,
    ];

    /// Position in [`Attribute::ALL`] (0-based).
    pub fn index(self) -> usize {
        self as usize
    }

    /// The id used by the `special` table (1-based).
    pub fn id(self) -> i64 {
        self as i64 + 1
    }

    pub fn from_id(id: i64) -> Option<Attribute> {
        if (1..=7).contains(&id) {
            Some(Attribute::ALL[(id - 1) as usize])
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Attribute::Strength => "Strength",
            Attribute::Perception => "Perception",
            Attribute::Endurance => "Endurance",
            Attribute::Charisma => "Charisma",
            Attribute::Intelligence => "Intelligence",
            Attribute::Agility => "Agility",
            Attribute::Luck => "Luck",
        }
    }

    pub fn abbreviation(self) -> &'static str {
        match self {
            Attribute::Strength => "STR",
            Attribute::Perception => "PER",
            Attribute::Endurance => "END",
            Attribute::Charisma => "CHA",
            Attribute::Intelligence => "INT",
            Attribute::Agility => "AGI",
            Attribute::Luck => "LCK",
        }
    }

    /// Accepts the full name or the three-letter abbreviation, any case.
    pub fn parse(text: &str) -> Option<Attribute> {
        let t = text.trim().to_ascii_lowercase();
        Attribute::ALL.iter().copied().find(|a| {
            a.name().to_ascii_lowercase() == t || a.abbreviation().to_ascii_lowercase() == t
        })
    }
}

/// One value per attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Special {
    values: [i32; 7],
}

impl Special {
    pub fn new(values: [i32; 7]) -> Self {
        Special { values }
    }

    pub fn uniform(value: i32) -> Self {
        Special { values: [value; 7] }
    }

    pub fn get(&self, attribute: Attribute) -> i32 {
        self.values[attribute.index()]
    }

    pub fn set(&mut self, attribute: Attribute, value: i32) {
        self.values[attribute.index()] = value;
    }

    pub fn total(&self) -> i32 {
        self.values.iter().sum()
    }

    pub fn iter(&self) -> impl Iterator<Item = (Attribute, i32)> + '_ {
        Attribute::ALL.iter().map(move |a| (*a, self.values[a.index()]))
    }
}

impl Index<Attribute> for Special {
    type Output = i32;
    fn index(&self, attribute: Attribute) -> &i32 {
        &self.values[attribute.index()]
    }
}

impl IndexMut<Attribute> for Special {
    fn index_mut(&mut self, attribute: Attribute) -> &mut i32 {
        &mut self.values[attribute.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for a in Attribute::ALL {
            assert_eq!(Attribute::from_id(a.id()), Some(a));
        }
        assert_eq!(Attribute::from_id(0), None);
        assert_eq!(Attribute::from_id(8), None);
    }

    #[test]
    fn parse_names_and_abbreviations() {
        assert_eq!(Attribute::parse("endurance"), Some(Attribute::Endurance));
        assert_eq!(Attribute::parse(" LCK "), Some(Attribute::Luck));
        assert_eq!(Attribute::parse("nonsense"), None);
    }

    #[test]
    fn special_indexing() {
        let mut s = Special::uniform(5);
        s[Attribute::Luck] = 9;
        assert_eq!(s.get(Attribute::Luck), 9);
        assert_eq!(s.total(), 5 * 6 + 9);
    }
}
