use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=capabilities/default.json");
    println!("cargo:rerun-if-changed=linux/Scoreko.desktop.hbs");
    println!("cargo:rerun-if-changed=windows/Scoreko.exe.manifest");
    println!("cargo:rerun-if-changed=../static/icons/icon.png");
    println!("cargo:rerun-if-changed=../static/icons/16x16.png");
    println!("cargo:rerun-if-changed=../static/icons/24x24.png");
    println!("cargo:rerun-if-changed=../static/icons/32x32.png");
    println!("cargo:rerun-if-changed=../static/icons/48x48.png");
    println!("cargo:rerun-if-changed=../static/icons/64x64.png");
    println!("cargo:rerun-if-changed=../static/icons/128x128.png");
    println!("cargo:rerun-if-changed=../static/icons/256x256.png");
    println!("cargo:rerun-if-changed=../static/icons/512x512.png");
    println!("cargo:rerun-if-changed=../static/icons/icon.ico");
    println!("cargo:rerun-if-changed=../static/icons/icon.icns");

    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let tauri_conf_path = manifest_dir.join("tauri.conf.json");
    if !tauri_conf_path.is_file() {
        panic!(
            "Missing Tauri configuration file at {}",
            tauri_conf_path.display()
        );
    }

    let conf_contents =
        fs::read_to_string(&tauri_conf_path).expect("Failed to read tauri.conf.json");
    if !conf_contents.contains("\"com.scoreko.desktop\"") {
        panic!("tauri.conf.json must define identifier \"com.scoreko.desktop\"");
    }

    let default_cap_path = manifest_dir.join("capabilities").join("default.json");
    if !default_cap_path.is_file() {
        panic!(
            "Missing Tauri capability file at {}",
            default_cap_path.display()
        );
    }

    let win_manifest_path = manifest_dir.join("windows").join("Scoreko.exe.manifest");
    if !win_manifest_path.is_file() {
        panic!(
            "Missing Windows application manifest at {}",
            win_manifest_path.display()
        );
    }

    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows/Scoreko.exe.manifest"));
    let attributes = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
