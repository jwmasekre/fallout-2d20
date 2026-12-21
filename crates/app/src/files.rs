//! The system's file dialogs.

use std::path::Path;

/// A kind of file to offer: name shown, extensions without the dot.
pub struct FileKind {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

pub const JSON: FileKind = FileKind { name: "character JSON", extensions: &["json"] };
pub const NPCS: FileKind = FileKind { name: "NPC JSON", extensions: &["json"] };
pub const DATABASE: FileKind = FileKind { name: "SQLite database", extensions: &["db", "sqlite", "sqlite3"] };
pub const PDF: FileKind = FileKind { name: "PDF", extensions: &["pdf"] };
pub const FONT: FileKind = FileKind { name: "font", extensions: &["ttf", "otf"] };

fn start_dir(current: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(current.trim());
    let dir = if path.is_dir() { Some(path) } else { path.parent() };
    dir.filter(|d| !d.as_os_str().is_empty() && d.is_dir()).map(|d| d.to_path_buf())
}

fn base(title: &str, kind: &FileKind, current: &str) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().set_title(title).add_filter(kind.name, kind.extensions);
    if let Some(dir) = start_dir(current) {
        dialog = dialog.set_directory(dir);
    }
    dialog
}

/// Asks for an existing file. `None` when the dialog is canceled.
pub fn pick_file(title: &str, kind: &FileKind, current: &str) -> Option<String> {
    base(title, kind, current).pick_file().map(|p| p.to_string_lossy().into_owned())
}

/// Asks for a folder, starting near `current`.
pub fn pick_folder(title: &str, current: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = start_dir(current) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder().map(|p| p.to_string_lossy().into_owned())
}

/// Asks for a program.
pub fn pick_program(title: &str, current: &str) -> Option<String> {
    if cfg!(windows) {
        return pick_file(title, &FileKind { name: "program", extensions: &["exe"] }, current);
    }
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = start_dir(current) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file().map(|p| p.to_string_lossy().into_owned())
}

/// Asks where to save. `None` when the dialog is canceled.
pub fn save_file(title: &str, kind: &FileKind, current: &str) -> Option<String> {
    let mut dialog = base(title, kind, current);
    if let Some(name) = Path::new(current.trim()).file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.save_file().map(|p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_folder_is_the_current_one_when_it_exists() {
        assert!(start_dir("").is_none());
        assert!(start_dir("no_such_folder/file.json").is_none());
        let here = std::env::current_dir().unwrap();
        assert_eq!(start_dir(&here.to_string_lossy()), Some(here.clone()));
        assert_eq!(start_dir(&here.join("file.json").to_string_lossy()), Some(here));
    }
}
