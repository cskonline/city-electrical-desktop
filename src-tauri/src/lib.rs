//! City Electrical asztali alkalmazás.
//!
//! A felület (belépés, kezdőképernyő a modulokkal, beépített Villanytervező) az alkalmazásban van
//! (dist/, a vistec repó `resources/js/desktop` mappájából buildelve), nem a weboldalt tölti be.
//! A szerverrel csak adatot cserél:
//! - server.rs: szervercím, HTTP-kliens, a bejelentkezési token a rendszer kulcstartójában;
//! - auth.rs: belépés / kijelentkezés / alkalmazásadatok (Tauri-parancsok);
//! - discord.rs: Discordos belépés a böngészőben (helyi visszahívás);
//! - proxy.rs: `vapi://` – a felület kérései tokennel a szerverre;
//! - menu.rs: natív menü (a tervező parancsai);
//! - files.rs: fájlmentés a gép Mentés ablakával;
//! - help.rs: a súgó saját ablaka (máshová, pl. a második monitorra húzható);
//! - updates.rs: automatikus frissítés (aláírt csomagok az éles szerverről).
//!
//! A szerver alapból az éles szerver; fejlesztéshez: `npm run dev:local` (VISTEC_URL=http://vistec.test).

mod auth;
mod discord;
mod files;
mod help;
mod menu;
mod proxy;
mod server;
mod updates;

use tauri::webview::PageLoadEvent;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // a második indítás a meglévő ablakot hozza előre (az első plugin kell legyen)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window(menu::MAIN_WINDOW) {
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(server::Server::from_env())
        .manage(menu::ZoomState::default())
        .register_asynchronous_uri_scheme_protocol(proxy::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(proxy::forward(app, request).await);
            });
        })
        .invoke_handler(tauri::generate_handler![
            files::save_file,
            auth::auth_login,
            discord::auth_discord_login,
            auth::auth_logout,
            auth::auth_status,
            auth::app_info,
            auth::open_external,
            updates::update_check,
            updates::update_install,
            help::open_help_window,
        ])
        .on_menu_event(menu::handle)
        // a főablakkal együtt a súgóablak is bezárul
        .on_window_event(|win, event| {
            if win.label() == menu::MAIN_WINDOW && matches!(event, WindowEvent::Destroyed) {
                help::close_help_window(win.app_handle());
            }
        })
        .setup(|app| {
            app.set_menu(menu::build(app.handle())?)?;
            WebviewWindowBuilder::new(app, menu::MAIN_WINDOW, WebviewUrl::App("index.html".into()))
                .title("City Electrical")
                .inner_size(1440.0, 900.0)
                .min_inner_size(1024.0, 680.0)
                .center()
                // a tervezőparancsok csak a tervező oldalán élnek: betöltés kezdetén tiltás, a tervező betöltése után engedélyezés
                .on_page_load(|win, payload| {
                    let on = payload.event() == PageLoadEvent::Finished && menu::is_planner_page(payload.url());
                    menu::set_planner_commands(win.app_handle(), on);
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("a City Electrical asztali alkalmazás nem indult el");
}
