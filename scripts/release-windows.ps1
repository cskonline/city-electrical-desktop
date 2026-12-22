<#
.SYNOPSIS
  Windowsos kiadás: (verzió beírása) → Windows-telepítő (NSIS, x64) → a frissítés aláírása →
  feltöltés az éles szerverre (telepítő + latest-windows.json) → (commit + címke) → push a GitHubra.

.DESCRIPTION
  Használat:
    pwsh scripts/release-windows.ps1 0.3.9

  - A kiadási jegyzet KÖTELEZŐ: release-notes/NEXT.md (Új funkciók, Javítások). Új verziónál ebből lesz a
    release-notes/v<verzió>.md (a mostani verziónál a meglévőt használja). Ebből készül a frissítési ablak szövege és a
    fórumbejegyzés (Windows-app frissítések: php artisan forum:release a szerveren). Segítség: node scripts/notes.mjs draft

  - Ha a verzió újabb a mostaninál, beírja a fájlokba, és a végén commitol + címkéz (mint a release.sh).
  - Ha a verzió a mostani (a macOS-kiadás már megtörtént), csak a Windows-csomagot készíti el és tölti fel.

  A Windows-alkalmazások a latest-windows.json-t figyelik (src-tauri/tauri.windows.conf.json), a macOS-ek
  a latest.json-t: a két platform kiadása így egymástól függetlenül is mehet.

  Kell hozzá:
  - a frissítések aláírókulcsa: ~/.tauri/city-electrical-desktop.key (ugyanaz, mint a Macen!);
  - ssh-kulcs a szerverhez (ugyanaz, mint a vistec deployhoz);
  - opcionálisan kódaláírás, a ~/.tauri/city-electrical-desktop.windows.env-ben (KULCS=érték soronként):
    a) Azure Artifact Signing (cargo install artifact-signing-cli):
         AZURE_TENANT_ID=…  AZURE_CLIENT_ID=…  AZURE_CLIENT_SECRET=…
         AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE=<tanúsítványprofil neve>
         (opcionális: AZURE_ARTIFACT_SIGNING_ACCOUNT=cityelectrical, AZURE_ARTIFACT_SIGNING_ENDPOINT=https://eus.codesigning.azure.net)
       A szolgáltatásnévnek (city-electrical-desktop-signer) két szerep kell: „Artifact Signing Certificate Profile Signer”
       a fiókon, és Reader a city-electrical-signing erőforráscsoporton (enélkül az `az login` elutasítja). Az aláírást a
       scripts/sign-windows.ps1 végzi; a kész telepítő aláírását a szkript feltöltés előtt ellenőrzi.
    b) vagy tanúsítvány a Windows tanúsítványtárában: WINDOWS_CERTIFICATE_THUMBPRINT=<SHA1 ujjlenyomat>
    Nélküle a telepítő aláíratlan: első futtatáskor a SmartScreen rákérdez.
#>
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$Notes = ''
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path -Parent $PSScriptRoot)

$Vps = 'csabavill@91.214.112.203'
$RemoteDir = '/var/www/html/public/downloads/city-electrical-desktop'
$BaseUrl = 'https://csaba-villszer.hu/downloads/city-electrical-desktop'
$Key = if ($env:TAURI_KEY_FILE) { $env:TAURI_KEY_FILE } else { Join-Path $HOME '.tauri/city-electrical-desktop.key' }
$EnvFile = Join-Path $HOME '.tauri/city-electrical-desktop.windows.env'
$VersionFiles = 'src-tauri/tauri.conf.json', 'package.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock'

function Fail([string]$msg) { Write-Host "HIBA: $msg" -ForegroundColor Red; exit 1 }
function Step([string]$msg) { Write-Host ">> $msg" -ForegroundColor Cyan }

if ($Version -notmatch '^\d+\.\d+\.\d+$') { Fail "Hibás verzió: $Version (alak: 1.2.3)" }
if (-not (Test-Path $Key)) { Fail "Nincs meg a frissítések aláírókulcsa: $Key (másold át a Macről: ~/.tauri/city-electrical-desktop.key)" }
if (git status --porcelain -- . ':!release-notes') { Fail 'Előbb commitold a változásokat (git status).' }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $HOME '.cargo/bin'
    if (Test-Path $cargoBin) { $env:Path += ";$cargoBin" } else { Fail 'Nincs Rust (winget install Rustlang.Rustup).' }
}

$Current = (Get-Content package.json -Raw | ConvertFrom-Json).version
$Bump = $Version -ne $Current
$TagExists = [bool](git tag --list "v$Version")
if ($Bump -and [version]$Version -le [version]$Current) { Fail "A $Version nem újabb a mostani $Current verziónál." }
# a kiadási jegyzet: üres jegyzettel nincs kiadás
$PSNativeCommandUseErrorActionPreference = $false
# a Mac-csomagot a GitHub (macOS-kiadás munkafolyamat) ugyanarról a vistec-commitról építi: annak fent kell lennie
git -C ../vistec fetch -q origin
if (-not (git -C ../vistec branch -r --contains HEAD)) { Fail 'A vistec mostani commitja nincs a GitHubon (git push a vistecben) – a Mac-build nem találná.' }
$NotesFile = node scripts/notes.mjs prepare $Version
if ($LASTEXITCODE -ne 0) { exit 1 }
$PSNativeCommandUseErrorActionPreference = $true
$Build = node scripts/notes.mjs build
if (-not $Notes) { $Notes = (node scripts/notes.mjs plain $Version) -join "`n" }
Step "Kiadási jegyzet: $NotesFile (build $Build)"
if ($Bump) {
    if ([version]$Version -le [version]$Current) { Fail "A $Version nem újabb a mostani $Current verziónál." }
    if ($TagExists) { Fail "A v$Version címke már létezik (git pull, majd: pwsh scripts/release-windows.ps1 $Current)." }
    Step "Verzió: $Current -> $Version"
    $utf8 = [System.Text.UTF8Encoding]::new($false)
    foreach ($f in 'src-tauri/tauri.conf.json', 'package.json') {
        $text = [IO.File]::ReadAllText((Resolve-Path $f), $utf8)
        $text = ([regex]'"version": "[^"]+"').Replace($text, "`"version`": `"$Version`"", 1)
        [IO.File]::WriteAllText((Resolve-Path $f), $text, $utf8)
    }
    $cargo = [IO.File]::ReadAllText((Resolve-Path 'src-tauri/Cargo.toml'), $utf8)
    $cargo = ([regex]'(?m)^version = "[^"]+"').Replace($cargo, "version = `"$Version`"", 1)
    [IO.File]::WriteAllText((Resolve-Path 'src-tauri/Cargo.toml'), $cargo, $utf8)
} else {
    Step "Verzió: $Version (a mostani – csak a Windows-csomag készül el)"
}

# opcionális kódaláírás
if (Test-Path $EnvFile) {
    foreach ($line in Get-Content $EnvFile) {
        if ($line -match '^\s*([A-Z_]+)\s*=\s*"?([^"]*)"?\s*$') { Set-Item "env:$($Matches[1])" $Matches[2] }
    }
}
$BuildArgs = @('tauri', 'build', '--bundles', 'nsis')
$ExpectSigned = $false
$ConfigFile = $null
$SignConfig = $null
if ($env:AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE) {
    # Azure Artifact Signing: a Tauri minden aláírandó fájlra (a program exe-je, a telepítő) lefuttatja az
    # artifact-signing-cli-t; a hozzáférés (AZURE_TENANT_ID / AZURE_CLIENT_ID / AZURE_CLIENT_SECRET) környezeti változóból jön.
    foreach ($name in 'AZURE_TENANT_ID', 'AZURE_CLIENT_ID', 'AZURE_CLIENT_SECRET') {
        if (-not (Get-Item "env:$name" -ErrorAction SilentlyContinue)) { Fail "Az Azure-os aláíráshoz hiányzik: $name ($EnvFile)" }
    }
    if (-not (Get-Command artifact-signing-cli -ErrorAction SilentlyContinue)) { Fail 'Nincs artifact-signing-cli (cargo install artifact-signing-cli).' }
    if (-not $env:AZURE_ARTIFACT_SIGNING_ACCOUNT) { $env:AZURE_ARTIFACT_SIGNING_ACCOUNT = 'cityelectrical' }
    $account = $env:AZURE_ARTIFACT_SIGNING_ACCOUNT
    # a burkoló külön Azure CLI-profillal lép be, a titkos kulcsot kiszűri a kimenetből, és egyszer újrapróbál
    $SignConfig = @{ signCommand = @{
        cmd  = 'pwsh'
        args = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'sign-windows.ps1'), '%1')
    } }
    $ExpectSigned = $true
    Step "Kódaláírás: Azure Artifact Signing ($account / $($env:AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE))"
} elseif ($env:WINDOWS_CERTIFICATE_THUMBPRINT) {
    # saját tanúsítvány a Windows tanúsítványtárában
    $SignConfig = @{
        certificateThumbprint = $env:WINDOWS_CERTIFICATE_THUMBPRINT
        digestAlgorithm = 'sha256'
        timestampUrl = $(if ($env:WINDOWS_TIMESTAMP_URL) { $env:WINDOWS_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' })
    }
    Step 'Kódaláírás: tanúsítvány a tanúsítványtárból'
    $ExpectSigned = $true
} else {
    Write-Host ">> Figyelem: nincs kódaláírás beállítva ($EnvFile) – a telepítő aláíratlan lesz." -ForegroundColor Yellow
}
if ($SignConfig) {
    $ConfigFile = New-TemporaryFile
    @{ bundle = @{ windows = $SignConfig } } | ConvertTo-Json -Depth 6 | Set-Content $ConfigFile -Encoding utf8
    $BuildArgs += @('--config', $ConfigFile.FullName)
}

Step 'Build (x86_64-pc-windows-msvc, NSIS)'
$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $Key -Raw).Trim()
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '' }
try {
    & npx @BuildArgs
} finally {
    if ($ConfigFile) { Remove-Item $ConfigFile -ErrorAction SilentlyContinue }
}

$Setup = Get-ChildItem "src-tauri/target/release/bundle/nsis/*_${Version}_x64-setup.exe" | Select-Object -First 1
if (-not $Setup -or -not (Test-Path "$($Setup.FullName).sig")) { Fail 'Hiányzik a build eredménye (src-tauri/target/release/bundle/nsis).' }
if ($ExpectSigned) {
    # aláíratlan vagy hibásan aláírt telepítő ne kerüljön ki
    $sig = Get-AuthenticodeSignature $Setup.FullName
    if ($sig.Status -ne 'Valid') { Fail "A telepítő aláírása nem érvényes ($($sig.Status)): $($Setup.Name)" }
    Step "Aláírás rendben: $($sig.SignerCertificate.GetNameInfo('SimpleName', $false))"
}

$Out = Join-Path ([IO.Path]::GetTempPath()) "ce-release-$Version-$(Get-Random)"
New-Item -ItemType Directory $Out | Out-Null
try {
    $UpdateFile = "CityElectrical_${Version}_x64-setup.exe"
    Copy-Item $Setup.FullName (Join-Path $Out $UpdateFile)
    Copy-Item $Setup.FullName (Join-Path $Out 'CityElectrical-Setup.exe')   # állandó letöltési cím a legújabb telepítőhöz

    $platform = [ordered]@{ signature = (Get-Content "$($Setup.FullName).sig" -Raw).Trim(); url = "$BaseUrl/$UpdateFile" }
    $latest = [ordered]@{
        version   = $Version
        notes     = $Notes
        pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        platforms = [ordered]@{ 'windows-x86_64' = $platform; 'windows-x86_64-nsis' = $platform }
    }
    [IO.File]::WriteAllText((Join-Path $Out 'latest-windows.json'), ($latest | ConvertTo-Json -Depth 5), [System.Text.UTF8Encoding]::new($false))

    Step "Feltöltés: ${Vps}:$RemoteDir"
    # a telepítők előbb, a latest-windows.json utoljára: a futó alkalmazások csak a teljes feltöltés után látják az új verziót.
    # Ideiglenes néven töltünk fel és a végén nevezzük át, hogy félig feltöltött fájlt senki ne kapjon meg.
    ssh $Vps "mkdir -p '$RemoteDir'"
    foreach ($name in $UpdateFile, 'CityElectrical-Setup.exe', 'latest-windows.json') {
        scp -q (Join-Path $Out $name) "${Vps}:$RemoteDir/.$name.part"
        ssh $Vps "chmod 0644 '$RemoteDir/.$name.part' && mv -f '$RemoteDir/.$name.part' '$RemoteDir/$name'"
    }
    $live = Invoke-RestMethod "$BaseUrl/latest-windows.json?t=$(Get-Random)"
    Step "Élesben (Windows): $($live.version)"
} finally {
    Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
}

# fórumbejegyzés (Windows-app frissítések): a kiadás ekkor már él – ha nem sikerül, csak szólunk
Step 'Fórum: Windows-app frissítések'
$PSNativeCommandUseErrorActionPreference = $false
$tmp = "/tmp/ce-notes-windows-$Version.md"
scp -q $NotesFile "${Vps}:$tmp"
ssh $Vps "cd /var/www/html && php artisan forum:release windows $Version --build=$Build --file=$tmp; rm -f $tmp"
if ($LASTEXITCODE -ne 0) { Write-Host ">> Figyelem: a fórumbejegyzés nem sikerült – pótold: scp $NotesFile ${Vps}:$tmp, majd ssh: php artisan forum:release windows $Version --build=$Build --file=$tmp" -ForegroundColor Yellow }
$PSNativeCommandUseErrorActionPreference = $true

if ($Bump) {
    git add @VersionFiles release-notes
    git commit -q -m "Kiadás: v$Version"
    git tag "v$Version"
    Step "GitHub: a kiadási commit és a v$Version címke"
    $env:GIT_TERMINAL_PROMPT = '0'
    $PSNativeCommandUseErrorActionPreference = $false
    git push -q origin HEAD "v$Version"
    if ($LASTEXITCODE -ne 0) { Write-Host ">> Figyelem: a push nem sikerült – pótold kézzel: git push origin HEAD v$Version" -ForegroundColor Yellow }
    Write-Host ">> A macOS-csomag ehhez a verzióhoz a GitHubon magától elkészül (Actions › macOS-kiadás): $((git remote get-url origin) -replace '\.git$','')/actions" -ForegroundColor Yellow
} elseif (git status --porcelain -- release-notes) {
    # a mostani verzió jegyzete most készült (régebbi kiadásnál még nem volt): külön commitban
    git add release-notes
    git commit -q -m "Kiadási jegyzet: v$Version"
    $PSNativeCommandUseErrorActionPreference = $false
    git push -q origin HEAD
}
Step "Build szám: $Build (a vistec commitjainak száma; a Macen ugyanarról a vistec-állapotról ugyanez)"
Step "Kész: v$Version. Letöltés: $BaseUrl/CityElectrical-Setup.exe"
