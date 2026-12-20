use std::{env, path::PathBuf};
#[path = "build/app_icon.rs"]
mod app_icon;
#[path = "build/character.rs"]
mod character;

fn main() {
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    character::write(&output);
    println!("cargo:rerun-if-changed=build/app_icon.rs");
    println!("cargo:rerun-if-changed=art/original/gongxudao-poses.png");
    println!("cargo:rerun-if-env-changed=RC");
    app_icon::write(&output);
    println!("cargo:rerun-if-changed=windows/app.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let manifest =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("windows/app.manifest");
    app_icon::compile(&output);
    // Embed the application's explicit standard-user execution level in
    // EVERY build. Do not leave elevation up to legacy installer detection.
    println!("cargo:rustc-link-arg-bin=gongxudao=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bin=gongxudao=/MANIFESTUAC:NO");
    println!(
        "cargo:rustc-link-arg-bin=gongxudao=/MANIFESTINPUT:{}",
        manifest.display()
    );
}
