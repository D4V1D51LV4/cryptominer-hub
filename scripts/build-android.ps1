# Compila o CryptoMiner Hub Mobile: APK de testes, APK de lançamento assinado e AAB.
# A assinatura usa ~/.cryptominerhub/keystore.properties (FORA do repositório) ou a variável
# CHM_KEYSTORE_PROPERTIES. Sem esse arquivo, o APK de lançamento sai sem assinatura.
#
# Criar uma chave própria (uma vez):
#   keytool -genkeypair -keystore $HOME\.cryptominerhub\release.jks -alias cryptominerhub -keyalg RSA -keysize 4096 -validity 10000
#   e crie keystore.properties com storeFile, storePassword, keyAlias, keyPassword.
$ErrorActionPreference = 'Continue'  # comandos nativos escrevem em stderr; checamos $LASTEXITCODE
$root = Split-Path -Parent $PSScriptRoot
if (-not $env:JAVA_HOME) { $env:JAVA_HOME = 'C:\Program Files\Java\jdk-17.0.19' }
if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
Push-Location (Join-Path $root 'apps\android')
try {
    if (-not (Test-Path local.properties)) { "sdk.dir=$($env:ANDROID_HOME -replace '\\','/')" | Out-File -Encoding ascii local.properties }
    .\gradlew.bat --no-daemon assembleDebug assembleRelease bundleRelease
    if ($LASTEXITCODE -ne 0) { throw "falha na compilação Android" }
    $bt = Get-ChildItem "$env:ANDROID_HOME\build-tools" | Sort-Object Name | Select-Object -Last 1
    & "$($bt.FullName)\apksigner.bat" verify --print-certs app\build\outputs\apk\release\app-release.apk
}
finally { Pop-Location }
