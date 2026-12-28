#!/bin/bash
# Unpacks a package from dist/ and runs it for a moment without a screen.
#   release/start.sh linux|windows|macos
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p run
case $1 in
  linux) tar -C run -xzf dist/Offangle-linux.tar.gz; game=run/Offangle/Offangle.x86_64 ;;
  windows) 7z x -bso0 -orun dist/Offangle-windows.zip; game=run/Offangle/Offangle.exe ;;
  macos)
    ditto -xk dist/Offangle-macos.zip run
    codesign --verify --deep run/Offangle.app
    game=run/Offangle.app/Contents/MacOS/Offangle ;;
esac
"$game" --headless -- --no-save --start-check > run/log.txt 2>&1 || { cat run/log.txt; exit 1; }
cat run/log.txt
grep -q "start check: ok" run/log.txt
if grep -E "SCRIPT ERROR|Can't open|not found" run/log.txt; then exit 1; fi
