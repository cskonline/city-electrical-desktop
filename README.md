# Vistec asztali alkalmazás

Tauri 2 alapú natív alkalmazás. **Nem a weboldalt tölti be**: a felület (belépés, kezdőképernyő a
modulokkal, a beépített Villanytervező) az alkalmazásban van, a szerverrel csak adatot cserél.

- Saját belépés (a mobil appéval azonos fiók és végpont). A bejelentkezés a rendszer kulcstartójában
  marad (macOS Kulcskarika, Windows Hitelesítőadat-kezelő) kijelentkezésig.
- A jogokat és a licencet mindig a szerver adja (`/api/mobile/me`): induláskor és amikor az ablak
  előtérbe kerül. Internet nélkül nem indul.
- A tervek, a mentések, az előnézetek és a Marketplace-könyvtár közvetlenül a szerverrel
  szinkronizálnak – ugyanaz, mint a webes felületen.
- Natív menü (Fájl, Szerkesztés, Nézet, Tervezés, Ablak, Súgó), az exportok a gép Mentés ablakával.

## Felépítés

| Hol | Mi |
| --- | --- |
| `vistec/resources/js/desktop/` | a felület (React): belépés, kezdőképernyő, modulok (`modules/registry.ts`), `planner.html` |
| `vistec/resources/js/apps/modules/villany_tervezo/planner/` | a tervező – ugyanaz a kód, mint a weben |
| `vistec/vite.desktop.config.js` | a felület buildje (`npm run build:desktop`) |
| `src-tauri/src/server.rs` | szervercím, HTTP-kliens, token a kulcstartóban |
| `src-tauri/src/auth.rs` | belépés, kijelentkezés, alkalmazásadatok |
| `src-tauri/src/proxy.rs` | `vapi://` csatorna: a felület kérései tokennel a szerverre (a token nem jut a JS-be) |
| `src-tauri/src/menu.rs` | natív menü (a tervező parancsai) |
| `src-tauri/src/files.rs` | mentés a gép Mentés ablakával |

Szerveroldal: `GET /api/villany-tervezo/projects/{id}/boot` (Api\VillanyTervezoBootController) adja a
tervező indulási adatait – ugyanazt, amit a webes oldal (VillanyTervezoPlannerBoot).

### Új modul felvétele

1. A modul felülete a `vistec/resources/js/desktop/modules/<modul>/` alá.
2. Egy bejegyzés a `modules/registry.ts` `MODULES` listájába (cím, ikon, a modul kapujának joga, nézet).
3. A modul API-útvonalai fogadják el a tokent: `auth:sanctum,api`.

## Futtatás

```sh
npm install
npm run dev:local    # helyi szerver: http://vistec.test
npm run dev          # éles szerver: https://csaba-villszer.hu
npm run build        # telepítőcsomag: src-tauri/target/release/bundle/
npm run icons        # az ikon újrarajzolása (tools/draw_icon.swift) és az ikonkészlet
```

A felület buildje a vistec repóból történik (`VISTEC_DIR`, alapból `../../Server/vistec`); a `dev` és a
`build` ezt magától lefuttatja. Fejlesztői buildben a `vapi` kérései a konzolra naplózódnak.

Fejlesztés közben macOS minden újrafordítás után engedélyt kér a kulcskarikához (megváltozik a program
aláírása) – „Engedélyezés mindig”. Az aláírt kiadásnál ez nem jön elő.

## Élesítés

A szerveroldali változásokat (útvonalak, boot végpont, a tervező `boot.js` / `pageHeader.js`, Blade) és
a webes buildet (`public/build`) együtt kell feltölteni, utána `php artisan route:cache`.

## Még nincs kész

- Windows-build és -teszt (Rust + Visual Studio Build Tools + WebView2 kell hozzá; kódaláíró tanúsítvány);
- macOS aláírás és hitelesítés (Developer ID), automatikus frissítés (tauri-plugin-updater);
- Discordos belépés az alkalmazásban (most e-mail + jelszó);
- a bemutató mintaház és a Marketplace-műhely (szerkesztői felület) – ezek a webes felületen maradtak.
