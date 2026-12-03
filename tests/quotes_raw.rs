// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! What the comments of `src/raw.rs` quote from the paper is what
//! `docs/research/wavl-paper.md` records of it, as `tests/quotes.rs` does
//! for `src/lib.rs`.  Every passage in double quotes, split where "..."
//! leaves words out and at each sentence, is in the notes, but for
//! spacing and a final stop; the passages that are not the paper's, and
//! the sentences the notes abridge, are named below.  Reads `docs/`, which the package leaves out, as
//! `tests/decisions.rs` does.

#![cfg(not(miri))]

/// Passages in double quotes in `src/raw.rs` that are not the paper's.
const NOT_THE_PAPERS: [&str; 2] = [
    "Rank-Balanced Trees",
    "nothing but the tree may write its link",
];

/// Sentences of §4 (pp. 0:6-0:8 of the manuscript) that the notes abridge:
/// the first two, across a page break, to "the new node is a 0-child".
const ABRIDGED_IN_THE_NOTES: [&str; 3] = [
    "The third case violates the rank rule: the new node is a 0-child",
    "In this case we rebalance the tree as follows",
    "To finish the rebalancing in this case, and to do the rebalancing in the case of a deletion that produces a 3-child, let x be the 3-child, let y be its sibling, and proceed as follows",
];

/// Collapses runs of white space to one space, and writes the paper's
/// minus sign as a hyphen, as the notes and the comments may differ in
/// either.
fn squeeze(text: &str) -> String {
    text.replace('\u{2212}', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn passages_quoted_in_raw_rs_are_in_the_notes() {
    let notes = squeeze(
        &include_str!("../docs/research/wavl-paper.md")
            .replace("\n  - ", " ")
            .replace("\n- ", " ")
            .replace('"', ""),
    );
    let mut blocks: Vec<String> = Vec::new();
    let mut block = String::new();
    for line in include_str!("../src/raw.rs").lines() {
        if let Some(comment) = line.trim_start().strip_prefix("//") {
            block.push(' ');
            block.push_str(comment.trim_start_matches(['/', '!']));
        } else if !block.is_empty() {
            blocks.push(squeeze(&block));
            block.clear();
        }
    }
    let mut checked = 0;
    for block in blocks {
        for (at, quoted) in block.split('"').enumerate() {
            // Odd pieces lie between a pair of double quotes.
            if at % 2 == 0 {
                continue;
            }
            for part in quoted.split("...") {
                // `. ` ends a sentence; the stop that ends a quote is gone.
                for sentence in part.split(". ") {
                    let sentence = sentence.trim().trim_end_matches(['.', ',']);
                    if sentence.is_empty() || NOT_THE_PAPERS.contains(&quoted) {
                        continue;
                    }
                    assert!(
                        notes.contains(sentence)
                            || ABRIDGED_IN_THE_NOTES.contains(&sentence),
                        "not in the notes: {sentence}",
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 30, "only {checked} passages checked");
}
