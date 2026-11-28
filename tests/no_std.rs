// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! `adapter!` in a `no_std` crate that puts itself under the name `std`.
//! `hygiene.rs` catches a `::core` path in the expansion, and this test a
//! `::std` one, which would fail every `no_std` user and resolve, like
//! `::core`, in the caller's crate, which can shadow it.

#![no_std]
#![forbid(unsafe_code)]

// The macro must not resolve anything through this crate: if its
// expansion named `::std`, this crate would be used and the expectation
// unfulfilled, and the expansion would not find `std::mem`.
#[expect(
    unused_extern_crates,
    reason = "adapter! must name nothing through the caller's `std`"
)]
extern crate self as std;

use wavl::{Link, WavlTree};

/// A node with a payload.
struct Node {
    link: Link,
    key: u32,
    hits: u32,
}

wavl::adapter!(NodeLink = Node { link, key key: u32, mut hits: u32 });

#[test]
fn adapters_need_no_std() {
    let mut nodes = [2, 1].map(|key| Node {
        link: Link::new(),
        key,
        hits: 0,
    });
    let mut tree = WavlTree::<'_, NodeLink>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    for hits in &mut tree {
        *hits = hits.wrapping_add(10);
    }
    assert_eq!(
        tree.pop_last().map(|node| (node.key, node.hits)),
        Some((2, 10))
    );
    assert_eq!(tree.first().map(|node| node.key), Some(1));
}
