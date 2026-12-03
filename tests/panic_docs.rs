// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Every public method of `WavlTree` that has a debug-build panic names it
//! in a `# Panics` section, as `tests/documentation.rs` checks for `get_mut`
//! and the pops.  `first_mut`, `last_mut`, `get_mut` and `iter_mut` all call
//! `assert_the_head_is_outside_the_payload`, which panics in debug builds
//! when the head lies inside the payload they lend.

// Text scans, which Miri has nothing to check in and runs without end on text
// this size: `tests/quotes.rs` says why.
#![cfg(not(miri))]

/// Returns the `///` block above the first line of `source` that holds
/// `marker`, with the comment markers dropped.
fn doc_block_above(source: &str, marker: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let at = lines.iter().position(|l| l.contains(marker)).expect(marker);
    let mut doc: Vec<&str> = Vec::new();
    let mut above = at;
    while above > 0 {
        let line = lines[above - 1].trim_start();
        if line.starts_with("#[") {
            above -= 1;
        } else if line.starts_with("///") {
            above -= 1;
            doc.push(line.trim_start_matches('/').trim());
        } else {
            break;
        }
    }
    doc.reverse();
    doc.join(" ")
}

#[test]
fn the_payload_lenders_document_their_head_check() {
    let lib = include_str!("../src/lib.rs");
    for marker in [
        "pub fn first_mut(",
        "pub fn last_mut(",
        "pub fn get_mut<",
        "pub fn iter_mut(",
    ] {
        let doc = doc_block_above(lib, marker);
        assert!(
            doc.contains("the head lies inside"),
            "{marker}: no debug panic for the head inside the payload is documented: {doc}",
        );
    }
}

/// The crate docs and the README both list what debug builds check, and
/// list the checks of the head, of a query and of a leaving node's parent.
#[test]
fn the_lists_of_debug_checks_name_the_parent_the_query_and_the_head() {
    let lib: String = include_str!("../src/lib.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("//!"))
        .collect::<Vec<_>>()
        .join(" ");
    let readme = include_str!("../README.md").replace('\n', " ");
    for (name, text) in
        [("src/lib.rs", lib.as_str()), ("README.md", readme.as_str())]
    {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for claim in [
            "its parent's child",
            "a query lies outside",
            "the head does too",
            "a walk finds a node after the one it yielded",
        ] {
            assert!(text.contains(claim), "{name} does not list: {claim}");
        }
    }
}

/// `clear` documents its debug panic on an overwritten link, and that
/// dropping the tree does not check.
#[test]
fn clear_documents_its_check_of_overwritten_links() {
    let doc = doc_block_above(include_str!("../src/lib.rs"), "pub fn clear(");
    assert!(doc.contains("overwritten while linked"), "{doc}");
    assert!(doc.contains("Dropping the tree does not"), "{doc}");
}

/// The overwritten-link checks of the walks reach every method below
/// (`tests/misuse.rs` proves it for `pop_first_ptr`, `insert` and
/// `remove_node_ptr`), so each names them in its `# Panics`.
#[test]
fn every_method_that_reaches_an_overwritten_link_check_documents_it() {
    let lib = include_str!("../src/lib.rs");
    let mut missing = Vec::new();
    for marker in [
        "pub fn pop_first(",
        "pub fn pop_last(",
        "pub fn pop_first_ptr(",
        "pub fn pop_last_ptr(",
        "pub unsafe fn remove_node_ptr(",
        "pub fn insert(",
        "pub unsafe fn insert_ptr(",
        "pub fn remove<",
        "pub fn remove_ptr<",
    ] {
        let doc = doc_block_above(lib, marker);
        if !(doc.contains("# Panics")
            && doc.contains(
                "the walk meets a link that was overwritten while linked",
            ))
        {
            missing.push(marker);
        }
    }
    assert!(
        missing.is_empty(),
        "no debug panic for an overwritten link is documented on: {missing:?}",
    );
}
