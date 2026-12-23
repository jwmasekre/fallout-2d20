//! Where quests go on the map when the GM hasn't put them somewhere.

use std::collections::HashMap;

use super::model::{Kind, LinkKind, Outline};
use super::pacing::Pace;

/// Columns by what comes before, rows within a column; each chapter has a
/// band of its own. In boxes, not pixels. Only quests: the first of the two
/// is the column.
pub fn places(o: &Outline, p: &Pace) -> HashMap<String, (f32, f32)> {
    let mut out = HashMap::new();
    let mut first = 0.0_f32;
    let mut column: HashMap<&str, i64> = HashMap::new();
    for chapter in p.order.iter().filter_map(|id| o.node(id)).filter(|n| n.parent.is_none()) {
        let quests: Vec<_> = if chapter.kind == Kind::Quest {
            vec![chapter]
        } else {
            p.order.iter().filter_map(|id| o.node(id)).filter(|n| n.kind == Kind::Quest && n.parent.as_deref() == Some(&chapter.id)).collect()
        };
        let mut rows: HashMap<i64, i64> = HashMap::new();
        let mut last = 0;
        for q in quests {
            // after everything in this chapter that leads here
            let col = o
                .links
                .iter()
                .filter(|l| l.to == q.id && l.kind != LinkKind::Leads && o.node(&l.from).is_some_and(|f| f.parent == q.parent))
                .filter_map(|l| column.get(l.from.as_str()))
                .max()
                .map_or(0, |c| c + 1);
            column.insert(&q.id, col);
            let row = rows.entry(col).or_insert(0);
            last = last.max(*row);
            out.insert(q.id.clone(), q.place.unwrap_or((col as f32, first + *row as f32)));
            *row += 1;
        }
        first += last as f32 + 1.5;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::pacing::pace;
    use super::super::templates::{tests::sample, CAMPAIGNS};
    use super::*;

    #[test]
    fn nothing_overlaps_and_links_go_right() {
        for s in CAMPAIGNS {
            let o = sample(s.key, 1, None);
            let at = places(&o, &pace(&o, None));
            assert_eq!(at.len(), o.nodes.iter().filter(|n| n.kind == Kind::Quest).count());
            let all: Vec<_> = at.values().collect();
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| (a.0 - b.0).abs() >= 1.0 || (a.1 - b.1).abs() >= 1.0), "{}: {a:?}", s.key);
            }
            for l in &o.links {
                let (Some(a), Some(b)) = (at.get(&l.from), at.get(&l.to)) else { continue };
                assert!(b.0 > a.0 || b.1 > a.1, "{}", s.key);
            }
        }
    }
}
