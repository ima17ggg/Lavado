# ============================================================================
# Inicia el proxy HTTPS con Caddy apuntando a la IP local de Windows (:8443)
# y exporta el certificado raíz local (deploy\caddy-root-ca.crt) para instalarlo
# como perfil de confianza en los iPhone y Android del patio.
# ============================================================================
$ErrorActionPreference = "Stop"

$lanIp = (Get-NetIPAddress -AddressFamily IPv4 |
    Where-Object { $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" } |
    Select-Object -First 1 -ExpandProperty IPAddress)

if (-not $lanIp) {
    $lanIp = "127.0.0.1"
}

$env:LAVADO_HTTPS_HOST = "https://${lanIp}:8443, https://localhost:8443, https://127.0.0.1:8443"
Write-Host "Iniciando proxy HTTPS Caddy en: https://${lanIp}:8443 -> http://127.0.0.1:3000" -ForegroundColor Cyan

$caddyRootCert = Join-Path $env:APPDATA "Caddy\pki\authorities\local\root.crt"
$exportCert = Join-Path $PSScriptRoot "caddy-root-ca.crt"
if (Test-Path $caddyRootCert) {
    Copy-Item $caddyRootCert $exportCert -Force
    Write-Host "Certificado CA local exportado en: $exportCert" -ForegroundColor Green
}

$caddyCmd = Get-Command caddy -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $caddyCmd) {
    $caddyCmd = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\CaddyServer.Caddy*" -Recurse -Filter "caddy.exe" -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $caddyCmd) {
    throw "Caddy no está instalado. Instálalo con: winget install --id CaddyServer.Caddy -e"
}

& $caddyCmd run --config (Join-Path $PSScriptRoot "Caddyfile") --adapter caddyfile
