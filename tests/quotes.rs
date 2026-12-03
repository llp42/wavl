// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! What the comments of `src/lib.rs` quote from the paper's §2 is what the
//! paper says.

/// The paper's §2 on searching and inserting (authors' manuscript,
/// p. 0:3), as far as the comments of `src/lib.rs` quote it.
const SECTION_2: &str = "If they are equal, we have found the desired item. \
    If the search key is less, respectively greater than that of the item in \
    the root, we search recursively in the left, respectively right subtree \
    of the root. [...] To insert a new item into such a tree, we first do a \
    search on its key. When the search reaches a missing node, we replace \
    this node with a node containing the new item.";

/// Each passage in double quotes that a comment of `src/lib.rs` cites as
/// "(§2)", split where "..." leaves words out, is in the paper, but for its
/// spacing and a final stop.
///
/// Miri skips it: the test compares text and runs no unsafe code, and Miri's
/// Tree Borrows takes minutes over the 46 KiB of `src/lib.rs` that it reads,
/// which is most of the 600 seconds that `limit.sh` gives a whole run.
#[test]
#[cfg_attr(miri, ignore = "compares text, and Tree Borrows is too slow at it")]
fn passages_quoted_from_section_2_are_the_papers_words() {
    // Stepwise collects, a character-by-character join and the scan below:
    // a fused chain over the source, a slice-by-slice copy out of it and
    // the standard searchers on text this size grow without end under
    // Miri's Tree Borrows, which costs the standard library nothing here.
    //
    // Only the runs of comment lines that cite "(§2)" are scanned: a
    // passage is quoted in the run that cites it, and the rest of the
    // comments is most of the text, which the scan below pays for byte by
    // byte under Miri.
    let lines: Vec<&str> = include_str!("../src/lib.rs").lines().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let mut cites = false;
    for line in lines.iter().copied().chain([""]) {
        if let Some(text) = line.trim_start().strip_prefix("//") {
            cites |= text.contains("(§2)");
            run.push(text);
        } else {
            if cites {
                kept.extend(run.iter().copied());
            }
            run.clear();
            cites = false;
        }
    }
    let mut words: Vec<&str> = Vec::new();
    for line in kept {
        words.extend(line.trim_start_matches('/').split_whitespace());
    }
    let mut comments = String::new();
    for word in words {
        if !comments.is_empty() {
            comments.push(' ');
        }
        for letter in word.chars() {
            comments.push(letter);
        }
    }
    // Each text but the last ends with a passage, after its first quote.
    let marks = finds(&comments, "\" (§2)");
    assert!(!marks.is_empty(), "no comment quotes §2");
    let mut text_at = 0;
    for mark in marks {
        let text = &comments[text_at..mark];
        text_at = mark + "\" (§2)".len();
        let passage = finds(text, "\"")
            .pop()
            .map_or(text, |quote| &text[quote + 1..]);
        let cuts = finds(passage, "...");
        let mut part_at = 0;
        for cut in cuts.iter().copied().chain([passage.len()]) {
            let part = passage[part_at..cut].trim().trim_end_matches('.');
            part_at = cut + "...".len();
            assert!(
                part.is_empty() || !finds(SECTION_2, part).is_empty(),
                "not in the paper: {part}",
            );
        }
    }
}

/// Returns where `needle` occurs in `haystack`.  It stands in for
/// `str::split` and `str::contains`, whose searches the run above cannot
/// finish under Miri's Tree Borrows.
fn finds(haystack: &str, needle: &str) -> Vec<usize> {
    let (hay, pin) = (haystack.as_bytes(), needle.as_bytes());
    let mut at = Vec::new();
    if !pin.is_empty() && hay.len() >= pin.len() {
        for start in 0..=hay.len() - pin.len() {
            // One index at a time: a slice per window, like a copy per
            // word, grows without end under Miri's Tree Borrows.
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
