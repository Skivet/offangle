//! Players and servers must run the same rules. This makes a number out of the
//! source code of both, so different builds refuse each other instead of
//! misbehaving.

use std::path::Path;

fn main() {
    let mut files = Vec::new();
    for folder in ["src", "../sim/src"] {
        println!("cargo:rerun-if-changed={folder}");
        let entries = std::fs::read_dir(Path::new(folder)).expect("source folder");
        files.extend(entries.map(|entry| entry.expect("source file").path()));
    }
    files.sort_by_key(|path| path.file_name().map(|name| name.to_owned()));

    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for file in files {
        // Line endings differ between systems.
        let text = std::fs::read(file).expect("source file");
        for byte in text.into_iter().filter(|b| *b != b'\r') {
            hash = (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=RULES_VERSION={hash}");
}
