// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Queries by position in the order of the keys: `lower_bound`,
//! `upper_bound`, `range`, `next_ptr`, `prev_ptr` and `insert_or_get`.  A
//! `BTreeSet` is the oracle, and Miri the judge of the pointers.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ops::Bound::{self, Excluded, Included, Unbounded};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use wavl::{Link, WavlTree};

struct Item {
    key: u32,
    link: Link,
}
wavl::adapter!(ItemLink = Item { link, key key: u32 });

struct Rng(u64);
impl Rng {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(self.next() % u64::from(n)).expect("a small number")
    }
}

const N: u32 = if cfg!(miri) { 24 } else { 150 };
const SEEDS: u64 = if cfg!(miri) { 4 } else { 30 };
const PROBES: u32 = if cfg!(miri) { 12 } else { 120 };

/// Distinct keys below `2 * N`, in a random order, so that there are gaps.
fn random_keys(rng: &mut Rng) -> Vec<u32> {
    let len = rng.below(N + 1);
    let mut set = BTreeSet::new();
    while set.len() < len as usize {
        set.insert(rng.below(2 * N));
    }
    let mut keys: Vec<u32> = set.into_iter().collect();
    for i in (1..keys.len()).rev() {
        keys.swap(i, rng.below(u32::try_from(i).expect("small") + 1) as usize);
    }
    keys
}

fn items(keys: &[u32]) -> Vec<Item> {
    keys.iter()
        .map(|&key| Item {
            key,
            link: Link::new(),
        })
        .collect()
}

fn filled(nodes: &mut [Item]) -> WavlTree<'_, ItemLink> {
    let mut tree = WavlTree::new();
    for node in nodes {
        assert!(tree.insert(node).is_ok());
    }
    tree
}

const fn bound(kind: u32, key: u32) -> Bound<u32> {
    match kind {
        0 => Included(key),
        1 => Excluded(key),
        _ => Unbounded,
    }
}

#[test]
fn bounds_agree_with_a_btreeset() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let keys = random_keys(&mut rng);
        let set: BTreeSet<u32> = keys.iter().copied().collect();
        let mut nodes = items(&keys);
        let tree = filled(&mut nodes);
        for probe in 0..=2 * N + 1 {
            let lower = set.range(probe..).next().copied();
            let upper = set.range((Excluded(probe), Unbounded)).next().copied();
            let floor = set.range(..=probe).next_back().copied();
            assert_eq!(tree.lower_bound(&probe).map(|n| n.key), lower);
            assert_eq!(tree.upper_bound(&probe).map(|n| n.key), upper);
            assert_eq!(tree.floor(&probe).map(|n| n.key), floor);
            // The pointers are the ones the references stand for.
            assert_eq!(
                tree.lower_bound_ptr(&probe),
                tree.lower_bound(&probe).map(NonNull::from)
            );
            assert_eq!(
                tree.upper_bound_ptr(&probe),
                tree.upper_bound(&probe).map(NonNull::from)
            );
            assert_eq!(
                tree.floor_ptr(&probe),
                tree.floor(&probe).map(NonNull::from)
            );
        }
    }
}

#[test]
fn bounds_of_an_empty_tree_are_none() {
    let tree = WavlTree::<ItemLink>::new();
    assert!(tree.lower_bound(&5).is_none());
    assert!(tree.upper_bound(&5).is_none());
    assert!(tree.floor(&5).is_none());
    assert!(tree.range::<u32, _>(..).next().is_none());
    assert!(tree.range_ptr::<u32, _>(3..9).next_back().is_none());
}

#[test]
fn ranges_agree_with_a_btreeset_in_every_shape() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let keys = random_keys(&mut rng);
        let set: BTreeSet<u32> = keys.iter().copied().collect();
        let mut nodes = items(&keys);
        let tree = filled(&mut nodes);
        for _ in 0..PROBES {
            let (mut from, mut to) =
                (rng.below(2 * N + 2), rng.below(2 * N + 2));
            if from > to {
                (from, to) = (to, from);
            }
            let (lo_kind, hi_kind) = (rng.below(3), rng.below(3));
            if from == to && lo_kind == 1 && hi_kind == 1 {
                continue; // the oracle panics on these; ours is empty, below
            }
            let shape = (bound(lo_kind, from), bound(hi_kind, to));
            let want: Vec<u32> = set.range(shape).copied().collect();
            let got: Vec<u32> =
                tree.range::<u32, _>(shape).map(|n| n.key).collect();
            assert_eq!(got, want, "{shape:?}");
            let back: Vec<u32> =
                tree.range::<u32, _>(shape).rev().map(|n| n.key).collect();
            assert_eq!(
                back,
                set.range(shape).rev().copied().collect::<Vec<_>>(),
                "{shape:?}"
            );
            // The pointers of the same walk.
            let ptrs: Vec<NonNull<Item>> =
                tree.range_ptr::<u32, _>(shape).collect();
            assert_eq!(ptrs.len(), want.len());
            for (ptr, key) in ptrs.iter().zip(&want) {
                assert_eq!(unsafe { ptr.as_ref() }.key, *key);
            }
            // Both ends at once, in a random order.
            let mut it = tree.range::<u32, _>(shape);
            let mut oracle = set.range(shape);
            loop {
                let (got, want) = if rng.below(2) == 0 {
                    (it.next().map(|n| n.key), oracle.next().copied())
                } else {
                    (it.next_back().map(|n| n.key), oracle.next_back().copied())
                };
                assert_eq!(got, want, "{shape:?}");
                if want.is_none() {
                    break;
                }
            }
            // Fused: once `None`, always `None`.
            assert!(it.next().is_none() && it.next_back().is_none());
        }
    }
}

#[test]
fn inverted_and_empty_ranges_are_empty() {
    let keys: Vec<u32> = (0..20).map(|k| k * 2).collect();
    let mut nodes = items(&keys);
    let tree = filled(&mut nodes);
    let count = |r: (Bound<u32>, Bound<u32>)| tree.range::<u32, _>(r).count();
    // Where `BTreeSet::range` panics, the range is empty.
    assert_eq!(count((Included(30), Included(10))), 0);
    assert_eq!(count((Excluded(30), Excluded(10))), 0);
    assert_eq!(count((Included(5), Excluded(5))), 0);
    assert_eq!(count((Excluded(5), Included(5))), 0);
    assert_eq!(count((Excluded(10), Excluded(10))), 0);
    assert_eq!(count((Excluded(10), Included(10))), 0);
    // A single key.
    assert_eq!(count((Included(10), Included(10))), 1);
    // Beyond either end.
    assert_eq!(count((Included(1000), Unbounded)), 0);
    assert_eq!(count((Unbounded, Excluded(0))), 0);
    assert_eq!(count((Included(100), Included(200))), 0);
    assert_eq!(count((Unbounded, Unbounded)), 20);
    // Between two keys, with no key in it.
    assert_eq!(count((Included(11), Included(11))), 0);
    assert_eq!(count((Included(11), Excluded(12))), 0);
}

#[test]
fn a_range_has_a_debug_form_a_clone_and_a_size_hint() {
    let mut nodes = items(&[1, 2, 3, 4]);
    let tree = filled(&mut nodes);
    let mut r = tree.range::<u32, _>(2..4);
    assert_eq!(r.size_hint(), (1, None));
    let copy = r.clone();
    assert_eq!(r.next().map(|n| n.key), Some(2));
    assert_eq!(copy.map(|n| n.key).collect::<Vec<_>>(), [2, 3]);
    assert!(format!("{r:?}").starts_with("Range"));
    let mut p = tree.range_ptr::<u32, _>(2..4);
    assert!(format!("{p:?}").starts_with("RangePtr"));
    let q = p.clone();
    assert_eq!(p.by_ref().count(), 2);
    assert_eq!(p.size_hint(), (0, Some(0)));
    assert_eq!(q.count(), 2);
    assert_eq!(r.by_ref().count(), 1);
    assert_eq!(r.size_hint(), (0, Some(0)));
}

#[test]
fn a_range_borrows_its_bounds_as_the_key_does() {
    struct Word {
        text: String,
        link: Link,
    }
    wavl::adapter!(WordLink = Word { link, key text: String });
    let mut words =
        ["delta", "alpha", "echo", "charlie", "bravo"].map(|w| Word {
            text: w.to_owned(),
            link: Link::new(),
        });
    let mut tree = WavlTree::<WordLink>::new();
    for w in &mut words {
        assert!(tree.insert(w).is_ok());
    }
    let got: Vec<&str> = tree
        .range::<str, _>((Included("b"), Excluded("d")))
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(got, ["bravo", "charlie"]);
    assert_eq!(
        tree.lower_bound("c").map(|w| w.text.as_str()),
        Some("charlie")
    );
    assert_eq!(tree.upper_bound("echo").map(|w| w.text.as_str()), None);
    assert_eq!(tree.floor("c").map(|w| w.text.as_str()), Some("bravo"));
    assert_eq!(tree.floor("alpha").map(|w| w.text.as_str()), Some("alpha"));
    assert!(tree.floor("a").is_none());
}

#[test]
fn neighbors_walk_the_tree_both_ways() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407));
        let keys = random_keys(&mut rng);
        let mut nodes = items(&keys);
        let tree = filled(&mut nodes);
        let order: Vec<NonNull<Item>> = tree.iter_ptr().collect();
        for (i, &p) in order.iter().enumerate() {
            let next = unsafe { tree.next_ptr(p) };
            let prev = unsafe { tree.prev_ptr(p) };
            assert_eq!(next, order.get(i + 1).copied());
            assert_eq!(prev, i.checked_sub(1).map(|j| order[j]));
        }
    }
}

#[test]
fn the_neighbor_of_a_lone_node_is_none() {
    let mut nodes = items(&[7]);
    let tree = filled(&mut nodes);
    let p = tree.first_ptr().unwrap();
    assert!(unsafe { tree.next_ptr(p) }.is_none());
    assert!(unsafe { tree.prev_ptr(p) }.is_none());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "wavl tree: the node is on no tree")]
fn the_neighbor_of_a_node_on_no_tree_panics() {
    let mut nodes = items(&[1]);
    let tree = filled(&mut nodes);
    let mut loose = items(&[2]);
    let stray = NonNull::from(&mut loose[0]);
    let _ = unsafe { tree.next_ptr(stray) };
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn the_neighbor_of_a_node_on_another_tree_panics() {
    let mut nodes = items(&[1, 2]);
    let tree = filled(&mut nodes);
    let mut others = items(&[3, 4]);
    let other = filled(&mut others);
    let stray = other.first_ptr().unwrap();
    let _ = unsafe { tree.prev_ptr(stray) };
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn the_neighbor_of_a_node_asked_of_an_empty_tree_panics() {
    let empty = WavlTree::<ItemLink>::new();
    let mut others = items(&[3, 4]);
    let other = filled(&mut others);
    let stray = other.first_ptr().unwrap();
    let _ = unsafe { empty.next_ptr(stray) };
}

#[test]
fn a_neighbor_survives_a_removal_of_the_node_before() {
    // A cursor kept as a pointer to the next node, as an event loop does.
    let mut nodes = items(&[10, 20, 30, 40]);
    let mut tree = filled(&mut nodes);
    let first = tree.first_ptr().unwrap();
    let next = unsafe { tree.next_ptr(first) }.unwrap();
    assert!(tree.remove(&10).is_some());
    assert_eq!(unsafe { next.as_ref() }.key, 20);
    assert_eq!(tree.first_ptr(), Some(next));
    assert_eq!(
        unsafe { tree.next_ptr(next) }.map(|p| unsafe { p.as_ref() }.key),
        Some(30)
    );
}

#[test]
fn insert_or_get_hands_back_the_node_and_the_one_in_the_way() {
    let mut nodes = items(&[5, 1, 9]);
    let mut twin = Item {
        key: 9,
        link: Link::new(),
    };
    let twin_at = &raw const twin;
    let mut fresh = Item {
        key: 3,
        link: Link::new(),
    };
    let mut tree = filled(&mut nodes);
    let in_the_way = tree.get_ptr(&9).unwrap();
    {
        let Err((given, existing)) = tree.insert_or_get(&mut twin) else {
            panic!("a node with an equal key is on the tree");
        };
        assert!(std::ptr::eq(given, twin_at));
        assert!(!given.link.is_linked());
        assert_eq!(existing.key, 9);
        assert!(std::ptr::eq(existing, in_the_way.as_ptr()));
    }
    assert_eq!(tree.len(), 3);
    assert!(tree.insert_or_get(&mut fresh).is_ok());
    assert_eq!(tree.len(), 4);
    assert_eq!(tree.iter().map(|n| n.key).collect::<Vec<_>>(), [1, 3, 5, 9]);
}

#[test]
fn insert_or_get_ptr_names_both_nodes() {
    // Declared before the tree, which drops last and unlinks what it holds.
    let mut twin = Item {
        key: 4,
        link: Link::new(),
    };
    let mut fresh = Item {
        key: 3,
        link: Link::new(),
    };
    let mut nodes = items(&[2, 4]);
    let mut tree = filled(&mut nodes);
    let twin_at = NonNull::from(&mut twin);
    let got = unsafe { tree.insert_or_get_ptr(twin_at) };
    assert_eq!(got, Err((twin_at, tree.get_ptr(&4).unwrap())));
    assert_eq!(
        unsafe { tree.insert_or_get_ptr(NonNull::from(&mut fresh)) },
        Ok(())
    );
    assert_eq!(tree.len(), 3);
}

#[test]
fn insert_or_get_agrees_with_insert_on_random_input() {
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D));
        // Keys with repeats, so that many inserts find a node in the way.
        let keys: Vec<u32> = (0..N).map(|_| rng.below(N / 2)).collect();
        let mut a = items(&keys);
        let mut b = items(&keys);
        let mut by_insert = WavlTree::<ItemLink>::new();
        let mut by_get = WavlTree::<ItemLink>::new();
        let mut set = BTreeSet::new();
        for (x, y) in a.iter_mut().zip(&mut b) {
            let fresh = set.insert(x.key);
            assert_eq!(by_insert.insert(x).is_ok(), fresh);
            match by_get.insert_or_get(y) {
                Ok(()) => assert!(fresh),
                Err((given, existing)) => {
                    assert!(!fresh);
                    assert_eq!(given.key, existing.key);
                }
            }
        }
        let keys_of = |t: &WavlTree<ItemLink>| -> Vec<u32> {
            t.iter().map(|n| n.key).collect()
        };
        assert_eq!(keys_of(&by_insert), keys_of(&by_get));
        assert_eq!(by_get.len(), set.len());
    }
}

/// A key whose comparison panics while the bomb is armed.
static BOMB: AtomicBool = AtomicBool::new(false);
#[derive(PartialEq, Eq, Debug)]
struct Wild(u32);
impl PartialOrd for Wild {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Wild {
    fn cmp(&self, other: &Self) -> Ordering {
        assert!(!BOMB.load(Relaxed), "the comparison blew up");
        self.0.cmp(&other.0)
    }
}
struct WildItem {
    key: Wild,
    link: Link,
}
wavl::adapter!(WildLink = WildItem { link, key key: Wild });

#[test]
fn a_panicking_comparison_leaves_the_tree_as_it_was() {
    let mut nodes: Vec<WildItem> = (0..16)
        .map(|k| WildItem {
            key: Wild(k),
            link: Link::new(),
        })
        .collect();
    let mut tree = WavlTree::<WildLink>::new();
    for n in &mut nodes {
        assert!(tree.insert(n).is_ok());
    }
    let mut extra = WildItem {
        key: Wild(7),
        link: Link::new(),
    };
    let extra_at = NonNull::from(&mut extra);
    BOMB.store(true, Relaxed);
    let hits = [
        catch_unwind(AssertUnwindSafe(|| {
            tree.lower_bound(&Wild(5)).map(|_| ())
        }))
        .is_err(),
        catch_unwind(AssertUnwindSafe(|| {
            tree.upper_bound(&Wild(5)).map(|_| ())
        }))
        .is_err(),
        catch_unwind(AssertUnwindSafe(|| tree.floor(&Wild(5)).map(|_| ())))
            .is_err(),
        catch_unwind(AssertUnwindSafe(|| {
            tree.range::<Wild, _>(Wild(3)..Wild(9)).count()
        }))
        .is_err(),
        catch_unwind(AssertUnwindSafe(|| {
            unsafe { tree.insert_or_get_ptr(extra_at) }.is_ok()
        }))
        .is_err(),
    ];
    BOMB.store(false, Relaxed);
    assert_eq!(hits, [true; 5]);
    assert_eq!(tree.len(), 16);
    assert!(!extra.link.is_linked());
    let order: Vec<u32> = tree.iter().map(|n| n.key.0).collect();
    assert_eq!(order, (0..16).collect::<Vec<_>>());
}
