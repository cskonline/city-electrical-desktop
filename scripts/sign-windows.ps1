<#
  Egy fájl aláírása Azure Artifact Signinggal – a release-windows.ps1 ezt adja a Tauri signCommand-jának (%1 = a fájl).
  - Az artifact-signing-cli belül `az login --service-principal`-t futtat: saját AZURE_CONFIG_DIR-be, hogy a gépen
    bejelentkezett felhasználó Azure CLI-profilját ne írja felül.
  - A CLI hiba esetén a teljes parancssort kiírja, benne a titkos kulccsal: a kimenetből kiszűrjük.
  - Átmeneti hibánál (pl. frissen kiosztott jog, szolgáltatás-hiba) egyszer újrapróbálja.
  Környezet: AZURE_TENANT_ID, AZURE_CLIENT_ID, AZURE_CLIENT_SECRET, AZURE_ARTIFACT_SIGNING_ACCOUNT,
  AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE, AZURE_ARTIFACT_SIGNING_ENDPOINT.
#>
param([Parameter(Mandatory = $true)][string]$File)

$ErrorActionPreference = 'Stop'
$env:AZURE_CONFIG_DIR = Join-Path $HOME '.tauri/azure-signer'
New-Item -ItemType Directory -Force $env:AZURE_CONFIG_DIR | Out-Null
$endpoint = if ($env:AZURE_ARTIFACT_SIGNING_ENDPOINT) { $env:AZURE_ARTIFACT_SIGNING_ENDPOINT } else { 'https://eus.codesigning.azure.net' }
$secret = $env:AZURE_CLIENT_SECRET

for ($try = 1; $try -le 2; $try++) {
    $out = & artifact-signing-cli -e $endpoint -d 'City Electrical' $File 2>&1 | Out-String
    if ($secret) { $out = $out.Replace($secret, '***') }
    if ($LASTEXITCODE -eq 0) { Write-Host $out.Trim(); exit 0 }
    Write-Host $out.Trim()
    if ($try -lt 2) { Write-Host ">> Az aláírás nem sikerült, újrapróba 30 s múlva: $File" -ForegroundColor Yellow; Start-Sleep -Seconds 30 }
}
exit 1
