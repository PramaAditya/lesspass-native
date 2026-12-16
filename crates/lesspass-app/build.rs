//! Windows gives the main thread a 1 MiB stack by default, while debug builds of Rune's
//! renderer and text engine use deeper call chains than that during headless rendering.
//! Give the app binary an 8 MiB main stack on Windows (macOS and Linux already default to 8 MiB).

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("gnu") => println!("cargo::rustc-link-arg-bins=-Wl,--stack,8388608"),
        _ => println!("cargo::rustc-link-arg-bins=/STACK:8388608"),
    }
}
