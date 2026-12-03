// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The rendered documentation has no link that names a path where an
//! address belongs.  A link to a hidden item, such as the macro
//! `__adapter!` once was in the `# Safety` section of `Payload`, comes out
//! as `href="crate::__adapter"`, because rustdoc renders no page for a
//! hidden item, and `cargo doc` does not warn about it.

#![cfg(all(target_os = "linux", not(miri)))]

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Returns the directory `cargo doc` wrote the crate's pages to: under
/// `at/doc`, or under `at/<triple>/doc` when a target is configured.
fn pages(at: &Path) -> std::path::PathBuf {
    let plain = at.join("doc/wavl");
    if plain.is_dir() {
        return plain;
    }
    fs::read_dir(at)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("doc/wavl"))
        .find(|path| path.is_dir())
        .expect("the pages of the crate")
}

#[test]
fn no_rendered_link_is_an_unresolved_path() {
    let at = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("doc-links-{}", std::process::id()));
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let docs = Command::new(cargo)
        .args(["doc", "--no-deps", "--manifest-path"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &at)
        .output()
        .unwrap();
    let mut dead = Vec::new();
    if docs.status.success() {
        let mut dirs = vec![pages(&at)];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|ext| ext == "html") {
                    let html = fs::read_to_string(&path).unwrap();
                    for part in html.split("href=\"").skip(1) {
                        let target = part.split('"').next().unwrap();
                        if target.starts_with("crate::")
                            || target.starts_with("self::")
                        {
                            dead.push(format!("{}: {target}", path.display()));
                        }
                    }
                }
            }
        }
    }
    fs::remove_dir_all(&at).unwrap();
    assert!(
        docs.status.success(),
        "cargo doc failed: {}",
        String::from_utf8_lossy(&docs.stderr),
    );
    assert!(
        dead.is_empty(),
        "unresolved links in the rendered docs: {dead:#?}",
    );
}
