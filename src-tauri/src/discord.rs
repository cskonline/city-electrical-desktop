//! Discordos belépés (RFC 8252, „loopback” visszahívás).
//!
//! 1. Az alkalmazás a belépés idejére egy helyi címet nyit: `http://127.0.0.1:<véletlen port>/callback`.
//! 2. A rendszer böngészőjében megnyitja a szerver Discordos belépését (a mobil appéval azonos végpont,
//!    `desktop_return` + egyszer használatos `desktop_nonce` paraméterrel).
//! 3. A Discord után a szerver erre a helyi címre küldi vissza a tokent (más címre nem hajlandó), a nonce-szal;
//!    az alkalmazás ellenőrzi, a tokent a kulcstartóba teszi, a böngészőben pedig egy „visszatérhetsz” oldal marad.

use std::collections::HashMap;
use std::time::Duration;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::menu::MAIN_WINDOW;
use crate::server::Server;

/// ennyi ideje van a felhasználónak a böngészőben belépni
const TIMEOUT: Duration = Duration::from_secs(300);
const CALLBACK_PATH: &str = "/callback";

/// a szerver hibakódjai (MobileDiscordAuthController) felhasználói szövegként
fn error_text(code: &str) -> String {
    match code {
        "invalid_state" => "A belépési kérés lejárt. Próbáld újra.".into(),
        "missing_code" | "token_exchange_failed" => "A Discord nem engedélyezte a belépést.".into(),
        "discord_identity_failed" => "A Discord-fiók adatai nem kérhetők le.".into(),
        other => format!("A Discordos belépés nem sikerült ({other})."),
    }
}

fn page(title: &str, text: &str) -> String {
    format!(
        "<!doctype html><html lang=\"hu\"><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#f4f6fa;\
         font:15px/1.5 Inter,'Segoe UI',system-ui,sans-serif;color:#18212d}}\
         div{{max-width:420px;padding:28px;background:#fff;border-radius:16px;box-shadow:0 12px 36px rgba(30,58,110,.16);text-align:center}}\
         h1{{font-size:20px;margin:0 0 8px}}p{{margin:0;color:#5b6675}}</style></head>\
         <body><div><h1>{title}</h1><p>{text}</p></div></body></html>"
    )
}

async fn respond(stream: &mut TcpStream, status: &str, html: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// A visszahívás fogadása; a nem hozzánk tartozó kéréseket (pl. favicon, idegen nonce) elutasítja és vár tovább.
async fn wait_for_token(listener: &TcpListener, nonce: &str) -> Result<String, String> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 16 * 1024];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        let head = String::from_utf8_lossy(&buf[..n]);
        let target = head.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or("");
        let Ok(url) = url::Url::parse(&format!("http://127.0.0.1{target}")) else {
            respond(&mut stream, "400 Bad Request", &page("Hibás kérés", "")).await;
            continue;
        };
        if url.path() != CALLBACK_PATH {
            respond(&mut stream, "404 Not Found", &page("Nem található", "")).await;
            continue;
        }
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        if params.get("nonce").map(String::as_str) != Some(nonce) {
            respond(&mut stream, "400 Bad Request", &page("Ismeretlen belépési kérés", "Indítsd újra a belépést az alkalmazásból.")).await;
            continue;
        }
        if let Some(code) = params.get("error") {
            let text = error_text(code);
            respond(&mut stream, "200 OK", &page("A belépés nem sikerült", &format!("{text} Térj vissza a City Electrical alkalmazásba."))).await;
            return Err(text);
        }
        return match params.get("access_token").filter(|t| !t.is_empty()) {
            Some(token) => {
                respond(&mut stream, "200 OK", &page("Sikeres belépés", "Visszatérhetsz a City Electrical alkalmazásba, ezt a lapot bezárhatod.")).await;
                Ok(token.clone())
            }
            None => {
                respond(&mut stream, "200 OK", &page("A belépés nem sikerült", "A szerver nem adott belépési tokent.")).await;
                Err("A szerver nem adott belépési tokent.".into())
            }
        };
    }
}

/// Belépés Discorddal: a böngészőben folytatódik, siker esetén a token a kulcstartóba kerül, az ablak előre jön.
#[tauri::command]
pub async fn auth_discord_login(app: AppHandle, server: State<'_, Server>) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| format!("A belépéshez szükséges helyi cím nem nyitható meg: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let nonce = uuid::Uuid::new_v4().simple().to_string();

    let mut start = server.url("/api/mobile/auth/discord/redirect").ok_or("Érvénytelen szervercím")?;
    start
        .query_pairs_mut()
        .append_pair("desktop_return", &format!("http://127.0.0.1:{port}{CALLBACK_PATH}"))
        .append_pair("desktop_nonce", &nonce);
    app.opener().open_url(start.as_str(), None::<&str>).map_err(|e| e.to_string())?;

    let token = tokio::time::timeout(TIMEOUT, wait_for_token(&listener, &nonce))
        .await
        .map_err(|_| "A Discordos belépés ideje lejárt. Próbáld újra.".to_string())??;
    server.set_token(Some(token))?;
    if let Some(win) = app.get_webview_window(MAIN_WINDOW) {
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
    Ok(())
}
