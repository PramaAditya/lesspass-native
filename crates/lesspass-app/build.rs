//! Build script for LessPass Native.
//!
//! - Windows: embeds the app icon, manifest, and `VS_VERSION_INFO` into the executable so the
//!   taskbar, Alt+Tab, Start menu shortcut, and Apps & features entry show the right identity;
//!   also gives the main thread an 8 MiB stack (Windows defaults to 1 MiB, which debug builds of
//!   Rune's renderer and text engine can overflow during headless rendering).
//! - macOS and Linux already default to an 8 MiB main thread stack.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("gnu") => println!("cargo::rustc-link-arg-bins=-Wl,--stack,8388608"),
            _ => println!("cargo::rustc-link-arg-bins=/STACK:8388608"),
        }
    }
}

fn embed_windows_resources() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set");
    let root = std::path::Path::new(&manifest_dir).join("../..");
    let icon = root.join("assets/icon.ico");
    let manifest = root.join("assets/lesspass-native.manifest");
    let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is set");

    println!("cargo::rerun-if-changed={}", icon.display());
    println!("cargo::rerun-if-changed={}", manifest.display());

    let resources = rune_update::win_install::resources::Resources::new(
        &icon,
        &manifest,
        "lesspass-native.exe",
        &version,
    )
    .names("LessPass Native", "LessPass Native", "Prama Aditya Putra");

    if let Err(err) = rune_update::win_install::resources::embed(&resources) {
        panic!("failed to embed Windows icon/version resources: {err}");
    }
}
