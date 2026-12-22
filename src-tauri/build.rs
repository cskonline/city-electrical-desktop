use std::{path::PathBuf, process::Command};

/// A build szám: a felületet adó vistec repó commitjainak száma (+ rövid azonosító). Ugyanarról a vistec-állapotról
/// Windowson és macOS-en ugyanaz – így a két csomag összevethető. Felülírható: CE_BUILD=<szám>.
fn build_number() -> (String, String) {
    println!("cargo:rerun-if-env-changed=CE_BUILD");
    println!("cargo:rerun-if-env-changed=VISTEC_DIR");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dirs: Vec<PathBuf> = match std::env::var("VISTEC_DIR") {
        Ok(d) => vec![here.join("..").join(d)],
        Err(_) => vec![here.join("../../../Server/vistec"), here.join("../../vistec")],
    };
    let git = |dir: &PathBuf, args: &[&str]| Command::new("git").arg("-C").arg(dir).args(args).output().ok()
        .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty());
    let found = dirs.iter().find(|d| d.join("vite.desktop.config.js").exists());
    if let Some(d) = found {
        // a commit / merge / pull a logs/HEAD-et írja: ekkor új build szám
        let log = d.join(".git/logs/HEAD");
        if log.exists() { println!("cargo:rerun-if-changed={}", log.display()); }
    }
    let sha = found.and_then(|d| git(d, &["rev-parse", "--short=8", "HEAD"])).unwrap_or_default();
    if let Ok(b) = std::env::var("CE_BUILD") { if !b.trim().is_empty() { return (b.trim().to_string(), sha); } }
    (found.and_then(|d| git(d, &["rev-list", "--count", "HEAD"])).unwrap_or_else(|| "0".into()), sha)
}

fn main() {
    let (build, sha) = build_number();
    println!("cargo:rustc-env=CE_BUILD={build}");
    println!("cargo:rustc-env=CE_BUILD_SHA={sha}");
    // A saját parancsokhoz jogosultság generálódik (allow-<parancs>); a capabilities/default.json adja meg őket
    // a beépített felületnek. Fájlrendszer-hozzáférést a felület nem kap, csak a Mentés ablakon át ír.
    const COMMANDS: &[&str] = &["save_file", "project_file_save", "project_file_target", "project_file_pick", "project_file_read", "project_file_recent", "project_file_forget", "project_file_pending", "auth_login", "auth_discord_login", "auth_logout", "auth_status", "app_info", "open_external", "update_check", "update_install", "open_help_window"];
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)))
        .expect("a Tauri build-lépés nem sikerült");
}
