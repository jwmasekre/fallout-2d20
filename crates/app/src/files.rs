//! The system's file dialogs.
//!
//! A phone's file picker is another app that answers later, so the player's
//! pages use `ask_file` and look for the answer with `picked` each frame. The
//! `pick_..` and `save_file` functions wait for the answer: they're for pages
//! only a computer shows, and give nothing on a phone.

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
pub const MARKDOWN: FileKind = FileKind { name: "Markdown", extensions: &["md"] };
pub const FONT: FileKind = FileKind { name: "font", extensions: &["ttf", "otf"] };

#[cfg_attr(not(computer), allow(dead_code))]
fn start_dir(current: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(current.trim());
    let dir = if path.is_dir() { Some(path) } else { path.parent() };
    dir.filter(|d| !d.as_os_str().is_empty() && d.is_dir()).map(|d| d.to_path_buf())
}

#[cfg(computer)]
fn base(title: &str, kind: &FileKind, current: &str) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().set_title(title).add_filter(kind.name, kind.extensions);
    if let Some(dir) = start_dir(current) {
        dialog = dialog.set_directory(dir);
    }
    dialog
}

/// Asks for an existing file. `None` when the dialog is canceled.
#[cfg(computer)]
pub fn pick_file(title: &str, kind: &FileKind, current: &str) -> Option<String> {
    base(title, kind, current).pick_file().map(|p| p.to_string_lossy().into_owned())
}

/// Asks for a folder, starting near `current`.
#[cfg(computer)]
pub fn pick_folder(title: &str, current: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = start_dir(current) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder().map(|p| p.to_string_lossy().into_owned())
}

/// Asks for a program.
#[cfg(computer)]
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
#[cfg(computer)]
pub fn save_file(title: &str, kind: &FileKind, current: &str) -> Option<String> {
    let mut dialog = base(title, kind, current);
    if let Some(name) = Path::new(current.trim()).file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.save_file().map(|p| p.to_string_lossy().into_owned())
}

#[cfg(not(computer))]
pub fn pick_file(_: &str, _: &FileKind, _: &str) -> Option<String> {
    None
}

#[cfg(not(computer))]
pub fn pick_folder(_: &str, _: &str) -> Option<String> {
    None
}

#[cfg(not(computer))]
pub fn pick_program(_: &str, _: &str) -> Option<String> {
    None
}

#[cfg(not(computer))]
pub fn save_file(_: &str, _: &FileKind, _: &str) -> Option<String> {
    None
}

// ------------------------------------------------- dialogs that answer later

#[cfg(computer)]
static PICKED: std::sync::Mutex<Vec<(&'static str, String)>> = std::sync::Mutex::new(Vec::new());

/// Asks for an existing file; the answer comes from `picked(key)`.
#[cfg_attr(not(computer), allow(unused_variables))]
pub fn ask_file(key: &'static str, title: &str, kind: &FileKind, current: &str) {
    #[cfg(target_os = "android")]
    crate::android::ask_file(key);
    #[cfg(target_arch = "wasm32")]
    crate::web::ask_file(key, kind.extensions);
    #[cfg(computer)]
    if let Some(path) = pick_file(title, kind, current) {
        PICKED.lock().unwrap_or_else(|e| e.into_inner()).push((key, path));
    }
}

/// The file chosen for `key`, once. On a phone it's a copy the app can read.
pub fn picked(key: &str) -> Option<Result<String, String>> {
    #[cfg(target_os = "android")]
    return crate::android::picked(key);
    // a browser gives the contents, not a path: `read_text` has them
    #[cfg(target_arch = "wasm32")]
    return crate::web::chosen(key).map(|f| {
        f.map(|(name, text)| {
            READ.with_borrow_mut(|r| *r = Some((name.clone(), text)));
            name
        })
    });
    #[cfg(computer)]
    {
        let mut all = PICKED.lock().unwrap_or_else(|e| e.into_inner());
        let n = all.iter().position(|(k, _)| *k == key)?;
        Some(Ok(all.remove(n).1))
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// The last file they chose: (name, contents).
    static READ: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) };
}

/// The text in a file they chose.
pub fn read_text(path: &str) -> Result<String, String> {
    #[cfg(target_arch = "wasm32")]
    return READ.with_borrow(|r| r.as_ref().filter(|(name, _)| name == path).map(|(_, text)| text.clone())).ok_or("choose a file first".into());
    #[cfg(not(target_arch = "wasm32"))]
    std::fs::read_to_string(path).map_err(|e| format!("could not read the file: {e}"))
}

/// Gives them a file with `text` in it, without asking for a path: a phone lets
/// them choose where, a browser downloads it.
pub fn give(name: &str, text: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    return crate::web::download(name, text);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = outgoing(name);
        std::fs::write(&path, text).map_err(|e| format!("could not save: {e}"))?;
        hand_over(&path, "application/json");
        Ok(())
    }
}

/// A place for a file on its way out of the app.
#[cfg_attr(computer, allow(dead_code))]
pub fn outgoing(name: &str) -> std::path::PathBuf {
    let dir = crate::platform::config_dir().unwrap_or_else(std::env::temp_dir).join("outgoing");
    // only the last one is kept
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir.join(name)
}

/// Lets them choose where a file the app wrote goes. On a computer it's
/// already where they said.
#[cfg_attr(not(target_os = "android"), allow(unused_variables))]
pub fn hand_over(path: &Path, mime: &str) {
    #[cfg(target_os = "android")]
    crate::android::save_out(&path.to_string_lossy(), mime);
}

/// How the last `hand_over` went, once.
pub fn handed_over() -> Option<String> {
    #[cfg(target_os = "android")]
    return crate::android::saved();
    #[cfg(not(target_os = "android"))]
    None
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
