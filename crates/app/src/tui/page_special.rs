//! The SPECIAL page in the terminal. A child of `special_page`, so it works
//! on the same page state with the same rules.

use fallout_core::special::{ASSIGN_MIN, GIFTED_PICKS};
use fallout_core::{final_value, Attribute, SpecialMode};
use fallout_db::SpecialRow;
use ratatui::text::{Line, Span};

use super::{mode_label, SpecialPage};
use crate::tui::ui::{self, Item, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Mode,
    Attr(Attribute),
    Gifted(Attribute),
}

pub fn rows(page: &SpecialPage, info: &[SpecialRow], width: usize) -> Vec<Item<Act>> {
    let mut out: Vec<Item<Act>> = Vec::new();
    out.push(Item::head("special assignment"));
    out.push(Item::blank());
    let mode = page.assignment.mode();
    out.push(
        Item::act(
            Line::from(vec![
                Span::styled("array   ", ui::dim()),
                Span::styled(format!("< {} >", mode_label(mode)), ui::strong()),
            ]),
            Act::Mode,
        )
        .detail("left / right (or enter) picks the array. Custom spends 40 points, 4 to 10 each (the origin's maximum still applies)."),
    );
    if mode == SpecialMode::Custom {
        out.push(Item::styled(format!("points remaining: {}", page.assignment.points_remaining()), ui::strong()));
    } else {
        let values: Vec<String> = page.assignment.remaining_values().iter().map(|v| format!("[{v}]")).collect();
        let text = if values.is_empty() { "all handed out".to_string() } else { values.join(" ") };
        out.push(Item::styled(format!("available: {text}"), ui::strong()));
    }
    out.push(Item::blank());
    let limits = page.limits();
    let mods = page.mods();
    for a in Attribute::ALL {
        let row = info.iter().find(|r| r.id == a.id());
        let name = row.map(|r| r.name.as_str()).unwrap_or(a.name());
        let value = page.assignment.value(a);
        let shown = value.map(|v| format!("{v:>2}")).unwrap_or_else(|| " -".to_string());
        let result = match value {
            Some(v) => {
                let fin = final_value(v, a, &limits, &mods);
                format!("-> {:>2} ({:+})", fin, fin - v)
            }
            None => "->  -".to_string(),
        };
        let line = Line::from(vec![
            Span::styled(format!("{name:<14}"), ui::strong()),
            Span::styled(format!(" < {shown} > "), ui::base()),
            Span::raw(format!("{result}  ")),
            Span::styled(format!("max {}", limits.final_max(a)), ui::dim()),
        ]);
        let help = if mode == SpecialMode::Custom {
            "left / right: one point less / more"
        } else {
            "left / right: the next value from the array; 0: clear; or type the number (0 is 10 on a ten)"
        };
        let description = row.map(|r| r.description.clone()).unwrap_or_default();
        out.push(Item::act(line, Act::Attr(a)).detail(format!("{name}\n\n{description}\n\n{help}")));
    }
    if page.has_gifted {
        out.push(Item::blank());
        out.push(Item::head(format!("gifted: choose two attributes to raise by 1 ({} of {GIFTED_PICKS})", page.gifted.len())));
        for a in Attribute::ALL {
            let on = page.gifted.contains(&a);
            let style = if on || page.gifted.len() < GIFTED_PICKS { ui::base() } else { ui::dim() };
            out.push(Item::act(Line::styled(format!("{} {}", ui::check(on), a.name()), style), Act::Gifted(a)));
        }
    }
    out.push(Item::blank());
    let status = if page.is_complete() {
        ("all values assigned", ui::accent())
    } else if !page.assignment.is_complete() {
        ("assign every attribute to continue", ui::warn())
    } else {
        ("choose both gifted attributes to continue", ui::warn())
    };
    out.extend(ui::para(status.0, width, 0, status.1));
    out
}

pub fn act(page: &mut SpecialPage, act: Act, key: Key) {
    match act {
        Act::Mode => {
            let all = SpecialMode::ALL;
            let i = all.iter().position(|m| *m == page.assignment.mode()).unwrap_or(0);
            let n = all.len();
            let next = match key {
                Key::Dec => (i + n - 1) % n,
                Key::Inc | Key::Activate => (i + 1) % n,
                _ => return,
            };
            page.assignment.set_mode(all[next]);
        }
        Act::Attr(a) => {
            if page.assignment.mode() == SpecialMode::Custom {
                match key {
                    Key::Dec => {
                        if page.assignment.value(a).unwrap_or(0) > ASSIGN_MIN {
                            page.assignment.decrease(a);
                        }
                    }
                    Key::Inc | Key::Activate => {
                        page.assignment.increase(a);
                    }
                    Key::Char(c) => {
                        if let Some(d) = c.to_digit(10) {
                            let v = if d == 0 { 10 } else { d as i32 };
                            let _ = page.assignment.assign(a, v);
                        }
                    }
                }
                return;
            }
            // an array: step through what is left, lowest to highest
            let mut options = page.assignment.assignable_options(a);
            options.sort_unstable();
            let current = page.assignment.value(a);
            let i = current.and_then(|v| options.iter().position(|x| *x == v));
            match key {
                Key::Inc | Key::Activate => {
                    let next = match i {
                        None => options.first().copied(),
                        Some(i) => options.get(i + 1).copied(),
                    };
                    match next {
                        Some(v) => {
                            let _ = page.assignment.assign(a, v);
                        }
                        None => page.assignment.clear(a),
                    }
                }
                Key::Dec => match i {
                    None => {
                        if let Some(v) = options.last() {
                            let _ = page.assignment.assign(a, *v);
                        }
                    }
                    Some(0) => page.assignment.clear(a),
                    Some(i) => {
                        let _ = page.assignment.assign(a, options[i - 1]);
                    }
                },
                Key::Char(c) => match c.to_digit(10) {
                    Some(0) if !options.contains(&10) => page.assignment.clear(a),
                    Some(d) => {
                        let v = if d == 0 { 10 } else { d as i32 };
                        let _ = page.assignment.assign(a, v);
                    }
                    None => {}
                },
            }
        }
        Act::Gifted(a) => {
            if !matches!(key, Key::Activate) {
                return;
            }
            if page.gifted.contains(&a) {
                page.gifted.retain(|x| *x != a);
            } else if page.gifted.len() < GIFTED_PICKS {
                page.gifted.push(a);
            }
        }
    }
}
