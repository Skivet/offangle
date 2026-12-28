#!/bin/bash
# Downloads Godot and what it needs to export the game to a folder.
#   GODOT=4.8-stable release/get_godot.sh FOLDER
set -euo pipefail
mkdir -p "$1" && cd "$1"
here=$PWD
from=https://github.com/godotengine/godot/releases/download/$GODOT
curl -fsSLO $from/SHA512-SUMS.txt
for file in Godot_v${GODOT}_linux.x86_64.zip Godot_v${GODOT}_export_templates.tpz; do
  curl -fsSLO $from/$file
  grep " $file\$" SHA512-SUMS.txt | sha512sum -c
  unzip -q $file && rm $file
done
mv Godot_v${GODOT}_linux.x86_64 godot
cd templates && ls | grep -vxE "linux_release.x86_64|windows_release_x86_64.exe|macos.zip|version.txt" | xargs -d '\n' rm -rf
for file in LICENSE COPYRIGHT; do
  curl -fsSL -o "$here/$file.txt" https://raw.githubusercontent.com/godotengine/godot/$GODOT/$file.txt
done
