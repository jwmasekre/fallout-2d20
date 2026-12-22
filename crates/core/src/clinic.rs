//! What a medical store does for its patients (6.4.0): Settler's Guide
//! p. 50, with First Aid from the core rulebook p. 26 and 34.

use crate::dice_pool::{Test, TestResult};
use crate::store::StoreSize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clinic {
    /// The vendor's INT and Medicine, a tag skill.
    pub intelligence: u32,
    pub medicine: u32,
    /// The stimpak they use, and its HP.
    pub stimpak: &'static str,
    pub hp: i64,
    pub heal_caps: i64,
    /// The RadAway they use, and what it takes away.
    pub radaway: &'static str,
    pub rads: i64,
    pub rads_caps: i64,
    pub cure_caps: i64,
}

/// `None` for a doctor on the road: the GM decides what they can do.
pub fn clinic(size: StoreSize) -> Option<Clinic> {
    let (intelligence, stimpak, hp, heal_caps) = match size {
        StoreSize::Merchant => return None,
        StoreSize::Stand => (5, "a diluted stimpak", 2, 60),
        StoreSize::Shop => (6, "a stimpak", 4, 100),
        StoreSize::Emporium => (7, "a super stimpak", 8, 180),
    };
    let small = size == StoreSize::Stand;
    Some(Clinic {
        intelligence,
        medicine: intelligence - 3,
        stimpak,
        hp,
        heal_caps,
        radaway: if small { "diluted RadAway" } else { "RadAway" },
        rads: if small { 2 } else { 4 },
        rads_caps: if small { 70 } else { 100 },
        cure_caps: 100,
    })
}

impl Clinic {
    /// First Aid on someone with this many injuries.
    pub fn first_aid(&self, injuries: i64) -> Test {
        Test { target: self.intelligence + self.medicine, critical: self.medicine, complication: 20, difficulty: injuries.max(0) as u32 }
    }

    /// HP from the stimpak and, passed, from First Aid. AP gives 2 each when
    /// a stimpak is used. `healing`: First Aid went on HP, not on an injury.
    pub fn healed(&self, r: &TestResult, healing: bool) -> i64 {
        let aid = if r.passed && healing { i64::from(self.medicine) + 2 * i64::from(r.ap) } else { 0 };
        self.hp + aid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_can_do() {
        assert_eq!(clinic(StoreSize::Merchant), None);
        let c = clinic(StoreSize::Emporium).unwrap();
        assert_eq!((c.intelligence, c.medicine, c.heal_caps, c.rads_caps), (7, 4, 180, 100));
        let t = c.first_aid(2);
        assert_eq!((t.target, t.critical, t.difficulty), (11, 4, 2));
        // two criticals and a success: 5 - 2 is 3 AP
        let r = t.result(&[1, 4, 9]);
        assert_eq!((c.healed(&r, true), c.healed(&r, false)), (8 + 4 + 6, 8));
        assert_eq!(c.healed(&t.result(&[20, 19]), true), 8, "the stimpak still works");
        let c = clinic(StoreSize::Stand).unwrap();
        assert_eq!((c.hp, c.rads, c.medicine, c.rads_caps), (2, 2, 2, 70));
    }
}
