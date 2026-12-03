// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The docs say a head is `repr(C)`, "the root's link, then the
//! number of nodes, two words" (src/lib.rs, README: "A two-word head: the root
//! and the number of nodes"), and "four words" for a link.  No test holds
//! either would hold if a field moved or one were added.

use core::mem::size_of;
use wavl::{Link, WavlTree};

struct Item {
    link: Link,
    key: u32,
}
wavl::adapter!(ItemLink = Item { link, key key: u32 });

#[test]
fn a_head_is_the_root_then_the_count_and_a_link_is_four_words() {
    assert_eq!(
        size_of::<WavlTree<'static, ItemLink>>(),
        2 * size_of::<usize>()
    );
    assert_eq!(size_of::<Link>(), 4 * size_of::<usize>());
    let mut node = Item {
        link: Link::new(),
        key: 1,
    };
    let at = (&raw const node.link).addr();
    let mut tree = WavlTree::<ItemLink>::new();
    assert!(tree.insert(&mut node).is_ok());
    // SAFETY: a head is `repr(C)` and two words, which is what is tested.
    let words = unsafe {
        (&raw const tree)
            .cast::<usize>()
            .cast::<[usize; 2]>()
            .read()
    };
    assert_eq!(words, [at, 1]);
}
