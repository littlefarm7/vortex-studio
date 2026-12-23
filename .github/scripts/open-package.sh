#!/bin/bash
# Instala o pacote como o usuário faria, abre o aplicativo e confere se ele criou
# o banco de dados e continua aberto. Copia o pacote para pronto/.
set -euo pipefail
version=$(node -p "require('./apps/desktop/src-tauri/tauri.conf.json').version")
id=studio.vortex.desktop
mkdir -p pronto
fail() { echo "::error title=Pacote $1::$2"; exit 1; }

case $1 in
  linux)
    out="pronto/Vortex-Studio_${version}_linux_x64.AppImage"
    cp target/release/bundle/appimage/*.AppImage "$out"
    chmod +x "$out"
    data="$HOME/.local/share/$id"
    start() { APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a "./$out"; }
    ;;
  windows)
    out="pronto/Vortex-Studio_${version}_windows_x64.exe"
    cp target/release/bundle/nsis/*.exe "$out"
    "./$out" //S
    app=$(find "$LOCALAPPDATA/Vortex Studio" -maxdepth 1 -name 'vortex-studio.exe' | head -1)
    [ -n "$app" ] || fail "$1" "o instalador não criou o programa: $(ls "$LOCALAPPDATA")"
    data="$APPDATA/$id"
    start() { "$app"; }
    ;;
  macos)
    out="pronto/Vortex-Studio_${version}_macos_universal.dmg"
    cp target/universal-apple-darwin/release/bundle/dmg/*.dmg "$out"
    hdiutil attach -quiet -mountpoint /tmp/vortex "$out"
    cp -R "/tmp/vortex/Vortex Studio.app" /Applications/
    hdiutil detach -quiet /tmp/vortex
    codesign --verify --deep --strict "/Applications/Vortex Studio.app" || fail "$1" "assinatura inválida"
    lipo -archs "/Applications/Vortex Studio.app/Contents/MacOS/vortex-studio"
    data="$HOME/Library/Application Support/$id"
    start() { "/Applications/Vortex Studio.app/Contents/MacOS/vortex-studio"; }
    ;;
esac

start > abrir.txt 2>&1 &
pid=$!
for _ in $(seq 1 40); do
  sleep 1
  [ -n "$(find "$data" -name '*.db' 2>/dev/null | head -1)" ] && break
done
sleep 5
kill -0 $pid 2>/dev/null || fail "$1" "o aplicativo fechou: $(tail -c 1500 abrir.txt | tr '\r\n' '  ')"
[ -n "$(find "$data" -name '*.db' 2>/dev/null | head -1)" ] || fail "$1" "banco não criado em $data: $(tail -c 1500 abrir.txt | tr '\r\n' '  ')"
echo "::notice title=Pacote $1::Instalou, abriu e criou o banco. $(ls -lh pronto | tail -1 | awk '{print $5, $NF}')"
kill $pid 2>/dev/null || true
[ "$1" != windows ] || taskkill //F //IM vortex-studio.exe > /dev/null || true
