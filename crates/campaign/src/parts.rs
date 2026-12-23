//! Small pieces the pages share.

use eframe::egui;
use fallout_app::books;
use fallout_app::scale::px;
use fallout_core::campaign::slots::{Example, Slot};
use fallout_core::campaign::{ideas, Status};
use fallout_core::Rng;

pub const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);
pub const WARN: egui::Color32 = egui::Color32::from_rgb(255, 120, 100);

pub fn status_color(ui: &egui::Ui, s: Status) -> egui::Color32 {
    match s {
        Status::Planned => ui.visuals().text_color(),
        Status::Active => ui.visuals().selection.stroke.color,
        Status::Done => OK,
        Status::Failed => WARN,
        Status::Skipped => ui.visuals().weak_text_color(),
    }
}

pub fn examples(ui: &mut egui::Ui, list: &[Example]) {
    if list.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.weak("see");
        for e in list {
            books::page_link(ui, e.book, e.page);
            ui.weak(format!("({})", e.what));
        }
    });
}

/// A question with room for its answer.
pub fn slot_ui(ui: &mut egui::Ui, id: &str, slot: &Slot, text: &mut String, rng: &mut Rng) {
    ui.add_space(px(ui, 8.0));
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{}:", slot.label));
        ui.label(slot.question);
    });
    if !slot.hint.is_empty() {
        ui.weak(slot.hint);
    }
    ui.add(egui::TextEdit::multiline(text).id_salt((id, slot.key)).desired_rows(2).desired_width(f32::INFINITY));
    ui.horizontal_wrapped(|ui| {
        if let Some(table) = slot.idea {
            if ui.button("roll an idea").on_hover_text("adds one, or replaces the last one rolled").clicked() {
                roll_into(text, table, rng);
            }
        }
        examples(ui, slot.examples);
    });
}

/// Puts an idea in the answer. The last line makes way when it's an idea too;
/// what the GM wrote stays.
pub fn roll_into(text: &mut String, table: &str, rng: &mut Rng) {
    let last = text.lines().last().unwrap_or("").to_string();
    let Some(idea) = ideas::roll(table, rng, &last) else { return };
    let rolled = ideas::table(table).is_some_and(|t| t.rows.contains(&last.as_str()));
    if rolled {
        text.truncate(text.trim_end().len() - last.len());
    } else if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(idea);
}

/// A level that can be left open.
pub fn level_box(ui: &mut egui::Ui, value: &mut Option<i64>, start: i64) {
    let mut on = value.is_some();
    if ui.checkbox(&mut on, "").changed() {
        *value = on.then_some(start);
    }
    match value {
        Some(v) => {
            ui.add(egui::DragValue::new(v).range(1..=50));
        }
        None => {
            ui.weak("not set");
        }
    }
}

/// A button that asks again before it does something for good.
pub fn sure(ui: &mut egui::Ui, asking: &mut Option<String>, id: &str, label: &str) -> bool {
    if asking.as_deref() != Some(id) {
        if ui.button(label).clicked() {
            *asking = Some(id.to_string());
        }
        return false;
    }
    let yes = ui.button(egui::RichText::new(format!("{label} for good")).color(WARN)).clicked();
    if yes || ui.add(fallout_app::widgets::inverted(ui, "keep")).clicked() {
        *asking = None;
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_is_in_a_book_the_app_knows() {
        use fallout_core::campaign::{slots, templates};
        let shapes = templates::CAMPAIGNS.iter().chain(templates::QUESTS).flat_map(|s| s.examples);
        for e in slots::all().flat_map(|s| s.examples).chain(shapes) {
            assert!(books::book(e.book).is_some() && e.page > 0 && !e.what.is_empty(), "{e:?}");
        }
    }

    #[test]
    fn ideas_never_replace_what_the_gm_wrote() {
        let mut rng = Rng::new(3);
        let mut text = "mine, with é".to_string();
        for _ in 0..50 {
            roll_into(&mut text, "twist", &mut rng);
            assert_eq!(text.lines().count(), 2);
            assert!(text.starts_with("mine, with é\n"));
        }
        text.push_str("!");
        roll_into(&mut text, "twist", &mut rng);
        assert_eq!(text.lines().count(), 3);
        let mut text = String::new();
        roll_into(&mut text, "goal", &mut rng);
        roll_into(&mut text, "goal", &mut rng);
        assert_eq!(text.lines().count(), 1);
    }
}
