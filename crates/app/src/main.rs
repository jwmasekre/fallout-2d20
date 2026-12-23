// a windowed app: no console window behind it in release builds (debug
// builds keep the console for messages)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result {
    fallout_app::run()
}

#[cfg(target_os = "android")]
fn main() {}
