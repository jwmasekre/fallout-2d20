//! The player's own sourcebook PDFs (3.2.0): each book's file and page
//! offset are in the settings, `page_refs` says which page an entry is on,
//! and clicking a reference opens the PDF there.
//!
//! Like the hints, what the links need is published in egui's memory each
//! frame, so any page can call `source` or `line`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use eframe::egui;
use fallout_db::PageRefs;
use serde::{Deserialize, Serialize};

use crate::scale::px;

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
    let mut best: BTreeMap<i64, (u64, String)> = BTreeMap::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Some(id) = guess(&entry.file_name().to_string_lossy()) else { continue };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if best.get(&id).is_none_or(|(s, _)| size > *s) {
            best.insert(id, (size, entry.path().to_string_lossy().into_owned()));
        }
    }
    best.into_iter().map(|(id, (_, path))| (id, path)).collect()
}

/// One book in the settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookLink {
    pub path: String,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookSettings {
    /// By `sourcebooks.id`.
    pub links: BTreeMap<i64, BookLink>,
    /// The program to open PDFs with; empty picks one.
    pub viewer: String,
    /// Its arguments, with {page}, {path} and {url}; empty uses what the
    /// program is known to take.
    pub arguments: String,
}

impl BookSettings {
    /// The settings row for a book, with the usual offset the first time.
    pub fn link_mut(&mut self, book: &Book) -> &mut BookLink {
        self.links.entry(book.id).or_insert_with(|| BookLink { path: String::new(), offset: book.offset })
    }

    fn linked(&self, id: i64) -> Option<&BookLink> {
        self.links.get(&id).filter(|l| !l.path.trim().is_empty())
    }
}

// ------------------------------------------------------------ PDF viewers

/// `file:///C:/My%20Books/core.pdf`
fn file_url(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut out = String::from("file://");
    if !path.starts_with('/') {
        out.push('/');
    }
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The arguments that open `pdf` at `page` in this program, when it is one
/// that is known to take a page.
fn arguments(program: &str, pdf: &str, page: i64) -> Option<Vec<String>> {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).to_lowercase();
    let is = |names: &[&str]| names.iter().any(|n| name.starts_with(n));
    let pdf = pdf.to_string();
    if is(&["msedge", "microsoft-edge", "chrome", "google-chrome", "chromium", "brave", "vivaldi", "opera", "launcher", "firefox", "librewolf", "waterfox"]) {
        Some(vec![format!("{}#page={page}", file_url(&pdf))])
    } else if is(&["acro"]) {
        Some(vec!["/A".into(), format!("page={page}"), pdf])
    } else if is(&["pdfxedit", "pdfxcview"]) {
        Some(vec!["/A".into(), format!("page={page}"), pdf])
    } else if is(&["foxit"]) {
        Some(vec![pdf, "/A".into(), format!("page={page}")])
    } else if is(&["sumatrapdf"]) {
        Some(vec!["-reuse-instance".into(), "-page".into(), page.to_string(), pdf])
    } else if is(&["okular"]) {
        Some(vec!["-p".into(), page.to_string(), pdf])
    } else if is(&["evince", "papers", "atril", "xreader"]) {
        Some(vec![format!("--page-index={page}"), pdf])
    } else if is(&["zathura"]) {
        Some(vec!["-P".into(), page.to_string(), pdf])
    } else {
        None
    }
}

/// The player's own arguments: split at spaces outside quotes, then filled
/// in, so a path with spaces stays one argument.
fn custom_arguments(template: &str, pdf: &str, page: i64) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut any) = (false, false);
    for ch in template.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    parts.push(std::mem::take(&mut current));
                }
                any = false;
            }
            c => {
                current.push(c);
                any = true;
            }
        }
    }
    if any {
        parts.push(current);
    }
    parts
        .into_iter()
        .map(|p| p.replace("{page}", &page.to_string()).replace("{url}", &file_url(pdf)).replace("{path}", pdf))
        .collect()
}

/// The program in a registry command line: `"C:\..\msedge.exe" --x %1`.
#[cfg_attr(not(windows), allow(dead_code))]
fn program_of(command: &str) -> Option<String> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        return rest.split('"').next().map(str::to_string).filter(|p| !p.is_empty());
    }
    let end = command.to_lowercase().find(".exe")? + 4;
    Some(command[..end].to_string())
}

/// The value in `reg query`'s output. The value's name can be translated
/// ("(Default)"), its type can't.
#[cfg_attr(not(windows), allow(dead_code))]
fn registry_value(output: &str) -> Option<String> {
    output.lines().find_map(|l| {
        ["REG_EXPAND_SZ", "REG_SZ"].iter().find_map(|t| l.split_once(t).map(|(_, v)| v.trim().to_string()))
    })
}

#[cfg(windows)]
fn registry(key: &str, value: Option<&str>) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["query", key]);
    match value {
        Some(v) => cmd.args(["/v", v]),
        None => cmd.arg("/ve"),
    };
    let out = cmd.creation_flags(CREATE_NO_WINDOW).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let mut text = registry_value(&String::from_utf8_lossy(&out.stdout))?;
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData", "SystemRoot"] {
        if let Ok(v) = std::env::var(var) {
            for form in [format!("%{var}%"), format!("%{}%", var.to_uppercase())] {
                text = text.replace(&form, &v);
            }
        }
    }
    Some(text)
}

/// A program that can open a PDF at a page: the one PDFs open with, if it
/// is known to take a page, otherwise Edge, which every Windows has.
#[cfg(windows)]
fn find_viewer() -> Option<String> {
    let default = registry(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.pdf\UserChoice", Some("ProgId"))
        .and_then(|id| registry(&format!(r"HKCR\{id}\shell\open\command"), None))
        .and_then(|c| program_of(&c))
        .filter(|p| arguments(p, "", 1).is_some() && Path::new(p).exists());
    default.or_else(|| {
        registry(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe", None)
            .map(|p| p.trim_matches('"').to_string())
            .filter(|p| Path::new(p).exists())
    })
}

#[cfg(not(windows))]
fn find_viewer() -> Option<String> {
    let known = ["okular", "evince", "papers", "atril", "xreader", "zathura", "firefox", "google-chrome", "chromium", "microsoft-edge"];
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<_> = std::env::split_paths(&path).collect();
    known.iter().find_map(|k| dirs.iter().map(|d| d.join(k)).find(|p| p.is_file())).map(|p| p.to_string_lossy().into_owned())
}

/// The automatic choice, looked up once.
pub fn automatic_viewer() -> Option<&'static str> {
    static FOUND: OnceLock<Option<String>> = OnceLock::new();
    FOUND.get_or_init(find_viewer).as_deref()
}

/// What to run for this PDF page, and whether it will go to the page.
fn command(settings: &BookSettings, pdf: &str, page: i64, automatic: Option<&str>) -> Option<(String, Vec<String>, bool)> {
    let chosen = settings.viewer.trim();
    let program = if chosen.is_empty() { automatic?.to_string() } else { chosen.to_string() };
    if !chosen.is_empty() && !settings.arguments.trim().is_empty() {
        return Some((program, custom_arguments(&settings.arguments, pdf, page), true));
    }
    match arguments(&program, pdf, page) {
        Some(args) => Some((program, args, true)),
        None => Some((program, vec![pdf.to_string()], false)),
    }
}

/// Open a book at a printed page. `Ok` may carry something to tell the
/// player; `Err` is why it didn't open.
pub fn open(settings: &BookSettings, id: i64, page: i64) -> Result<Option<String>, String> {
    let title = book(id).map(|b| b.title).unwrap_or("this book");
    let Some(link) = settings.linked(id) else {
        return Err(format!("{title} p. {page}: choose its PDF in settings, under \"sourcebook PDFs\", to open it from here"));
    };
    let pdf = link.path.trim();
    if !Path::new(pdf).is_file() {
        return Err(format!("{title}: there is no file at {pdf} (settings, \"sourcebook PDFs\")"));
    }
    let at = (page + link.offset).max(1);
    let (program, args, exact) = match command(settings, pdf, at, automatic_viewer()) {
        Some(c) => c,
        None if cfg!(target_os = "macos") => ("open".to_string(), vec![pdf.to_string()], false),
        None if cfg!(windows) => ("explorer".to_string(), vec![pdf.to_string()], false),
        None => ("xdg-open".to_string(), vec![pdf.to_string()], false),
    };
    let mut child = std::process::Command::new(&program)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start {program}: {e}"))?;
    // collect it when it ends
    std::thread::spawn(move || child.wait());
    Ok((!exact).then(|| format!("{title}: go to page {at} of the PDF (this viewer can't be told a page)")))
}

// ------------------------------------------------------------- in the pages

/// What the links on every page draw on.
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    pub refs: Arc<PageRefs>,
    pub settings: BookSettings,
}

fn shelf_id() -> egui::Id {
    egui::Id::new("book_shelf")
}

fn notice_id() -> egui::Id {
    egui::Id::new("book_notice")
}

pub fn publish(ctx: &egui::Context, refs: &Arc<PageRefs>, settings: &BookSettings) {
    let same = ctx.data(|d| {
        d.get_temp::<Arc<Shelf>>(shelf_id()).is_some_and(|s| Arc::ptr_eq(&s.refs, refs) && s.settings == *settings)
    });
    if !same {
        ctx.data_mut(|d| d.insert_temp(shelf_id(), Arc::new(Shelf { refs: refs.clone(), settings: settings.clone() })));
    }
}

fn shelf(ctx: &egui::Context) -> Option<Arc<Shelf>> {
    ctx.data(|d| d.get_temp(shelf_id()))
}

/// Open it and show what went wrong, if anything did.
pub fn open_from(ctx: &egui::Context, settings: &BookSettings, id: i64, page: i64) {
    let text = match open(settings, id, page) {
        Ok(None) => return,
        Ok(Some(t)) | Err(t) => t,
    };
    let until = ctx.input(|i| i.time) + 8.0;
    ctx.data_mut(|d| d.insert_temp(notice_id(), (text, until)));
    ctx.request_repaint();
}

/// The message from the last click, for a few seconds.
pub fn notice_ui(ctx: &egui::Context) {
    let Some((text, until)) = ctx.data(|d| d.get_temp::<(String, f64)>(notice_id())) else {
        return;
    };
    let left = until - ctx.input(|i| i.time);
    if left <= 0.0 {
        ctx.data_mut(|d| d.remove::<(String, f64)>(notice_id()));
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    let shown = egui::Area::new(notice_id())
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -24.0])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(px(ui, 640.0));
                ui.label(text)
            });
        });
    if shown.response.interact(egui::Sense::CLICK).clicked() {
        ctx.data_mut(|d| d.remove::<(String, f64)>(notice_id()));
    }
}

fn reference(id: i64, page: i64) -> String {
    format!("{} p. {page}", book(id).map(|b| b.title).unwrap_or("sourcebook"))
}

fn page_of(shelf: &Shelf, kind: &str, id: &str) -> Option<(i64, i64)> {
    shelf.refs.get(&(kind.to_string(), id.to_string())).copied()
}

/// "Core Rulebook p. 96" as a link to that page.
pub fn page_link(ui: &mut egui::Ui, id: i64, page: i64) {
    link(ui, id, page, reference(id, page), "open the PDF at this page");
}

/// "map" as a link to a place's map, in the same book.
pub fn map_link(ui: &mut egui::Ui, id: i64, page: i64) {
    link(ui, id, page, "map".into(), "open the PDF at this place's map");
}

fn link(ui: &mut egui::Ui, id: i64, page: i64, text: String, hover: &str) {
    let Some(shelf) = shelf(ui.ctx()) else {
        ui.weak(text);
        return;
    };
    let linked = shelf.settings.linked(id).is_some();
    let label = egui::RichText::new(text).weak();
    let r = ui
        .add(egui::Label::new(if linked { label.underline() } else { label }).selectable(false).sense(egui::Sense::CLICK))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if linked { hover } else { "choose this book's PDF in settings to open it from here" });
    if r.clicked() {
        open_from(ui.ctx(), &shelf.settings, id, page);
    }
}

pub fn known(ctx: &egui::Context, kind: &str, id: &str) -> bool {
    shelf(ctx).is_some_and(|s| page_of(&s, kind, id).is_some())
}

/// The same for an entry (`kind` is its table), or nothing when its page
/// isn't known (custom items).
pub fn line(ui: &mut egui::Ui, kind: &str, id: impl ToString) {
    if let Some((book, page)) = shelf(ui.ctx()).and_then(|s| page_of(&s, kind, &id.to_string())) {
        page_link(ui, book, page);
    }
}

/// For an entry's name in a table: hovering says where it is in the books,
/// clicking opens it.
pub fn source(response: egui::Response, kind: &str, id: impl ToString) -> egui::Response {
    let ctx = response.ctx.clone();
    let Some(shelf) = shelf(&ctx) else {
        return response;
    };
    // clickable but not focusable: Tab still goes from button to button
    let response = response.interact(egui::Sense::CLICK);
    if !response.hovered() && !response.clicked() {
        return response;
    }
    let Some((book, page)) = page_of(&shelf, kind, &id.to_string()) else {
        return response;
    };
    if response.clicked() {
        open_from(&ctx, &shelf.settings, book, page);
    }
    let more = if shelf.settings.linked(book).is_some() { ", click to open the PDF" } else { "" };
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{}{more}", reference(book, page)))
}

// ---------------------------------------------------------------- settings

pub fn settings_ui(ui: &mut egui::Ui, settings: &mut BookSettings) {
    ui.label("choose your own PDFs, and page references in the app open them at that page");
    if ui.button("find them in a folder...").on_hover_text("looks for the books by file name").clicked() {
        let near = settings.links.values().map(|l| l.path.clone()).find(|p| !p.trim().is_empty()).unwrap_or_default();
        if let Some(folder) = crate::files::pick_folder("the folder with your PDFs", &near) {
            let found = find_in(Path::new(&folder));
            let text = if found.is_empty() {
                "no sourcebooks found in that folder: choose them one by one below".to_string()
            } else {
                let names: Vec<&str> = found.iter().filter_map(|(id, _)| book(*id)).map(|b| b.title).collect();
                format!("found {}", names.join(", "))
            };
            for (id, path) in found {
                if let Some(b) = book(id) {
                    settings.link_mut(b).path = path;
                }
            }
            let until = ui.input(|i| i.time) + 8.0;
            ui.ctx().data_mut(|d| d.insert_temp(notice_id(), (text, until)));
        }
    }
    let mut test: Option<i64> = None;
    for b in &BOOKS {
        ui.add_space(px(ui, 4.0));
        ui.label(b.title);
        // (looking at the list doesn't put a book in the settings)
        let mut link = settings.links.get(&b.id).cloned().unwrap_or(BookLink { path: String::new(), offset: b.offset });
        let before = link.clone();
        ui.add(egui::TextEdit::singleline(&mut link.path).id_salt(("book_path", b.id)).hint_text("no PDF").desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            if ui.button("browse...").clicked() {
                if let Some(path) = crate::files::pick_file("choose the PDF", &crate::files::PDF, &link.path) {
                    link.path = path;
                }
            }
            ui.label("page offset");
            ui.add(egui::DragValue::new(&mut link.offset).range(-50..=100)).on_hover_text(
                "the PDF's page number minus the one printed on the page; covers and blank pages at the front make them differ",
            );
            if ui
                .add_enabled(!link.path.trim().is_empty(), egui::Button::new("test p. 20"))
                .on_hover_text("opens at the page with 20 printed on it; if another page comes up, change the offset by the difference")
                .clicked()
            {
                test = Some(b.id);
            }
        });
        if link != before {
            settings.links.insert(b.id, link);
        }
    }
    ui.add_space(px(ui, 6.0));
    ui.label("PDF viewer (empty = automatic)");
    ui.add(egui::TextEdit::singleline(&mut settings.viewer).id_salt("pdf_viewer").desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        if ui.button("browse...").clicked() {
            if let Some(path) = crate::files::pick_program("choose the PDF viewer", &settings.viewer) {
                settings.viewer = path;
            }
        }
        if ui.button("automatic").clicked() {
            settings.viewer.clear();
            settings.arguments.clear();
        }
    });
    if settings.viewer.trim().is_empty() {
        let found = automatic_viewer().unwrap_or("the system's own (it can't be told a page)");
        ui.weak(format!("uses {found}"));
    } else {
        let known = arguments(settings.viewer.trim(), "", 1).is_some();
        ui.label(if known { "arguments (empty = the usual ones for this viewer)" } else { "arguments: this viewer needs them to go to a page" });
        ui.add(
            egui::TextEdit::singleline(&mut settings.arguments)
                .id_salt("pdf_arguments")
                .hint_text("such as: /A page={page} {path}")
                .desired_width(f32::INFINITY),
        )
        .on_hover_text("{page} is the page, {path} the file, {url} the file as an address");
    }
    if let Some(id) = test {
        open_from(ui.ctx(), settings, id, 20);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn viewers_get_the_page_their_own_way() {
        let pdf = r"C:\My Books\Core [2d20] #1.pdf";
        assert_eq!(
            arguments(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", pdf, 98).unwrap(),
            ["file:///C:/My%20Books/Core%20%5B2d20%5D%20%231.pdf#page=98"]
        );
        assert_eq!(arguments("Acrobat.exe", pdf, 98).unwrap(), ["/A", "page=98", pdf]);
        assert_eq!(arguments("AcroRd32.exe", pdf, 98).unwrap(), ["/A", "page=98", pdf]);
        assert_eq!(arguments("SumatraPDF.exe", pdf, 98).unwrap(), ["-reuse-instance", "-page", "98", pdf]);
        assert_eq!(arguments("FoxitPDFReader.exe", pdf, 98).unwrap(), [pdf, "/A", "page=98"]);
        assert_eq!(file_url("/home/me/a.pdf"), "file:///home/me/a.pdf");
        assert!(arguments("notepad.exe", pdf, 98).is_none());
    }

    #[test]
    fn custom_arguments_keep_paths_whole() {
        assert_eq!(custom_arguments("--at {page}  {path}", "C:\\My Books\\a.pdf", 7), ["--at", "7", "C:\\My Books\\a.pdf"]);
        assert_eq!(custom_arguments("\"p {page}\" \"{path}\"", "a b.pdf", 7), ["p 7", "a b.pdf"]);
    }

    #[test]
    fn the_chosen_viewer_comes_before_the_automatic_one() {
        let mut s = BookSettings::default();
        let auto = Some("msedge.exe");
        assert_eq!(command(&s, "a.pdf", 3, auto).unwrap().0, "msedge.exe");
        assert_eq!(command(&s, "a.pdf", 3, None), None);
        s.viewer = "other.exe".into();
        assert_eq!(command(&s, "a.pdf", 3, auto).unwrap(), ("other.exe".into(), vec!["a.pdf".into()], false));
        s.arguments = "-g {page} {path}".into();
        assert_eq!(command(&s, "a.pdf", 3, auto).unwrap(), ("other.exe".into(), vec!["-g".into(), "3".into(), "a.pdf".into()], true));
    }

    #[test]
    fn the_registrys_answers_are_read() {
        let out = "\r\nHKEY_CLASSES_ROOT\\MSEdgePDF\\shell\\open\\command\r\n    (Default)    REG_SZ    \"C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe\" --single-argument %1\r\n\r\n";
        let value = registry_value(out).unwrap();
        assert_eq!(program_of(&value).unwrap(), "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe");
        assert_eq!(registry_value("    ProgId    REG_SZ    MSEdgePDF\r\n").as_deref(), Some("MSEdgePDF"));
        assert_eq!(program_of("C:\\Apps\\Sumatra PDF\\SumatraPDF.exe %1").unwrap(), "C:\\Apps\\Sumatra PDF\\SumatraPDF.exe");
        assert_eq!(registry_value("ERROR: not found"), None);
    }

    #[test]
    fn a_missing_pdf_says_what_to_do() {
        let mut s = BookSettings::default();
        assert!(open(&s, 1, 96).unwrap_err().contains("Core Rulebook p. 96: choose its PDF"));
        s.link_mut(book(1).unwrap()).path = "/no/such.pdf".into();
        assert_eq!(s.links[&1].offset, 2);
        assert!(open(&s, 1, 96).unwrap_err().contains("no file at"));
    }
}
