#!/usr/bin/env bash
# Új verzió kiadása: verzió beírása → univerzális macOS-build (Apple Silicon + Intel) → frissítés aláírása →
# feltöltés az éles szerverre (frissítési csatorna + letölthető .dmg) → commit + címke → push a GitHubra.
#
# Használat:  scripts/release.sh 0.2.0 "Egy sor arról, mi változott"
#
# - Ha a verzió újabb a mostaninál: beírja, és a végén commitol + címkéz + pushol.
# - Ha a verzió a mostani (pl. a Windowson már kiadták – előtte git pull): csak a macOS-csomagot készíti el és
#   tölti fel; így a két platform verziója mindig egyezhet (Windows: scripts/release-windows.ps1, ugyanígy).
#
# Kell hozzá:
# - a frissítések aláírókulcsa: ~/.tauri/city-electrical-desktop.key (ha elveszik, a kiadott appok nem fogadnak el új frissítést!);
# - opcionálisan az Apple-aláírás és hitelesítés adatai: ~/.tauri/city-electrical-desktop.env
#     APPLE_SIGNING_IDENTITY="Developer ID Application: Név (TEAMID)"
#     APPLE_ID="apple-id@example.com"   APPLE_PASSWORD="<alkalmazásspecifikus jelszó>"   APPLE_TEAM_ID="TEAMID"
#   Ha nincs, a csomag aláíratlan (első megnyitás: jobb klikk → Megnyitás), a frissítés ettől még működik.
set -euo pipefail

VERSION="${1:?Add meg a verziót, pl.: scripts/release.sh 0.2.0 \"mi változott\"}"
NOTES="${2:-}"
cd "$(dirname "$0")/.."

VPS="csabavill@91.214.112.203"
REMOTE_DIR="/var/www/html/public/downloads/city-electrical-desktop"
BASE_URL="https://csaba-villszer.hu/downloads/city-electrical-desktop"
KEY="${TAURI_KEY_FILE:-$HOME/.tauri/city-electrical-desktop.key}"
ENV_FILE="$HOME/.tauri/city-electrical-desktop.env"
TARGET="universal-apple-darwin"

[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Hibás verzió: $VERSION (alak: 1.2.3)"; exit 1; }
[ -f "$KEY" ] || { echo "Nincs meg a frissítések aláírókulcsa: $KEY"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Előbb commitold a változásokat (git status)."; exit 1; }
CURRENT="$(python3 -c 'import json; print(json.load(open("package.json"))["version"])')"
if [ "$VERSION" = "$CURRENT" ]; then
    BUMP=0
    echo ">> Verzió: $VERSION (a mostani – csak a macOS-csomag készül el)"
else
    BUMP=1
    ! git rev-parse -q --verify "refs/tags/v$VERSION" >/dev/null || { echo "A v$VERSION címke már létezik (git pull, majd: scripts/release.sh $CURRENT)."; exit 1; }
    echo ">> Verzió: $CURRENT -> $VERSION"
fi

if [ "$BUMP" = 1 ]; then
python3 - "$VERSION" <<'PY'
import json, re, sys
v = sys.argv[1]
for path in ("src-tauri/tauri.conf.json", "package.json"):
    data = json.load(open(path))
    data["version"] = v
    json.dump(data, open(path, "w"), indent=2, ensure_ascii=False)
    open(path, "a").write("\n")
cargo = open("src-tauri/Cargo.toml").read()
cargo = re.sub(r'(?m)^version = "[^"]+"', f'version = "{v}"', cargo, count=1)
open("src-tauri/Cargo.toml", "w").write(cargo)
PY
fi

if [ -f "$ENV_FILE" ]; then set -a; . "$ENV_FILE"; set +a; fi
if [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    echo ">> Figyelem: nincs Developer ID ($ENV_FILE) – a csomag aláíratlan lesz."
fi

echo ">> Build ($TARGET)"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
npm run build -- --target "$TARGET"

BUNDLE="src-tauri/target/$TARGET/release/bundle"
APP_TGZ="$BUNDLE/macos/City Electrical.app.tar.gz"
DMG="$(ls "$BUNDLE"/dmg/*.dmg | head -1)"
[ -f "$APP_TGZ" ] && [ -f "$APP_TGZ.sig" ] && [ -f "$DMG" ] || { echo "Hiányzik a build eredménye ($BUNDLE)."; exit 1; }

# a Tauri csak az appot hitelesítteti; a letölthető .dmg-t külön kell, különben a Gatekeeper megnyitáskor figyelmeztet
if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
    echo ">> A .dmg hitelesítése (notarizálás)"
    xcrun notarytool submit "$DMG" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
    xcrun stapler staple "$DMG"
fi

OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
UPDATE_FILE="CityElectrical_${VERSION}_universal.app.tar.gz"
cp "$APP_TGZ" "$OUT/$UPDATE_FILE"
cp "$DMG" "$OUT/CityElectrical_${VERSION}_universal.dmg"
cp "$DMG" "$OUT/CityElectrical.dmg"   # állandó letöltési cím a legújabb telepítőhöz

python3 - "$VERSION" "$NOTES" "$BASE_URL/$UPDATE_FILE" "$APP_TGZ.sig" "$OUT/latest.json" <<'PY'
import json, sys, datetime
version, notes, url, sig_path, out = sys.argv[1:]
signature = open(sig_path).read().strip()
platform = {"signature": signature, "url": url}
json.dump({
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": platform, "darwin-x86_64": platform},
}, open(out, "w"), indent=2, ensure_ascii=False)
PY

echo ">> Feltöltés: $VPS:$REMOTE_DIR"
# a csomagok előbb, a latest.json utoljára: a futó alkalmazások csak a teljes feltöltés után látják az új verziót
COPYFILE_DISABLE=1 tar -czf - --no-xattrs -C "$OUT" "$UPDATE_FILE" "CityElectrical_${VERSION}_universal.dmg" CityElectrical.dmg \
    | ssh "$VPS" "umask 0022; mkdir -p '$REMOTE_DIR' && tar -xzf - -C '$REMOTE_DIR' --no-same-permissions"
COPYFILE_DISABLE=1 tar -czf - --no-xattrs -C "$OUT" latest.json \
    | ssh "$VPS" "umask 0022; tar -xzf - -C '$REMOTE_DIR' --no-same-permissions"
curl -fsS "$BASE_URL/latest.json" | python3 -c 'import json,sys; print(">> Élesben:", json.load(sys.stdin)["version"])'

if [ "$BUMP" = 1 ]; then
    git add src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock package.json
    git commit -q -m "Kiadás: v$VERSION"
    git tag "v$VERSION"

    # a kiadás ekkor már él: ha a push nem sikerül (pl. nincs hálózat), csak szólunk, a kiadást nem vonjuk vissza
    echo ">> GitHub: a kiadási commit és a v$VERSION címke"
    if ! GIT_TERMINAL_PROMPT=0 git push -q origin HEAD "v$VERSION"; then
        echo ">> Figyelem: a push nem sikerült – pótold kézzel: git push origin HEAD v$VERSION"
    fi
    echo ">> A Windows-csomag ehhez a verzióhoz: Windowson git pull, majd pwsh scripts/release-windows.ps1 $VERSION"
fi
echo ">> Build szám: $(git -C "${VISTEC_DIR:-../../Server/vistec}" rev-list --count HEAD 2>/dev/null || git -C ../vistec rev-list --count HEAD)"
echo ">> Kész: v$VERSION. Letöltés: $BASE_URL/CityElectrical.dmg"
