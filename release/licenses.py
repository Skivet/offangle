"""Collects the licences of all Rust packages in the game into one text."""

import json
import pathlib
import subprocess

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked"]))
own = set(metadata["workspace_members"])
print("Offangle contains the Rust packages below. Their source code is at")
print("https://crates.io under the names given here.\n")
for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    if package["id"] in own:
        continue
    print("=" * 72)
    print(package["name"], package["version"], "-", package["license"])
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            print(f"\n--- {file.name}\n")
            print(file.read_text(errors="replace").strip())
    print()
