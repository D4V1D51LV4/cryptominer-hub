#!/usr/bin/env bash
# Compila o CryptoMiner Hub Desktop para Linux x86_64 e gera AppImage e DEB.
# Testado em CI (Ubuntu 24.04). Requer as dependências do Tauri 2:
#   sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
#        libssl-dev libdbus-1-dev build-essential curl wget file patchelf
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/apps/desktop"
[ -d node_modules ] || npm ci
npx tauri build --bundles appimage,deb
find "$ROOT/target/release/bundle" \( -name '*.AppImage' -o -name '*.deb' \) -exec ls -l {} \;
