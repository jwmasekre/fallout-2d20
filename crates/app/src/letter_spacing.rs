//! Room between letters (7.3.2). egui can only space out single pieces of
//! text, so this changes the font itself as it's loaded: every letter gets
//! wider by the same amount, and everything that measures text follows.

/// The font (TrueType, OpenType, or the first one of a collection) with
/// `em` font sizes added after each letter. `None` when it can't be read.
pub fn spread(font: &[u8], em: f32) -> Option<Vec<u8>> {
    let u16_at = |at: usize| font.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |at: usize| font.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let start = if font.get(..4)? == b"ttcf" { u32_at(12)? } else { 0 };
    let tables = usize::from(u16_at(start + 4)?);
    let table = |tag: &[u8; 4]| {
        let entry = (0..tables).map(|i| start + 12 + i * 16).find(|at| font.get(*at..at + 4) == Some(tag))?;
        u32_at(entry + 8)
    };
    let units = f32::from(u16_at(table(b"head")? + 18)?);
    let count = usize::from(u16_at(table(b"hhea")? + 34)?);
    let widths = table(b"hmtx")?;
    let more = (units * em).round() as i32;
    let mut out = font.to_vec();
    for at in (0..count).map(|i| widths + i * 4) {
        let width = i32::from(u16_at(at)?);
        // accents that sit on the letter before them have no width
        if width > 0 {
            let width = (width + more).clamp(1, i32::from(u16::MAX)) as u16;
            out[at..at + 2].copy_from_slice(&width.to_be_bytes());
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// How wide some text is at 100 pt, in the built-in font.
    fn width(em: f32) -> f32 {
        let mut fonts = egui::FontDefinitions::default();
        for data in fonts.font_data.values_mut() {
            let wider = spread(&data.font, em).expect("a readable font");
            std::sync::Arc::make_mut(data).font = wider.into();
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        let mut width = 0.0;
        let _ = ctx.run(Default::default(), |ctx| {
            width = ctx.fonts(|f| f.layout_no_wrap("Vault".into(), egui::FontId::monospace(100.0), egui::Color32::WHITE).size().x);
        });
        width
    }

    #[test]
    fn every_letter_gets_the_same_room() {
        let own = width(0.0);
        assert!((width(0.1) - own - 50.0).abs() < 3.0, "{} {own}", width(0.1));
        assert!((own - width(-0.1) - 50.0).abs() < 3.0);
    }

    #[test]
    fn what_isnt_a_font_is_left_alone() {
        assert_eq!(spread(b"", 0.1), None);
        assert_eq!(spread(b"ttcf", 0.1), None);
        assert_eq!(spread(&[0; 40], 0.1), None);
    }
}
