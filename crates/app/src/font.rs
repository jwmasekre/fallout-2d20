//! The player's own font: checking it, keeping it on a phone (7.3.3), and
//! room between its letters (7.3.2). egui can only space out single pieces of
//! text, so `spread` changes the font itself as it's loaded: every letter
//! gets wider by the same amount, and everything that measures text follows.

use std::path::Path;

/// Whether egui can use this file as a font. It panics over one it can't,
/// which on a phone would be at every start.
pub fn usable(font: &[u8]) -> bool {
    use ab_glyph::Font;
    ab_glyph::FontRef::try_from_slice_and_index(font, 0).is_ok_and(|f| {
        // part of a download still opens, but has no letters to draw
        f.units_per_em().is_some() && ['a', 'A', '0'].iter().all(|c| f.outline(f.glyph_id(*c)).is_some())
    })
}

/// Keeps a copy of a chosen font in `home`, in place of the last one. Gives
/// its path from there, for the settings.
pub fn keep(from: &Path, home: &Path) -> Result<String, String> {
    let bytes = std::fs::read(from).map_err(|e| format!("could not read the font: {e}"))?;
    if !usable(&bytes) {
        return Err("that file isn't a font the app can use: look for a .ttf or .otf".into());
    }
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "font".into());
    let dir = home.join("fonts");
    let failed = |e: std::io::Error| format!("could not keep the font: {e}");
    std::fs::create_dir_all(&dir).map_err(failed)?;
    // written whole before the old one goes
    let new = dir.join(".new");
    std::fs::write(&new, &bytes).map_err(failed)?;
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if old.path() != new {
            let _ = std::fs::remove_file(old.path());
        }
    }
    std::fs::rename(&new, dir.join(&name)).map_err(failed)?;
    Ok(format!("fonts/{name}"))
}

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
    fn a_phone_keeps_one_font_and_only_a_real_one() {
        let home = std::env::temp_dir().join(format!("fallout_font_{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let fonts = egui::FontDefinitions::default();
        let real = &fonts.font_data["Hack"].font;
        let mut kept = String::new();
        for name in ["one.ttf", "two.ttf"] {
            std::fs::write(home.join(name), real).unwrap();
            kept = keep(&home.join(name), &home).unwrap();
        }
        // a picture, or half a download, changes nothing
        for bytes in [&b"\x89PNG and so on"[..], &real[..2000], &real[..real.len() / 2], b""] {
            std::fs::write(home.join("bad.ttf"), bytes).unwrap();
            assert!(keep(&home.join("bad.ttf"), &home).is_err());
        }
        assert_eq!(kept, "fonts/two.ttf");
        assert_eq!(std::fs::read(home.join(&kept)).unwrap(), &real[..]);
        assert_eq!(std::fs::read_dir(home.join("fonts")).unwrap().count(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_isnt_a_font_is_left_alone() {
        assert_eq!(spread(b"", 0.1), None);
        assert_eq!(spread(b"ttcf", 0.1), None);
        assert_eq!(spread(&[0; 40], 0.1), None);
    }
}
