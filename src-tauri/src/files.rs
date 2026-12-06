//! Fájlmentés a gép saját Mentés ablakával.
//!
//! A webes oldal (planner/core/desktop.ts) a fájl bájtjait nyers törzsként küldi, a javasolt nevet az
//! `x-file-name` fejlécben (URL-kódolva). A helyet mindig a felhasználó választja ki, így a távoli oldal
//! nem írhat a tudta nélkül sehova.

use std::path::Path;

use percent_encoding::percent_decode_str;
use tauri::ipc::{InvokeBody, Request};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

const NAME_HEADER: &str = "x-file-name";
const FALLBACK_NAME: &str = "export";

/// A javasolt fájlnév: dekódolva, útvonal-elválasztók nélkül.
fn suggested_name(request: &Request<'_>) -> String {
    let raw = request
        .headers()
        .get(NAME_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| percent_decode_str(v).decode_utf8_lossy().into_owned())
        .unwrap_or_default();
    let clean: String = raw
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '\0') { '_' } else { c })
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() { FALLBACK_NAME.to_string() } else { clean }
}

/// Mentés ablak, majd a fájl kiírása. Mégse esetén `None`, siker esetén a mentett fájl útvonala.
#[tauri::command]
pub async fn save_file(app: AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Hiányzik a fájl tartalma".into());
    };
    let name = suggested_name(&request);

    let mut dialog = app.dialog().file().set_file_name(&name);
    if let Some(ext) = Path::new(&name).extension().and_then(|e| e.to_str()) {
        dialog = dialog.add_filter(ext.to_uppercase(), &[ext]);
    }
    let Some(target) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let path = target.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("A fájl nem írható ({}): {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}
