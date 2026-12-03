// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! `adapter!` documents the names its expansion reserves: the prefix
//! `__wavl`.  `src/adapter.rs` is read as text, as
//! `tests/quotes.rs` reads `src/lib.rs`.

// Text scans, which Miri has nothing to check in and runs without end on text
// this size: `tests/quotes.rs` says why.
#![cfg(not(miri))]

/// The words of the `__adapter` rules that start with two underscores.
fn double_underscore_words(src: &str) -> Vec<&str> {
    let body = &src[src.find("macro_rules! __adapter").unwrap()..];
    let mut words: Vec<&str> = body
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| word.starts_with("__"))
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// Every name the expansion declares after two underscores is under the
/// prefix `__wavl` that the paragraph reserves.
#[test]
fn every_double_underscore_name_the_expansion_declares_has_the_documented_prefix()
 {
    let src = include_str!("../src/adapter.rs");
    assert!(src.contains("`__wavl`"), "the documented prefix changed");
    let mut undocumented = Vec::new();
    for word in double_underscore_words(src) {
        if !word.starts_with("__wavl")
            && !matches!(word, "__adapter" | "__private")
        {
            undocumented.push(word);
        }
    }
    assert!(
        undocumented.is_empty(),
        "names outside the documented prefix: {undocumented:?}"
    );
}
