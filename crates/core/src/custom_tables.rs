//! The GM's own encounter and loot tables (4.5.2): any number of d20s added
//! up, and whether the results cover them.

use crate::loot::chance;

/// Tables with this for a sourcebook are the GM's.
pub const CUSTOM: i64 = 2;
/// Their category, and their place after the books'.
pub const CATEGORY: &str = "custom";
pub const SORT: i64 = 1000;
pub const MOST_D20S: u32 = 10;

/// The lowest and highest this many d20s come to.
pub fn span(d20s: u32) -> (u32, u32) {
    let n = d20s.max(1);
    (n, n * 20)
}

/// The fewest d20s with at least this many different totals.
pub fn d20s_for(results: usize) -> u32 {
    (1..MOST_D20S).find(|n| (19 * n + 1) as usize >= results).unwrap_or(MOST_D20S)
}

/// Ranges for this many results in order, each as likely as can be; `None`
/// when there are more results than totals.
pub fn spread(d20s: u32, results: usize) -> Option<Vec<(u32, u32)>> {
    let (low, high) = span(d20s);
    if results == 0 || results > (high - low + 1) as usize {
        return None;
    }
    let mut out = Vec::new();
    let (mut from, mut so_far) = (low, 0.0);
    for i in 0..results {
        // one total at least for each that's still to come
        let last = high - (results - i - 1) as u32;
        let goal = (i + 1) as f64 / results as f64;
        let mut to = from;
        so_far += chance(d20s.max(1), from, from);
        while to < last {
            let next = chance(d20s.max(1), to + 1, to + 1);
            // stop where it's nearest
            if i + 1 < results && (so_far + next - goal) > (goal - so_far) - 1e-9 {
                break;
            }
            to += 1;
            so_far += next;
        }
        out.push((from, to));
        from = to + 1;
    }
    Some(out)
}

fn ranges(list: &[(u32, u32)]) -> String {
    list.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(", ")
}

/// Totals as ranges: [3, 4, 5, 9] is 3-5, 9.
fn runs(values: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for v in values {
        match out.last_mut() {
            Some((_, b)) if *b + 1 == v => *b = v,
            _ => out.push((v, v)),
        }
    }
    out
}

/// What's off with a table's results, to tell the GM; it still works.
/// `first`: where results overlap only the first counts.
pub fn check(d20s: u32, list: &[(u32, u32)], first: bool) -> Vec<String> {
    let (low, high) = span(d20s);
    let on = |v: u32| list.iter().filter(|(a, b)| *a <= v && v <= *b).count();
    let mut out = Vec::new();
    let none = runs((low..=high).filter(|v| on(*v) == 0));
    if !none.is_empty() && !list.is_empty() {
        out.push(format!("nothing happens on {}", ranges(&none)));
    }
    let twice = runs((low..=high).filter(|v| on(*v) > 1));
    if !twice.is_empty() {
        out.push(format!("more than one result on {}: {}", ranges(&twice), if first { "the first counts" } else { "they're all found" }));
    }
    let never: Vec<(u32, u32)> = list.iter().copied().filter(|(a, b)| a > b || *b < low || *a > high).collect();
    if !never.is_empty() {
        out.push(format!("{} can't come up on {}d20", ranges(&never), d20s.max(1)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_spread_over_the_dice() {
        assert_eq!(spread(1, 4).unwrap(), [(1, 5), (6, 10), (11, 15), (16, 20)]);
        assert_eq!(spread(1, 20).unwrap(), (1..=20).map(|v| (v, v)).collect::<Vec<_>>());
        assert_eq!(spread(1, 21), None);
        assert_eq!(spread(2, 39).unwrap().len(), 39);
        for (d20s, n) in [(1, 3), (1, 7), (2, 5), (2, 25), (3, 10), (3, 52)] {
            let s = spread(d20s, n).unwrap();
            assert!(s.len() == n && check(d20s, &s, true).is_empty(), "{d20s} {n} {s:?}");
        }
        // three about even on 2d20
        for (a, b) in spread(2, 3).unwrap() {
            assert!((chance(2, a, b) - 1.0 / 3.0).abs() < 0.04, "{a}-{b}");
        }
        assert_eq!([d20s_for(5), d20s_for(20), d20s_for(21), d20s_for(52)], [1, 1, 2, 3]);
    }

    #[test]
    fn gaps_are_told() {
        assert_eq!(check(1, &[(1, 5), (5, 9), (12, 20), (22, 25)], true), ["nothing happens on 10-11", "more than one result on 5: the first counts", "22-25 can't come up on 1d20"]);
        assert!(check(1, &[(1, 20)], true).is_empty());
    }
}
