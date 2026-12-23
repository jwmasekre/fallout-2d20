//! Running on Android (7.0.0): the entry point, and the bridge to
//! `MainActivity.java`, which does what only Java can ask for (the on-screen
//! keyboard, the file pickers, how much of the screen is covered).
//!
//! Java calls the `Java_..` functions from its own threads. They only leave a
//! note here and wake the app; `feed` hands the notes to egui each frame.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use eframe::egui;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::jint;
use jni::{JNIEnv, JavaVM};
use winit::platform::android::activity::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
static INBOX: Mutex<Inbox> = Mutex::new(Inbox { typed: Vec::new(), picked: Vec::new(), saved: None, insets: [0; 4] });

struct Inbox {
    typed: Vec<egui::Event>,
    /// (what it was asked for, the app's own copy or what went wrong)
    picked: Vec<(String, Result<String, String>)>,
    saved: Option<String>,
    /// Covered by the system: left, top, right, bottom, in pixels.
    insets: [i32; 4],
}

fn inbox() -> std::sync::MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(|e| e.into_inner())
}

fn wake() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

// ------------------------------------------------------------------- start

#[no_mangle]
fn android_main(app: AndroidApp) {
    let _ = APP.set(app.clone());
    // Android has no shared folder for SQLite's temporary files
    if let Some(dir) = files_dir() {
        std::env::set_var("SQLITE_TMPDIR", dir);
    }
    std::panic::set_hook(Box::new(|info| {
        let text = format!("{info}\n{}", std::backtrace::Backtrace::force_capture());
        log(&text);
        if let Some(dir) = files_dir() {
            let _ = std::fs::write(dir.join("crash.txt"), &text);
        }
    }));
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let result = eframe::run_native(
        "fallout_2d20",
        options,
        Box::new(|cc| {
            let _ = CTX.set(cc.egui_ctx.clone());
            Ok(Box::new(crate::app::App::new(cc)))
        }),
    );
    if let Err(e) = result {
        log(&format!("the app stopped: {e}"));
    }
    // the window library can't start twice in one process, which is what
    // Android would do if the app were opened again
    std::process::exit(0);
}

/// Writes to logcat (`adb logcat -s fallout_2d20`).
pub fn log(text: &str) {
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    for line in text.lines() {
        if let Ok(line) = std::ffi::CString::new(line) {
            // SAFETY: both are C strings that live through the call
            unsafe { __android_log_write(6, c"fallout_2d20".as_ptr(), line.as_ptr()) };
        }
    }
}

/// The app's private folder: settings and the database.
pub fn files_dir() -> Option<PathBuf> {
    APP.get().and_then(|a| a.internal_data_path())
}

// ------------------------------------------------------------ calling Java

fn call(name: &str, signature: &str, args: impl FnOnce(&mut JNIEnv) -> jni::errors::Result<Vec<jni::objects::JValueOwned<'static>>>) {
    let run = || -> jni::errors::Result<()> {
        let Some(app) = APP.get() else { return Ok(()) };
        // SAFETY: the pointers are the running process' VM and activity; the
        // activity outlives the app's thread, and the object isn't deleted
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let mut env = vm.attach_current_thread_permanently()?;
        // the thread stays attached, so its references are freed by hand
        env.with_local_frame(8, |env| {
            let args = args(env)?;
            let args: Vec<JValue> = args.iter().map(|a| a.borrow()).collect();
            let done = env.call_method(&activity, name, signature, &args);
            if env.exception_check()? {
                env.exception_describe()?;
                env.exception_clear()?;
            }
            done.map(|_| ())
        })
    };
    if let Err(e) = run() {
        log(&format!("{name}: {e}"));
    }
}

fn call_text(name: &str, texts: &[&str]) {
    let signature = format!("({})V", "Ljava/lang/String;".repeat(texts.len()));
    call(name, &signature, |env| {
        texts
            .iter()
            .map(|t| {
                let s = env.new_string(t)?;
                // SAFETY: a local reference of the app's own thread, which
                // stays attached; it's used in the call right after
                Ok(jni::objects::JValueGen::Object(unsafe { JObject::from_raw(s.into_raw()) }))
            })
            .collect()
    });
}

fn call_bool(name: &str, on: bool) {
    call(name, "(Z)V", |_| Ok(vec![jni::objects::JValueGen::Bool(on.into())]));
}

/// Asks for a file; `picked(key)` has the app's copy of it later.
pub fn ask_file(key: &str) {
    call_text("pickFile", &[key]);
}

pub fn picked(key: &str) -> Option<Result<String, String>> {
    let mut inbox = inbox();
    let n = inbox.picked.iter().position(|(k, _)| k == key)?;
    Some(inbox.picked.remove(n).1)
}

/// Offers a file the app wrote to a folder they choose; `saved` says how it
/// went.
pub fn save_out(path: &str, mime: &str) {
    call_text("saveFile", &[path, mime]);
}

pub fn saved() -> Option<String> {
    inbox().saved.take()
}

/// Leaves the app running behind the home screen.
pub fn background() {
    call("background", "()V", |_| Ok(Vec::new()));
}

/// Lets broadcasts through while looking for a game.
pub fn lan(on: bool) {
    call_bool("lan", on);
}

/// Shows the keyboard while a text box has the focus. Call after the pages.
pub fn keyboard(ctx: &egui::Context) {
    static SHOWN: Mutex<bool> = Mutex::new(false);
    let wanted = ctx.output(|o| o.ime.is_some());
    // a tap on the box brings back a keyboard they put away
    let tapped = wanted && ctx.input(|i| i.pointer.any_click());
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if *shown != wanted || tapped {
        *shown = wanted;
        call_bool("keyboard", wanted);
    }
}

// ------------------------------------------------------------ into the app

/// What Java left, and the room it says there is.
pub fn feed(ctx: &egui::Context, raw: &mut egui::RawInput) {
    for event in &mut raw.events {
        // the phone's back button is Escape
        if let egui::Event::Key { key, .. } = event {
            if *key == egui::Key::BrowserBack {
                *key = egui::Key::Escape;
            }
        }
    }
    let mut inbox = inbox();
    raw.events.append(&mut inbox.typed);
    if let Some(screen) = raw.screen_rect.as_mut() {
        let [l, t, r, b] = inbox.insets.map(|n| n.max(0) as f32 / ctx.pixels_per_point());
        screen.min += egui::vec2(l, t);
        screen.max -= egui::vec2(r, b);
    }
}

fn read(env: &mut JNIEnv, text: &JString) -> Option<String> {
    if text.is_null() {
        return None;
    }
    env.get_string(text).ok().map(Into::into)
}

#[no_mangle]
extern "system" fn Java_io_github_jwmasekre_fallout2d20_MainActivity_onTyped(mut env: JNIEnv, _: JClass, text: JString) {
    if let Some(text) = read(&mut env, &text) {
        inbox().typed.push(egui::Event::Text(text));
        wake();
    }
}

#[no_mangle]
extern "system" fn Java_io_github_jwmasekre_fallout2d20_MainActivity_onKey(_: JNIEnv, _: JClass, key: jint) {
    let key = match key {
        1 => egui::Key::Backspace,
        2 => egui::Key::Delete,
        3 => egui::Key::Enter,
        _ => return,
    };
    let mut inbox = inbox();
    for pressed in [true, false] {
        inbox.typed.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
    }
    drop(inbox);
    wake();
}

#[no_mangle]
extern "system" fn Java_io_github_jwmasekre_fallout2d20_MainActivity_onInsets(_: JNIEnv, _: JClass, l: jint, t: jint, r: jint, b: jint) {
    inbox().insets = [l, t, r, b];
    wake();
}

#[no_mangle]
extern "system" fn Java_io_github_jwmasekre_fallout2d20_MainActivity_onPicked(
    mut env: JNIEnv,
    _: JClass,
    key: JString,
    path: JString,
    error: JString,
) {
    let Some(key) = read(&mut env, &key) else { return };
    let result = match read(&mut env, &path) {
        Some(p) => Ok(p),
        None => Err(read(&mut env, &error).unwrap_or_else(|| "could not read the file".into())),
    };
    inbox().picked.push((key, result));
    wake();
}

#[no_mangle]
extern "system" fn Java_io_github_jwmasekre_fallout2d20_MainActivity_onSaved(mut env: JNIEnv, _: JClass, message: JString) {
    inbox().saved = read(&mut env, &message);
    wake();
}
