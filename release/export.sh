#!/bin/bash
# Packs the game for all systems into dist/.
#   release/export.sh GODOT_FOLDER LIBRARY_FOLDER
# The first has `godot`, `templates/` and Godot's licence texts. Changes files
# in game/, so use a separate copy of the project.
set -euo pipefail
tools=$(realpath "$1") libraries=$(realpath "$2")
cd "$(dirname "$0")/.."

mkdir -p game/bin dist out/{linux,windows,macos}
cp "$libraries"/{libbridge.so,bridge.dll,libbridge.dylib} game/bin/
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
export_for Linux linux/Offangle.x86_64
export_for Windows windows/Offangle.exe
export_for macOS macos/Offangle.zip

for system in linux windows; do
  cp LICENSE.md "out/$system/LICENSE-Offangle.txt"
  cp out/licenses.txt "out/$system/LICENSES-packages.txt"
  cp "$tools/LICENSE.txt" "out/$system/LICENSE-Godot.txt"
  cp "$tools/COPYRIGHT.txt" "out/$system/LICENSES-Godot-parts.txt"
done
tar -C out --owner=0 --group=0 --transform 's/^linux/Offangle/' -czf dist/Offangle-linux.tar.gz linux
mv out/windows out/Offangle
(cd out && zip -qr ../dist/Offangle-windows.zip Offangle)
mv out/macos/Offangle.zip dist/Offangle-macos.zip
(cd out/linux && zip -q ../../dist/Offangle-macos.zip LICENSE*)
if [ -f "$libraries/offangle-server-linux" ]; then
  install -m 755 "$libraries/offangle-server-linux" dist/
fi
ls -l dist
