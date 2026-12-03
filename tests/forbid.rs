// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! `adapter!` in a crate that forbids lints.  A `forbid` overrules an
//! `allow`, so an expansion that allowed a lint, dead code or single-use
//! lifetimes, would declare no adapter in a crate that forbids it.  The
//! expansion allows nothing, so adapters declare here, generic ones too.
//! The one item it declares for a payload, a lower case struct that is
//! never built, trips no lint of a caller's `forbid`: a macro of another
//! crate expands it, and the lints leave such an expansion alone.

#![forbid(dead_code, non_camel_case_types, single_use_lifetimes, unsafe_code)]

use wavl::{Link, WavlTree};

/// A node borrowing a name, with a payload.
struct Named<'name> {
    link: Link,
    name: &'name str,
    hits: u32,
}

wavl::adapter!(
    NamedLink<'name> = Named<'name> { link, key name: &'name str, mut hits: u32 }
);

#[test]
fn adapters_declare_under_a_forbid() {
    let mut named = Named {
        link: Link::new(),
        name: "a",
        hits: 0,
    };
    let mut tree = WavlTree::<'_, NamedLink<'_>>::new();
    assert!(tree.insert(&mut named).is_ok());
    if let Some(hits) = tree.get_mut("a") {
        *hits = hits.wrapping_add(1);
    }
    assert_eq!(
        tree.first().map(|first| (first.name, first.hits)),
        Some(("a", 1))
    );
}
