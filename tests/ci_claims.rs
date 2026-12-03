// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! What the README's "Development" section says CI runs is what the
//! workflows run: each command of its `sh` block, with its Miri flags and
//! arguments, is a step of a workflow, the nightly it names is the one the
//! workflows pin, and the Rust version it names is `rust-version` in
//! `Cargo.toml` and the toolchain `setup-rust` pins.  Reads `.github`,
//! which the package leaves out, as `tests/limits.rs` does.

#![cfg(all(target_os = "linux", not(miri)))]

use std::fs;
use std::path::Path;

fn read(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap()
}

/// The text of every workflow, one string.
fn workflows() -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows");
    let mut all = String::new();
    for entry in fs::read_dir(dir).unwrap() {
        all.push_str(&fs::read_to_string(entry.unwrap().path()).unwrap());
    }
    all
}

/// The lines of the README's first `sh` block.
fn development() -> Vec<String> {
    let readme = read("README.md");
    let mut lines = readme.lines().skip_while(|line| *line != "```sh");
    assert!(lines.next().is_some(), "the README has no sh block");
    lines
        .take_while(|line| *line != "```")
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_command_of_the_readme_is_a_step_of_a_workflow() {
    let text = workflows();
    let block = development();
    let nightly = block
        .iter()
        .find_map(|line| line.strip_prefix("nightly=+"))
        .expect("the README names a nightly");
    let strict = block
        .iter()
        .find_map(|line| line.strip_prefix("strict="))
        .expect("the README names the strict flag");
    let mut checked = 0;
    for line in &block {
        let line = line.split('#').next().unwrap().trim();
        let plain = line.starts_with("cargo ") || line.starts_with("python3 ");
        if plain && !line.contains("miri setup") {
            let command = line.replace("$nightly ", "");
            assert!(
                text.contains(&command),
                "the README says CI runs `{command}`, and no workflow does",
            );
            checked += 1;
        } else if let Some(rest) = line.strip_prefix("MIRIFLAGS=") {
            // `MIRIFLAGS="$strict -Zmiri-..." $miri --target x` or
            // `MIRIFLAGS=$strict $miri --release`.
            let (flags, args) = rest.split_once("$miri").unwrap();
            let flags =
                flags.trim().trim_matches('"').replace("$strict", strict);
            let args = args.trim();
            let entry = format!("flags: {flags}\n");
            let found = text.match_indices(&entry).any(|(at, _)| {
                let next = text[at + entry.len()..]
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim();
                if args.is_empty() {
                    !next.starts_with("args:")
                } else {
                    next == format!("args: {args}")
                }
            });
            assert!(
                found,
                "no workflow runs Miri with {flags} and `{args}`, as the README says",
            );
            checked += 1;
        }
    }
    assert!(checked >= 12, "only {checked} commands checked");
    // Every nightly the workflows name is the README's.
    for line in text.lines().filter(|line| line.contains("nightly-")) {
        assert!(
            line.contains(nightly),
            "a workflow pins another nightly than the README's {nightly}: {line}",
        );
    }
    assert!(text.contains(&format!("toolchain: {nightly}")));
}

#[test]
fn the_readme_names_the_toolchain_cargo_toml_and_ci_pin() {
    let manifest = read("Cargo.toml");
    let version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = "))
        .expect("a rust-version")
        .trim_matches('"');
    assert!(
        read("README.md").contains(&format!("Rust {version}. The crate")),
        "the README names another minimum Rust than {version}",
    );
    assert!(
        read(".github/actions/setup-rust/action.yml")
            .contains(&format!("default: \"{version}.0\"")),
        "CI's stable toolchain is not {version}.0",
    );
}
