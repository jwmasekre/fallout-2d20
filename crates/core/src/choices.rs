//! Resolving the `alt_id` columns of the `background_*` tables into explicit
//! choices the UI can show ("pick one of these options").
//!
//! The db encodes "either / or" with `alt_id` links between rows of one
//! background. The shapes found in the data are:
//!
//! * a pair that point at each other: pick one
//! * a loop of N rows: pick one
//! * rows that share an `alt_id` target: they form one option together
//!   (`160, 161 -> 162, 162 -> 160` means "160 and 161" or "162")
//! * the same item listed once per alternative, nobody pointing at the
//!   copies (`leather torso` x4 -> arm/leg rows): one "universal" item that
//!   is the alternative to picking one limb from each pair
//! * stackable items (consumables): identical options add up
//!   ("4 of one or 2 of another")
//!
//! [`resolve_choices`] turns any background's rows into the fixed items plus
//! a list of [`ChoiceGroup`]s; the UI then stores one selected option index
//! per group.

use std::collections::{BTreeMap, BTreeSet};

/// One row of a `background_*` table, reduced to what choice logic needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceRow {
    pub row_id: i64,
    /// weapon_id / apparel_id / consumable_id / robot_module_id
    pub item_id: i64,
    /// `None` or `Some(0)` means the row is simply given to the character.
    pub alt_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceItem {
    pub item_id: i64,
    pub quantity: u32,
    /// The source rows, so callers can look up per-row data (like a weapon's mod).
    pub row_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    pub items: Vec<ChoiceItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceGroup {
    pub options: Vec<ChoiceOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedChoices {
    /// Items the character always gets.
    pub fixed: Vec<ChoiceItem>,
    /// Decisions the player must make, one option each.
    pub groups: Vec<ChoiceGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// Weapons, apparel, robot modules: one row = one item.
    Unique,
    /// Consumables: repeated rows mean quantity.
    Stackable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceError {
    WrongSelectionCount { expected: usize, got: usize },
    OutOfRange { group: usize, index: usize },
}

impl ResolvedChoices {
    /// Every group has an option picked.
    pub fn is_complete(&self, selections: &[Option<usize>]) -> bool {
        selections.len() == self.groups.len()
            && self
                .groups
                .iter()
                .zip(selections)
                .all(|(g, s)| matches!(s, Some(i) if *i < g.options.len()))
    }

    /// The final item list: fixed items plus the chosen option of each group.
    pub fn apply(&self, selections: &[usize]) -> Result<Vec<ChoiceItem>, ChoiceError> {
        if selections.len() != self.groups.len() {
            return Err(ChoiceError::WrongSelectionCount {
                expected: self.groups.len(),
                got: selections.len(),
            });
        }
        let mut out = self.fixed.clone();
        for (g, (group, index)) in self.groups.iter().zip(selections).enumerate() {
            match group.options.get(*index) {
                Some(option) => out.extend(option.items.iter().cloned()),
                None => return Err(ChoiceError::OutOfRange { group: g, index: *index }),
            }
        }
        Ok(out)
    }
}

struct Node {
    rows: Vec<i64>,
    item_id: i64,
    /// Node ids this node points at (row ids until remapped).
    targets: BTreeSet<i64>,
    universal: bool,
}

pub fn resolve_choices(rows: &[ChoiceRow], kind: ItemKind) -> ResolvedChoices {
    let all_ids: BTreeSet<i64> = rows.iter().map(|r| r.row_id).collect();
    let item_of: BTreeMap<i64, i64> = rows.iter().map(|r| (r.row_id, r.item_id)).collect();

    // Rows whose alt points nowhere valid are treated as plain gifts.
    let mut fixed_rows: Vec<&ChoiceRow> = Vec::new();
    let mut chosen: Vec<(i64, i64, i64)> = Vec::new(); // (row, item, alt)
    for r in rows {
        match r.alt_id.filter(|a| *a != 0 && all_ids.contains(a)) {
            Some(alt) => chosen.push((r.row_id, r.item_id, alt)),
            None => fixed_rows.push(r),
        }
    }
    let fixed = build_fixed(&fixed_rows, kind);

    let mut indegree: BTreeMap<i64, u32> = BTreeMap::new();
    for (_, _, alt) in &chosen {
        *indegree.entry(*alt).or_insert(0) += 1;
    }

    let mut nodes: BTreeMap<i64, Node> = BTreeMap::new();
    let mut row_to_node: BTreeMap<i64, i64> = BTreeMap::new();

    // Universal items: the same unique item repeated on rows nobody points
    // at, whose targets are different items.
    if kind == ItemKind::Unique {
        let mut by_item: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new(); // item -> (row, alt)
        for (row, item, alt) in &chosen {
            if indegree.get(row).copied().unwrap_or(0) == 0 {
                by_item.entry(*item).or_default().push((*row, *alt));
            }
        }
        for (item, members) in by_item {
            if members.len() < 2 {
                continue;
            }
            let target_items: BTreeSet<i64> = members
                .iter()
                .filter_map(|(_, alt)| item_of.get(alt).copied())
                .collect();
            if target_items.len() < 2 {
                continue;
            }
            let row_ids: Vec<i64> = members.iter().map(|(r, _)| *r).collect();
            let node_id = *row_ids.iter().min().expect("members is not empty");
            for r in &row_ids {
                row_to_node.insert(*r, node_id);
            }
            nodes.insert(
                node_id,
                Node {
                    rows: row_ids,
                    item_id: item,
                    targets: members.iter().map(|(_, a)| *a).collect(),
                    universal: true,
                },
            );
        }
    }

    for (row, item, alt) in &chosen {
        if row_to_node.contains_key(row) {
            continue;
        }
        row_to_node.insert(*row, *row);
        let mut targets = BTreeSet::new();
        targets.insert(*alt);
        nodes.insert(
            *row,
            Node {
                rows: vec![*row],
                item_id: *item,
                targets,
                universal: false,
            },
        );
    }

    // Targets were row ids; make them node ids.
    for node in nodes.values_mut() {
        node.targets = node
            .targets
            .iter()
            .filter_map(|t| row_to_node.get(t).copied())
            .collect();
    }

    let universal: BTreeSet<i64> = nodes
        .iter()
        .filter(|(_, n)| n.universal)
        .map(|(id, _)| *id)
        .collect();
    let rest: Vec<i64> = nodes
        .keys()
        .copied()
        .filter(|id| !universal.contains(id))
        .collect();

    // Connected components of the non-universal nodes.
    let mut adj: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    for id in &rest {
        for t in &nodes[id].targets {
            if !universal.contains(t) {
                adj.entry(*id).or_default().insert(*t);
                adj.entry(*t).or_default().insert(*id);
            }
        }
    }
    let mut comps: Vec<Vec<i64>> = Vec::new();
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    for start in &rest {
        if seen.contains(start) {
            continue;
        }
        let mut comp: Vec<i64> = Vec::new();
        let mut stack = vec![*start];
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            comp.push(x);
            if let Some(next) = adj.get(&x) {
                stack.extend(next.iter().copied());
            }
        }
        comp.sort_unstable();
        comps.push(comp);
    }
    let mut comp_of: BTreeMap<i64, usize> = BTreeMap::new();
    for (k, comp) in comps.iter().enumerate() {
        for id in comp {
            comp_of.insert(*id, k);
        }
    }

    // Universal items that touch the same components belong to one decision.
    let mut ugroups: Vec<(Vec<i64>, BTreeSet<usize>)> = Vec::new();
    for u in &universal {
        let touched: BTreeSet<usize> = nodes[u]
            .targets
            .iter()
            .filter_map(|t| comp_of.get(t).copied())
            .collect();
        let pos = ugroups.iter().position(|(_, t)| !t.is_disjoint(&touched));
        match pos {
            Some(p) => {
                ugroups[p].0.push(*u);
                ugroups[p].1.extend(touched);
            }
            None => ugroups.push((vec![*u], touched)),
        }
    }

    let mut decisions: Vec<Vec<Vec<i64>>> = Vec::new();
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for (members, touched) in &ugroups {
        // the universal item itself, or one pick out of every touched component
        let mut options: Vec<Vec<i64>> = members.iter().map(|u| vec![*u]).collect();
        if !touched.is_empty() {
            let mut combos: Vec<Vec<i64>> = vec![Vec::new()];
            for k in touched {
                let opts = bundle_options(&nodes, &comps[*k]);
                let mut next: Vec<Vec<i64>> = Vec::new();
                for combo in &combos {
                    for opt in &opts {
                        let mut c = combo.clone();
                        c.extend(opt.iter().copied());
                        next.push(c);
                    }
                }
                combos = next;
            }
            for mut c in combos {
                c.sort_unstable();
                options.push(c);
            }
        }
        used.extend(touched.iter().copied());
        decisions.push(options);
    }
    for (k, comp) in comps.iter().enumerate() {
        if !used.contains(&k) {
            decisions.push(bundle_options(&nodes, comp));
        }
    }

    let mut groups: Vec<ChoiceGroup> = decisions
        .iter()
        .map(|d| make_group(&nodes, d, kind))
        .collect();
    if kind == ItemKind::Stackable {
        groups = merge_identical_groups(groups);
    }
    ResolvedChoices { fixed, groups }
}

fn build_fixed(rows: &[&ChoiceRow], kind: ItemKind) -> Vec<ChoiceItem> {
    let mut out: Vec<ChoiceItem> = Vec::new();
    for r in rows {
        if kind == ItemKind::Stackable {
            if let Some(existing) = out.iter_mut().find(|i| i.item_id == r.item_id) {
                existing.quantity += 1;
                existing.row_ids.push(r.row_id);
                continue;
            }
        }
        out.push(ChoiceItem {
            item_id: r.item_id,
            quantity: 1,
            row_ids: vec![r.row_id],
        });
    }
    out
}

/// Options of one component: nodes that share a target are one option.
fn bundle_options(nodes: &BTreeMap<i64, Node>, comp: &[i64]) -> Vec<Vec<i64>> {
    let members: BTreeSet<i64> = comp.iter().copied().collect();
    let mut by_key: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for id in comp {
        let key = nodes[id]
            .targets
            .iter()
            .copied()
            .filter(|t| members.contains(t))
            .min()
            .unwrap_or(-1);
        by_key.entry(key).or_default().push(*id);
    }
    let mut out: Vec<Vec<i64>> = by_key
        .into_values()
        .map(|mut v| {
            v.sort_unstable();
            v
        })
        .collect();
    out.sort_by_key(|v| v[0]);
    out
}

fn option_key(nodes: &BTreeMap<i64, Node>, option: &[i64], kind: ItemKind) -> Vec<(i64, u32)> {
    let mut counts: BTreeMap<i64, u32> = BTreeMap::new();
    for id in option {
        let n = &nodes[id];
        let amount = if kind == ItemKind::Stackable { n.rows.len() as u32 } else { 1 };
        *counts.entry(n.item_id).or_insert(0) += amount;
    }
    counts.into_iter().collect()
}

/// Builds the group, collapsing options with identical content: unique items
/// are de-duplicated ("the one item shows up twice, once per alternative"),
/// stackable items add up.
fn make_group(nodes: &BTreeMap<i64, Node>, decision: &[Vec<i64>], kind: ItemKind) -> ChoiceGroup {
    let mut buckets: Vec<(Vec<(i64, u32)>, Vec<&Vec<i64>>)> = Vec::new();
    for option in decision {
        let key = option_key(nodes, option, kind);
        match buckets.iter().position(|(k, _)| *k == key) {
            Some(p) => buckets[p].1.push(option),
            None => buckets.push((key, vec![option])),
        }
    }

    let mut options: Vec<ChoiceOption> = Vec::new();
    for (_, members) in &buckets {
        let items: Vec<ChoiceItem> = match kind {
            ItemKind::Unique => members[0]
                .iter()
                .map(|id| {
                    let n = &nodes[id];
                    ChoiceItem {
                        item_id: n.item_id,
                        quantity: 1,
                        row_ids: n.rows.clone(),
                    }
                })
                .collect(),
            ItemKind::Stackable => {
                let mut agg: BTreeMap<i64, ChoiceItem> = BTreeMap::new();
                for member in members {
                    for id in member.iter() {
                        let n = &nodes[id];
                        let entry = agg.entry(n.item_id).or_insert(ChoiceItem {
                            item_id: n.item_id,
                            quantity: 0,
                            row_ids: Vec::new(),
                        });
                        entry.quantity += n.rows.len() as u32;
                        entry.row_ids.extend(n.rows.iter().copied());
                    }
                }
                agg.into_values().collect()
            }
        };
        options.push(ChoiceOption { items });
    }
    ChoiceGroup { options }
}

/// Stackable decisions that offer exactly the same options are one decision
/// with the quantities multiplied: two components of "2 x A or 1 x B" mean
/// "4 x A or 2 x B".
fn merge_identical_groups(groups: Vec<ChoiceGroup>) -> Vec<ChoiceGroup> {
    fn key_of(g: &ChoiceGroup) -> Vec<Vec<(i64, u32)>> {
        g.options
            .iter()
            .map(|o| o.items.iter().map(|i| (i.item_id, i.quantity)).collect())
            .collect()
    }

    let mut merged: Vec<(Vec<Vec<(i64, u32)>>, u32, ChoiceGroup)> = Vec::new();
    for g in groups {
        let key = key_of(&g);
        match merged.iter().position(|(k, _, _)| *k == key) {
            Some(p) => {
                merged[p].1 += 1;
                for (oi, option) in g.options.into_iter().enumerate() {
                    for (ii, item) in option.items.into_iter().enumerate() {
                        merged[p].2.options[oi].items[ii].row_ids.extend(item.row_ids);
                    }
                }
            }
            None => merged.push((key, 1, g)),
        }
    }
    merged
        .into_iter()
        .map(|(_, count, mut g)| {
            if count > 1 {
                for option in g.options.iter_mut() {
                    for item in option.items.iter_mut() {
                        item.quantity *= count;
                    }
                }
            }
            g
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(spec: &[(i64, i64, Option<i64>)]) -> Vec<ChoiceRow> {
        spec.iter()
            .map(|(row_id, item_id, alt_id)| ChoiceRow {
                row_id: *row_id,
                item_id: *item_id,
                alt_id: *alt_id,
            })
            .collect()
    }

    /// (item, quantity) pairs of an option, sorted.
    fn content(option: &ChoiceOption) -> Vec<(i64, u32)> {
        let mut v: Vec<(i64, u32)> = option.items.iter().map(|i| (i.item_id, i.quantity)).collect();
        v.sort_unstable();
        v
    }

    fn contents(group: &ChoiceGroup) -> Vec<Vec<(i64, u32)>> {
        group.options.iter().map(content).collect()
    }

    #[test]
    fn plain_rows_are_fixed() {
        let r = resolve_choices(&rows(&[(1, 34, None), (2, 35, Some(0))]), ItemKind::Unique);
        assert_eq!(r.fixed.len(), 2);
        assert!(r.groups.is_empty());
    }

    #[test]
    fn same_weapon_twice_stays_two_rows() {
        // weapon 7 listed twice with different mods (background_weapons 90/91)
        let r = resolve_choices(&rows(&[(90, 7, None), (91, 7, None)]), ItemKind::Unique);
        assert_eq!(r.fixed.len(), 2);
    }

    #[test]
    fn dangling_alt_is_a_gift() {
        let r = resolve_choices(&rows(&[(1, 10, Some(99))]), ItemKind::Unique);
        assert_eq!(r.fixed.len(), 1);
        assert!(r.groups.is_empty());
    }

    #[test]
    fn pair() {
        let r = resolve_choices(&rows(&[(2, 18, Some(3)), (3, 2, Some(2))]), ItemKind::Unique);
        assert_eq!(r.groups.len(), 1);
        assert_eq!(contents(&r.groups[0]), vec![vec![(18, 1)], vec![(2, 1)]]);
    }

    #[test]
    fn loop_of_three() {
        let r = resolve_choices(
            &rows(&[(7, 35, Some(8)), (8, 39, Some(9)), (9, 49, Some(7))]),
            ItemKind::Unique,
        );
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].options.len(), 3);
    }

    #[test]
    fn two_weapons_or_one() {
        // 160 and 161 share a target: "110 and 34" or "119"
        let r = resolve_choices(
            &rows(&[(160, 110, Some(162)), (161, 34, Some(162)), (162, 119, Some(160))]),
            ItemKind::Unique,
        );
        assert_eq!(r.groups.len(), 1);
        assert_eq!(
            contents(&r.groups[0]),
            vec![vec![(34, 1), (110, 1)], vec![(119, 1)]]
        );
    }

    #[test]
    fn loop_with_a_bundled_member() {
        // "163, 164, or 165 and 166"
        let r = resolve_choices(
            &rows(&[
                (163, 7, Some(164)),
                (164, 113, Some(165)),
                (165, 12, Some(163)),
                (166, 13, Some(163)),
            ]),
            ItemKind::Unique,
        );
        assert_eq!(r.groups.len(), 1);
        assert_eq!(
            contents(&r.groups[0]),
            vec![vec![(7, 1)], vec![(113, 1)], vec![(12, 1), (13, 1)]]
        );
    }

    #[test]
    fn two_items_or_one_item_listed_twice() {
        // Protectron background: 256 + 257, or the factory body (248) which
        // appears twice, once per alternative.
        let r = resolve_choices(
            &rows(&[
                (101, 244, None),
                (102, 256, Some(104)),
                (103, 257, Some(104)),
                (104, 248, Some(102)),
                (105, 248, Some(103)),
            ]),
            ItemKind::Unique,
        );
        assert_eq!(r.fixed.len(), 1);
        assert_eq!(r.groups.len(), 1);
        assert_eq!(
            contents(&r.groups[0]),
            vec![vec![(256, 1), (257, 1)], vec![(248, 1)]]
        );
    }

    #[test]
    fn torso_or_one_arm_and_one_leg() {
        // Mercenary background: leather torso (56, listed four times) or
        // one arm (59/60) plus one leg (57/58).
        let r = resolve_choices(
            &rows(&[
                (5, 6, None),
                (6, 59, Some(7)),
                (7, 60, Some(6)),
                (8, 57, Some(9)),
                (9, 58, Some(8)),
                (10, 56, Some(6)),
                (11, 56, Some(7)),
                (12, 56, Some(8)),
                (13, 56, Some(9)),
            ]),
            ItemKind::Unique,
        );
        assert_eq!(r.fixed.len(), 1);
        assert_eq!(r.groups.len(), 1);
        let mut got = contents(&r.groups[0]);
        got.sort();
        let mut want = vec![
            vec![(56, 1)],
            vec![(57, 1), (59, 1)],
            vec![(58, 1), (59, 1)],
            vec![(57, 1), (60, 1)],
            vec![(58, 1), (60, 1)],
        ];
        want.sort();
        assert_eq!(got, want);
        // the torso option records all four source rows
        let torso = r.groups[0]
            .options
            .iter()
            .find(|o| o.items.len() == 1)
            .unwrap();
        assert_eq!(torso.items[0].row_ids.len(), 4);
    }

    #[test]
    fn unrelated_decisions_with_a_shared_item_stay_separate() {
        // Nurse Handy: weapon 164 and 101 appear in a pair and in a loop of
        // five; they must not be merged into one decision.
        let r = resolve_choices(
            &rows(&[
                (72, 164, Some(73)),
                (73, 101, Some(72)),
                (74, 101, None),
                (75, 2, Some(76)),
                (76, 101, Some(77)),
                (77, 22, Some(78)),
                (78, 18, Some(79)),
                (79, 164, Some(75)),
            ]),
            ItemKind::Unique,
        );
        assert_eq!(r.fixed.len(), 1);
        assert_eq!(r.groups.len(), 2);
        assert_eq!(r.groups[0].options.len(), 2);
        assert_eq!(r.groups[1].options.len(), 5);
    }

    #[test]
    fn four_of_one_or_two_of_another() {
        // Nukatron background: 148 x4 or 147 x2
        let r = resolve_choices(
            &rows(&[
                (24, 44, None),
                (25, 148, Some(29)),
                (26, 148, Some(29)),
                (27, 148, Some(30)),
                (28, 148, Some(30)),
                (29, 147, Some(25)),
                (30, 147, Some(27)),
            ]),
            ItemKind::Stackable,
        );
        assert_eq!(r.fixed.len(), 1);
        assert_eq!(r.groups.len(), 1);
        let mut got = contents(&r.groups[0]);
        got.sort();
        assert_eq!(got, vec![vec![(147, 2)], vec![(148, 4)]]);
    }

    #[test]
    fn applying_selections() {
        let r = resolve_choices(
            &rows(&[(1, 10, None), (2, 18, Some(3)), (3, 2, Some(2))]),
            ItemKind::Unique,
        );
        assert!(!r.is_complete(&[None]));
        assert!(r.is_complete(&[Some(1)]));
        let items = r.apply(&[1]).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].item_id, 2);
        assert_eq!(
            r.apply(&[]),
            Err(ChoiceError::WrongSelectionCount { expected: 1, got: 0 })
        );
        assert_eq!(r.apply(&[5]), Err(ChoiceError::OutOfRange { group: 0, index: 5 }));
    }
}
