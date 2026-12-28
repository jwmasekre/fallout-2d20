//! Putting together what two sides made of the same thing, piece by piece: what
//! only one of them changed is taken over, and for what both changed it depends
//! on what it is (`Kinds`).

use serde_json::{Map, Value};

/// By name, wherever they are.
pub(crate) struct Kinds {
    /// Changed as a whole: half of one side's makes no sense with half of the
    /// other's.
    pub whole: &'static [&'static str],
    /// Numbers that both add to and take from.
    pub sums: &'static [&'static str],
    /// Lists that both add to and take from.
    pub lists: &'static [&'static str],
}

/// `here`, with what became of `was` in `there`. Changed on both sides, `here`'s
/// counts. `None`: it isn't there.
pub(crate) fn merged(kinds: &Kinds, name: &str, here: Option<&Value>, was: Option<&Value>, there: Option<&Value>) -> Option<Value> {
    // (both took 5 HP: that's 10, though they have the same now)
    let adds_up = match here {
        Some(Value::Object(_)) => !kinds.whole.contains(&name),
        Some(Value::Number(_)) => kinds.sums.contains(&name),
        _ => false,
    };
    if there == was || (here == there && !adds_up) {
        return here.cloned();
    }
    if here == was {
        return there.cloned();
    }
    let (here, there) = (here?, there?);
    match (here, there) {
        (Value::Object(h), Value::Object(t)) if !kinds.whole.contains(&name) => {
            let empty = Map::new();
            let w = was.and_then(Value::as_object).unwrap_or(&empty);
            let mut keys: Vec<&String> = h.keys().chain(t.keys()).collect();
            keys.sort();
            keys.dedup();
            Some(Value::Object(keys.into_iter().filter_map(|k| Some((k.clone(), merged(kinds, k, h.get(k), w.get(k), t.get(k))?))).collect()))
        }
        (Value::Number(h), Value::Number(t)) if kinds.sums.contains(&name) => {
            let of = |n: &serde_json::Number| n.as_i64().unwrap_or(0);
            let was = was.and_then(Value::as_i64).unwrap_or(of(h));
            Some((of(h) + of(t) - was).max(0).into())
        }
        (Value::Array(h), Value::Array(t)) if kinds.lists.contains(&name) => {
            let mut out = h.clone();
            let mut gone = was.and_then(Value::as_array).cloned().unwrap_or_default();
            for x in t {
                match gone.iter().position(|g| g == x) {
                    Some(i) => drop(gone.remove(i)),
                    None => out.push(x.clone()),
                }
            }
            for x in gone {
                if let Some(i) = out.iter().position(|o| *o == x) {
                    out.remove(i);
                }
            }
            Some(Value::Array(out))
        }
        _ => Some(here.clone()),
    }
}
