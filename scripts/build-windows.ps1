# Compila o CryptoMiner Hub Desktop para Windows x64 e gera instaladores .exe (NSIS) e .msi (WiX).
# Requisitos: Rust (MSVC), Node.js 20+, Visual Studio Build Tools (C++), WebView2 (já presente no Windows 10/11).
$ErrorActionPreference = 'Continue'  # comandos nativos escrevem em stderr; checamos $LASTEXITCODE
$root = Split-Path -Parent $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Push-Location (Join-Path $root 'apps\desktop')
try {
    if (-not (Test-Path node_modules)) { npm ci }
    npx tauri build --bundles nsis,msi
    if ($LASTEXITCODE -ne 0) { throw "falha na compilação" }
}
finally { Pop-Location }
Get-ChildItem (Join-Path $root 'target\release\bundle') -Recurse -Include *.exe, *.msi | Select-Object FullName, Length
