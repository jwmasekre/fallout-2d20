// a windowed app: no console window behind it in release builds (debug
// builds keep the console for messages)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(computer)]
fn main() -> eframe::Result {
    fallout_app::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    fallout_app::web::start();
}

#[cfg(target_os = "android")]
fn main() {}
