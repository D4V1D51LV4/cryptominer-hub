# Monta uma versão PORTÁTIL do CryptoMiner Hub numa pasta (ex.: num pendrive).
# Roda do próprio local, guarda tudo ao lado do executável e pode iniciar a
# mineração automaticamente — para o DONO usar nos SEUS próprios computadores.
#
# Exemplo:
#   ./scripts/make-portable.ps1 -Target "E:\CryptoMiner Hub Portatil" `
#       -Wallet "44hp..." -Pool supportxmr -Profile economico -AutoStart
#
# Pré-requisitos: ter compilado o app (npx tauri build --no-bundle) e ter o XMRig
# já instalado e verificado por uma execução anterior do aplicativo.
param(
    [Parameter(Mandatory = $true)][string]$Target,
    [Parameter(Mandatory = $true)][string]$Wallet,
    [string]$WalletName = "Minha carteira principal",
    [string]$Coin = "monero",
    [string]$Pool = "supportxmr",
    [int]$ServerIndex = 0,
    [ValidateSet("economico", "equilibrado", "desempenho")][string]$Profile = "economico",
    [string]$Worker = "pendrive",
    [switch]$AutoStart,
    [switch]$NoWebView2
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

$exe = Join-Path $root "target\release\cryptominer-hub.exe"
$integrations = Join-Path $root "integrations"
$minersSrc = Join-Path $env:APPDATA "com.cryptominerhub.desktop\miners"
$wv2Src = Get-ChildItem "C:\Program Files (x86)\Microsoft\EdgeWebView\Application", "C:\Program Files\Microsoft\EdgeWebView\Application" -Directory -ErrorAction SilentlyContinue |
    Where-Object { Test-Path (Join-Path $_.FullName "msedgewebview2.exe") } | Sort-Object Name | Select-Object -Last 1

if (-not (Test-Path $exe)) { throw "Executável não encontrado: $exe (rode: npx tauri build --no-bundle)" }
if (-not (Test-Path "$minersSrc\xmrig\xmrig.exe".Replace("xmrig\xmrig", "xmrig\6.27.0\xmrig")) -and -not (Test-Path "$minersSrc\xmrig")) {
    Write-Warning "XMRig instalado não encontrado em $minersSrc. O minerador não será pré-colocado; o app pedirá para instalar na primeira máquina."
}

Write-Host "Montando versão portátil em: $Target"
New-Item -ItemType Directory -Force $Target | Out-Null
New-Item -ItemType Directory -Force (Join-Path $Target "data") | Out-Null

# 1) Executável + marcador de modo portátil
Copy-Item $exe (Join-Path $Target "CryptoMiner Hub.exe") -Force
New-Item -ItemType File -Force (Join-Path $Target "portable.marker") | Out-Null

# 2) Catálogo (moedas, pools, mineradores) ao lado do executável
Copy-Item $integrations (Join-Path $Target "integrations") -Recurse -Force

# 3) Configuração (carteira/pool/perfil já definidos)
$cfg = [ordered]@{
    auto_start     = [bool]$AutoStart
    coin_id        = $Coin
    wallet_address = $Wallet.Trim()
    wallet_name    = $WalletName
    pool_id        = $Pool
    server_index   = $ServerIndex
    profile        = $Profile
    worker         = $Worker
}
# Grava sem BOM (o leitor JSON não aceita BOM).
[IO.File]::WriteAllText((Join-Path $Target "data\config.json"), ($cfg | ConvertTo-Json), (New-Object Text.UTF8Encoding $false))

# 4) XMRig já instalado e verificado (copiado da instalação local)
if (Test-Path $minersSrc) {
    Write-Host "Copiando o minerador verificado..."
    Copy-Item $minersSrc (Join-Path $Target "data\miners") -Recurse -Force
}

# 5) WebView2 embutido (opcional): funciona em máquinas sem o WebView2
if (-not $NoWebView2 -and $wv2Src) {
    $dst = Join-Path $Target "runtime\webview2"
    New-Item -ItemType Directory -Force $dst | Out-Null
    Write-Host "Copiando o WebView2 embutido ($([math]::Round((Get-ChildItem $wv2Src.FullName -Recurse -File | Measure-Object Length -Sum).Sum/1MB)) MB)... pode levar alguns minutos no pendrive."
    robocopy $wv2Src.FullName $dst /E /NFL /NDL /NJH /NJS /NP | Out-Null
}
elseif ($NoWebView2) {
    Write-Host "Sem WebView2 embutido (usará o do Windows da máquina)."
}

# 6) Leia-me
@"
CryptoMiner Hub - versão PORTÁTIL
=================================
Para usar nos SEUS próprios computadores.

Como usar:
1. Conecte o pendrive.
2. Abra a pasta e dê dois cliques em "CryptoMiner Hub.exe".
3. A janela abre e a mineração começa sozinha (se o início automático estiver ligado),
   minerando para a sua carteira. Tudo é salvo aqui no pendrive.
4. Para parar: feche a janela OU remova o pendrive com segurança.

Observações:
- A primeira vez em cada computador, o antivírus (Windows Defender) pode bloquear o
  minerador XMRig. É preciso liberar manualmente: Segurança do Windows > Proteção contra
  vírus e ameaças > Histórico de proteção > item do XMRig > Permitir no dispositivo.
  O aplicativo NUNCA desativa o antivírus.
- Use apenas em computadores seus. Minerar na máquina de outra pessoa sem autorização é proibido.
- A janela fica sempre visível; nada roda escondido.

Configuração atual: carteira $($Wallet.Substring(0,[Math]::Min(10,$Wallet.Length)))... | pool $Pool | perfil $Profile | início automático: $([bool]$AutoStart)
"@ | Out-File -Encoding utf8 (Join-Path $Target "LEIA-ME.txt")

Write-Host "Pronto."
Get-ChildItem $Target | Select-Object Name, Length
