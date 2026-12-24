//! What differs between a computer and a phone (7.0.0).

use std::path::PathBuf;
use std::sync::OnceLock;

/// Shows a computer what the phone version looks like: `--phone`.
#[cfg(computer)]
pub const PHONE_FLAG: &str = "--phone";

/// In a browser (8.0.0): no files, no other windows, and the GM's side is on
/// their computer.
pub const fn web() -> bool {
    cfg!(target_arch = "wasm32")
}

/// Only the player's side, whatever it's shown on.
pub fn player_only() -> bool {
    web() || phone()
}

/// A touch screen: one column, bigger things to tap. In a browser it can be
/// either.
pub fn phone() -> bool {
    static PHONE: OnceLock<bool> = OnceLock::new();
    *PHONE.get_or_init(|| {
        #[cfg(target_os = "android")]
        return true;
        #[cfg(target_arch = "wasm32")]
        return crate::web::touch();
        #[cfg(computer)]
        return std::env::args().skip(1).any(|a| a == PHONE_FLAG);
    })
}

/// Lifting a finger comes with "the pointer is gone", at which egui forgets
/// how fast it was moving, and a page stops dead instead of rolling on
/// (7.3.1). So that part waits for the next frame. `held`: it's waiting.
/// Returns `true` when there has to be a next frame.
pub fn keep_momentum(held: &mut bool, events: &mut Vec<eframe::egui::Event>) -> bool {
    use eframe::egui::Event;
    if std::mem::take(held) {
        events.insert(0, Event::PointerGone);
    }
    let lifted = events.iter().rposition(|e| matches!(e, Event::PointerButton { .. }));
    let Some(lifted) = lifted.filter(|i| matches!(events[*i], Event::PointerButton { pressed: false, .. })) else {
        return false;
    };
    if let Some(gone) = events[lifted..].iter().position(|e| matches!(e, Event::PointerGone)) {
        events.remove(lifted + gone);
        *held = true;
    }
    *held
}

/// Where the settings are kept.
pub fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return crate::android::files_dir();
    #[cfg(target_arch = "wasm32")]
    return None;
    #[cfg(computer)]
    return dirs::config_dir().map(|d| d.join("fallout_2d20"));
}

/// Where exported characters go unless they choose otherwise.
pub fn documents_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    let dir = crate::android::files_dir();
    #[cfg(target_arch = "wasm32")]
    let dir = None;
    #[cfg(computer)]
    let dir = dirs::document_dir().or_else(dirs::home_dir);
    dir.unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::keep_momentum;
    use eframe::egui::{self, pos2, vec2, Event, PointerButton, Rect};

    /// Flicks a long page upward; how far it went by itself after the finger
    /// was lifted.
    fn flick(fixed: bool) -> f32 {
        let ctx = egui::Context::default();
        let (mut time, mut held) = (0.0, false);
        let mut frame = |mut events: Vec<Event>| {
            if fixed {
                keep_momentum(&mut held, &mut events);
            }
            time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 800.0))), time: Some(time), events, ..Default::default() };
            let mut offset = 0.0;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for i in 0..500 {
                            ui.add(egui::Label::new(format!("line {i}")).selectable(false));
                        }
                    });
                    offset = out.state.offset.y;
                });
            });
            offset
        };
        let button = |y: f32, pressed: bool| Event::PointerButton { pos: pos2(200.0, y), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![]);
        frame(vec![]);
        frame(vec![Event::PointerMoved(pos2(200.0, 700.0)), button(700.0, true)]);
        let mut y = 700.0;
        for _ in 0..8 {
            y -= 25.0;
            frame(vec![Event::PointerMoved(pos2(200.0, y))]);
        }
        let lifted = frame(vec![button(y, false), Event::PointerGone]);
        let mut after = lifted;
        for _ in 0..60 {
            after = frame(vec![]);
        }
        after - lifted
    }

    #[test]
    fn a_flicked_page_rolls_on() {
        // (what egui does by itself: when this fails, the fix can go)
        assert!(flick(false).abs() < 1.0);
        assert!(flick(true) > 300.0, "{}", flick(true));
    }

    #[test]
    fn a_new_touch_is_not_undone_by_the_last_one() {
        let button = |pressed| Event::PointerButton { pos: pos2(1.0, 1.0), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut held = false;
        let mut events = vec![button(false), Event::PointerGone];
        assert!(keep_momentum(&mut held, &mut events));
        assert_eq!(events, [button(false)]);
        let mut events = vec![button(true)];
        assert!(!keep_momentum(&mut held, &mut events));
        assert_eq!(events, [Event::PointerGone, button(true)]);
        // a mouse leaving the window is left alone
        let mut events = vec![Event::PointerGone];
        assert!(!keep_momentum(&mut held, &mut events));
        assert_eq!(events, [Event::PointerGone]);
    }
}
