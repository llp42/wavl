// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Where a tree and its walks may go: `Send` and `Sync` follow the nodes
//! and the payloads, and nothing locks.

use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::MutexGuard;
use std::thread;
use wavl::{Iter, IterMut, IterPtr, Link, Range, RangePtr, WavlTree};

/// A node ordered by `key`, as `Send` and as `Sync` as its payload.
struct Item<T> {
    key: u32,
    link: Link,
    value: T,
}

impl<T> Item<T> {
    const fn new(key: u32, value: T) -> Self {
        Self {
            key,
            link: Link::new(),
            value,
        }
    }
}

wavl::adapter!(ItemLink<T> = Item<T> { link, key key: u32, mut value: T });

type Tree<'nodes, T> = WavlTree<'nodes, ItemLink<T>>;

/// A node that is neither `Send` nor `Sync`, with a payload that is both.
struct Local {
    key: u32,
    link: Link,
    hits: u32,
    owner: Rc<u32>,
}

wavl::adapter!(LocalLink = Local { link, key key: u32, mut hits: u32 });

/// Both `Send` and `Sync`.
type Both = u32;
/// `Send` alone.
type SendOnly = Cell<u32>;
/// `Sync` alone.
type SyncOnly = MutexGuard<'static, u32>;
/// Neither.
type Neither = Rc<u32>;

/// Tells whether `T` is `Send` and whether it is `Sync`: its own constants
/// exist only where their bounds hold, and then hide the trait's.
struct Probe<T>(PhantomData<T>);

trait Fallback {
    const SEND: bool = false;
    const SYNC: bool = false;
}

impl<T> Fallback for Probe<T> {}

impl<T: Send> Probe<T> {
    const SEND: bool = true;
}

impl<T: Sync> Probe<T> {
    const SYNC: bool = true;
}

/// Returns whether a type is `Send` and whether it is `Sync`.
macro_rules! send_sync {
    ($type:ty) => {
        (Probe::<$type>::SEND, Probe::<$type>::SYNC)
    };
}

#[test]
fn the_probe_tells_send_and_sync_apart() {
    assert_eq!(send_sync!(Both), (true, true));
    assert_eq!(send_sync!(SendOnly), (true, false));
    assert_eq!(send_sync!(SyncOnly), (false, true));
    assert_eq!(send_sync!(Neither), (false, false));
}

/// A tree moves as its nodes' `&mut` do, and is shared when its nodes may
/// also be.
#[test]
fn a_tree_is_send_when_its_nodes_are() {
    assert_eq!(send_sync!(Tree<'static, Both>), (true, true));
    assert_eq!(send_sync!(Tree<'static, SendOnly>), (true, false));
    assert_eq!(send_sync!(Tree<'static, SyncOnly>), (false, false));
    assert_eq!(send_sync!(Tree<'static, Neither>), (false, false));
}

/// An `Iter` goes where `&Node` may.
#[test]
fn a_shared_walk_is_send_and_sync_when_the_nodes_are_sync() {
    assert_eq!(send_sync!(Iter<'static, ItemLink<Both>>), (true, true));
    assert_eq!(
        send_sync!(Iter<'static, ItemLink<SendOnly>>),
        (false, false)
    );
    assert_eq!(send_sync!(Iter<'static, ItemLink<SyncOnly>>), (true, true));
    assert_eq!(send_sync!(Iter<'static, ItemLink<Neither>>), (false, false));
}

/// A `Range` goes where an `Iter` does.
#[test]
fn a_shared_range_is_send_and_sync_when_the_nodes_are_sync() {
    assert_eq!(send_sync!(Range<'static, ItemLink<Both>>), (true, true));
    assert_eq!(
        send_sync!(Range<'static, ItemLink<SendOnly>>),
        (false, false)
    );
    assert_eq!(send_sync!(Range<'static, ItemLink<SyncOnly>>), (true, true));
    assert_eq!(
        send_sync!(Range<'static, ItemLink<Neither>>),
        (false, false)
    );
}

/// An `IterMut` goes where `&mut Payload` may, whatever the rest of the
/// node is.
#[test]
fn a_payload_walk_is_as_send_and_sync_as_the_payloads() {
    assert_eq!(send_sync!(IterMut<'static, ItemLink<Both>>), (true, true));
    assert_eq!(
        send_sync!(IterMut<'static, ItemLink<SendOnly>>),
        (true, false)
    );
    assert_eq!(
        send_sync!(IterMut<'static, ItemLink<SyncOnly>>),
        (false, true)
    );
    assert_eq!(
        send_sync!(IterMut<'static, ItemLink<Neither>>),
        (false, false)
    );
    assert_eq!(send_sync!(IterMut<'static, LocalLink>), (true, true));
}

/// An `IterPtr` and a `RangePtr` yield raw pointers, which are neither.
#[test]
fn a_pointer_walk_is_neither_send_nor_sync() {
    assert_eq!(send_sync!(IterPtr<'static, ItemLink<Both>>), (false, false));
    assert_eq!(
        send_sync!(RangePtr<'static, ItemLink<Both>>),
        (false, false)
    );
}

#[test]
fn a_tree_of_cells_moves_to_another_thread_and_back() {
    let mut nodes: Vec<_> =
        (0..8).map(|key| Item::new(key, Cell::new(key))).collect();
    let mut late = Item::new(8, Cell::new(8));
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let mut tree = thread::scope(|scope| {
        scope
            .spawn(|| {
                let mut tree = tree;
                for item in &tree {
                    item.value.set(item.value.get() * 10);
                }
                assert!(tree.insert(&mut late).is_ok());
                assert!(tree.remove(&3).is_some_and(|item| item.key == 3));
                tree
            })
            .join()
            .expect("the thread")
    });
    let values: Vec<u32> = tree.iter().map(|item| item.value.get()).collect();
    assert_eq!(values, [0, 10, 20, 40, 50, 60, 70, 8]);
    assert!(tree.pop_last().is_some_and(|item| item.key == 8));
}

#[test]
fn shared_walks_run_on_several_threads_at_once() {
    let mut nodes: Vec<_> = (0..16).map(|key| Item::new(key, key)).collect();
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let mut walk = tree.iter();
    assert!(walk.next().is_some_and(|item| item.key == 0));
    let sums = thread::scope(|scope| {
        let forward = walk.clone();
        let backward = walk.clone().rev();
        let forward =
            scope.spawn(move || forward.map(|item| item.value).sum::<u32>());
        let backward =
            scope.spawn(move || backward.map(|item| item.value).sum::<u32>());
        [
            walk.map(|item| item.value).sum(),
            forward.join().expect("the forward walk"),
            backward.join().expect("the backward walk"),
        ]
    });
    assert_eq!(sums, [120; 3]);
}

/// One thread walks on, through the links of nodes whose payloads other
/// threads write, though the nodes themselves stay on their own thread.
#[test]
fn a_payload_walk_goes_on_while_other_threads_write_its_payloads() {
    let owner = Rc::new(7);
    let mut nodes: Vec<_> = (0..16)
        .map(|key| Local {
            key,
            link: Link::new(),
            hits: 0,
            owner: Rc::clone(&owner),
        })
        .collect();
    let mut tree = WavlTree::<LocalLink>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let mut walk = tree.iter_mut();
    thread::scope(|scope| {
        let lent: Vec<_> = walk.by_ref().take(8).collect();
        scope.spawn(move || {
            for hits in lent {
                *hits += 1;
            }
        });
        scope.spawn(move || {
            for hits in walk {
                *hits += 2;
            }
        });
    });
    assert!(tree.iter().all(|local| {
        local.hits == if local.key < 8 { 1 } else { 2 } && *local.owner == 7
    }));
}
