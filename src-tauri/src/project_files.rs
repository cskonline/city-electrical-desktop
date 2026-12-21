//! A tervező saját projektfájljai (.cet) a gépen: mentés, újramentés ugyanoda, megnyitás, legutóbbi fájlok, fájltársítás.
//!
//! A formátumot a felület kezeli (planner/io/projectFile.js); itt csak bájtok mennek oda-vissza. Biztonság: a felület
//! nem kap általános fájlrendszer-hozzáférést. Írni és olvasni csak olyan útvonalat lehet, amelyet a felhasználó maga
//! választott ki (Mentés / Megnyitás ablak), dupla kattintással nyitott meg (fájltársítás), vagy ami a legutóbbi fájlok
//! listáján van – és csak `.cet` / `.json` kiterjesztésűt.
//!
//! Megnyitás kívülről (dupla kattintás a fájlon, „Megnyitás ezzel”): Windowson és Linuxon az indítási paraméter (a már
//! futó példánynál a single-instance plugin adja tovább), macOS-en a `RunEvent::Opened`. A fájl „függő” lesz, és az
//! OPEN_EVENT szól a felületnek, amely a `project_file_pending` paranccsal veszi át (így nem nyílik meg kétszer), és
//! indulás után is megnézi, vár-e fájl.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use percent_encoding::percent_decode_str;
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

/// a felület ezt figyeli (planner/core/desktop.ts: OPEN_FILE_EVENT)
pub const OPEN_EVENT: &str = "vistec://open-file";
const NAME_HEADER: &str = "x-file-name";
const PATH_HEADER: &str = "x-file-path";
const RECENT_FILE: &str = "recent-project-files.json";
const RECENT_MAX: usize = 10;
const FILTER_NAME: &str = "City Electrical projekt";

#[derive(Default)]
pub struct ProjectFiles {
    /// ebben a futásban a felhasználó által kiválasztott / megnyitott fájlok
    known: Mutex<HashSet<PathBuf>>,
    /// kívülről megnyitott, a felület által még át nem vett fájl
    pending: Mutex<Option<PathBuf>>,
}

#[derive(Serialize)]
pub struct RecentFile {
    path: String,
    name: String,
    exists: bool,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn allowed_ext(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("cet") | Some("json"))
}

fn is_cet(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("cet"))
}

fn header(request: &Request<'_>, name: &str) -> Option<String> {
    let v = request.headers().get(name)?.to_str().ok()?;
    let s = percent_decode_str(v).decode_utf8_lossy().trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// a javasolt fájlnév útvonal-elválasztók nélkül, .cet végződéssel
fn suggested_name(request: &Request<'_>) -> String {
    clean_name(&header(request, NAME_HEADER).unwrap_or_default())
}

fn clean_name(raw: &str) -> String {
    let clean: String = raw.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '\0') { '_' } else { c }).collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    let base = if clean.is_empty() { "projekt.cet".to_string() } else { clean };
    if is_cet(Path::new(&base)) { base } else { format!("{base}.cet") }
}

/* ---------- legutóbbi fájlok (az alkalmazás beállításmappájában) ---------- */

fn recent_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(RECENT_FILE))
}

fn recent_load<R: Runtime>(app: &AppHandle<R>) -> Vec<PathBuf> {
    let Some(p) = recent_path(app) else { return vec![] };
    let list: Vec<String> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    list.into_iter().map(PathBuf::from).filter(|p| p.is_absolute() && allowed_ext(p)).take(RECENT_MAX).collect()
}

fn recent_store<R: Runtime>(app: &AppHandle<R>, list: &[PathBuf]) {
    let Some(p) = recent_path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let v: Vec<String> = list.iter().map(|p| p.display().to_string()).collect();
    if let Ok(json) = serde_json::to_vec_pretty(&v) {
        let _ = std::fs::write(p, json);
    }
}

/// a fájl a lista elejére (csak .cet: a régi JSON-mentés nem „projektfájl”)
fn recent_push<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    if !is_cet(path) {
        return;
    }
    let mut list = recent_load(app);
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(RECENT_MAX);
    recent_store(app, &list);
}

/// írható / olvasható-e a felület számára az útvonal
fn permitted<R: Runtime>(app: &AppHandle<R>, files: &ProjectFiles, path: &Path) -> bool {
    path.is_absolute() && allowed_ext(path) && (lock(&files.known).contains(path) || recent_load(app).iter().any(|p| p == path))
}

/// kiírás: előbb ideiglenes fájlba, aztán átnevezés – megszakadt mentésnél a korábbi fájl ép marad
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("cet.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("A fájl nem írható ({}): {e}", path.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("A fájl nem írható ({}): {e}", path.display())
    })
}

/* ---------- parancsok ---------- */

/// Mentés .cet fájlba. Az `x-file-path` fejléc egy korábban már használt fájl: oda menti ablak nélkül (újramentés);
/// ha nincs (vagy nem engedélyezett), a Mentés ablak nyílik. Mégse: `None`; siker: a fájl útvonala.
#[tauri::command]
pub async fn project_file_save(app: AppHandle, files: State<'_, ProjectFiles>, request: Request<'_>) -> Result<Option<String>, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Hiányzik a fájl tartalma".into());
    };
    let direct = header(&request, PATH_HEADER).map(PathBuf::from).filter(|p| is_cet(p) && permitted(&app, &files, p));
    let path = match direct {
        Some(p) => p,
        None => {
            let name = suggested_name(&request);
            let Some(target) = app.dialog().file().set_file_name(&name).add_filter(FILTER_NAME, &["cet"]).blocking_save_file() else {
                return Ok(None);
            };
            let mut p = target.into_path().map_err(|e| e.to_string())?;
            if !is_cet(&p) {
                p.set_extension("cet");
            }
            p
        }
    };
    write_atomic(&path, bytes)?;
    lock(&files.known).insert(path.clone());
    recent_push(&app, &path);
    Ok(Some(path.display().to_string()))
}

/// Mentés ablak írás nélkül: a kiválasztott hely. A felület előbb megnézi, mi van ott (egy régebbi terv ne írjon felül újabbat),
/// és utána ment oda a `project_file_save` paranccsal. Mégse: `None`.
#[tauri::command]
pub async fn project_file_target(app: AppHandle, files: State<'_, ProjectFiles>, name: String) -> Result<Option<String>, String> {
    let Some(target) = app.dialog().file().set_file_name(clean_name(&name)).add_filter(FILTER_NAME, &["cet"]).blocking_save_file() else {
        return Ok(None);
    };
    let mut path = target.into_path().map_err(|e| e.to_string())?;
    if !is_cet(&path) {
        path.set_extension("cet");
    }
    lock(&files.known).insert(path.clone());
    Ok(Some(path.display().to_string()))
}

/// Megnyitás ablak (.cet, régi .json). Mégse: `None`.
#[tauri::command]
pub async fn project_file_pick(app: AppHandle, files: State<'_, ProjectFiles>) -> Result<Option<String>, String> {
    let Some(f) = app.dialog().file().add_filter(FILTER_NAME, &["cet", "json"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = f.into_path().map_err(|e| e.to_string())?;
    if !allowed_ext(&path) {
        return Err("Csak .cet projektfájl vagy régi JSON-mentés nyitható meg.".into());
    }
    lock(&files.known).insert(path.clone());
    Ok(Some(path.display().to_string()))
}

/// Egy kiválasztott / legutóbbi fájl tartalma (nyers bájtok).
#[tauri::command]
pub async fn project_file_read(app: AppHandle, files: State<'_, ProjectFiles>, path: String) -> Result<Response, String> {
    let path = PathBuf::from(path);
    if !permitted(&app, &files, &path) {
        return Err("Ez a fájl nem nyitható meg innen – válaszd ki a Megnyitás ablakban.".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("A fájl nem olvasható ({}): {e}", path.display()))?;
    lock(&files.known).insert(path.clone());
    recent_push(&app, &path);
    Ok(Response::new(bytes))
}

/// A legutóbbi projektfájlok (a legfrissebb elöl); a már nem létezők is (exists: false), hogy látszódjon, mi tűnt el.
#[tauri::command]
pub fn project_file_recent(app: AppHandle) -> Vec<RecentFile> {
    recent_load(&app)
        .into_iter()
        .map(|p| RecentFile {
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            exists: p.is_file(),
            path: p.display().to_string(),
        })
        .collect()
}

/// Egy fájl levétele a legutóbbiak listájáról (a fájl maga megmarad).
#[tauri::command]
pub fn project_file_forget(app: AppHandle, path: String) {
    let mut list = recent_load(&app);
    list.retain(|p| p != Path::new(&path));
    recent_store(&app, &list);
}

/// A kívülről (dupla kattintással) megnyitott, még át nem vett fájl; egyszer adja vissza.
#[tauri::command]
pub fn project_file_pending(files: State<'_, ProjectFiles>) -> Option<String> {
    lock(&files.pending).take().map(|p| p.display().to_string())
}

/* ---------- megnyitás kívülről ---------- */

/// az indítási paraméterek közül az első .cet fájl
pub fn from_args<I: IntoIterator<Item = String>>(args: I, cwd: Option<&Path>) -> Option<PathBuf> {
    args.into_iter().skip(1).map(PathBuf::from).find(|p| is_cet(p)).map(|p| match (p.is_absolute(), cwd) {
        (false, Some(dir)) => dir.join(p),
        _ => p,
    })
}

/// A kívülről kapott fájl átadása a felületnek: függőnek jelöli, és szól a főablaknak.
pub fn open_external<R: Runtime>(app: &AppHandle<R>, path: PathBuf) {
    if !path.is_file() || !is_cet(&path) {
        return;
    }
    let files = app.state::<ProjectFiles>();
    lock(&files.known).insert(path.clone());
    *lock(&files.pending) = Some(path);
    let _ = app.emit_to(crate::menu::MAIN_WINDOW, OPEN_EVENT, ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kiterjesztes() {
        assert!(is_cet(Path::new("C:/a/Terv.CET")));
        assert!(!is_cet(Path::new("C:/a/terv.json")));
        assert!(allowed_ext(Path::new("/a/terv.json")) && allowed_ext(Path::new("/a/terv.cet")));
        assert!(!allowed_ext(Path::new("/a/terv.exe")) && !allowed_ext(Path::new("/a/terv")));
    }

    #[test]
    fn inditasi_parameter() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let cwd = std::env::temp_dir();
        // az első elem a program maga: azt nem nézi
        assert_eq!(from_args(args(&["app.cet"]), None), None);
        assert_eq!(from_args(args(&["app.exe", "--flag", "terv.cet"]), Some(&cwd)), Some(cwd.join("terv.cet")));
        let abs = cwd.join("x").join("terv.cet");
        assert_eq!(from_args(args(&["app.exe", abs.to_str().unwrap()]), Some(Path::new("/mas"))), Some(abs));
        assert_eq!(from_args(args(&["app.exe", "terv.json"]), Some(&cwd)), None);
    }

    #[test]
    fn atomi_iras() {
        let dir = std::env::temp_dir().join(format!("ce-cet-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("terv.cet");
        write_atomic(&p, b"elso").unwrap();
        write_atomic(&p, b"masodik").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"masodik");
        assert!(!p.with_extension("cet.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
