//! Bejelentkezés, kijelentkezés és az alkalmazás adatai (a felület Tauri-parancsai).

use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::server::Server;

const OFFLINE: &str = "Nincs kapcsolat a szerverrel. Ellenőrizd az internetkapcsolatot.";

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "desktop-macos"
    } else if cfg!(target_os = "windows") {
        "desktop-windows"
    } else {
        "desktop-linux"
    }
}

/// A szerver hibaüzenete: a mezőhiba (422), a `message`, különben általános szöveg.
fn error_message(status: StatusCode, body: &Value) -> String {
    body.pointer("/errors/email/0")
        .or_else(|| body.get("message"))
        .and_then(Value::as_str)
        .filter(|m| !m.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("A bejelentkezés nem sikerült ({}).", status.as_u16()))
}

/// Belépés e-mail címmel és jelszóval. Siker esetén a token a kulcstartóba kerül; a válasz a felhasználó
/// adatai (jogok, licenc) és az esetleges figyelmeztetés – a token nélkül.
#[tauri::command]
pub async fn auth_login(server: State<'_, Server>, email: String, password: String) -> Result<Value, String> {
    let url = server.url("/api/mobile/auth/login").ok_or("Érvénytelen szervercím")?;
    let response = server
        .request(Method::POST, url)
        .header("Accept", "application/json")
        .json(&json!({
            "email": email.trim(),
            "password": password,
            "device_name": "City Electrical asztali alkalmazás",
            "platform": platform(),
        }))
        .send()
        .await
        .map_err(|_| OFFLINE.to_string())?;
    let status = response.status();
    let mut body: Value = response.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(error_message(status, &body));
    }
    let token = body
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or("A szerver nem adott belépési tokent.")?
        .to_string();
    server.set_token(Some(token))?;
    if let Some(obj) = body.as_object_mut() {
        obj.remove("access_token");
        obj.remove("token");
    }
    Ok(body)
}

/// Kijelentkezés: a token visszavonása a szerveren (ha elérhető) és törlése a kulcstartóból.
#[tauri::command]
pub async fn auth_logout(server: State<'_, Server>) -> Result<(), String> {
    if let Some(url) = server.url("/api/mobile/logout") {
        let _ = server.request(Method::POST, url).header("Accept", "application/json").send().await;
    }
    server.set_token(None)
}

/// Van-e elmentett bejelentkezés (a felület ettől függően a belépést vagy a kezdőképernyőt mutatja).
#[tauri::command]
pub fn auth_status(server: State<'_, Server>) -> bool {
    server.has_token()
}

/// Az alkalmazás adatai a felületnek.
#[tauri::command]
pub fn app_info(app: AppHandle, server: State<'_, Server>) -> Value {
    json!({
        "origin": server.origin().as_str().trim_end_matches('/'),
        "version": app.package_info().version.to_string(),
        "build": env!("CE_BUILD"),
        "buildSha": env!("CE_BUILD_SHA"),
        "platform": platform(),
    })
}

/// Külső hivatkozás megnyitása a rendszer böngészőjében (csak http/https).
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Csak webcím nyitható meg".into());
    }
    app.opener().open_url(parsed.as_str(), None::<&str>).map_err(|e| e.to_string())
}
