//! The books that page references point into: their titles, how their pages are
//! numbered, and which file is which (3.2.0; for the web server too since
//! 8.25.0). Nothing of what's in them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Book {
    /// `sourcebooks.id`
    pub id: i64,
    pub title: &'static str,
    /// PDF page minus printed page, in the publisher's PDF.
    pub offset: i64,
    /// Words that tell the file apart by its name, any one set of them.
    words: &'static [&'static [&'static str]],
}

pub const CORE: i64 = 1;

/// The GM's Toolkit has tables and rules but no items, so it isn't in
/// `sourcebooks`.
pub const TOOLKIT: i64 = 100;

/// The Starter Set's adventures (7.4.0): only the campaign builder refers to
/// them.
pub const STARTER: i64 = 101;

pub const BOOKS: [Book; 18] = [
    Book { id: CORE, title: "Core Rulebook", offset: 2, words: &[&["core", "rule"], &["corebook"]] },
    Book { id: 3, title: "Settler's Guide", offset: 4, words: &[&["settler"]] },
    Book { id: 4, title: "Wanderer's Guide", offset: 4, words: &[&["wanderer"]] },
    Book { id: 5, title: "Winter of Atom", offset: 2, words: &[&["winter", "atom"]] },
    Book { id: 6, title: "New Vegas Setting Guide", offset: 4, words: &[&["new", "vegas"]] },
    Book { id: 7, title: "Royal Flush", offset: 4, words: &[&["royal", "flush"]] },
    // the NPC packs (7.1.0); most number their pages from the cover
    Book { id: 9, title: "Hollywood Heroes", offset: 0, words: &[&["hollywood", "heroes"]] },
    Book { id: 10, title: "Rust Devils", offset: 0, words: &[&["rust", "devils"]] },
    Book { id: 11, title: "Enclave Remnants", offset: 0, words: &[&["enclave", "remnants"]] },
    Book { id: 12, title: "Reilly's Rangers", offset: 0, words: &[&["reilly"]] },
    Book { id: 13, title: "Mariposa Military Base", offset: 2, words: &[&["mariposa"]] },
    // the quest books (7.2.0); the first five issues are one file, and go last
    // because the others can have the series' name in theirs
    Book { id: 15, title: "Into the Abyss", offset: 0, words: &[&["into the abyss"]] },
    Book { id: 16, title: "One Last Visit", offset: 2, words: &[&["one last visit"]] },
    Book { id: 14, title: "Astoundingly Awesome Tales", offset: 4, words: &[&["astoundingly awesome tales"]] },
    // the poster maps' booklets (7.3.0)
    Book { id: 17, title: "Map Pack 1: Vault", offset: 0, words: &[&["poster maps", "vault"]] },
    Book { id: 18, title: "Map Pack 2: Wasteland Locales", offset: 0, words: &[&["poster maps", "locales"]] },
    Book { id: TOOLKIT, title: "GM's Toolkit", offset: 0, words: &[&["toolkit"]] },
    Book { id: STARTER, title: "Starter Set: Adventures", offset: 0, words: &[&["starter", "adventure"]] },
];

pub fn book(id: i64) -> Option<&'static Book> {
    BOOKS.iter().find(|b| b.id == id)
}

/// The book a file is, going by its name.
fn guess(file_name: &str) -> Option<i64> {
    let name = file_name.to_lowercase();
    if !name.ends_with(".pdf") {
        return None;
    }
    // map packs, sheets and the like that come with a book
    let booklet = name.contains("poster maps");
    if !booklet && ["character sheet", "map", "sheets", "screen", "errata"].iter().any(|w| name.contains(w)) {
        return None;
    }
    BOOKS.iter().find(|b| b.words.iter().any(|set| set.iter().all(|w| name.contains(w)))).map(|b| b.id)
}

/// The books found in a folder. The largest file wins when several match
/// (a printer-friendly copy or a preview is smaller).
pub fn find_in(folder: &Path) -> Vec<(i64, String)> {
    find(&[folder.to_path_buf()]).into_iter().map(|(id, path)| (id, path.to_string_lossy().into_owned())).collect()
}

/// The same, also in the folders in it.
pub fn find_below(folder: &Path) -> Vec<(i64, PathBuf)> {
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir());
    find(&std::iter::once(folder.to_path_buf()).chain(inside).collect::<Vec<_>>())
}

fn find(folders: &[PathBuf]) -> Vec<(i64, PathBuf)> {
    let mut best: BTreeMap<i64, (u64, PathBuf)> = BTreeMap::new();
    for entry in folders.iter().flat_map(std::fs::read_dir).flatten().flatten() {
        let Some(id) = guess(&entry.file_name().to_string_lossy()) else { continue };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if best.get(&id).is_none_or(|(s, _)| size > *s) {
            best.insert(id, (size, entry.path()));
        }
    }
    best.into_iter().map(|(id, (_, path))| (id, path)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn also_in_the_folders_in_it() {
        let dir = std::env::temp_dir().join("fallout_books_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("packs/deeper")).unwrap();
        for (file, size) in [("Core Rulebook.pdf", 5), ("packs/core rules, for printing.pdf", 3), ("packs/Royal Flush.pdf", 1), ("packs/deeper/Settlers.pdf", 1)] {
            std::fs::write(dir.join(file), vec![0; size]).unwrap();
        }
        assert_eq!(find_below(&dir), [(1, dir.join("Core Rulebook.pdf")), (7, dir.join("packs").join("Royal Flush.pdf"))]);
        assert_eq!(find_in(&dir).len(), 1);
        assert!(find_below(&dir.join("nowhere")).is_empty());
    }

    #[test]
    fn files_are_told_apart_by_name() {
        for (name, id) in [
            ("1.Fallout RPG [2d20] - Core Rulebook [2026-01-28].pdf", Some(1)),
            ("3.Fallout-2d20-rpg-settlers-supplement.pdf", Some(3)),
            ("4.Wanderer's Guide Book.pdf", Some(4)),
            ("5.Fallout_Winter of Atom_Digital-052023.pdf", Some(5)),
            ("6.Fallout RPG [2d20] - New Vegas Setting Guide.pdf", Some(6)),
            ("7.[Quest Book] Royal Flush.pdf", Some(7)),
            (".6.Fallout - Starter Set - Rules Booklet [OEF][2022-02-28].pdf", None),
            ("0.MUH052193 Fallout - GM's Toolkit Booklet [2021-04-22].pdf", Some(TOOLKIT)),
            ("[NPC Pack] 0 - Hollywood Heroes.pdf", Some(9)),
            ("[NPC Pack] 1 - Rust Devils.pdf", Some(10)),
            ("[NPC Pack] 2 - Enclave Remnants.pdf", Some(11)),
            ("[NPC Pack] 3 - Reilly_s Rangers.pdf", Some(12)),
            ("[NPC Pack] 4 Mariposa Military Base.pdf", Some(13)),
            ("Astoundingly Awesome Tales Issues #1-5.pdf", Some(14)),
            ("Astoundingly Awesome Tales 06 - Into the Abyss.pdf", Some(15)),
            ("Astoundingly Awesome Tales 07 - One Last Visit.pdf", Some(16)),
            ("[Poster Maps] Pack 1 - Vault.pdf", Some(17)),
            ("[Poster Maps] Pack 2 Wasteland Locales.pdf", Some(18)),
            ("Core Rulebook.txt", None),
            ("Winter of Atom map pack.pdf", None),
        ] {
            assert_eq!(guess(name), id, "{name}");
        }
    }
}
