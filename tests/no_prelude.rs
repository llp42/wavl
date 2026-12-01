// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! `adapter!` in a crate without the standard prelude: the expansion names
//! what it takes from `core` through `$crate`, `Sized` and the derives
//! included, since a bare name would not resolve here.

#![no_implicit_prelude]

use ::wavl::{Link, WavlTree};

/// A node with a payload.
struct Node {
    key: u32,
    link: Link,
    hits: u32,
}

::wavl::adapter!(NodeLink = Node { link, key key: u32, mut hits: u32 });

#[test]
fn adapters_need_no_prelude() {
    let mut node = Node {
        key: 1,
        link: Link::new(),
        hits: 7,
    };
    let mut tree = WavlTree::<'_, NodeLink>::new();
    ::std::assert!(tree.insert(&mut node).is_ok());
    ::std::assert_eq!(
        tree.first_mut().copied(),
        ::std::option::Option::Some(7)
    );
}
