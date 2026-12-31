//! Small pieces the sheet, review and stats pages share, so the three read
//! the same way.

use eframe::egui;

use crate::layout::columns_that_fit;
use crate::scale::px;
use fallout_core::Attribute;

/// A heading that opens to show a description.
/// `from` is the entry's table and id, for a link to its page in the books.
pub fn expander(ui: &mut egui::Ui, title: &str, text: &str, from: Option<(&str, i64)>) {
    egui::CollapsingHeader::new(title.to_string())
        .id_salt(title.to_string())
        .show(ui, |ui| {
            if text.trim().is_empty() {
                ui.label(egui::RichText::new("no description").weak());
            } else {
                ui.label(text);
            }
            if let Some((kind, id)) = from {
                crate::books::line(ui, kind, id);
            }
        });
}

/// Label and value pairs laid out in at least two side-by-side columns
/// (more when the width allows, one on a phone), filled row by row.
pub fn pairs_grid(ui: &mut egui::Ui, id: &str, pairs: &[(String, String)]) {
    let cols = columns_that_fit(ui, 330.0, 4).max(if crate::layout::narrow(ui) { 1 } else { 2 });
    egui::Grid::new(id).num_columns(cols * 2).striped(true).spacing([px(ui, 16.0), px(ui, 4.0)]).show(ui, |ui| {
        for (i, (label, value)) in pairs.iter().enumerate() {
            ui.label(label.as_str());
            ui.label(egui::RichText::new(value.as_str()).strong());
            if (i + 1) % cols == 0 {
                ui.end_row();
            }
        }
        if pairs.len() % cols != 0 {
            ui.end_row();
        }
    });
}

/// SPECIAL on one wrapped line, like the top of the character sheet.
/// `marker` marks attributes whose shown value differs from the base.
pub fn special_strip(ui: &mut egui::Ui, values: &[(Attribute, i32)]) {
    let gap = px(ui, if crate::layout::narrow(ui) { 4.0 } else { 12.0 });
    ui.horizontal_wrapped(|ui| {
        for (a, value) in values {
            ui.label(
                egui::RichText::new(format!("{}: {:>2}", a.abbreviation(), value))
                    .strong()
                    .monospace(),
            );
            ui.add_space(gap);
        }
    });
}

/// Column widths shared by every inventory table, so the name, weight and
/// last columns line up from one table to the next.
/// Width of one character of the (monospaced) body font.
pub fn char_width(ui: &egui::Ui) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts(|f| f.glyph_width(&font, '0'))
}

/// Width of a small button showing `chars` characters.
pub fn button_width(ui: &egui::Ui, chars: usize) -> f32 {
    char_width(ui) * chars as f32 + ui.spacing().button_padding.x * 2.0
}

/// A table cell's text with the same one-space margins as `header`, so the
/// text lines up under the header's text (each line, for wrapped cells).
pub fn cell(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    text.lines().map(|l| format!(" {l} ")).collect::<Vec<_>>().join("\n")
}

/// Space that puts a button's text where a header's text starts (headers
/// have a one-character margin; buttons have their padding).
pub fn button_offset(ui: &mut egui::Ui) {
    let gap = char_width(ui) - ui.spacing().button_padding.x;
    if gap > 0.0 {
        ui.add_space(gap);
    }
}

pub fn inv_widths(ui: &egui::Ui) -> [f32; 3] {
    // " wgt " and, for the last column, the wider of " qty " and a
    // "get out" button, all measured in characters of the font
    let c = char_width(ui);
    let weight = c * 5.0;
    let last = (c * 5.0).max(button_width(ui, 7) + c);
    // the name column gives way in a narrow (two-column) inventory, leaving
    // room for the weight, the last column and a few buttons
    // (on a phone those are two letters: see equip_table)
    let buttons = if crate::layout::narrow(ui) { button_width(ui, 1) * 2.0 + ui.spacing().item_spacing.x * 6.0 } else { px(ui, 140.0) };
    let name = px(ui, 300.0).min(ui.available_width() - weight - last - buttons).max(px(ui, 100.0));
    [name, weight, last]
}

// The font is monospaced, so columns are aligned by padding their text.

/// Characters in the longest line of any of these.
pub fn text_width<'a>(cells: impl IntoIterator<Item = &'a str>) -> usize {
    cells.into_iter().flat_map(|c| c.lines()).map(|l| l.chars().count()).max().unwrap_or(0)
}

/// Each line padded on the left to `width` characters (right-aligned).
pub fn pad_right(text: &str, width: usize) -> String {
    text.lines().map(|l| format!("{l:>width$}")).collect::<Vec<_>>().join("\n")
}

/// Each line padded on both sides to `width` characters (centered).
pub fn pad_center(text: &str, width: usize) -> String {
    text.lines().map(|l| format!("{l:^width$}")).collect::<Vec<_>>().join("\n")
}

/// Puts a widget in a cell of at least `width`.
///
/// A normal one-row `horizontal` that is told its minimum width: it keeps
/// the row's natural height (an allocated box of a fixed height clipped the
/// text and made rows uneven) while making the column at least `width`.
pub fn fixed_cell(ui: &mut egui::Ui, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_width(width);
        add_contents(ui);
    });
}

/// A three-column table: name, weight, and a last column. `from` is the
/// rows' table in the database and their ids, for their pages in the books.
pub fn inv_table(ui: &mut egui::Ui, id: &str, title: &str, rows: Vec<(String, String, String)>, third: &str, from: (&str, &[i64])) {
    if rows.is_empty() {
        return;
    }
    let [name_w, weight_w, last_w] = inv_widths(ui);
    // weight and quantity right-aligned, "eq?" centered
    let ww = text_width(rows.iter().map(|r| r.1.as_str()).chain(["wgt"]));
    let lw = text_width(rows.iter().map(|r| r.2.as_str()).chain([third]));
    let last_cell = |t: &str| if third == "eq?" { pad_center(t, lw) } else { pad_right(t, lw) };
    ui.add_space(px(ui, 4.0));
    egui::Grid::new(("shared_inv", id)).num_columns(3).striped(true).show(ui, |ui| {
        fixed_cell(ui, name_w, |ui| {
            ui.label(header(ui, title));
        });
        fixed_cell(ui, weight_w, |ui| {
            ui.label(header(ui, &pad_right("wgt", ww)));
        });
        fixed_cell(ui, last_w, |ui| {
            ui.label(header(ui, &last_cell(third)));
        });
        ui.end_row();
        for (i, (name, weight, last)) in rows.into_iter().enumerate() {
            fixed_cell(ui, name_w, |ui| {
                let label = ui.label(cell(&name));
                if let Some(item) = from.1.get(i) {
                    crate::books::source(label, from.0, item);
                }
            });
            fixed_cell(ui, weight_w, |ui| {
                ui.label(cell(&pad_right(&weight, ww)));
            });
            fixed_cell(ui, last_w, |ui| {
                ui.label(cell(&last_cell(&last)));
            });
            ui.end_row();
        }
    });
}

/// A line of widgets centered in the space available. egui cannot center a
/// row of mixed widgets directly, so the width the row took last frame is
/// remembered and the next frame is padded by half of what is left over.
pub fn centered_row(ui: &mut egui::Ui, id: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let key = ui.id().with(("centered_row", id));
    let last: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    let available = ui.available_width();
    let mut used = 0.0;
    ui.horizontal(|ui| {
        let pad = ((available - last) / 2.0).max(0.0);
        ui.add_space(pad);
        let before = ui.min_rect().width();
        add_contents(ui);
        used = (ui.min_rect().width() - before).max(0.0);
    });
    if (used - last).abs() > 1.0 {
        ui.data_mut(|d| d.insert_temp(key, used));
        ui.ctx().request_repaint();
    }
}

/// Starts the next line of a wrapped row when a dropdown of this width (layout
/// pixels) doesn't fit: egui doesn't do it by itself. Not in a grid: there it
/// would start the grid's next row, every other frame.
pub fn wrap_combo(ui: &mut egui::Ui, width: f32) {
    if ui.available_size_before_wrap().x < px(ui, width + 10.0) {
        ui.end_row();
    }
}

/// A thick line across the page, where a separator is too easy to miss.
pub fn thick_line(ui: &mut egui::Ui) {
    let height = px(ui, 3.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, ui.visuals().text_color());
}

/// A button with the text and background colors swapped: everything that goes
/// back a page or closes a window (6.0.0), and character creation's steps.
pub fn inverted(ui: &egui::Ui, text: impl Into<egui::RichText>) -> egui::Button<'static> {
    let visuals = ui.visuals();
    egui::Button::new(text.into().color(visuals.panel_fill).strong())
        .fill(visuals.strong_text_color())
}

/// Swaps the colors of a window's own close button (the x `Window::open`
/// adds), to match `inverted`. egui has no style for it, so this paints over
/// it, where egui's title bar puts it.
pub fn invert_close<R>(ctx: &egui::Context, shown: Option<&egui::InnerResponse<R>>) {
    let Some(shown) = shown else { return };
    let style = ctx.style();
    let frame = egui::Frame::window(&style);
    let font = egui::TextStyle::Heading.resolve(&style);
    let height = ctx.fonts(|f| f.row_height(&font)).max(style.spacing.interact_size.y) + frame.inner_margin.sum().y;
    let title = shown.response.rect.shrink(frame.stroke.width);
    let center = egui::pos2(title.right() - height / 2.0, title.top() + height / 2.0);
    let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(style.spacing.icon_width));
    let v = &style.visuals;
    let painter = ctx.layer_painter(shown.response.layer_id);
    painter.rect_filled(rect.expand(2.0), v.widgets.inactive.corner_radius, v.strong_text_color());
    let (x, stroke) = (rect.shrink(rect.width() * 0.2), egui::Stroke::new(2.0, v.panel_fill));
    painter.line_segment([x.left_top(), x.right_bottom()], stroke);
    painter.line_segment([x.right_top(), x.left_bottom()], stroke);
}

/// Header text for tables: the text and background colors swapped, so the
/// header row stands out from the rows below.
pub fn header(ui: &egui::Ui, text: &str) -> egui::RichText {
    let visuals = ui.visuals();
    egui::RichText::new(format!(" {text} "))
        .strong()
        .color(visuals.panel_fill)
        .background_color(visuals.strong_text_color())
}

/// A warning, not a rule: the GM decides whether it's fine.
pub fn outside_books(ui: &mut egui::Ui, outside: &[String]) {
    if !outside.is_empty() {
        let text = format!("from sourcebooks this party doesn't use: {}. That's up to the GM; nothing stops you.", outside.join(", "));
        ui.add(egui::Label::new(egui::RichText::new(text).color(egui::Color32::from_rgb(255, 150, 90))).wrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_aligns_columns() {
        assert_eq!(text_width(["12", "wgt", "1\n1234"]), 4);
        assert_eq!(pad_right("7", 3), "  7");
        assert_eq!(pad_center("*", 3), " * ");
        assert_eq!(pad_right("a\nbb", 2), " a\nbb");
        assert_eq!(cell("x\nyz"), " x \n yz ");
        assert_eq!(cell(""), "");
    }
}
