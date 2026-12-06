//! Automatikus frissítés (tauri-plugin-updater).
//!
//! A frissítéseket az éles szerver szolgálja ki (tauri.conf.json → plugins.updater.endpoints:
//! /downloads/city-electrical-desktop/latest.json), a feltöltés: scripts/release.sh. Az alkalmazás csak a saját
//! kulcsunkkal (~/.tauri/city-electrical-desktop.key) aláírt csomagot telepíti; a nyilvános kulcs a tauri.conf.json-ban van.
//! Fejlesztői buildben nem keres frissítést.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

/// Van-e újabb verzió (a felület a kezdőképernyőn jelzi).
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone() }))
}

/// A frissítés letöltése, telepítése és az alkalmazás újraindítása.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| format!("A frissítés nem érhető el: {e}"))? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("A frissítés telepítése nem sikerült: {e}"))?;
    app.restart();
}
