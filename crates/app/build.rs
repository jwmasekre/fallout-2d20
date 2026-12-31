//! The app's icon. Put a square PNG (256x256 or more, transparent background)
//! at `crates/app/assets/icon.png` and build: it becomes the window and
//! taskbar icon and, on Windows, the icon of the exe. An `icon.ico` beside it
//! is used for the exe as it is instead, for hand-made small sizes. Without
//! either the app builds with the default icon. The campaign builder is built
//! with this script too, so the paths start from `crates`.

use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(app_icon)");
    // a computer: not a phone app, and not a browser
    println!("cargo:rustc-check-cfg=cfg(computer)");
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") != "android" && target("CARGO_CFG_TARGET_ARCH") != "wasm32" {
        println!("cargo:rustc-cfg=computer");
    }
    println!("cargo:rerun-if-changed=../app/build.rs");
    println!("cargo:rerun-if-changed=../app/assets");
    let assets = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo")).join("../app/assets");
    wireframes(&assets.join("wireframes"));
    let (png, ico) = (assets.join("icon.png"), assets.join("icon.ico"));
    if png.exists() {
        println!("cargo:rustc-cfg=app_icon");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let made = Path::new(&std::env::var("OUT_DIR").expect("set by cargo")).join("icon.ico");
    let icon = if ico.exists() {
        ico.as_path()
    } else if png.exists() {
        match make_ico(&png, &made) {
            Ok(()) => made.as_path(),
            Err(e) => {
                println!("cargo:warning=assets/icon.png: {e}; the exe keeps the default icon");
                return;
            }
        }
    } else {
        return;
    };
    embed(icon);
}

/// Lists the item drawings for `wireframe.rs`: every
/// `assets/wireframes/<weapons or apparel>/<name>.svg`.
fn wireframes(from: &Path) {
    let mut found = Vec::new();
    for folder in ["weapons", "apparel"] {
        println!("cargo:rerun-if-changed=../app/assets/wireframes/{folder}");
        for file in std::fs::read_dir(from.join(folder)).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "svg") {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                found.push(format!("({:?}, include_str!({:?})),\n", format!("{folder}/{name}"), path.display().to_string()));
            }
        }
    }
    found.sort();
    let out = Path::new(&std::env::var("OUT_DIR").expect("set by cargo")).join("wireframes.rs");
    std::fs::write(out, format!("&[\n{}]", found.concat())).expect("the list of drawings");
}

/// The sizes Windows asks for, scaled down from the PNG.
fn make_ico(png: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let source = image::open(png)?;
    if source.width() != source.height() {
        return Err(format!("it's {}x{}, not square", source.width(), source.height()).into());
    }
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let scaled = source.resize_exact(size, size, image::imageops::FilterType::Lanczos3).into_rgba8();
        frames.push(IcoFrame::as_png(scaled.as_raw(), size, size, image::ExtendedColorType::Rgba8)?);
    }
    IcoEncoder::new(std::fs::File::create(out)?).encode_images(&frames)?;
    Ok(())
}

#[cfg(windows)]
fn embed(icon: &Path) {
    let mut res = winresource::WindowsResource::new();
    res.set_icon(&icon.display().to_string());
    if let Err(e) = res.compile() {
        println!("cargo:warning=the exe's icon was not set: {e}");
    }
}

#[cfg(not(windows))]
fn embed(_: &Path) {
    println!("cargo:warning=the exe's icon is only set when building on Windows");
}
