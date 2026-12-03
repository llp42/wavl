// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The checks `adapter!` runs at compile time answer at run time too, both
//! ways, so that coverage reaches them.

use wavl::__private::{
    aligned, check_key, check_payload, key_offset, link_offset, payload_offset,
};
use wavl::{Link, WavlTree};

/// A node with a link, a key and a payload, apart.
struct Node {
    link: Link,
    key: u64,
    hits: u32,
}

wavl::adapter!(NodeLink = Node { link, key key: u64, mut hits: u32 });

/// A generic node, whose adapters below overlap their fields; a generic
/// adapter is checked only where the tree reads a key or lends a payload.
struct Wrapped<T> {
    link: Link,
    key: u64,
    extra: T,
}

wavl::adapter!(KeyOverLink<T> = Wrapped<T> { link, key link: Link });
wavl::adapter!(PayloadOverLink<T> = Wrapped<T> { link, key key: u64, mut link: Link });
wavl::adapter!(PayloadOverKey<T> = Wrapped<T> { link, key key: u64, mut key: u64 });

#[test]
fn the_compile_time_checks_answer_at_run_time() {
    assert!(aligned::<Node, Link>(0));
    assert!(!aligned::<Node, Link>(1));
    assert!(!aligned::<u8, Link>(0));
    assert_eq!(link_offset::<Node>(0, 0), 0);
    assert_eq!(key_offset::<Node, u64>(8, 8), 8);
    assert_eq!(payload_offset::<Node, u32>(16, 16), 16);
    check_key::<NodeLink>();
    check_payload::<NodeLink>();
    let node = Node {
        link: Link::new(),
        key: 1,
        hits: 2,
    };
    let wrapped = Wrapped {
        link: Link::new(),
        key: 3,
        extra: 7_u8,
    };
    assert!(!node.link.is_linked() && node.key == 1 && node.hits == 2);
    assert!(
        !wrapped.link.is_linked() && wrapped.key == 3 && wrapped.extra == 7
    );
}

/// A tree of a generic adapter whose key overlaps its link compiles while
/// it reads no key: it is created, walked, popped and cleared, and so never
/// holds a node.  The check runs where the tree first reads a key, which
/// the `compile_fail` doctests of `adapter!` show.
#[test]
fn a_generic_adapter_is_checked_where_the_tree_reads_a_key() {
    let mut tree = WavlTree::<KeyOverLink<u8>>::new();
    assert!(tree.first().is_none() && tree.last_ptr().is_none());
    assert_eq!(tree.iter().len(), 0);
    assert!(tree.pop_first().is_none());
    tree.clear();
    assert!(tree.is_empty());
}

#[test]
#[should_panic(expected = "wavl: the key overlaps the link")]
fn an_overlapping_key_fails_its_check() {
    check_key::<KeyOverLink<u8>>();
}

#[test]
#[should_panic(expected = "wavl: the payload overlaps the link")]
fn a_payload_over_the_link_fails_its_check() {
    check_payload::<PayloadOverLink<u8>>();
}

#[test]
#[should_panic(expected = "wavl: the payload overlaps the key")]
fn a_payload_over_the_key_fails_its_check() {
    check_payload::<PayloadOverKey<u8>>();
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the link is not aligned in every node"
)]
fn an_unaligned_link_fails_its_check() {
    assert_eq!(link_offset::<u8>(0, 0), 0);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the key is not aligned in every node"
)]
fn an_unaligned_key_fails_its_check() {
    assert_eq!(key_offset::<Node, u64>(1, 1), 1);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the payload is not aligned in every node"
)]
fn an_unaligned_payload_fails_its_check() {
    assert_eq!(payload_offset::<Node, u32>(1, 1), 1);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the key through a deref"
)]
fn a_key_reached_through_a_deref_fails_its_check() {
    assert_eq!(key_offset::<Node, u64>(8, 0), 8);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the link through a deref"
)]
fn a_link_reached_through_a_deref_fails_its_check() {
    assert_eq!(link_offset::<Node>(8, 0), 8);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the link through a deref"
)]
fn a_link_at_a_negative_place_fails_its_check() {
    assert_eq!(link_offset::<Node>(usize::MAX, -1), usize::MAX);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the payload through a deref"
)]
fn a_payload_reached_through_a_deref_fails_its_check() {
    assert_eq!(payload_offset::<Node, u32>(16, 0), 16);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the payload through a deref"
)]
fn a_payload_at_a_negative_place_fails_its_check() {
    assert_eq!(payload_offset::<Node, u32>(usize::MAX, -1), usize::MAX);
}

#[test]
#[should_panic(
    expected = "wavl::adapter!: the path reaches the key through a deref"
)]
fn a_key_at_a_negative_place_fails_its_check() {
    assert_eq!(key_offset::<Node, u64>(usize::MAX, -1), usize::MAX);
}
