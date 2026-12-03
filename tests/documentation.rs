// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! What the documentation promises.  `.github/workflows/lint.yml` says a
//! broken intra-doc link or a missing doc fails its build: a copy of the
//! crate with one undocumented public item fails `cargo doc`, which the
//! job runs (`--locked` apart, which bears on dependencies, of which there
//! are none), and one with that item documented passes it.  The text
//! checks below read the source of the comments they check, as
//! `tests/quotes.rs` reads the comments it compares with the paper.  The
//! build test spawns `cargo`, which Miri, that runs the suite as a whole,
//! does not offer.

#![cfg(all(target_os = "linux", not(miri)))]

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Copies the crate's manifest and source to a directory of its own,
/// appends `added` to the copy's `lib.rs`, and returns whether `cargo doc
/// --no-deps` documents the result.  The copy builds in a target directory
/// of its own, so it never waits on the build of this one.
fn documents(added: &str) -> bool {
    let at = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("documentation-{}", std::process::id()));
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::create_dir_all(at.join("src")).unwrap();
    for file in ["Cargo.toml", "Cargo.lock"] {
        if manifest.join(file).exists() {
            fs::copy(manifest.join(file), at.join(file)).unwrap();
        }
    }
    for entry in fs::read_dir(manifest.join("src")).unwrap() {
        let from = entry.unwrap().path();
        if from.extension().is_some_and(|ext| ext == "rs") {
            fs::copy(&from, at.join("src").join(from.file_name().unwrap()))
                .unwrap();
        }
    }
    let lib = fs::read_to_string(at.join("src/lib.rs")).unwrap();
    fs::write(at.join("src/lib.rs"), format!("{lib}{added}")).unwrap();
    let documented = Command::new("cargo")
        .args(["doc", "--no-deps"])
        .current_dir(&at)
        .env("CARGO_TARGET_DIR", at.join("target"))
        .output()
        .unwrap();
    fs::remove_dir_all(&at).unwrap();
    documented.status.success()
}

#[test]
fn a_missing_doc_fails_the_documentation_build() {
    assert!(
        !documents("\npub fn undocumented_by_the_check() {}\n"),
        "a missing doc passes the documentation build",
    );
    assert!(
        documents(
            "\n/// Documented for the check.\npub fn documented_by_the_check() {}\n"
        ),
        "a documented item fails the documentation build",
    );
    // lint.yml also says a broken intra-doc link fails the build, which
    // `warnings = "deny"` in Cargo.toml, copied here, brings about.
    assert!(
        !documents(
            "\n/// Links [`nowhere_at_all`].\npub fn linked_by_the_check() {}\n"
        ),
        "a broken intra-doc link passes the documentation build",
    );
    assert!(
        documents("\n/// Links [`Link`].\npub fn linked_by_the_check() {}\n"),
        "a working intra-doc link fails the documentation build",
    );
}

/// Returns where `needle` occurs in `haystack`, one byte at a time, as
/// `tests/quotes.rs` scans: the standard searchers do not finish under
/// Miri's Tree Borrows on text this size.
fn finds(haystack: &str, needle: &str) -> Vec<usize> {
    let (hay, pin) = (haystack.as_bytes(), needle.as_bytes());
    let mut at = Vec::new();
    if !pin.is_empty() && hay.len() >= pin.len() {
        for start in 0..=hay.len() - pin.len() {
            let mut matches = true;
            for (offset, byte) in pin.iter().enumerate() {
                if hay[start + offset] != *byte {
                    matches = false;
                    break;
                }
            }
            if matches {
                at.push(start);
            }
        }
    }
    at
}

/// Returns the words of `lines`, comment markers gone and one space
/// between words: a phrase may wrap over lines in the source.
fn prose<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let mut words = String::new();
    for line in lines {
        for word in line.trim().trim_start_matches('/').split_whitespace() {
            if !words.is_empty() {
                words.push(' ');
            }
            for letter in word.chars() {
                words.push(letter);
            }
        }
    }
    words
}

/// Returns the `///` comment block above the first line of `source` that
/// holds `marker`, the documentation of that item, as one line of words.
fn doc_block_above(source: &str, marker: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let mut at = 0;
    while at < lines.len() && !lines[at].contains(marker) {
        at += 1;
    }
    assert!(at < lines.len(), "no line holds {marker}");
    let mut doc: Vec<&str> = Vec::new();
    let mut above = at;
    while above > 0 {
        let line = lines[above - 1].trim_start();
        if line.starts_with("#[") {
            above -= 1;
        } else if line.starts_with("///") {
            above -= 1;
            doc.push(lines[above]);
        } else {
            break;
        }
    }
    doc.reverse();
    prose(doc.into_iter())
}

/// The debug check in `parent` panics for a removal's rebalancing and an
/// insertion's alike: both climb through `parent`, which rejects a parent
/// word of `None`.  The account of a removal in `tests/misuse.rs` must not
/// claim an asymmetry between the two rebalancings, that the removal stops
/// silently where an insertion panics.
#[test]
fn the_docs_do_not_claim_a_removal_stops_where_an_insertion_panics() {
    let misuse = prose(include_str!("misuse.rs").lines());
    assert!(
        finds(&misuse, "stops silently").is_empty(),
        "tests/misuse.rs still says a removal's rebalancing stops silently",
    );
}

/// `get_mut` hands out a `&mut` to the payload and debug builds panic when
/// the query's bytes lie in the payload it lends.  Its `# Panics` section
/// must say so, as `remove`'s says of its own debug checks.
#[test]
fn get_mut_documents_the_debug_check_of_its_query() {
    let lib = include_str!("../src/lib.rs");
    let doc = doc_block_above(lib, "pub fn get_mut");
    assert!(
        !finds(&doc, "the payload it lends").is_empty(),
        "get_mut's documentation does not name its debug check: {doc}",
    );
}

/// `pop_first` and `pop_last` hand out a `&'nodes mut` to the node and
/// debug builds panic when the head lies inside that node.  Their
/// documentation must say so, as `remove`'s `# Panics` says of the same
/// check.
#[test]
fn pops_document_the_debug_check_of_their_head() {
    let lib = include_str!("../src/lib.rs");
    for marker in ["pub fn pop_first(", "pub fn pop_last("] {
        let doc = doc_block_above(lib, marker);
        assert!(
            !finds(&doc, "the head lies inside").is_empty(),
            "{marker} documentation does not name its debug check: {doc}",
        );
    }
}
