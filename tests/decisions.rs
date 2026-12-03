// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! What `docs/decisions.md` says of the paper's variants is what the
//! research notes record of it.  The notes (§8.1) say the safe-node
//! variant keeps the bounds and its point is locking, that top-down
//! rebalancing loses the two-rotation worst case and Theorem 4.3, and that
//! rebalancing with promotion loses Theorem 4.3.  `docs/` is not in the
//! package, so the package leaves this test out, as it does `limits.rs`.

#![cfg(not(miri))]

use std::fs;
use std::path::Path;

/// The text of the file of `docs/` named `file`, with each run of white
/// space made one space.
fn doc(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join(file);
    fs::read_to_string(path)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The part of `text` from the heading `from` to the next `## ` or `### `.
fn section<'a>(text: &'a str, from: &str) -> &'a str {
    let at = text.find(from).expect(from);
    let rest = &text[at + from.len()..];
    &rest[..rest.find(" #").unwrap_or(rest.len())]
}

#[test]
fn decision_4_does_not_say_the_safe_node_variant_loses_a_bound() {
    let notes = doc("research/wavl-paper.md");
    assert!(
        notes.contains("Safe-node rebalancing** (§4, p. 0:11): bottom-up steps run top-down from a safe node"),
        "the notes' account of the safe-node variant changed",
    );
    let decisions = doc("decisions.md");
    let four = section(&decisions, "### 4. No variants");
    assert!(!four.contains("safe-node or promotion"), "{four}");
    assert!(
        four.contains("The safe-node variant (paper §4) keeps the bounds"),
        "{four}"
    );
    assert!(four.contains("top-down rebalancing, which loses"), "{four}");
}

#[test]
fn decision_11_does_not_say_the_paper_takes_up_concurrency_only_there() {
    let decisions = doc("decisions.md");
    let eleven = section(&decisions, "### 11. No locks");
    assert!(!eleven.contains("only for its safe-node"), "{eleven}");
    assert!(eleven.contains("made for concurrency"), "{eleven}");
}
