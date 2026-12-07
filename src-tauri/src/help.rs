//! A súgó saját ablaka (help.html a felületből): a főablaktól független rendszerablak, így máshová húzható
//! (pl. a második monitorra), átméretezhető; a helyét és méretét a window-state plugin megjegyzi.
//! A kezdőképernyő és a tervező (F1, „?”, Súgó menü) az `open_help_window` paranccsal nyitja; ha már nyitva van,
//! előtérbe jön, és a kért cikket eseményként kapja meg (desktop/helpWindow.ts).

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const HELP_WINDOW: &str = "help";
/// a nyitott súgóablak ezen kapja a következő cikket (desktop/lib/help.ts: HELP_EVENT)
const HELP_EVENT: &str = "vistec://help";

/// A súgóablak megnyitása vagy előtérbe hozása; `slug`: a megnyitandó cikk (üres = a súgó kezdőlapja).
/// Aszinkron parancs kell: Windowson a szinkron parancsban létrehozott ablak holtpontra fut (a parancs a fő szálon fut).
#[tauri::command]
pub async fn open_help_window(app: AppHandle, slug: Option<String>) -> Result<(), String> {
    let slug = slug.unwrap_or_default();
    if let Some(win) = app.get_webview_window(HELP_WINDOW) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        if !slug.is_empty() {
            let _ = app.emit_to(HELP_WINDOW, HELP_EVENT, slug);
        }
        return Ok(());
    }
    // a kezdő cikk az oldal szkriptjei előtt kerül a window-ra (a cím lekérdezőrésze nélkül, kódolási gond nélkül)
    let init = format!("window.__VT_HELP_SLUG__ = {};", serde_json::to_string(&slug).map_err(|e| e.to_string())?);
    let win = WebviewWindowBuilder::new(&app, HELP_WINDOW, WebviewUrl::App("help.html".into()))
        .title("Súgó – City Electrical")
        .inner_size(1040.0, 780.0)
        .min_inner_size(480.0, 360.0)
        .initialization_script(&init)
        .build()
        .map_err(|e| e.to_string())?;
    // Windowson / Linuxon az alkalmazás menüsora minden ablakra rákerülne: a súgóablaknak nem kell
    #[cfg(not(target_os = "macos"))]
    let _ = win.remove_menu();
    #[cfg(target_os = "macos")]
    let _ = win;
    Ok(())
}

/// A főablak bezárásakor a súgóablak is bezárul (különben az alkalmazás tovább futna egy magányos súgóval).
pub fn close_help_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(HELP_WINDOW) {
        let _ = win.close();
    }
}
