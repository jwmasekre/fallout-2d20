//! What differs between a computer and a phone (7.0.0).

use std::path::PathBuf;
use std::sync::OnceLock;

/// Shows a computer what the phone version looks like: `--phone`.
#[cfg(not(target_os = "android"))]
pub const PHONE_FLAG: &str = "--phone";

/// The phone version: the player's side, one column, bigger things to tap.
pub fn phone() -> bool {
    static PHONE: OnceLock<bool> = OnceLock::new();
    *PHONE.get_or_init(|| {
        #[cfg(target_os = "android")]
        return true;
        #[cfg(not(target_os = "android"))]
        return std::env::args().skip(1).any(|a| a == PHONE_FLAG);
    })
}

/// Where the settings are kept.
pub fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return crate::android::files_dir();
    #[cfg(not(target_os = "android"))]
    return dirs::config_dir().map(|d| d.join("fallout_2d20"));
}

/// Where exported characters go unless they choose otherwise.
pub fn documents_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    let dir = crate::android::files_dir();
    #[cfg(not(target_os = "android"))]
    let dir = dirs::document_dir().or_else(dirs::home_dir);
    dir.unwrap_or_else(|| PathBuf::from("."))
}
