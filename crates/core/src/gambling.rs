//! Games of chance (6.4.0): Royal Flush p. 44-47, and the shorter version in
//! the New Vegas guide p. 14-15. A whole evening at the table in a roll or
//! two: LCK with a skill, difficulty the risk.

use crate::Skill;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Game {
    #[default]
    Any,
    Blackjack,
    Caravan,
    Craps,
    Roulette,
    Poker,
}

/// How a game is settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// A test against the risk: pass and the stake comes back, and AP makes
    /// it more.
    House,
    /// The same, but passing wins everything on the table and AP doesn't add
    /// to it.
    Pot,
    /// Everyone rolls and the best takes the pot.
    Each,
    /// Two players roll; whoever has the most AP takes the pot.
    Duel,
    /// A bet on a d20.
    Bet,
}

impl Game {
    pub const ALL: [Game; 6] = [Game::Any, Game::Blackjack, Game::Caravan, Game::Craps, Game::Roulette, Game::Poker];

    pub fn name(self) -> &'static str {
        match self {
            Game::Any => "any game",
            Game::Blackjack => "blackjack",
            Game::Caravan => "caravan",
            Game::Craps => "craps",
            Game::Roulette => "roulette",
            Game::Poker => "poker",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Game::Any => "LCK with a skill that suits the game, difficulty 1 or whatever the risk is.",
            Game::Blackjack => "LCK + Science, difficulty 2. Passing wins the pot, and AP can't make it more.",
            Game::Caravan => "Two players: LCK + Science, difficulty 1, for each. The one with the most AP takes the pot.",
            Game::Craps => "Pure luck: bet on a d20, and a right guess gives AP to spend.",
            Game::Roulette => "Pure luck: bet on a d20, and a right guess gives AP to spend.",
            Game::Poker => "Everyone for themselves: LCK + Science or Speech, or another skill with a good reason. The most successes take the pot.",
        }
    }

    pub fn settled(self) -> Settled {
        match self {
            Game::Any => Settled::House,
            Game::Blackjack => Settled::Pot,
            Game::Caravan => Settled::Duel,
            Game::Craps | Game::Roulette => Settled::Bet,
            Game::Poker => Settled::Each,
        }
    }

    pub fn difficulty(self) -> u32 {
        if self == Game::Blackjack {
            2
        } else {
            1
        }
    }

    /// The skills that go with LCK; empty: any the GM agrees to.
    pub fn skills(self) -> &'static [Skill] {
        match self {
            Game::Any => &[],
            Game::Poker => &[Skill::Science, Skill::Speech],
            _ => &[Skill::Science],
        }
    }
}

/// A bet on the d20: (what, lowest, highest, AP). Odd and even are 0 and 1.
pub const BETS: [(&str, u32, u32, u32); 6] = [("odd", 1, 0, 1), ("even", 0, 0, 1), ("1-4", 1, 4, 2), ("5-9", 5, 9, 2), ("10-14", 10, 14, 2), ("15-20", 15, 20, 2)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bet {
    /// Into `BETS`.
    Kind(usize),
    Number(u32),
}

impl Bet {
    pub fn text(self) -> String {
        match self {
            Bet::Kind(k) => BETS[k.min(5)].0.to_string(),
            Bet::Number(n) => n.to_string(),
        }
    }

    pub fn wins(self, die: u32) -> bool {
        match self {
            Bet::Kind(0) => die % 2 == 1,
            Bet::Kind(1) => die % 2 == 0,
            Bet::Kind(k) => (BETS[k.min(5)].1..=BETS[k.min(5)].2).contains(&die),
            Bet::Number(n) => die == n,
        }
    }

    pub fn ap(self) -> u32 {
        match self {
            Bet::Kind(k) => BETS[k.min(5)].3,
            Bet::Number(_) => 3,
        }
    }
}

/// What doubling down this often adds to the stake: the stake again, then
/// half of it, then a quarter... The books give it no price; 1 AP each.
pub fn doubled(stake: i64, times: u32) -> i64 {
    let mut add = stake.max(0);
    let mut total = 0;
    for _ in 0..times {
        total += add;
        add /= 2;
    }
    total
}

/// Playing together against the house: +1 difficulty for every two who help
/// (Royal Flush p. 46).
pub fn together(difficulty: u32, helping: usize) -> u32 {
    difficulty + helping as u32 / 2
}

/// Who has the best score: more than one roll again between them. Nobody
/// when none passed.
pub fn best(scores: &[Option<u32>]) -> Vec<usize> {
    let Some(top) = scores.iter().flatten().max() else { return Vec::new() };
    (0..scores.len()).filter(|i| scores[*i].as_ref() == Some(top)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winnings() {
        assert_eq!([0, 1, 2, 3].map(|n| doubled(100, n)), [0, 100, 150, 175]);
        assert_eq!(doubled(3, 5), 4);
        assert_eq!([0, 1, 2, 3, 4].map(|n| together(1, n)), [1, 1, 2, 2, 3]);
    }

    #[test]
    fn bets_on_a_d20() {
        let wins = |b: Bet| (1..=20).filter(|d| b.wins(*d)).count();
        assert_eq!((0..6).map(|k| wins(Bet::Kind(k))).collect::<Vec<_>>(), [10, 10, 4, 5, 5, 6]);
        assert_eq!((wins(Bet::Number(7)), Bet::Number(7).ap(), Bet::Kind(0).ap(), Bet::Kind(3).ap()), (1, 3, 1, 2));
    }

    #[test]
    fn who_takes_the_pot() {
        assert_eq!(best(&[Some(2), None, Some(4), Some(4)]), [2, 3]);
        assert_eq!(best(&[None, None]), [0usize; 0]);
        assert_eq!(best(&[None, Some(0)]), [1]);
    }
}
