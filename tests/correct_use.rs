// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Debug checks on correct use: they must not panic where the contract is kept.
#![cfg(debug_assertions)]

use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use wavl::{Link, WavlTree};

#[repr(C)]
struct ZKey {
    link: Link,
    key: (),
    extra: u64,
}
wavl::adapter!(ZKeyLink = ZKey { link, key key: () });

/// A ZST key is no bytes: a reference to the key field of the node that
/// leaves, taken by pointer, hands the node back with nothing aliased.
#[test]
fn a_zero_sized_key_inside_the_leaving_node_is_no_overlap() {
    let mut node = ZKey {
        link: Link::new(),
        key: (),
        extra: 5,
    };
    let p = NonNull::from(&mut node);
    let mut tree = WavlTree::<ZKeyLink>::new();
    unsafe { assert!(tree.insert_ptr(p).is_ok()) };
    // SAFETY: node live; the reference is to a zero-sized field.
    let key: &() = unsafe { &(*p.as_ptr()).key };
    let out = tree.remove(key);
    assert!(out.is_some());
}

#[repr(C)]
struct ZPay {
    link: Link,
    key: u32,
    tag: (),
    pad: u64,
}
wavl::adapter!(ZPayLink = ZPay { link, key key: u32, mut tag: () });

#[test]
fn zero_sized_payload_lends() {
    let mut nodes = [1u32, 2, 3].map(|key| ZPay {
        link: Link::new(),
        key,
        tag: (),
        pad: 0,
    });
    let mut tree = WavlTree::<ZPayLink>::new();
    for n in &mut nodes {
        assert!(tree.insert(n).is_ok());
    }
    assert!(tree.first_mut().is_some());
    assert!(tree.last_mut().is_some());
    assert!(tree.get_mut(&2).is_some());
    assert_eq!(tree.iter_mut().count(), 3);
}

struct Item {
    link: Link,
    key: u32,
    note: u32,
}
wavl::adapter!(ItemLink = Item { link, key key: u32, mut note: u32 });

#[repr(C)]
struct HeadFirst {
    tree: WavlTree<'static, ItemLink>,
    nodes: [Item; 4],
}
#[repr(C)]
struct HeadLast {
    nodes: [Item; 4],
    tree: WavlTree<'static, ItemLink>,
}
fn items() -> [Item; 4] {
    [1, 2, 3, 4].map(|key| Item {
        link: Link::new(),
        key,
        note: key,
    })
}

#[test]
fn head_next_to_nodes_first() {
    let mut pool = Box::new(HeadFirst {
        tree: WavlTree::new(),
        nodes: items(),
    });
    let base = NonNull::from(&mut pool.nodes).cast::<Item>();
    let tree = &raw mut pool.tree;
    unsafe {
        for i in 0..4 {
            assert!((*tree).insert_ptr(base.add(i)).is_ok());
        }
        assert!((*tree).first_mut().is_some());
        assert!((*tree).get_mut(&2).is_some());
        assert!((*tree).last_mut().is_some());
        assert!((*tree).pop_first().is_some());
        assert!((*tree).pop_last().is_some());
        assert!((*tree).remove(&2).is_some());
        assert!((*tree).remove(&3).is_some());
    }
}

#[test]
fn head_next_to_nodes_last() {
    let mut pool = Box::new(HeadLast {
        nodes: items(),
        tree: WavlTree::new(),
    });
    let base = NonNull::from(&mut pool.nodes).cast::<Item>();
    let tree = &raw mut pool.tree;
    unsafe {
        for i in 0..4 {
            assert!((*tree).insert_ptr(base.add(i)).is_ok());
        }
        assert!((*tree).first_mut().is_some());
        assert!((*tree).get_mut(&4).is_some());
        assert!((*tree).last_mut().is_some());
        assert!((*tree).pop_first().is_some());
        assert!((*tree).pop_last().is_some());
        assert!((*tree).remove(&2).is_some());
        assert!((*tree).remove(&3).is_some());
    }
}

/// A query borrowed from a node that is not the one that leaves: a twin of
/// the node keyed 2, off the tree, sits next to the others, and its key,
/// which equals that of the node on the tree, lies in the twin's bytes, not
/// in the bytes of the node the call hands out.
#[test]
fn a_key_borrowed_from_a_neighbour_is_no_overlap() {
    let mut nodes = items();
    let twin = Item {
        link: Link::new(),
        key: 2,
        note: 20,
    };
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree, which is reached through `base`
    // and the tree alone; the twin is never on the tree and is read only
    // through the references taken here.
    unsafe {
        for i in 0..4 {
            assert!(tree.insert_ptr(base.add(i)).is_ok());
        }
        let query = &raw const twin.key;
        assert_eq!(tree.get_mut(&*query).map(|note| *note), Some(2));
        assert!(tree.remove(&*query).is_some());
    }
    assert_eq!(tree.len(), 3);
    assert!(tree.get_mut(&2).is_none());
    assert_eq!(twin.note, 20);
}

#[test]
fn unsized_keys() {
    struct S {
        link: Link,
        key: &'static str,
    }
    wavl::adapter!(SLink = S { link, key key: &'static str });
    let mut a = S {
        link: Link::new(),
        key: "a",
    };
    let mut b = S {
        link: Link::new(),
        key: "b",
    };
    let mut t = WavlTree::<SLink>::new();
    assert!(t.insert(&mut a).is_ok());
    assert!(t.insert(&mut b).is_ok());
    assert!(t.remove("a").is_some());
    assert!(t.remove("b").is_some());
}

#[test]
fn head_in_unrelated_struct_with_wrapped_head_in_manuallydrop() {
    let mut nodes = items();
    let mut tree = ManuallyDrop::new(WavlTree::<ItemLink>::new());
    for n in &mut nodes {
        assert!(tree.insert(n).is_ok());
    }
    assert!(tree.first_mut().is_some());
}
