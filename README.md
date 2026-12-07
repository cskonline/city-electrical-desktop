# City Electrical asztali alkalmazás

Tauri 2 alapú natív alkalmazás. **Nem a weboldalt tölti be**: a felület (belépés, kezdőképernyő a
modulokkal, a beépített Villanytervező) az alkalmazásban van, a szerverrel csak adatot cserél.

- Saját belépés (a mobil appéval azonos fiók és végpont). A bejelentkezés a rendszer kulcstartójában
  marad (macOS Kulcskarika, Windows Hitelesítőadat-kezelő) kijelentkezésig.
- A jogokat és a licencet mindig a szerver adja (`/api/mobile/me`): induláskor és amikor az ablak
  előtérbe kerül. Internet nélkül nem indul.
- A tervek, a mentések, az előnézetek és a Marketplace-könyvtár közvetlenül a szerverrel
  szinkronizálnak – ugyanaz, mint a webes felületen.
- Natív menü (Fájl, Szerkesztés, Nézet, Tervezés, Ablak, Súgó), az exportok a gép Mentés ablakával.
- Belépés Discorddal (a böngészőben, helyi visszahívással – `discord.rs`) vagy e-mail + jelszóval.
  A superadmin jelszóval nem léphet be (mint a weboldal nyilvános belépőjén), csak Discorddal.
- Automatikus frissítés: az oldalsávban jelzi az új verziót, egy gombbal telepít és újraindul.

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
npm run icons        # az ikonkészlet az icons-src/app_icon.png-ből (a mobilapp ikonja, macOS-rácsra igazítva)
```

A felület buildje a vistec repóból történik (`VISTEC_DIR`, alapból `../../Server/vistec`); a `dev` és a
`build` ezt magától lefuttatja. Fejlesztői buildben a `vapi` kérései a konzolra naplózódnak.

Fejlesztés közben macOS minden újrafordítás után engedélyt kér a kulcskarikához (megváltozik a program
aláírása) – „Engedélyezés mindig”. Az aláírt kiadásnál ez nem jön elő.

### Windows

Kell hozzá: Rust (`winget install Rustlang.Rustup`), Visual Studio 2022 Build Tools a C++ munkaterheléssel
és WebView2 (Windows 11-en gyárilag megvan). A vistec repót a `scripts/web.mjs` keresi (`VISTEC_DIR`, különben
`../../Server/vistec` vagy `../vistec`).

```powershell
npm install
npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'   # próba-build aláírókulcs nélkül
```

Eredmény: `src-tauri/target/release/bundle/nsis/City Electrical_<verzió>_x64-setup.exe`.

A Windows-csomag beállításai a `src-tauri/tauri.windows.conf.json`-ban vannak (csak Windowson érvényes, a
`tauri.conf.json`-ra rakódik rá): magyar NSIS-telepítő (`src-tauri/windows/Hungarian.nsh` – a Tauri saját
szövegei), telepítés a gépre (`C:\Program Files\City Electrical`, a telepítés és a frissítés rendszergazdai jóváhagyást kér), Start menü
és opcionális asztali parancsikon, kiadó/copyright az exe adataiban, a WebView2 telepítése, ha hiányzik, és a
frissítés csendes (`passive`) telepítése. A Windows-alkalmazások a `latest-windows.json`-t figyelik, a macOS-ek
a `latest.json`-t, így a két platform kiadása független.

#### Windowsos kiadás

```powershell
pwsh scripts/release-windows.ps1 0.3.9 "Egy sor arról, mi változott"
```

Ha a verzió újabb a mostaninál, beírja (mint a `release.sh`), és a végén commitol, címkéz, pushol. Ha a mostani
verzió (a Macen már kiadva, `git pull` után), csak a Windows-csomagot készíti el és tölti fel. A `release.sh`
ugyanígy működik, így a két platform verziója mindig egyezhet: amelyik előbb megy ki, az lépteti a verziót, a
másikon `git pull` után ugyanazzal a verzióval csak a saját csomag készül el. A szerverre kerül:
`CityElectrical_<verzió>_x64-setup.exe`, az állandó című `CityElectrical-Setup.exe` és utoljára a
`latest-windows.json`. A legújabb Windows-telepítő mindig:
`https://csaba-villszer.hu/downloads/city-electrical-desktop/CityElectrical-Setup.exe`.

Kell hozzá ugyanaz az aláírókulcs, mint a Macen (`~/.tauri/city-electrical-desktop.key` – másold át), és
ssh-kulcs a szerverhez.

#### Kódaláírás (Azure Artifact Signing)

A kiadó „Sándor Dóra e.v.”; a tanúsítványt az Azure Artifact Signing adja (fiók: `cityelectrical`, resource group
`city-electrical-signing`, East US → `https://eus.codesigning.azure.net`). Kell hozzá az
`artifact-signing-cli` (`cargo install artifact-signing-cli`), az Azure CLI (`winget install Microsoft.AzureCLI`)
és a Windows SDK `signtool`-ja (a Build Tools-szal települ). A hozzáférés a
`~/.tauri/city-electrical-desktop.windows.env`-ben (nem kerül a repóba):

```ini
AZURE_TENANT_ID=…
AZURE_CLIENT_ID=…            # az aláíró App registration azonosítója
AZURE_CLIENT_SECRET=…        # a titka (lejár: a portálon újítható)
AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE=…   # a tanúsítványprofil neve
```

Az App registration az Artifact Signing fiókon az „Artifact Signing Certificate Profile Signer” szerepet kapja.
Ha az env-fájl nincs meg, a kiadás aláíratlan telepítőt készít (a SmartScreen az első futtatáskor rákérdez).
Saját tanúsítvány a Windows tanúsítványtárából is használható: `WINDOWS_CERTIFICATE_THUMBPRINT=<SHA1>`.

## Kiadás és frissítés

```sh
scripts/release.sh 0.3.0 "Egy sor arról, mi változott"
```

Beírja a verziót, univerzális macOS-csomagot készít (Apple Silicon + Intel), aláírja a frissítést, feltölti az
éles szerverre (`/var/www/html/public/downloads/city-electrical-desktop/`: a csomag, a `.dmg` és utoljára a
`latest.json`), majd commitol, címkéz és feltölti a GitHubra (`cskonline/city-electrical-desktop`). A futó alkalmazások óránként és induláskor néznek rá a
`https://csaba-villszer.hu/downloads/city-electrical-desktop/latest.json`-ra. A legújabb telepítő mindig:
`https://csaba-villszer.hu/downloads/city-electrical-desktop/CityElectrical.dmg`.

**A frissítések aláírókulcsa: `~/.tauri/city-electrical-desktop.key` – mentsd el biztonságos helyre!** Ha elveszik, a
kiadott alkalmazások nem fogadnak el új frissítést (újra kézzel kellene telepíteni őket). A nyilvános párja a
`tauri.conf.json`-ban van.

### macOS-aláírás és hitelesítés (Developer ID)

Ha a `~/.tauri/city-electrical-desktop.env` létezik, a kiadás aláírja és hitelesítteti (notarizálja) a csomagot:

```sh
APPLE_SIGNING_IDENTITY="Developer ID Application: Csaba Katona (TEAMID)"
APPLE_ID="az-apple-id@example.com"
APPLE_PASSWORD="xxxx-xxxx-xxxx-xxxx"   # alkalmazásspecifikus jelszó: appleid.apple.com → Bejelentkezés és biztonság
APPLE_TEAM_ID="TEAMID"
```

A „Developer ID Application” tanúsítvány az Xcode-ban készíthető (Settings → Accounts → a csapat →
Manage Certificates → + → Developer ID Application; a fiók tulajdonosa hozhatja létre). Aláírás nélkül a
csomag működik, de első megnyitáskor jobb klikk → Megnyitás kell.

## Élesítés

A szerveroldali változásokat (útvonalak, boot végpont, a tervező `boot.js` / `pageHeader.js`, Blade) és
a webes buildet (`public/build`) együtt kell feltölteni, utána `php artisan route:cache`.

## Még nincs kész

- Windows: kódaláíró tanúsítvány (addig a SmartScreen az első futtatáskor rákérdez);
- macOS aláírás és hitelesítés: a Developer ID tanúsítvány és a `~/.tauri/city-electrical-desktop.env` hiányzik;
- a bemutató mintaház és a Marketplace-műhely (szerkesztői felület) – ezek a webes felületen maradtak.
