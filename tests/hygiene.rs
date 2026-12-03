// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! `adapter!` in a crate that puts itself under the name `core`.  A path
//! through `::core` resolves in the caller's crate, so through it a crate
//! with an `offset_of!` that lies could make an adapter step past the end
//! of a node, from safe code, and one with an `assert!` that checks
//! nothing could let a packed node through.  The macro names everything
//! through `$crate`, so this crate's `core` changes nothing.

#![forbid(unsafe_code)]

// The macro must not resolve anything through this crate: if its
// expansion named `::core`, this crate would be used and the
// expectation unfulfilled, and the expansion would not find `core::mem`.
#[expect(
    unused_extern_crates,
    reason = "adapter! must name nothing through the caller's `core`"
)]
extern crate self as core;

use wavl::{Adapter, Link, Payload, WavlTree};

/// A node whose link is neither its first nor its last field.
struct Node {
    key: u64,
    link: Link,
    hits: u32,
}

wavl::adapter!(NodeLink = Node { link, key key: u64, mut hits: u32 });

#[test]
fn adapters_ignore_a_crate_named_core() {
    assert_eq!(
        (
            <NodeLink as Adapter>::OFFSET,
            <NodeLink as Adapter>::KEY_OFFSET,
            <NodeLink as Payload>::PAYLOAD_OFFSET
        ),
        (
            std::mem::offset_of!(Node, link),
            std::mem::offset_of!(Node, key),
            std::mem::offset_of!(Node, hits)
        )
    );
    let mut nodes = [2, 1].map(|key| Node {
        key,
        link: Link::new(),
        hits: 0,
    });
    let mut tree = WavlTree::<'_, NodeLink>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    for hits in &mut tree {
        *hits = hits.wrapping_add(1);
    }
    let seen: Vec<(u64, u32)> =
        tree.iter().map(|node| (node.key, node.hits)).collect();
    assert_eq!(seen, [(1, 1), (2, 1)]);
    assert_eq!(tree.pop_last().map(|node| node.key), Some(2));
}

/// A bound outside the prefix `__wavl` that `adapter!` reserves: its `W` is
/// a capital.
trait __WavlHeaders {}

impl __WavlHeaders for u8 {}

/// A node of any type that keeps the bound.
struct Bounded<T> {
    key: u32,
    link: Link,
    extra: T,
}

wavl::adapter!(
    BoundedLink<T> = Bounded<T> { link, key key: u32 } where T: __WavlHeaders
);

#[test]
fn adapters_take_names_outside_the_reserved_prefix() {
    let mut node = Bounded {
        key: 1,
        link: Link::new(),
        extra: 2_u8,
    };
    let mut tree = WavlTree::<'_, BoundedLink<u8>>::new();
    assert!(tree.insert(&mut node).is_ok());
    let seen = tree.first().map(|node| (node.key, node.extra));
    assert_eq!(seen, Some((1, 2)));
}

/// A bound that ends the way a hand-written one may, with a comma.
trait Marker {}

impl Marker for u8 {}

/// A node with a payload, of any type that keeps the bound.
struct Loaded<T> {
    key: u32,
    link: Link,
    hits: u32,
    extra: T,
}

wavl::adapter!(
    LoadedLink<T> = Loaded<T> { link, key key: u32, mut hits: u32 } where T: Marker,
);

#[test]
fn adapters_with_a_payload_take_bounds_that_end_in_a_comma() {
    let mut node = Loaded {
        key: 1,
        link: Link::new(),
        hits: 7,
        extra: 2_u8,
    };
    let mut tree = WavlTree::<'_, LoadedLink<u8>>::new();
    assert!(tree.insert(&mut node).is_ok());
    assert_eq!(tree.first_mut().copied(), Some(7));
    assert_eq!(tree.first().map(|node| node.extra), Some(2));
}

/// A caller's `Sized`, which the expansion must not pick up.
mod shadowed {
    use wavl::{Link, WavlTree};

    /// Shadows the prelude's `Sized`, which nothing implements.
    #[allow(dead_code, reason = "only its name matters")]
    trait Sized {}

    /// A node with a payload.
    struct Node {
        key: u32,
        link: Link,
        hits: u32,
    }

    wavl::adapter!(NodeLink = Node { link, key key: u32, mut hits: u32 });

    #[test]
    fn adapters_ignore_a_sized_of_the_callers() {
        let mut node = Node {
            key: 1,
            link: Link::new(),
            hits: 7,
        };
        let mut tree = WavlTree::<'_, NodeLink>::new();
        assert!(tree.insert(&mut node).is_ok());
        assert_eq!(tree.first_mut().copied(), Some(7));
    }
}

/// A node of any type, lifetime and length.
struct Touching<'a, T, const N: usize> {
    key: u32,
    link: Link,
    extra: (&'a T, [u8; N]),
}

// The `>` touches the `=`, which the lexer reads as the one token `>=`.
wavl::adapter!(TouchingLink<'a, T, const N: usize>= Touching<'a, T, N> { link, key key: u32 });

#[test]
fn parameters_may_touch_the_equals_sign() {
    let value = 3_u8;
    let mut node = Touching {
        key: 1,
        link: Link::new(),
        extra: (&value, [0_u8; 2]),
    };
    let mut tree = WavlTree::<'_, TouchingLink<'_, u8, 2>>::new();
    assert!(tree.insert(&mut node).is_ok());
    assert_eq!(tree.first().map(|node| node.extra.0), Some(&3));
}

/// A type alias a const parameter may have.
mod sizes {
    /// The length of a node's tail.
    pub type Len = usize;
}

/// A node of any length.
struct Tail<const N: usize> {
    key: u32,
    link: Link,
}

// The type of the const parameter is a path, which touches the `=` too.
wavl::adapter!(AliasLink<const N: sizes::Len>= Tail<N> { link, key key: u32 });
wavl::adapter!(PrimitiveLink<const N: std::primitive::usize>= Tail<N> { link, key key: u32 });
wavl::adapter!(AbsoluteLink<const N: ::std::primitive::usize>= Tail<N> { link, key key: u32 });

#[test]
fn const_parameters_of_a_path_type_may_touch_the_equals_sign() {
    let mut node = Tail::<2> {
        key: 1,
        link: Link::new(),
    };
    let mut tree = WavlTree::<'_, AliasLink<2>>::new();
    assert!(tree.insert(&mut node).is_ok());
    assert_eq!(tree.first().map(|node| node.key), Some(1));
    let _ = (
        WavlTree::<'_, PrimitiveLink<2>>::new(),
        WavlTree::<'_, AbsoluteLink<2>>::new(),
    );
}
