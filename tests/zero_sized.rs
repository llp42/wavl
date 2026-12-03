// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! A zero-sized key or payload has no bytes, so it overlaps nothing: the
//! compile-time check that a payload lies apart from the key says so too,
//! as the debug check of a query does.
use std::ptr::NonNull;
use wavl::{Link, WavlTree};

#[repr(C)]
struct Pair {
    x: u64,
    z: (),
    y: u64,
}

#[repr(C)]
struct Node {
    link: Link,
    pair: Pair,
}

// payload = the whole `pair` (16 bytes at offset 32), key = the ZST `pair.z` inside it (offset 40).
wavl::adapter!(NodeLink = Node { link, key pair.z: (), mut pair: Pair });

#[test]
fn zst_key_inside_the_payload_range_is_accepted() {
    let mut n = Node {
        link: Link::new(),
        pair: Pair { x: 1, z: (), y: 2 },
    };
    let mut t = WavlTree::<NodeLink>::new();
    assert!(t.insert(&mut n).is_ok());
    assert!(t.first_mut().is_some());
}

/// A zero-sized payload sits strictly inside the bytes of the query: no byte
/// is lent, so nothing overlaps.  The query is the two bytes `c0`, `c1` around
/// the payload, equal to the key's.
#[repr(C)]
struct Zst {
    link: Link,
    key: [u8; 2],
    c0: u8,
    tag: (),
    c1: u8,
}
wavl::adapter!(ZstLink = Zst { link, key key: [u8; 2], mut tag: () });

#[test]
fn a_zero_sized_payload_inside_the_query_is_no_overlap() {
    let mut node = Zst {
        link: Link::new(),
        key: [1, 2],
        c0: 1,
        tag: (),
        c1: 2,
    };
    let p = NonNull::from(&mut node);
    let mut tree = WavlTree::<ZstLink>::new();
    // SAFETY: node live.
    unsafe { assert!(tree.insert_ptr(p).is_ok()) };
    // SAFETY: reads two bytes of the live node that nothing writes.
    let query: &[u8] =
        unsafe { std::slice::from_raw_parts(&raw const (*p.as_ptr()).c0, 2) };
    assert!(tree.get_mut(query).is_some());
}

/// The key is a whole pair, and the payload is the zero-sized field inside
/// it: a zero-sized payload has no bytes, so it lies apart from the key's,
/// as `adapter.rs`'s `apart` says of a zero-sized place.  The test above
/// has the zero-sized place as the key, inside the payload.
#[repr(C)]
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct KeyPair {
    x: u64,
    z: (),
    y: u64,
}

#[repr(C)]
struct KeyedNode {
    link: Link,
    pair: KeyPair,
}

// key = the whole `pair` (16 bytes at offset 32), payload = the ZST `pair.z` inside it (offset 40).
wavl::adapter!(KeyedNodeLink = KeyedNode { link, key pair: KeyPair, mut pair.z: () });

#[test]
fn zst_payload_inside_the_key_range_is_accepted() {
    let mut n = KeyedNode {
        link: Link::new(),
        pair: KeyPair { x: 1, z: (), y: 2 },
    };
    let mut t = WavlTree::<KeyedNodeLink>::new();
    assert!(t.insert(&mut n).is_ok());
    assert!(t.first_mut().is_some());
}
