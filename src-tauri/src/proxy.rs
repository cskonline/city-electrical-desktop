//! `vapi://` – a felület kérései a szerver felé.
//!
//! A beépített felület (tervező, projektlista) a szerver címei helyett `vapi://localhost/...` (Windowson
//! `http://vapi.localhost/...`) címre küld minden kérést (API, képek, betűk); itt kapják meg a tokent, és innen
//! mennek tovább a szerverre. Így nincs CORS- és sütiprobléma, és a token a JavaScriptbe sem kerül.
//! Lejárt / visszavont bejelentkezésnél (401) a felület eseményt kap, és a belépéshez lép.
//! Az űrlapokat és fájlokat a felület bájtként küldi (a WebView ezeket a saját sémán nem adná át):
//! resources/js/desktop/lib/api.ts, installBodyBridge.

use http::{header, HeaderValue, Request, Response, StatusCode};
use reqwest::Method;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::menu::MAIN_WINDOW;
use crate::server::Server;

pub const SCHEME: &str = "vapi";
pub const UNAUTHORIZED_EVENT: &str = "vistec://unauthorized";

/// a felületről továbbadott kérésfejlécek
const FORWARD_HEADERS: [&str; 6] = ["content-type", "accept", "accept-language", "x-company-id", "if-none-match", "range"];
/// a szerver válaszából visszaadott fejlécek
const RETURN_HEADERS: [&str; 6] = ["content-type", "content-disposition", "cache-control", "etag", "last-modified", "content-range"];

fn cors(mut res: Response<Vec<u8>>) -> Response<Vec<u8>> {
    let h = res.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("*"));
    h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS"));
    h.insert(header::ACCESS_CONTROL_EXPOSE_HEADERS, HeaderValue::from_static("*"));
    res
}

fn plain(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    let body = serde_json::json!({ "message": message }).to_string().into_bytes();
    cors(
        Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            .expect("érvényes válasz"),
    )
}

/// fejlesztői buildben a kérések naplója (a konzolra)
fn trace(line: impl FnOnce() -> String) {
    if cfg!(debug_assertions) {
        eprintln!("{}", line());
    }
}

pub async fn forward<R: Runtime>(app: AppHandle<R>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    if request.method() == http::Method::OPTIONS {
        return cors(Response::builder().status(StatusCode::NO_CONTENT).body(Vec::new()).expect("érvényes válasz"));
    }
    let server = app.state::<Server>();
    let path = request.uri().path_and_query().map(|p| p.as_str().to_string()).unwrap_or_else(|| "/".into());
    let Some(url) = server.url(&path) else {
        return plain(StatusCode::BAD_REQUEST, "Érvénytelen cím");
    };
    let Ok(method) = Method::from_bytes(request.method().as_str().as_bytes()) else {
        return plain(StatusCode::METHOD_NOT_ALLOWED, "Nem támogatott kérés");
    };
    let method_label = method.to_string();

    let mut req = server.request(method, url);
    for name in FORWARD_HEADERS {
        if let Some(v) = request.headers().get(name) {
            req = req.header(name, v.as_bytes());
        }
    }
    let body = request.into_body();
    trace(|| format!("vapi → {method_label} {path} ({} bájt)", body.len()));
    if !body.is_empty() {
        req = req.body(body);
    }

    let response = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            trace(|| format!("vapi ✕ {method_label} {path}: {e}"));
            return plain(StatusCode::BAD_GATEWAY, "Nincs kapcsolat a szerverrel. Ellenőrizd az internetkapcsolatot.");
        }
    };
    let status = response.status();
    trace(|| format!("vapi ← {} {method_label} {path}", status.as_u16()));
    if status == reqwest::StatusCode::UNAUTHORIZED && server.has_token() {
        let _ = app.emit_to(MAIN_WINDOW, UNAUTHORIZED_EVENT, ());
    }
    let mut out = Response::builder().status(status.as_u16());
    for name in RETURN_HEADERS {
        if let Some(v) = response.headers().get(name) {
            out = out.header(name, v.as_bytes());
        }
    }
    let bytes = match response.bytes().await {
        Ok(b) => b.to_vec(),
        Err(_) => return plain(StatusCode::BAD_GATEWAY, "A szerver válasza megszakadt."),
    };
    cors(out.body(bytes).unwrap_or_else(|_| plain(StatusCode::BAD_GATEWAY, "Hibás szerverválasz")))
}
