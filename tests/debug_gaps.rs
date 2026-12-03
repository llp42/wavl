// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Documented debug panics, each reached once.
#![cfg(debug_assertions)]

use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use wavl::{Link, WavlTree};

struct Headed {
    link: Link,
    key: u32,
    head: ManuallyDrop<WavlTree<'static, HeadedLink>>,
}
wavl::adapter!(HeadedLink = Headed { link, key key: u32 });

const fn headed() -> Headed {
    Headed {
        link: Link::new(),
        key: 2,
        head: ManuallyDrop::new(WavlTree::new()),
    }
}

/// Puts the head of a boxed node inside the node, on its own tree.  The
/// box must not move afterwards: the tree keeps pointers into it.
///
/// # Safety
///
/// The node is live, aligned and on no tree; holding the head inside it is
/// the misuse under test.
unsafe fn holds_its_own_head(node: &mut Box<Headed>) {
    let here = NonNull::from(&mut **node);
    // SAFETY: the caller's; the node is reached through `here` alone.
    assert!(unsafe { (*here.as_ptr()).head.insert_ptr(here) }.is_ok());
}

/// `pop_last` documents: "Debug builds panic when the head lies inside the
/// node that leaves."
#[test]
#[should_panic(expected = "wavl tree: the head is inside the node that leaves")]
fn popping_the_last_node_that_holds_the_head_panics() {
    let mut node = Box::new(headed());
    // SAFETY: as documented above.
    unsafe { holds_its_own_head(&mut node) };
    let _ = node.head.pop_last();
}

/// `remove` documents: "Debug builds also panic ... when the head lies
/// inside it."
#[test]
#[should_panic(expected = "wavl tree: the head is inside the node that leaves")]
fn removing_a_node_that_holds_the_head_panics() {
    let mut node = Box::new(headed());
    // SAFETY: as documented above.
    unsafe { holds_its_own_head(&mut node) };
    let _ = node.head.remove(&2);
}

struct Plain {
    link: Link,
    key: u32,
}
wavl::adapter!(PlainLink = Plain { link, key key: u32 });

/// `insert` documents: "In debug builds, when the node's link is marked as
/// on a tree."  Safe code reaches it: a forgotten tree leaves its nodes
/// marked as linked (`Link::is_linked`).
#[test]
#[should_panic(expected = "wavl tree: the link is already on a tree")]
fn inserting_a_node_a_forgotten_tree_left_linked_panics() {
    let mut node = Plain {
        link: Link::new(),
        key: 1,
    };
    let mut first = WavlTree::<PlainLink>::new();
    assert!(first.insert(&mut node).is_ok());
    std::mem::forget(first);
    let mut second = WavlTree::<PlainLink>::new();
    let _ = second.insert(&mut node);
}
