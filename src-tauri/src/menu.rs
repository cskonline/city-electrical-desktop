//! A natív menüsor.
//!
//! A `cmd:` előtagú menüpontok a webes tervező parancsazonosítóját küldik el (planner/ui/commandBindings.js),
//! az oldal ezt futtatja – ugyanaz történik, mint a szalag gombjára kattintva. Ezek a pontok szándékosan
//! nem kapnak gyorsbillentyűt: a Ctrl/⌘+S, P, Z, K billentyűket maga a tervező kezeli, így nincs dupla futás.
//! A tervezőparancsok csak a tervező oldalán (planner.html) engedélyezettek: a kezdőképernyőn nincs, aki
//! fogadná őket, ott szürkék (lib.rs: az oldalbetöltés kapcsolja őket, `set_planner_commands`).
//! A többi menüpont a keretet vezérli (nagyítás, újratöltés, megnyitás böngészőben).

use std::sync::Mutex;

use tauri::menu::{AboutMetadata, Menu, MenuBuilder, MenuEvent, MenuItemBuilder, MenuItemKind, PredefinedMenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::server::Server;

/// a webes oldal ezt az eseményt figyeli (planner/core/desktop.ts: MENU_EVENT)
pub const MENU_EVENT: &str = "vistec://menu";
const CMD_PREFIX: &str = "cmd:";
pub const MAIN_WINDOW: &str = "main";
/// a „megnyitás böngészőben” menüpont célja: a webes felület kezdőlapja
const WEB_HOME: &str = "/hu/members";
/// a Súgó menüpont azonosítója (a tervezőparancsokkal ellentétben minden oldalon engedélyezett)
const HELP_ACTION: &str = "help";

const ZOOM_STEP: f64 = 0.1;
const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 2.0;

/// az ablak nagyítása (a WebView nem adja vissza, ezért itt tartjuk számon)
#[derive(Default)]
pub struct ZoomState(Mutex<f64>);

/// Tervezőparancs menüpontja: a felirat és a tervező parancsazonosítója. Induláskor tiltott (a kezdőképernyő nyílik meg).
fn command<R: Runtime>(app: &AppHandle<R>, id: &str, label: &str) -> tauri::Result<tauri::menu::MenuItem<R>> {
    MenuItemBuilder::with_id(format!("{CMD_PREFIX}{id}"), label).enabled(false).build(app)
}

/// A tervező oldala-e a cím (a többi oldalon – belépés, kezdőképernyő – a tervezőparancsoknak nincs címzettje).
pub fn is_planner_page(url: &tauri::Url) -> bool {
    url.path().ends_with("/planner.html")
}

/// A tervezőparancsok (`cmd:` menüpontok) engedélyezése / tiltása.
pub fn set_planner_commands<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    let Some(menu) = app.menu() else { return };
    for item in menu.items().unwrap_or_default() {
        let MenuItemKind::Submenu(sub) = item else { continue };
        for child in sub.items().unwrap_or_default() {
            if let MenuItemKind::MenuItem(mi) = child {
                if mi.id().as_ref().starts_with(CMD_PREFIX) {
                    let _ = mi.set_enabled(enabled);
                }
            }
        }
    }
}

/// Keretvezérlő menüpont, opcionális gyorsbillentyűvel.
fn action<R: Runtime>(app: &AppHandle<R>, id: &str, label: &str, accel: Option<&str>) -> tauri::Result<tauri::menu::MenuItem<R>> {
    let mut b = MenuItemBuilder::with_id(id, label);
    if let Some(a) = accel {
        b = b.accelerator(a);
    }
    b.build(app)
}

#[cfg(target_os = "macos")]
fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    SubmenuBuilder::new(app, "City Electrical")
        .item(&about_item(app)?)
        .separator()
        .item(&PredefinedMenuItem::services(app, Some("Szolgáltatások"))?)
        .separator()
        .item(&PredefinedMenuItem::hide(app, Some("City Electrical elrejtése"))?)
        .item(&PredefinedMenuItem::hide_others(app, Some("Többi elrejtése"))?)
        .item(&PredefinedMenuItem::show_all(app, Some("Az összes mutatása"))?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, Some("Kilépés a City Electrical alkalmazásból"))?)
        .build()
}

fn file_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    let mut b = SubmenuBuilder::new(app, "Fájl")
        .item(&command(app, "file.save", "Mentés")?)
        .item(&command(app, "file.history", "Előzmények…")?)
        .separator()
        // a projektfájl (.cet): Ctrl/⌘+O, Ctrl/⌘+Shift+S – a billentyűket a tervező kezeli
        .item(&command(app, "file.cetOpen", "Projekt megnyitása fájlból…")?)
        .item(&command(app, "file.cetSave", "Projekt mentése fájlba")?)
        .item(&command(app, "file.cetSaveAs", "Projekt mentése fájlba másként…")?)
        .separator()
        .item(&command(app, "print.new", "Új nyomtatási lap")?)
        .item(&command(app, "print.export", "Nyomtatás / PDF…")?)
        .item(&command(app, "file.bom", "Anyaglista")?)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, Some("Ablak bezárása"))?);
    if cfg!(not(target_os = "macos")) {
        b = b.separator().item(&PredefinedMenuItem::quit(app, Some("Kilépés"))?);
    }
    b.build()
}

/// macOS-en a WebView a szövegmezők másolás/beillesztés/visszavonás billentyűit csak a menün át kapja meg.
/// A billentyű előbb az oldalhoz jut: ha a tervező lekezeli (pl. ⌘Z a rajzon), a menü nem fut le.
#[cfg(target_os = "macos")]
fn edit_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    SubmenuBuilder::new(app, "Szerkesztés")
        .item(&PredefinedMenuItem::undo(app, Some("Visszavonás"))?)
        .item(&PredefinedMenuItem::redo(app, Some("Újra"))?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, Some("Kivágás"))?)
        .item(&PredefinedMenuItem::copy(app, Some("Másolás"))?)
        .item(&PredefinedMenuItem::paste(app, Some("Beillesztés"))?)
        .item(&PredefinedMenuItem::select_all(app, Some("Az összes kijelölése"))?)
        .build()
}

fn view_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    // Windowson a WebView2 maga kezeli a Ctrl+=/−/0 és Ctrl+R billentyűket, ott nem kell gyorsbillentyű
    let mac = |a: &'static str| if cfg!(target_os = "macos") { Some(a) } else { None };
    SubmenuBuilder::new(app, "Nézet")
        .item(&command(app, "view.2d", "2D alaprajz")?)
        .item(&command(app, "view.3d", "3D nézet")?)
        .item(&command(app, "view.home", "Kezdőnézet")?)
        .item(&command(app, "app.mode", "CAD / BIM felület váltása")?)
        .separator()
        .item(&action(app, "zoom-in", "Nagyítás", mac("CmdOrCtrl+="))?)
        .item(&action(app, "zoom-out", "Kicsinyítés", mac("CmdOrCtrl+-"))?)
        .item(&action(app, "zoom-reset", "Eredeti méret", mac("CmdOrCtrl+0"))?)
        .separator()
        .item(&action(app, "reload", "Újratöltés", mac("CmdOrCtrl+R"))?)
        .item(&PredefinedMenuItem::fullscreen(app, Some("Teljes képernyő"))?)
        .build()
}

fn design_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    SubmenuBuilder::new(app, "Tervezés")
        .item(&command(app, "panel.lib", "Könyvtár")?)
        .item(&command(app, "lib.schematic", "Kapcsolási rajz")?)
        .item(&command(app, "view.render", "3D kép készítése")?)
        .separator()
        .item(&command(app, "proj.units", "Mértékegységek…")?)
        .item(&command(app, "proj.elec", "Elektromos beállítások…")?)
        .build()
}

fn window_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    SubmenuBuilder::new(app, "Ablak")
        .item(&PredefinedMenuItem::minimize(app, Some("Kis méret"))?)
        .item(&PredefinedMenuItem::maximize(app, Some("Nagy méret"))?)
        .build()
}

fn about_item<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<PredefinedMenuItem<R>> {
    // macOS a csomag adataiból is kitöltené; Windowson ezekből lesz a névjegyablak
    let info = app.package_info();
    let meta = AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(format!("{} (build {})", info.version, env!("CE_BUILD"))),
        copyright: app.config().bundle.copyright.clone(),
        website: Some("https://csaba-villszer.hu".into()),
        ..Default::default()
    };
    PredefinedMenuItem::about(app, Some("A City Electrical névjegye"), Some(meta))
}

fn help_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    let b = SubmenuBuilder::new(app, "Súgó")
        // minden oldalon él (nem `cmd:` pont): a kezdőképernyő is megnyitja a súgót, internet nélkül is (desktop/lib/help.ts)
        .item(&action(app, HELP_ACTION, "Villanytervező súgó", None)?)
        .item(&action(app, "open-in-browser", "Az oldal megnyitása böngészőben", None)?);
    // macOS-en a névjegy az alkalmazásmenüben van
    #[cfg(not(target_os = "macos"))]
    let b = b.separator().item(&about_item(app)?);
    b.build()
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let mut b = MenuBuilder::new(app);
    #[cfg(target_os = "macos")]
    {
        b = b.item(&app_menu(app)?);
    }
    b = b.item(&file_menu(app)?);
    #[cfg(target_os = "macos")]
    {
        b = b.item(&edit_menu(app)?);
    }
    b.item(&view_menu(app)?)
        .item(&design_menu(app)?)
        .item(&window_menu(app)?)
        .item(&help_menu(app)?)
        .build()
}

fn set_zoom<R: Runtime>(app: &AppHandle<R>, change: impl Fn(f64) -> f64) {
    let Some(win) = app.get_webview_window(MAIN_WINDOW) else { return };
    let state = app.state::<ZoomState>();
    let mut z = state.0.lock().unwrap_or_else(|e| e.into_inner());
    let cur = if *z <= 0.0 { 1.0 } else { *z };
    *z = change(cur).clamp(ZOOM_MIN, ZOOM_MAX);
    let _ = win.set_zoom(*z);
}

pub fn handle<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id = event.id().as_ref();
    if let Some(cmd) = id.strip_prefix(CMD_PREFIX) {
        let _ = app.emit_to(MAIN_WINDOW, MENU_EVENT, cmd);
        return;
    }
    match id {
        // a súgó parancsa: a tervező a helyzethez illő cikket nyitja, a kezdőképernyő a súgó kezdőlapját
        HELP_ACTION => {
            let _ = app.emit_to(MAIN_WINDOW, MENU_EVENT, "help.open");
        }
        "zoom-in" => set_zoom(app, |z| z + ZOOM_STEP),
        "zoom-out" => set_zoom(app, |z| z - ZOOM_STEP),
        "zoom-reset" => set_zoom(app, |_| 1.0),
        "reload" => {
            if let Some(win) = app.get_webview_window(MAIN_WINDOW) {
                let _ = win.eval("location.reload()");
            }
        }
        "open-in-browser" => {
            if let Some(url) = app.state::<Server>().url(WEB_HOME) {
                let _ = app.opener().open_url(url.as_str(), None::<&str>);
            }
        }
        _ => {}
    }
}
