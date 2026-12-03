// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The checks `adapter!` runs of a node's places compare whole ranges: a
//! place that starts before another and runs into it overlaps it.
//! `tests/checks.rs` has places that start together, so a check that
//! compared only the first byte of the place that comes first would pass
//! them.  A generic adapter is checked where the tree first reads a key or
//! lends a payload, which these tests call directly.

use core::cmp::Ordering;
use wavl::__private::{check_key, check_payload};
use wavl::Link;

/// A struct that holds a link one word in, ordered by its first word.
#[repr(C)]
struct Inner {
    gap: u64,
    link: Link,
}

impl PartialEq for Inner {
    fn eq(&self, other: &Self) -> bool {
        self.gap == other.gap
    }
}
impl Eq for Inner {}
impl PartialOrd for Inner {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Inner {
    fn cmp(&self, other: &Self) -> Ordering {
        self.gap.cmp(&other.gap)
    }
}

#[repr(C)]
struct Outer<T> {
    inner: Inner,
    key: u64,
    extra: T,
}

// The key is the struct that holds the link: it starts before the link.
wavl::adapter!(KeyAroundLink<T> = Outer<T> { inner.link, key inner: Inner });
// The payload is that struct.
wavl::adapter!(PayloadAroundLink<T> = Outer<T> { inner.link, key key: u64, mut inner: Inner });

/// A struct that holds a key one word in.
#[repr(C)]
struct Pair {
    gap: u64,
    key: u64,
}

#[repr(C)]
struct Keyed<T> {
    link: Link,
    pair: Pair,
    extra: T,
}

wavl::adapter!(PayloadAroundKey<T> = Keyed<T> { link, key pair.key: u64, mut pair: Pair });

#[test]
#[should_panic(expected = "wavl: the key overlaps the link")]
fn a_key_that_starts_before_the_link_and_runs_into_it_fails_its_check() {
    check_key::<KeyAroundLink<u8>>();
}

#[test]
#[should_panic(expected = "wavl: the payload overlaps the link")]
fn a_payload_that_starts_before_the_link_and_runs_into_it_fails_its_check() {
    check_payload::<PayloadAroundLink<u8>>();
}

#[test]
#[should_panic(expected = "wavl: the payload overlaps the key")]
fn a_payload_that_starts_before_the_key_and_runs_into_it_fails_its_check() {
    check_payload::<PayloadAroundKey<u8>>();
}

/// A struct that holds a payload one word in, ordered by its first word.
#[repr(C)]
struct Whole {
    gap: u64,
    note: u64,
}

impl PartialEq for Whole {
    fn eq(&self, other: &Self) -> bool {
        self.gap == other.gap
    }
}
impl Eq for Whole {}
impl PartialOrd for Whole {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Whole {
    fn cmp(&self, other: &Self) -> Ordering {
        self.gap.cmp(&other.gap)
    }
}

#[repr(C)]
struct Noted<T> {
    link: Link,
    whole: Whole,
    extra: T,
}

// The key is the whole struct, and the payload is the field inside it: the
// key starts before the payload.
wavl::adapter!(PayloadInKey<T> = Noted<T> { link, key whole: Whole, mut whole.note: u64 });

#[test]
#[should_panic(expected = "wavl: the payload overlaps the key")]
fn a_payload_that_starts_inside_the_key_fails_its_check() {
    check_payload::<PayloadInKey<u8>>();
}
