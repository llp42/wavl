// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Misuse that debug builds catch, before the operation writes anything:
//! a node inserted while its link is on a tree, and a node removed by
//! pointer from a tree it is not on.  Release builds leave these checks
//! out, and the misuse is then undefined behaviour.

#![cfg(debug_assertions)]

use std::ptr::NonNull;
use wavl::{Link, WavlTree};

struct Item {
    key: u32,
    link: Link,
}

wavl::adapter!(ItemLink = Item { link, key key: u32 });

const fn item(key: u32) -> Item {
    Item {
        key,
        link: Link::new(),
    }
}

#[test]
#[should_panic(expected = "wavl tree: the link is already on a tree")]
fn inserting_a_node_that_is_on_a_tree_panics() {
    let mut node = item(1);
    let pointer = NonNull::from(&mut node);
    let mut first = WavlTree::<ItemLink>::new();
    let mut second = WavlTree::<ItemLink>::new();
    // SAFETY: the node outlives both trees; the second insertion breaks
    // the contract, and the check catches it before it writes anything.
    unsafe {
        assert!(first.insert_ptr(pointer).is_ok());
        let _ = second.insert_ptr(pointer);
    }
}

#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn removing_a_node_that_is_on_no_tree_panics() {
    let mut other = item(1);
    let mut node = item(2);
    let mut tree = WavlTree::<ItemLink>::new();
    assert!(tree.insert(&mut other).is_ok());
    // SAFETY: breaks the contract, which the check catches before it
    // writes anything.
    unsafe { tree.remove_node_ptr(NonNull::from(&mut node)) };
}

#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn removing_a_node_from_another_tree_panics() {
    let mut mine = item(1);
    let mut theirs = item(2);
    let pointer = NonNull::from(&mut theirs);
    let mut tree = WavlTree::<ItemLink>::new();
    let mut other = WavlTree::<ItemLink>::new();
    assert!(tree.insert(&mut mine).is_ok());
    // SAFETY: the node outlives both trees; removing it from the wrong one
    // breaks the contract, and the check catches it before it writes
    // anything.
    unsafe {
        assert!(other.insert_ptr(pointer).is_ok());
        tree.remove_node_ptr(pointer);
    }
}
