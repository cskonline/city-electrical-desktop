//! A szerver (csaba-villszer.hu) elérése: cím, HTTP-kliens és a bejelentkezési token.
//!
//! A token (a mobil appéval azonos Passport-token, /api/mobile/auth/login) a rendszer kulcstartójában van
//! (macOS Kulcskarika, Windows Hitelesítőadat-kezelő), szerverenként külön – így a bejelentkezés kijelentkezésig
//! megmarad. A webes felület (JavaScript) a tokent sosem látja: minden kérés a proxy.rs-en át, itt kapja meg.

use std::sync::RwLock;

use keyring::Entry;
use reqwest::{Client, Method, RequestBuilder};
use url::Url;

const KEYRING_SERVICE: &str = "hu.csabavillszer.cityelectrical.desktop";
const DEFAULT_ORIGIN: &str = "https://csaba-villszer.hu";

pub struct Server {
    origin: Url,
    http: Client,
    token: RwLock<Option<String>>,
}

impl Server {
    /// A szerver címe: `VISTEC_URL` (fejlesztéshez, pl. http://vistec.test), különben az éles szerver.
    pub fn from_env() -> Self {
        let origin = std::env::var("VISTEC_URL")
            .ok()
            .and_then(|s| Url::parse(s.trim()).ok())
            .filter(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
            .map(|u| Url::parse(&u.origin().ascii_serialization()).expect("érvényes szervercím"))
            .unwrap_or_else(|| Url::parse(DEFAULT_ORIGIN).expect("érvényes alapértelmezett szervercím"));
        let http = Client::builder()
            .user_agent(concat!("CityElectricalDesktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("a HTTP-kliens nem hozható létre");
        let token = Self::entry(&origin).and_then(|e| e.get_password().ok());

        Self { origin, http, token: RwLock::new(token) }
    }

    fn entry(origin: &Url) -> Option<Entry> {
        Entry::new(KEYRING_SERVICE, origin.host_str()?).ok()
    }

    pub fn origin(&self) -> &Url {
        &self.origin
    }

    pub fn has_token(&self) -> bool {
        self.token.read().map(|t| t.is_some()).unwrap_or(false)
    }

    /// A token mentése (Some) vagy törlése (None) a kulcstartóban is.
    pub fn set_token(&self, token: Option<String>) -> Result<(), String> {
        if let Some(entry) = Self::entry(&self.origin) {
            match &token {
                Some(t) => entry.set_password(t).map_err(|e| format!("A bejelentkezés nem menthető a kulcstartóba: {e}"))?,
                None => {
                    let _ = entry.delete_credential();
                }
            }
        }
        if let Ok(mut lock) = self.token.write() {
            *lock = token;
        }
        Ok(())
    }

    /// A szerver egy címe; csak ugyanarra a szerverre mutathat (a `//masik.hu` alakú utat is kiszűri).
    pub fn url(&self, path_and_query: &str) -> Option<Url> {
        let url = self.origin.join(path_and_query).ok()?;
        (url.origin() == self.origin.origin()).then_some(url)
    }

    /// Kérés a szerverre, a tokennel (ha van).
    pub fn request(&self, method: Method, url: Url) -> RequestBuilder {
        let mut req = self.http.request(method, url).header("X-Requested-With", "XMLHttpRequest");
        if let Some(token) = self.token.read().ok().and_then(|t| t.clone()) {
            req = req.bearer_auth(token);
        }
        req
    }
}
