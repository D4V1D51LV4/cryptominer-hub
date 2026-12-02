# Executa todos os testes automatizados e grava um resumo em releases/test-results.txt
# Uso: ./scripts/test.ps1 [-Real]   (-Real inclui download/verificação/benchmark do XMRig oficial)
param([switch]$Real)
$ErrorActionPreference = 'Continue'  # comandos nativos escrevem em stderr; checamos $LASTEXITCODE
$root = Split-Path -Parent $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
if (-not $env:JAVA_HOME) { $env:JAVA_HOME = 'C:\Program Files\Java\jdk-17.0.19' }
$out = Join-Path $root 'releases\test-results.txt'
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
"CryptoMiner Hub - resultados de testes - $(Get-Date -Format s)" | Out-File -Encoding utf8 $out
function Log($t) { $t | Tee-Object -FilePath $out -Append }

Push-Location $root
try {
    Log "== Rust (núcleo, hardware, banco, segurança, calculadora, mineração simulada, comunicação, relatórios)"
    cargo test --workspace --exclude cryptominer-hub --features chm-mining/test-fake-miner 2>&1 | Select-String 'test result|FAILED|panicked' | ForEach-Object { Log $_.Line }
    if ($LASTEXITCODE -ne 0) { throw "testes Rust falharam" }

    if ($Real) {
        Log "== XMRig REAL (download oficial + SHA-256 + benchmark offline)"
        cargo test -p chm-mining --test real_xmrig real_install -- --ignored --nocapture --test-threads=1 2>&1 | Select-String 'BENCHMARK|test result|FAILED|panicked|antivírus' | ForEach-Object { Log $_.Line }
    }

    Log "== Interface desktop (Vitest + TypeScript)"
    Push-Location apps\desktop
    npx tsc --noEmit; if ($LASTEXITCODE -ne 0) { throw "tsc falhou" }
    npx vitest run 2>&1 | Select-String 'Tests|failed' | ForEach-Object { Log $_.Line }
    Pop-Location

    Log "== Android (unitários + interoperabilidade com o servidor Rust real)"
    cargo build -p chm-communication --example interop_server | Out-Null
    $qr = Join-Path $env:TEMP 'chm-interop-qr.json'
    Remove-Item $qr -ErrorAction SilentlyContinue
    $srv = Start-Process (Join-Path $root 'target\debug\examples\interop_server.exe') -ArgumentList $qr, '600' -PassThru -WindowStyle Hidden
    for ($i = 0; $i -lt 40 -and -not (Test-Path $qr); $i++) { Start-Sleep -Milliseconds 500 }
    $env:CHM_INTEROP_QR = $qr
    Push-Location apps\android
    .\gradlew.bat --no-daemon testDebugUnitTest --rerun-tasks 2>&1 | Select-String 'BUILD|FAILED' | ForEach-Object { Log $_.Line }
    Get-ChildItem app\build\test-results\testDebugUnitTest\*.xml | ForEach-Object {
        [xml]$x = Get-Content $_.FullName
        Log ("   {0}: {1} testes, {2} falhas, {3} erros, {4} ignorados" -f $x.testsuite.name, $x.testsuite.tests, $x.testsuite.failures, $x.testsuite.errors, $x.testsuite.skipped)
    }
    Pop-Location
    Stop-Process -Id $srv.Id -ErrorAction SilentlyContinue
}
finally { Pop-Location }
Log "Concluído."
