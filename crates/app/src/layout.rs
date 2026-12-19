//! Fitting a page to the window width (960 px to 1920 px and beyond).
//!
//! Pages ask how many columns fit instead of assuming two. Widths are in
//! layout pixels at the reference font and scale with the font size, so a
//! large font on a narrow window collapses to fewer columns, just as a
//! narrow window does at the normal size.

use eframe::egui;

use crate::scale::{factor_of, REFERENCE_FONT};

/// How many columns of at least `min_px` (layout pixels) fit in
/// `available` real pixels, between 1 and `max`.
pub fn column_count_for(available: f32, body_size: f32, min_px: f32, max: usize) -> usize {
    let min_width = (min_px * factor_of(body_size)).max(1.0);
    let fit = (available / min_width).floor() as i64;
    fit.clamp(1, max.max(1) as i64) as usize
}

/// The same for the space left in `ui`.
pub fn columns_that_fit(ui: &egui::Ui, min_px: f32, max: usize) -> usize {
    let body = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| f.size)
        .unwrap_or(REFERENCE_FONT);
    column_count_for(ui.available_width(), body, min_px, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_windows_get_one_column_and_wide_ones_more() {
        assert_eq!(column_count_for(800.0, 16.0, 700.0, 2), 1);
        assert_eq!(column_count_for(960.0, 16.0, 450.0, 3), 2);
        assert_eq!(column_count_for(1920.0, 16.0, 450.0, 3), 3);
        assert_eq!(column_count_for(4000.0, 16.0, 450.0, 3), 3);
    }

    #[test]
    fn a_bigger_font_needs_more_room_per_column() {
        assert_eq!(column_count_for(1400.0, 16.0, 450.0, 3), 3);
        assert_eq!(column_count_for(1400.0, 32.0, 450.0, 3), 1);
    }

    #[test]
    fn there_is_always_at_least_one_column() {
        assert_eq!(column_count_for(10.0, 16.0, 450.0, 3), 1);
        assert_eq!(column_count_for(0.0, 16.0, 450.0, 0), 1);
    }
}
