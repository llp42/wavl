// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The patterns by which a node's pointer is held, against every climb of
//! `src/raw.rs`: a `Drop` that removes its own node through `&mut self`, and
//! pointers from shared references, from `iter_ptr`, from pinned boxes and
//! from `UnsafeCell::get`.  Miri is the oracle.

use std::cell::UnsafeCell;
use std::mem::ManuallyDrop;
use std::pin::Pin;
use std::ptr::{self, NonNull};
use wavl::{Link, WavlTree};

struct Task {
    key: u32,
    link: Link,
    tree: *mut WavlTree<'static, TaskLink>,
    /// Another task this one's Drop takes off the tree too, by the pointer it was inserted with.
    buddy: Option<NonNull<Self>>,
}
wavl::adapter!(TaskLink = Task { link, key key: u32 });

impl Drop for Task {
    fn drop(&mut self) {
        if self.link.is_linked() {
            let me = NonNull::from(&mut *self);
            unsafe { (*self.tree).remove_node_ptr(me) };
        }
        if let Some(b) = self.buddy {
            // The buddy is a live node, still reached through its own insertion pointer.
            if unsafe { b.as_ref() }.link.is_linked() {
                unsafe { (*self.tree).remove_node_ptr(b) };
            }
        }
    }
}

struct Rng(u64);
impl Rng {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).expect("a small bound"))
            .expect("a small index")
    }
}

const N: u32 = if cfg!(miri) { 28 } else { 200 };
const SEEDS: u64 = if cfg!(miri) { 6 } else { 40 };

fn build(
    len: u32,
    rng: &mut Rng,
    head: *mut WavlTree<'static, TaskLink>,
    order: &mut Vec<u32>,
) -> Vec<NonNull<Task>> {
    let mut keys: Vec<u32> = (0..len).collect();
    for i in (1..keys.len()).rev() {
        keys.swap(i, rng.below(i + 1));
    }
    order.clone_from(&keys);
    let mut tasks: Vec<Option<NonNull<Task>>> = vec![None; len as usize];
    for &key in &keys {
        let b = Box::new(Task {
            key,
            link: Link::new(),
            tree: head,
            buddy: None,
        });
        let p = NonNull::from(Box::leak(b));
        unsafe { assert!((*head).insert_ptr(p).is_ok()) };
        tasks[key as usize] = Some(p);
    }
    tasks.into_iter().map(Option::unwrap).collect()
}

/// A: every node freed through its Box while linked, in random order, in trees of many levels.
#[test]
fn drop_removes_in_random_orders() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut head = WavlTree::<'static, TaskLink>::new();
        let tree = ptr::from_mut(&mut head);
        let len =
            1 + u32::try_from(rng.below(N as usize)).expect("a small length");
        let mut order = Vec::new();
        let mut tasks = build(len, &mut rng, tree, &mut order);
        let mut live: Vec<usize> = (0..len as usize).collect();
        let mut fresh = 0u32;
        while !live.is_empty() {
            let i = live.swap_remove(rng.below(live.len()));
            unsafe {
                drop(Box::from_raw(tasks[i].as_ptr()));
                assert_eq!((*tree).iter().count(), live.len());
                // Reinsert a fresh node sometimes: climbs of inserts through nodes that were rebalanced.
                if rng.below(3) == 0 && fresh < 100_000 {
                    fresh += 1;
                    let b = Box::new(Task {
                        key: 1000 + fresh,
                        link: Link::new(),
                        tree,
                        buddy: None,
                    });
                    let p = NonNull::from(Box::leak(b));
                    assert!((*tree).insert_ptr(p).is_ok());
                    tasks[i] = p;
                    live.push(i);
                }
            }
        }
        assert!(head.is_empty());
    }
}

/// H: the Drop of one node takes a neighbour off the tree too (the buddy is not borrowed).
#[test]
fn drop_removes_a_neighbour_too() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut head = WavlTree::<'static, TaskLink>::new();
        let tree = ptr::from_mut(&mut head);
        let len = 2 + u32::try_from(rng.below(N as usize - 1))
            .expect("a small length");
        let mut order = Vec::new();
        let tasks = build(len, &mut rng, tree, &mut order);
        let a = rng.below(len as usize);
        let mut b = rng.below(len as usize);
        if b == a {
            b = (a + 1) % len as usize;
        }
        unsafe {
            (*tasks[a].as_ptr()).buddy = Some(tasks[b]);
            drop(Box::from_raw(tasks[a].as_ptr()));
            assert_eq!((*tree).iter().count(), len as usize - 2);
            while let Some(t) = (*tree).pop_first_ptr() {
                drop(Box::from_raw(t.as_ptr()));
            }
            drop(Box::from_raw(tasks[b].as_ptr()));
        }
    }
}

/// B: `remove_node_ptr` through a pointer taken from a `&Node` the tree handed out (link-only reach via cells).
struct Plain {
    key: u32,
    link: Link,
}
wavl::adapter!(PlainLink = Plain { link, key key: u32 });

#[test]
fn remove_through_a_shared_reference_pointer() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407));
        let len = 1 + rng.below(N as usize);
        let mut nodes: Vec<Plain> = (0..u32::try_from(len)
            .expect("a small length"))
            .map(|key| Plain {
                key,
                link: Link::new(),
            })
            .collect();
        let mut tree = WavlTree::<PlainLink>::new();
        let mut idx: Vec<usize> = (0..len).collect();
        for i in (1..idx.len()).rev() {
            idx.swap(i, rng.below(i + 1));
        }
        let base = nodes.as_mut_ptr();
        unsafe {
            for &i in &idx {
                assert!(
                    tree.insert_ptr(NonNull::new_unchecked(base.add(i)))
                        .is_ok()
                );
            }
        }
        let mut live = len;
        while live > 0 {
            let k = u32::try_from(rng.below(len)).expect("a small key");
            if let Some(r) = tree.get(&k) {
                // pointer from a shared reference, derived with the tree's get
                let p = NonNull::from(r);
                unsafe { tree.remove_node_ptr(p) };
                live -= 1;
            } else if let Some(r) = tree.iter().nth(rng.below(live)) {
                let p = NonNull::from(r);
                unsafe { tree.remove_node_ptr(p) };
                live -= 1;
            }
            assert_eq!(tree.len(), live);
        }
    }
}

/// G: remove with pointers from `iter_ptr`.
#[test]
fn remove_through_iter_ptr_pointers() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D));
        let len = 1 + rng.below(N as usize);
        let mut nodes: Vec<Plain> = (0..u32::try_from(len)
            .expect("a small length"))
            .map(|key| Plain {
                key,
                link: Link::new(),
            })
            .collect();
        let mut tree = WavlTree::<PlainLink>::new();
        for n in &mut nodes {
            assert!(tree.insert(n).is_ok());
        }
        while !tree.is_empty() {
            let p = tree.iter_ptr().nth(rng.below(tree.len())).unwrap();
            unsafe { tree.remove_node_ptr(p) };
        }
    }
}

/// Pinned nodes in boxes, inserted through `Pin::get_unchecked_mut`.
#[test]
fn pinned_nodes() {
    let mut boxes: Vec<Pin<Box<Plain>>> = (0..20)
        .map(|key| {
            Box::pin(Plain {
                key,
                link: Link::new(),
            })
        })
        .collect();
    let mut tree = WavlTree::<PlainLink>::new();
    for b in &mut boxes {
        let r: &mut Plain = unsafe { b.as_mut().get_unchecked_mut() };
        assert!(tree.insert(r).is_ok());
    }
    let mut rng = Rng(77);
    while !tree.is_empty() {
        let p = tree.iter_ptr().nth(rng.below(tree.len())).unwrap();
        unsafe { tree.remove_node_ptr(p) };
    }
}

/// UnsafeCell-wrapped nodes reached by `UnsafeCell::get`, a raw-only provenance.
struct Cellular {
    key: u32,
    link: Link,
}
wavl::adapter!(CellLink = Cellular { link, key key: u32 });

#[test]
fn nodes_in_unsafe_cells() {
    let cells: Vec<UnsafeCell<Cellular>> = (0..30)
        .map(|key| {
            UnsafeCell::new(Cellular {
                key,
                link: Link::new(),
            })
        })
        .collect();
    let mut tree = ManuallyDrop::new(WavlTree::<CellLink>::new());
    unsafe {
        let mut order: Vec<usize> = (0..30).collect();
        let mut rng = Rng(5);
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        for &i in &order {
            assert!(
                tree.insert_ptr(NonNull::new_unchecked(cells[i].get()))
                    .is_ok()
            );
        }
        // the cells' own `get` pointers, shared access to the whole vector
        for cell in cells.iter().step_by(2) {
            tree.remove_node_ptr(NonNull::new_unchecked(cell.get()));
        }
        assert_eq!(tree.len(), 15);
        while tree.pop_last_ptr().is_some() {}
    }
}
