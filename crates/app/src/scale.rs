//! Sizes that follow the font size.
//!
//! Layout numbers in the pages are written for the default 16 pt font. `px`
//! turns one into what it should be at the current body font size, so a
//! bigger font gets bigger gaps, columns and dialogs instead of clipped text.

use eframe::egui;

/// The font size the layout numbers were written for.
pub const REFERENCE_FONT: f32 = 16.0;

/// Ratio of the current body font to the reference font.
pub fn factor_of(body_size: f32) -> f32 {
    (body_size / REFERENCE_FONT).clamp(0.5, 4.0)
}

fn body_size(style: &egui::Style) -> f32 {
    style
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| f.size)
        .unwrap_or(REFERENCE_FONT)
}

/// The built-in font's letters are this wide, in font sizes.
const REFERENCE_WIDTH: f32 = 0.602;

/// How much wider than the built-in font's the letters are: a wide font, or
/// letters spaced out in the settings (7.3.2). Never less than 1.
pub fn wideness(letter: f32, body_size: f32) -> f32 {
    (letter / (body_size * REFERENCE_WIDTH).max(1.0)).clamp(1.0, 2.0)
}

fn letters(ctx: &egui::Context, style: &egui::Style) -> f32 {
    let font = egui::TextStyle::Body.resolve(style);
    wideness(ctx.fonts(|f| f.glyph_width(&font, '0')), font.size)
}

/// The body font's factor, with its letters' width.
pub fn factor(ui: &egui::Ui) -> f32 {
    factor_of(body_size(ui.style())) * letters(ui.ctx(), ui.style())
}

/// A layout number scaled to the current font.
pub fn px(ui: &egui::Ui, value: f32) -> f32 {
    value * factor(ui)
}

/// The same, where only the context is at hand (window builders).
pub fn px_ctx(ctx: &egui::Context, value: f32) -> f32 {
    let style = ctx.style();
    value * factor_of(body_size(&style)) * letters(ctx, &style)
}

/// egui's own spacing (padding, item gaps, widget heights) scaled from its
/// defaults, so buttons and rows grow with the text.
pub fn scale_spacing(style: &mut egui::Style, body: f32) {
    let k = factor_of(body);
    let base = egui::Style::default().spacing;
    let s = &mut style.spacing;
    s.item_spacing = base.item_spacing * k;
    s.window_margin = base.window_margin;
    s.button_padding = base.button_padding * k;
    s.menu_margin = base.menu_margin;
    s.indent = base.indent * k;
    s.interact_size = base.interact_size * k;
    s.slider_width = base.slider_width * k;
    s.text_edit_width = base.text_edit_width * k;
    s.icon_width = base.icon_width * k;
    s.icon_width_inner = base.icon_width_inner * k;
    s.icon_spacing = base.icon_spacing * k;
    s.combo_width = base.combo_width * k;
    // room of its own for the scroll bar, which otherwise lies over the right
    // edge of the page (7.3.2)
    s.scroll.bar_width = 8.0;
    s.scroll.floating_allocated_width = 10.0;
    if crate::platform::phone() {
        // fingers need more than a mouse does
        s.interact_size.y = base.interact_size.y.max(18.0) * k * 1.8;
        s.button_padding = base.button_padding * k * 2.0;
        s.icon_width = base.icon_width * k * 1.5;
        s.icon_width_inner = base.icon_width_inner * k * 1.5;
        // a tap counts for the nearest button this close
        style.interaction.interact_radius = 14.0 * k;
        // dragging over text scrolls the page instead of selecting it
        style.interaction.selectable_labels = false;
    }
}

/// How many choices an open dropdown shows (8.26.0).
const CHOICES: usize = 8;

/// Room for `most` rows and half of the next, which shows there's more below;
/// fewer when they'd take up more than half of the screen.
fn rows_height(row: f32, gap: f32, most: usize, screen: f32) -> f32 {
    let height = |n: usize| n as f32 * (row + gap) + row * 0.5;
    let n = (2..=most).rev().find(|n| height(*n) <= screen * 0.5).unwrap_or(2);
    height(n)
}

/// The height of an open dropdown with this many choices in sight.
pub fn dropdown(ctx: &egui::Context, most: usize) -> f32 {
    let style = ctx.style();
    let text = ctx.fonts(|f| f.row_height(&egui::TextStyle::Button.resolve(&style)));
    let row = (text + style.spacing.button_padding.y * 2.0).max(style.spacing.interact_size.y);
    rows_height(row, style.spacing.item_spacing.y, most, ctx.screen_rect().height())
}

/// Every dropdown that doesn't ask for more. Each frame: the window's size
/// counts too.
pub fn fit_dropdowns(ctx: &egui::Context) {
    let height = dropdown(ctx, CHOICES);
    if (ctx.style().spacing.combo_height - height).abs() > 0.5 {
        ctx.style_mut(|s| s.spacing.combo_height = height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdowns_end_in_half_a_row() {
        assert_eq!(rows_height(20.0, 4.0, 8, 1000.0), 8.0 * 24.0 + 10.0);
        // a small screen: fewer, still with a half
        assert_eq!(rows_height(40.0, 8.0, 8, 500.0), 4.0 * 48.0 + 20.0);
        assert_eq!(rows_height(40.0, 8.0, 8, 100.0), 2.0 * 48.0 + 20.0);
    }

    #[test]
    fn the_reference_font_changes_nothing() {
        assert_eq!(factor_of(16.0), 1.0);
        assert_eq!(factor_of(32.0), 2.0);
        assert_eq!(factor_of(8.0), 0.5);
    }

    #[test]
    fn wide_letters_need_more_room_and_narrow_ones_no_less() {
        assert_eq!(wideness(16.0 * REFERENCE_WIDTH, 16.0), 1.0);
        assert_eq!(wideness(5.0, 16.0), 1.0);
        assert!((wideness(12.04, 16.0) - 1.25).abs() < 0.01);
        assert_eq!(wideness(100.0, 16.0), 2.0);
    }

    #[test]
    fn the_factor_is_kept_sane() {
        assert_eq!(factor_of(1.0), 0.5);
        assert_eq!(factor_of(500.0), 4.0);
    }
}
