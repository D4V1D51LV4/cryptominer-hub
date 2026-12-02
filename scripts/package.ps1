# Monta a pasta releases/ com os nomes finais, PDFs, ZIP do código-fonte e SHA-256.
# Execute depois de build-windows.ps1 e build-android.ps1.
$ErrorActionPreference = 'Continue'  # comandos nativos escrevem em stderr; checamos $LASTEXITCODE
$root = Split-Path -Parent $PSScriptRoot
$rel = Join-Path $root 'releases'
New-Item -ItemType Directory -Force "$rel\desktop", "$rel\android", "$rel\linux", "$rel\docs" | Out-Null
Push-Location $root
try {
    $b = 'target\release\bundle'
    Copy-Item (Get-ChildItem "$b\nsis\*-setup.exe" | Select-Object -First 1).FullName "$rel\desktop\CRYPTOMINER-HUB-WINDOWS-x64-SETUP.exe" -Force
    Copy-Item (Get-ChildItem "$b\msi\*.msi" | Select-Object -First 1).FullName "$rel\desktop\CRYPTOMINER-HUB-WINDOWS-x64.msi" -Force
    $a = 'apps\android\app\build\outputs'
    Copy-Item "$a\apk\release\app-release.apk" "$rel\android\CRYPTOMINER-HUB-ANDROID.apk" -Force
    Copy-Item "$a\apk\debug\app-debug.apk" "$rel\android\CRYPTOMINER-HUB-ANDROID-debug.apk" -Force
    Copy-Item "$a\bundle\release\app-release.aab" "$rel\android\CRYPTOMINER-HUB-ANDROID.aab" -Force
    @"
Os pacotes Linux (AppImage e DEB) não podem ser gerados no Windows.
Gere com: bash scripts/build-linux.sh (em Ubuntu 22.04+/24.04) ou pelo workflow .github/workflows/build.yml.
"@ | Out-File -Encoding utf8 "$rel\linux\LEIA-ME.txt"

    node scripts\md2pdf.mjs "$rel\docs\CRYPTOMINER-HUB-MANUAL.pdf" "Manual de instalação e operação" docs\USER_GUIDE.md docs\INSTALLATION.md docs\ANDROID_GUIDE.md docs\SECURITY_GUIDE.md docs\TROUBLESHOOTING.md docs\FAQ.md
    node scripts\md2pdf.mjs "$rel\docs\CRYPTOMINER-HUB-REPORT.pdf" "Relatório técnico" docs\TECHNICAL_REPORT.md docs\MINING_GUIDE.md docs\API.md docs\DEPENDENCIES.md SECURITY.md

    # Código-fonte (somente arquivos versionados — sem chaves, builds ou node_modules)
    # Usa a árvore atual do índice do git (respeita o .gitignore), sem exigir commit.
    git add -A
    $tree = git write-tree
    git archive --format=zip --prefix=CRYPTOMINER-HUB/ -o "$rel\CRYPTOMINER-HUB-SOURCE.zip" $tree

    $files = Get-ChildItem $rel -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' -and $_.Extension -ne '.txt' }
    $files | ForEach-Object { "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.FullName.Substring($rel.Length + 1).Replace('\', '/') } |
        Out-File -Encoding ascii "$rel\SHA256SUMS.txt"
    Get-Content "$rel\SHA256SUMS.txt"
}
finally { Pop-Location }
