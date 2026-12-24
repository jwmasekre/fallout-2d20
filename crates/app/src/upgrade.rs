//! Replaces the program with another version of itself (8.0.4, Windows): the
//! update zip from GitHub, checked, over the program's own files. The
//! database isn't one of them. A running program can't be overwritten, but it
//! can be renamed: the old files become `.old`, and go at the next start.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fallout_net::updates::{fetch, release};

/// The program in the zip.
const PROGRAM: &str = "fallout_2d20.exe";
/// What else in it is ours. Anything other than these stays in the zip.
const BESIDE: [&str; 3] = ["fallout_campaign.exe", "readme.txt", "LICENSE"];
const ZIP: &str = "-windows-update.zip";
/// Bigger than any of the files will be.
const LIMIT: u64 = 400 * 1024 * 1024;

static RESTART: OnceLock<PathBuf> = OnceLock::new();

/// Downloads a version and puts it in this one's place; where it is.
pub async fn upgrade(version: &str, progress: impl Fn(String)) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    progress("looking on GitHub...".into());
    let r = release(Some(version)).await?;
    if !r.newer_than(fallout_net::app_version()) {
        return Err("that isn't a newer version than this one".into());
    }
    let zip = fetch(&r, ZIP, |part| progress(format!("downloading... {part}%"))).await?;
    progress("putting it in place...".into());
    install(&zip, &exe)?;
    Ok(exe)
}

fn with(path: &Path, end: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(end);
    path.with_file_name(name)
}

/// The files of the zip, and where each goes.
fn unpack(zip: &[u8], exe: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let bad = |e: zip::result::ZipError| format!("the download can't be read: {e}");
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).map_err(bad)?;
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(bad)?;
        let name = file.name().to_string();
        let to = if name == PROGRAM {
            exe.to_path_buf()
        } else if BESIDE.contains(&name.as_str()) {
            exe.with_file_name(&name)
        } else {
            continue;
        };
        let mut bytes = Vec::new();
        file.take(LIMIT).read_to_end(&mut bytes).map_err(|e| format!("the download can't be read: {e}"))?;
        files.push((to, bytes));
    }
    match files.iter().find(|(to, _)| to == exe) {
        Some((_, bytes)) if bytes.starts_with(b"MZ") => Ok(files),
        _ => Err("there's no program in the download".into()),
    }
}

/// All of the files, or none.
fn install(zip: &[u8], exe: &Path) -> Result<(), String> {
    let files = unpack(zip, exe)?;
    let failed = |to: &Path, e: std::io::Error| {
        let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
        format!("can't replace {name}: {e}. Nothing has changed. Is another fallout_2d20 or the campaign builder open?")
    };
    // everything is on the disk before anything is replaced
    for (to, bytes) in &files {
        let written = std::fs::File::create(with(to, ".new")).and_then(|mut f| {
            std::io::Write::write_all(&mut f, bytes)?;
            f.sync_all()
        });
        if let Err(e) = written {
            files.iter().for_each(|(to, _)| drop(std::fs::remove_file(with(to, ".new"))));
            return Err(failed(to, e));
        }
    }
    let mut done: Vec<(&Path, bool)> = Vec::new();
    for (to, _) in &files {
        let had = to.exists();
        let swapped = if had { std::fs::rename(to, with(to, ".old")) } else { Ok(()) }.and_then(|_| {
            std::fs::rename(with(to, ".new"), to).inspect_err(|_| {
                if had {
                    let _ = std::fs::rename(with(to, ".old"), to);
                }
            })
        });
        if let Err(e) = swapped {
            for (to, had) in done.into_iter().rev() {
                let _ = std::fs::remove_file(to);
                if had {
                    let _ = std::fs::rename(with(to, ".old"), to);
                }
            }
            files.iter().for_each(|(to, _)| drop(std::fs::remove_file(with(to, ".new"))));
            return Err(failed(to, e));
        }
        done.push((to, had));
    }
    Ok(())
}

/// Start this once the window is closed: by then everything is saved, and the
/// database is free for the new version.
pub fn restart_later(exe: PathBuf) {
    let _ = RESTART.set(exe);
}

pub fn restart_now() {
    if let Some(exe) = RESTART.get() {
        if let Err(e) = std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn() {
            eprintln!("fallout_2d20: can't start the new version: {e}");
        }
    }
}

/// Removes what an upgrade left. The old program may still be closing.
pub fn tidy() {
    let Ok(exe) = std::env::current_exe() else { return };
    let left: Vec<PathBuf> = std::iter::once(exe.clone())
        .chain(BESIDE.iter().map(|n| exe.with_file_name(n)))
        .map(|p| with(&p, ".old"))
        .filter(|p| p.exists())
        .collect();
    if left.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..20 {
            left.iter().for_each(|p| drop(std::fs::remove_file(p)));
            if !left.iter().any(|p| p.exists()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("fallout_upgrade_{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.0.join(name), text).unwrap();
        }
        fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.0.join(name)).unwrap_or_else(|_| "-".into())
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_the_programs_files_are_replaced() {
        let f = Folder::new("files");
        f.put("renamed by them.exe", "old program");
        f.put("readme.txt", "old");
        f.put("fallout_2d20.db", "characters");
        let zip = zipped(&[
            (PROGRAM, b"MZ new"),
            ("fallout_campaign.exe", b"MZ builder"),
            ("readme.txt", b"new"),
            ("fallout_2d20.db", b"empty"),
            ("../outside.txt", b"x"),
        ]);
        install(&zip, &f.0.join("renamed by them.exe")).unwrap();
        assert_eq!(f.read("renamed by them.exe"), "MZ new");
        assert_eq!(f.read("renamed by them.exe.old"), "old program");
        assert_eq!((f.read("readme.txt"), f.read("fallout_campaign.exe")), ("new".into(), "MZ builder".into()));
        assert_eq!(f.read("fallout_2d20.db"), "characters");
        assert!(!f.0.join(PROGRAM).exists() && !f.0.parent().unwrap().join("outside.txt").exists());
        assert!(!std::fs::read_dir(&f.0).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".new")));
    }

    #[test]
    fn all_or_nothing() {
        let f = Folder::new("nothing");
        f.put(PROGRAM, "old program");
        let exe = f.0.join(PROGRAM);
        assert!(install(b"not a zip", &exe).is_err());
        assert!(install(&zipped(&[("readme.txt", b"new")]), &exe).is_err());
        assert!(install(&zipped(&[(PROGRAM, b"<html>")]), &exe).is_err());
        // the last file can't be put in place
        f.put("readme.txt", "old");
        std::fs::create_dir_all(f.0.join("readme.txt.old").join("in the way")).unwrap();
        assert!(install(&zipped(&[(PROGRAM, b"MZ new"), ("readme.txt", b"new")]), &exe).unwrap_err().contains("readme.txt"));
        assert_eq!((f.read(PROGRAM), f.read("readme.txt")), ("old program".into(), "old".into()));
        assert!(!f.0.join("readme.txt.new").exists() && !f.0.join("fallout_2d20.exe.new").exists());
    }

    /// Run by the next test, from a copy.
    #[test]
    #[ignore]
    fn stays_open_a_while() {
        if std::env::var_os("FALLOUT_STAY").is_some() {
            std::thread::sleep(std::time::Duration::from_secs(4));
        }
    }

    #[test]
    fn a_running_program_can_be_replaced() {
        let f = Folder::new("running");
        let exe = f.0.join(PROGRAM);
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let mut running = std::process::Command::new(&exe)
            .args(["--ignored", "stays_open_a_while"])
            .env("FALLOUT_STAY", "1")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert!(running.try_wait().unwrap().is_none(), "it's open");
        assert!(std::fs::write(&exe, "x").is_err(), "Windows holds on to it");
        install(&zipped(&[(PROGRAM, b"MZ new")]), &exe).unwrap();
        assert_eq!(f.read(PROGRAM), "MZ new");
        assert!(running.try_wait().unwrap().is_none(), "still open");
        running.wait().unwrap();
    }

    /// Downloads a real release from GitHub (17 MB).
    #[test]
    #[ignore]
    fn a_real_release() {
        let f = Folder::new("real");
        f.put(PROGRAM, "old program");
        let rt = tokio::runtime::Runtime::new().unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let zip = rt
            .block_on(async {
                let r = release(Some("8.0.3")).await?;
                assert!(fetch(&r, "-nothing.zip", |_| {}).await.is_err());
                fetch(&r, ZIP, |part| seen.lock().unwrap().push(part)).await
            })
            .unwrap();
        assert_eq!(seen.lock().unwrap().last(), Some(&100));
        install(&zip, &f.0.join(PROGRAM)).unwrap();
        for name in [PROGRAM, "fallout_campaign.exe"] {
            assert!(std::fs::read(f.0.join(name)).unwrap().starts_with(b"MZ"), "{name}");
        }
        assert!(f.0.join("LICENSE").exists() && f.0.join("readme.txt").exists() && !f.0.join("fallout_2d20.db").exists());
    }
}
