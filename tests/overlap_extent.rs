// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The debug checks that a head or a query lies outside the payload a call
//! lends compare byte ranges: the payload's whole size and the other's whole
//! size, not just one byte of either.  `tests/misuse.rs` puts the head at the
//! payload's first byte, or the payload at the head's first byte, so a check
//! that looked at one byte only would still pass it; here the head lies in
//! the middle of the payload, and the payload starts inside the head through
//! `iter_mut`, and a query starts before the payload and runs into it.
#![cfg(debug_assertions)]

use std::mem::{ManuallyDrop, MaybeUninit};
use std::ptr::NonNull;
use wavl::{Link, WavlTree};

/// A payload that holds the head one word in.
#[repr(C)]
struct Wrapper {
    gap: usize,
    head: ManuallyDrop<WavlTree<'static, MidLink>>,
}

#[repr(C)]
struct Mid {
    link: Link,
    key: u32,
    slot: Wrapper,
}
wavl::adapter!(MidLink = Mid { link, key key: u32, mut slot: Wrapper });

/// Returns the head in the payload of the node at `here`, after linking the
/// node into that head.
///
/// # Safety
///
/// `here` must point at a live `Mid` that is on no tree, outlives the calls
/// below, and is reached through `here` alone; holding the head in the
/// payload is the misuse under test.
unsafe fn holds_its_own_head(
    here: NonNull<Mid>,
) -> &'static mut ManuallyDrop<WavlTree<'static, MidLink>> {
    // SAFETY: the caller's.
    unsafe {
        assert!((*here.as_ptr()).slot.head.insert_ptr(here).is_ok());
        &mut (*here.as_ptr()).slot.head
    }
}

/// A boxed node, whose payload will hold the head.
fn boxed() -> Box<Mid> {
    Box::new(Mid {
        link: Link::new(),
        key: 1,
        slot: Wrapper {
            gap: 0,
            head: ManuallyDrop::new(WavlTree::new()),
        },
    })
}

#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn first_mut_with_the_head_in_the_middle_of_the_payload_panics() {
    let mut node = boxed();
    let here = NonNull::from(&mut *node);
    // SAFETY: as documented above.
    let head = unsafe { holds_its_own_head(here) };
    let _ = head.first_mut();
}

#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn iter_mut_with_the_head_in_the_middle_of_the_payload_panics() {
    let mut node = boxed();
    let here = NonNull::from(&mut *node);
    // SAFETY: as documented above.
    let head = unsafe { holds_its_own_head(here) };
    let _ = head.iter_mut().next();
}

/// A payload that begins inside the head, after its first byte, lent by
/// `iter_mut`, as `tests/misuse.rs` has it for `first_mut`.
#[repr(C)]
struct Lent {
    gap: usize,
    slot: [usize; 2],
    link: Link,
    key: u32,
}
wavl::adapter!(LentLink = Lent { link, key key: u32, mut slot: [usize; 2] });

#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn iter_mut_lending_a_payload_that_starts_inside_the_head_panics() {
    let mut buf = MaybeUninit::<[usize; 12]>::zeroed();
    let at = buf.as_mut_ptr().cast::<usize>();
    // SAFETY: zeroed memory is an empty tree and an unlinked node; the
    // payload starts one word into the head, which is the misuse under test.
    unsafe {
        let tree = &mut *at.cast::<WavlTree<'static, LentLink>>();
        let node = at.cast::<Lent>();
        (*node).key = 5;
        assert!(tree.insert_ptr(NonNull::new_unchecked(node)).is_ok());
        let _ = tree.iter_mut().next();
    }
}

/// A node whose key is eight bytes, followed by a four-byte payload.
#[repr(C)]
struct Bytes {
    link: Link,
    key: [u8; 8],
    note: [u8; 4],
}
wavl::adapter!(BytesLink = Bytes { link, key key: [u8; 8], mut note: [u8; 4] });

/// The query is the last four bytes of the key and the payload: it starts
/// before the payload and runs into it, and reads as the key, so the node is
/// found.  The `&mut` the call lends covers bytes the query covers.
#[test]
#[should_panic(expected = "wavl tree: the key lies in the payload it lends")]
fn a_query_that_starts_before_the_payload_and_runs_into_it_panics() {
    let mut node = Bytes {
        link: Link::new(),
        key: [1, 2, 3, 4, 1, 2, 3, 4],
        note: [1, 2, 3, 4],
    };
    let at = NonNull::from(&mut node);
    let mut tree = WavlTree::<BytesLink>::new();
    // SAFETY: the node is live and outlives the tree.
    assert!(unsafe { tree.insert_ptr(at) }.is_ok());
    // SAFETY: the bytes are the live node's, which nothing writes until the
    // call; reading them as a query that overlaps the payload is the misuse
    // under test.
    let query: &[u8] = unsafe {
        std::slice::from_raw_parts(
            (&raw const (*at.as_ptr()).key).cast::<u8>().add(4),
            8,
        )
    };
    let _ = tree.get_mut(query);
}
