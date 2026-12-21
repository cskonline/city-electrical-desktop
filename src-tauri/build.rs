fn main() {
    // A saját parancsokhoz jogosultság generálódik (allow-<parancs>); a capabilities/default.json adja meg őket
    // a beépített felületnek. Fájlrendszer-hozzáférést a felület nem kap, csak a Mentés ablakon át ír.
    const COMMANDS: &[&str] = &["save_file", "project_file_save", "project_file_target", "project_file_pick", "project_file_read", "project_file_recent", "project_file_forget", "project_file_pending", "auth_login", "auth_discord_login", "auth_logout", "auth_status", "app_info", "open_external", "update_check", "update_install", "open_help_window"];
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)))
        .expect("a Tauri build-lépés nem sikerült");
}
