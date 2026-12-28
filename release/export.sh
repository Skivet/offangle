#!/bin/bash
# Packs the game into dist/.
#   release/export.sh GODOT_FOLDER LIBRARY_FOLDER linux|windows|macos...
# The first has `godot`, `templates/` and Godot's licence texts. Changes files
# in game/, so use a separate copy of the project.
set -euo pipefail
tools=$(realpath "$1") libraries=$(realpath "$2")
shift 2
wants() { [[ " $systems " == *" $1 "* ]]; }
systems="$*"
cd "$(dirname "$0")/.."

mkdir -p game/bin dist out/{linux,windows,macos}
for file in libbridge.so bridge.dll libbridge.dylib; do
  if [ -f "$libraries/$file" ]; then cp "$libraries/$file" game/bin/; fi
done
cp release/offangle.gdextension game/offangle.gdextension
python3 release/licenses.py > out/licenses.txt

# Godot looks for its templates in the data folder.
export XDG_DATA_HOME=$PWD/out/data
mkdir -p "$XDG_DATA_HOME/godot/export_templates"
ln -sfn "$tools/templates" "$XDG_DATA_HOME/godot/export_templates/$(cat "$tools/templates/version.txt")"

chmod +x "$tools/godot"
# Godot 4.8 crashes at the end of the very first import, but finishes it.
"$tools/godot" --headless --path game --import > /dev/null 2>&1 || true
export_for() {
  "$tools/godot" --headless --path game --export-release "$1" "$PWD/out/$2" 2>&1 | tee out/export.log
  if grep -E "^(SCRIPT )?ERROR" out/export.log; then exit 1; fi
  test -s "out/$2"
}
if wants linux; then export_for Linux linux/Offangle.x86_64; fi
if wants windows; then export_for Windows windows/Offangle.exe; fi
if wants macos; then export_for macOS macos/Offangle.zip; fi

# The texts are the same everywhere.
for system in linux windows macos; do
  cp LICENSE.md "out/$system/LICENSE-Offangle.txt"
  cp game/fonts/ChakraPetch-OFL.txt "out/$system/LICENSE-Chakra-Petch-font.txt"
  cp out/licenses.txt "out/$system/LICENSES-packages.txt"
  cp "$tools/LICENSE.txt" "out/$system/LICENSE-Godot.txt"
  cp "$tools/COPYRIGHT.txt" "out/$system/LICENSES-Godot-parts.txt"
done
if wants linux; then
  tar -C out --owner=0 --group=0 --transform 's/^linux/Offangle/' -czf dist/Offangle-linux.tar.gz linux
  install -m 755 "$libraries/offangle-server-linux" dist/
fi
if wants windows; then
  mv out/windows out/Offangle
  (cd out && zip -qr ../dist/Offangle-windows.zip Offangle)
fi
if wants macos; then
  mv out/macos/Offangle.zip dist/Offangle-macos.zip
  (cd out/macos && zip -q ../../dist/Offangle-macos.zip LICENSE*)
fi
ls -l dist
