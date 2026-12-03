// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Misuse that debug builds catch, before the operation writes anything:
//! a node inserted while its link is on a tree, or while it is not
//! aligned, a node removed by pointer from a tree it is not on, and a node
//! whose link was overwritten while it was linked, when it is inserted
//! again or leaves.  Release builds leave these checks out, and the misuse
//! may then be undefined behaviour.

#![cfg(debug_assertions)]

use std::mem::{ManuallyDrop, MaybeUninit};
use std::ptr::{self, NonNull};
use wavl::{Link, WavlTree};

struct Item {
    key: u32,
    link: Link,
}

wavl::adapter!(ItemLink = Item { link, key key: u32 });

const fn item(key: u32) -> Item {
    Item {
        key,
        link: Link::new(),
    }
}

#[test]
#[should_panic(expected = "wavl tree: the link is already on a tree")]
fn inserting_a_node_that_is_on_a_tree_panics() {
    let mut node = item(1);
    let pointer = NonNull::from(&mut node);
    let mut first = WavlTree::<ItemLink>::new();
    let mut second = WavlTree::<ItemLink>::new();
    // SAFETY: the node outlives both trees; the second insertion breaks
    // the contract, and the check catches it before it writes anything.
    unsafe {
        assert!(first.insert_ptr(pointer).is_ok());
        let _ = second.insert_ptr(pointer);
    }
}

#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn removing_a_node_that_is_on_no_tree_panics() {
    let mut other = item(1);
    let mut node = item(2);
    let mut tree = WavlTree::<ItemLink>::new();
    assert!(tree.insert(&mut other).is_ok());
    // SAFETY: breaks the contract, which the check catches before it
    // writes anything.
    unsafe { tree.remove_node_ptr(NonNull::from(&mut node)) };
}

#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn removing_a_node_from_another_tree_panics() {
    let mut mine = item(1);
    let mut theirs = item(2);
    let pointer = NonNull::from(&mut theirs);
    let mut tree = WavlTree::<ItemLink>::new();
    let mut other = WavlTree::<ItemLink>::new();
    assert!(tree.insert(&mut mine).is_ok());
    // SAFETY: the node outlives both trees; removing it from the wrong one
    // breaks the contract, and the check catches it before it writes
    // anything.
    unsafe {
        assert!(other.insert_ptr(pointer).is_ok());
        tree.remove_node_ptr(pointer);
    }
}

#[test]
#[should_panic(expected = "wavl tree: the node is not aligned")]
fn inserting_a_node_that_is_not_aligned_panics() {
    let mut room = [const { MaybeUninit::<Item>::uninit() }; 2];
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the buffer has room for a node one byte in; its alignment
    // breaks the contract, which the check catches before it reads the
    // node.
    unsafe {
        let node = room.as_mut_ptr().byte_add(1).cast::<Item>();
        node.write_unaligned(item(1));
        let _ = tree.insert_ptr(NonNull::new(node).expect("not null"));
    }
}

/// The overwritten link reads as on no tree, so only the search, which
/// meets the node itself, tells that it is still on this one.
#[test]
#[should_panic(expected = "wavl tree: the node is already on this tree")]
fn inserting_a_node_overwritten_on_the_tree_panics() {
    let mut node = item(1);
    let pointer = NonNull::from(&mut node);
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the node outlives the tree; overwriting its link breaks the
    // contract, and the check catches it before anything is written.
    unsafe {
        assert!(tree.insert_ptr(pointer).is_ok());
        pointer.write(item(1));
        let _ = tree.insert_ptr(pointer);
    }
}

/// Inserts three nodes, which leaves the second at the root, and overwrites
/// the link of the first, a leaf.
///
/// # Safety
///
/// `nodes` must point at three nodes that outlive the tree, on no tree.
unsafe fn overwrite_the_first_link(
    tree: &mut WavlTree<'_, ItemLink>,
    nodes: NonNull<Item>,
) {
    for i in 0..3 {
        // SAFETY: the caller's.
        assert!(unsafe { tree.insert_ptr(nodes.add(i)) }.is_ok());
    }
    // SAFETY: the node is live.
    unsafe { (*nodes.as_ptr()).link = Link::new() };
}

/// Inserts three nodes, which leaves the second at the root, and overwrites
/// the link of that root.
///
/// # Safety
///
/// `nodes` must point at three nodes that outlive the tree, on no tree.
unsafe fn overwrite_the_root_link(
    tree: &mut WavlTree<'_, ItemLink>,
    nodes: NonNull<Item>,
) {
    for i in 0..3 {
        // SAFETY: the caller's.
        assert!(unsafe { tree.insert_ptr(nodes.add(i)) }.is_ok());
    }
    // SAFETY: the node is live.
    unsafe { (*nodes.add(1).as_ptr()).link = Link::new() };
}

/// A linked node's parent word is never `None`, not even the root's, so a
/// node without one would pass for the root, and the pop would lose the
/// others.
#[test]
#[should_panic(expected = "wavl tree: the leaving link is on no tree")]
fn popping_a_node_whose_link_was_overwritten_panics() {
    let mut nodes = [1, 2, 3].map(item);
    let first = NonNull::from(&mut nodes).cast();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree; overwriting a link breaks the
    // contract, and the check catches it before the pop writes anything.
    unsafe { overwrite_the_first_link(&mut tree, first) };
    let _ = tree.pop_first_ptr();
}

/// The overwritten link also hides from the insertion check that the node
/// is on a tree, so it becomes the root of another.
#[test]
#[should_panic(expected = "wavl tree: the leaving node is another tree's root")]
fn popping_a_node_that_became_another_trees_root_panics() {
    let mut nodes = [1, 2, 3].map(item);
    let first = NonNull::from(&mut nodes).cast();
    let mut tree = WavlTree::<ItemLink>::new();
    let mut other = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive both trees; overwriting a link and
    // inserting its node again break the contract, and the check catches
    // it before the pop writes anything.
    unsafe {
        overwrite_the_first_link(&mut tree, first);
        assert!(other.insert_ptr(first).is_ok());
    }
    let _ = tree.pop_first_ptr();
}

/// The rebalancing of an insertion climbs to the root through the parent
/// words and stops at one that reads as the root's, which the overwritten
/// link of the root reads as too: the climb would stop at the root that
/// lost its children and keep the rest of the tree out of it.
#[test]
#[should_panic(expected = "wavl tree: the climbing link is on no tree")]
fn inserting_below_a_link_that_was_overwritten_panics() {
    let mut nodes = [1, 2, 3].map(item);
    let first = NonNull::from(&mut nodes).cast();
    let mut late = item(4);
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree; overwriting a link breaks the
    // contract, and the check catches it during the insertion's
    // rebalancing.
    unsafe { overwrite_the_root_link(&mut tree, first) };
    assert!(tree.insert(&mut late).is_ok());
}

/// A node ordered by `key`, with a payload.
struct Other {
    key: u32,
    link: Link,
    note: u32,
}

wavl::adapter!(OtherLink = Other {
    link,
    key key: u32,
    mut note: u32
});

/// A node that embeds the head of the tree it is on.
struct Headed {
    link: Link,
    key: u32,
    head: ManuallyDrop<WavlTree<'static, HeadedLink>>,
}

wavl::adapter!(HeadedLink = Headed { link, key key: u32 });

/// Links the nodes at `base`, keyed 2, 1 and 3, into a tree: 2 is the
/// root, and 1 and 3 are its leaves.
///
/// # Safety
///
/// `base` must point at three nodes keyed 2, 1 and 3, as the contract of
/// `insert_ptr` asks of each.
unsafe fn three(tree: &mut WavlTree<'_, ItemLink>, base: NonNull<Item>) {
    for i in 0..3 {
        // SAFETY: the caller's.
        assert!(unsafe { tree.insert_ptr(base.add(i)) }.is_ok());
    }
}

/// Removes a node by a reference to its own key, which the call reads and
/// then shadows with the `&mut` it hands back.  The node leaves as "the
/// only way to the node", which the key still is: the query's bytes must
/// lie outside the node's.
#[test]
#[should_panic(expected = "wavl tree: the key lies in the node that leaves")]
fn removing_a_node_by_a_key_inside_it_panics() {
    let mut nodes = [1, 2, 3].map(item);
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree and are reached through `base`
    // and the tree meanwhile.  The read below breaks the contract, which
    // this test is for.
    unsafe { three(&mut tree, base) };
    // SAFETY: the node is live and on the tree, and the key is read only
    // while the call runs; the call hands back a `&mut` to the node the
    // key lies in.
    let key = unsafe { &(*base.as_ptr()).key };
    let _ = tree.remove(key);
}

/// Lends a payload by a reference to a key inside it, which the call reads
/// and then shadows with the `&mut` it hands out.  The payload is lent
/// under a borrow of its own bytes: the query's bytes must lie outside the
/// payload's.
#[test]
#[should_panic(expected = "wavl tree: the key lies in the payload it lends")]
fn a_payload_is_lent_by_a_key_inside_it_panics() {
    let mut nodes = [1, 2, 3].map(|key| Other {
        key,
        link: Link::new(),
        note: key,
    });
    let base = NonNull::from(&mut nodes).cast::<Other>();
    let mut tree = WavlTree::<OtherLink>::new();
    for i in 0..3 {
        // SAFETY: the nodes outlive the tree and are reached through
        // `base` and the tree meanwhile.  The read below breaks the
        // contract, which this test is for.
        assert!(unsafe { tree.insert_ptr(base.add(i)) }.is_ok());
    }
    // SAFETY: the node is live and on the tree, and the key is read only
    // while the call runs; the call hands out a `&mut` to the very bytes
    // the key names.
    let key = unsafe { &(*base.as_ptr()).note };
    let _ = tree.get_mut(key);
}

/// Pops a node from a head that lies inside it, which the call writes and
/// then shadows with the `&mut` it hands back.  The reference the pop
/// returns covers the head it was called through: the head's bytes must
/// lie outside the node's.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the node that leaves")]
fn popping_a_node_that_holds_the_head_panics() {
    let mut node = Box::new(Headed {
        link: Link::new(),
        key: 2,
        head: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: the node is live, aligned and on no tree, and is reached
    // through `here` alone.  Putting a tree's head inside one of its own
    // nodes breaks the contract, which this test is for.
    assert!(unsafe { (*here.as_ptr()).head.insert_ptr(here) }.is_ok());
    let _ = node.head.pop_first();
}

/// The rebalancing of a removal climbs the parent words and meets the
/// same check as an insertion's: `parent` panics at a word that reads as
/// on no tree.  Here the root's parent word is zeroed in place while its
/// child stays, and popping the leaf demotes the root and climbs into the
/// missing parent word.  Zeroing the parent word of a linked node breaks
/// `insert_ptr`'s "nothing but the tree may write its link".
#[test]
#[should_panic(expected = "wavl tree: the climbing link is on no tree")]
fn removing_below_a_link_that_was_overwritten_panics() {
    let mut nodes = [2, 1].map(item);
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree, are on no tree when inserted,
    // and are reached only through these pointers while it lives.
    unsafe {
        assert!(tree.insert_ptr(base).is_ok());
        assert!(tree.insert_ptr(base.add(1)).is_ok());
    }
    // SAFETY: the node is live and reached through `base`, and a link is
    // `repr(C)` and starts with its parent word; zeroing that word is the
    // misuse under test.
    unsafe {
        let word: *mut usize = (&raw mut (*base.as_ptr()).link).cast();
        word.write(0);
    }
    let _ = tree.pop_first_ptr();
}

/// A node whose payload holds the head of the tree it is on.
struct Held {
    link: Link,
    key: u32,
    slot: ManuallyDrop<WavlTree<'static, HeldLink>>,
}

wavl::adapter!(HeldLink = Held {
    link,
    key key: u32,
    mut slot: ManuallyDrop<WavlTree<'static, HeldLink>>
});

/// Returns the node at `here` linked into the tree inside its own payload,
/// the misuse under test below.
///
/// # Safety
///
/// `here` must point at a live `Held` that is on no tree and outlives the
/// calls below.
unsafe fn holds_its_own_head(
    here: NonNull<Held>,
) -> &'static mut ManuallyDrop<WavlTree<'static, HeldLink>> {
    // SAFETY: the caller's.
    unsafe {
        assert!((*here.as_ptr()).slot.insert_ptr(here).is_ok());
        &mut (*here.as_ptr()).slot
    }
}

/// Lends the payload of a node whose payload holds the head the call is
/// made through.  The `&mut` handed out covers that head: the head's bytes
/// must lie outside the payload's.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn a_payload_that_holds_the_head_is_lent_panics() {
    let mut node = Box::new(Held {
        link: Link::new(),
        key: 1,
        slot: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: the node is live, unmoved in the box, and reached through
    // `here` alone; holding the head in the payload is the misuse.
    let slot = unsafe { holds_its_own_head(here) };
    let _ = slot.first_mut();
}

/// The same through [`WavlTree::last_mut`], which lends from the other end.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn a_payload_that_holds_the_head_is_lent_at_the_other_end_panics() {
    let mut node = Box::new(Held {
        link: Link::new(),
        key: 1,
        slot: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: as above.
    let slot = unsafe { holds_its_own_head(here) };
    let _ = slot.last_mut();
}

/// The same through [`WavlTree::get_mut`], whose query is checked against
/// the payload while the head is not.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn a_looked_up_payload_holds_the_head_it_is_looked_up_through_panics() {
    let mut node = Box::new(Held {
        link: Link::new(),
        key: 1,
        slot: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: as above.
    let slot = unsafe { holds_its_own_head(here) };
    let _ = slot.get_mut(&1_u32);
}

/// A walk whose node leaves before the walk yields it: the walk's count
/// stays stale, a later step climbs past the root, and `raw::step`'s
/// promise ("`x` must be a node of a tree, with a node after it toward
/// `side`") is unmet.  The step holds the `Option` that says so.
#[test]
#[should_panic(
    expected = "wavl tree: the walk found no node after the one it yielded"
)]
fn a_walk_oversteps_after_a_node_it_has_not_yielded_leaves() {
    let mut nodes = [2, 1, 3, 5, 4, 7, 6, 8].map(item);
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    let head: *mut WavlTree<'_, ItemLink> = ptr::from_mut(&mut tree);
    // SAFETY: the nodes outlive the tree and are reached only through
    // `base` and the tree meanwhile.  The removal under the walk breaks
    // the step's promise, which this test is for; every node stays live
    // and unmoved, and the tree's own links are written by the tree.
    unsafe {
        for i in 0..8 {
            assert!((*head).insert_ptr(base.add(i)).is_ok());
        }
        let mut walk = (*head).iter_ptr();
        assert!(walk.next().is_some());
        (*head).remove_node_ptr(base.add(4));
        for _ in walk.take(7) {}
    }
}

/// `insert_ptr` asks the node to stay unmoved: a copy of a linked node keeps its
/// parent word, which leads to this tree's root, so the walk to the root
/// passes, and the copy then unlinks a place it is not on.
#[test]
#[should_panic(
    expected = "wavl tree: the leaving node is not its parent's child"
)]
fn removing_a_moved_copy_of_a_linked_node_panics() {
    let mut nodes = [2, 1, 3].map(item);
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree.
    unsafe {
        for i in 0..3 {
            assert!(tree.insert_ptr(base.add(i)).is_ok());
        }
    }
    // Moving a linked node breaks "stay live and unmoved": the copy keeps
    // the words of the leaf keyed 3, a right child of the root.
    // SAFETY: a bitwise copy of a live node, never dropped.
    let mut copy =
        ManuallyDrop::new(unsafe { ptr::read(base.as_ptr().add(2)) });
    // SAFETY: breaks the contract, which this test is for.
    unsafe { tree.remove_node_ptr(NonNull::from(&mut *copy)) };
}

/// `clear` documents: "Debug builds panic when the walk that frees the tree meets a
/// link that was overwritten while linked."  The overwritten leaf reads as a
/// root, and the walk would stop there and leave the other nodes linked.
#[test]
#[should_panic(
    expected = "wavl tree: the walk that frees the tree met a link with no parent that is not the root's"
)]
fn clearing_a_tree_with_an_overwritten_leaf_link_panics() {
    let mut nodes = [2, 1, 3].map(|key| Item {
        key,
        link: Link::new(),
    });
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = ManuallyDrop::new(WavlTree::<ItemLink>::new());
    // SAFETY: the nodes outlive the tree; overwriting the link of the leaf keyed 1 breaks insert_ptr's "nothing but
    // the tree may write its link", which this test is for.
    unsafe {
        for i in 0..3 {
            assert!(tree.insert_ptr(base.add(i)).is_ok());
        }
        (*base.add(1).as_ptr()).link = Link::new();
    }
    tree.clear();
}

/// `iter_mut` documents the same: "Debug builds panic, when the iterator yields
/// a payload, if the head lies inside it."  It is checked at each end.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn an_iterated_payload_that_holds_the_head_is_lent_panics() {
    let mut node = Box::new(Held {
        link: Link::new(),
        key: 1,
        slot: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: as above.
    let slot = unsafe { holds_its_own_head(here) };
    let _ = slot.iter_mut().next();
}

/// The same from the other end.
#[test]
#[should_panic(expected = "wavl tree: the head is inside the payload it lends")]
fn an_iterated_payload_that_holds_the_head_is_lent_at_the_other_end_panics() {
    let mut node = Box::new(Held {
        link: Link::new(),
        key: 1,
        slot: ManuallyDrop::new(WavlTree::new()),
    });
    let here = NonNull::from(&mut *node);
    // SAFETY: as above.
    let slot = unsafe { holds_its_own_head(here) };
    let _ = slot.iter_mut().next_back();
}

/// `release_all`'s check reads `word == Some(ROOT) && Some(x) == root`.  A leaf
/// whose link was overwritten with a copy of another tree's lone root link has
/// the root marker as parent word but is not this tree's root: the walk would
/// stop there and leave the other nodes linked.
#[test]
#[should_panic(
    expected = "wavl tree: the walk that frees the tree met a link with no parent that is not the root's"
)]
fn clearing_a_tree_whose_leaf_link_became_a_lone_roots_copy_panics() {
    let mut nodes = [2, 1, 3].map(item);
    let mut lone = item(9);
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let lone_ptr = NonNull::from(&mut lone);
    let mut tree = ManuallyDrop::new(WavlTree::<ItemLink>::new());
    let mut other = ManuallyDrop::new(WavlTree::<ItemLink>::new());
    // SAFETY: the nodes outlive the trees; the overwrite breaks insert_ptr's
    // "nothing but the tree may write its link", which this test is for.
    unsafe {
        for i in 0..3 {
            assert!(tree.insert_ptr(base.add(i)).is_ok());
        }
        assert!(other.insert_ptr(lone_ptr).is_ok());
        let copy = ptr::read(&raw const (*lone_ptr.as_ptr()).link);
        (*base.add(1).as_ptr()).link = copy;
    }
    tree.clear();
}

#[test]
#[should_panic(expected = "wavl tree: the node is not on this tree")]
fn removing_an_unlinked_node_from_an_empty_tree_panics_with_the_check() {
    let mut node = item(2);
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: breaks the contract, which the check catches.
    unsafe { tree.remove_node_ptr(NonNull::from(&mut node)) };
}

/// A node that begins inside the head, after its first byte.
#[repr(C)]
struct Pad {
    gap: usize,
    link: Link,
    key: u32,
}
wavl::adapter!(PadLink = Pad { link, key key: u32 });

#[test]
#[should_panic(expected = "wavl tree: the head is inside the node that leaves")]
fn popping_a_node_that_starts_inside_the_head_panics() {
    let mut buf = MaybeUninit::<[usize; 8]>::zeroed();
    let at = buf.as_mut_ptr().cast::<usize>();
    // SAFETY: zeroed memory is an empty tree and an unlinked node.  The node
    // starts one word into the head: misuse, which the check is for.
    unsafe {
        let tree = &mut *at.cast::<WavlTree<'static, PadLink>>();
        let node = at.add(1).cast::<Pad>();
        (*node).key = 5;
        assert!(tree.insert_ptr(NonNull::new_unchecked(node)).is_ok());
        let _ = tree.pop_first();
    }
}

/// A payload that begins inside the head, after its first byte.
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
fn lending_a_payload_that_starts_inside_the_head_panics() {
    let mut buf = MaybeUninit::<[usize; 12]>::zeroed();
    let at = buf.as_mut_ptr().cast::<usize>();
    // SAFETY: as above; the payload starts one word into the head.
    unsafe {
        let tree = &mut *at.cast::<WavlTree<'static, LentLink>>();
        let node = at.cast::<Lent>();
        (*node).key = 5;
        assert!(tree.insert_ptr(NonNull::new_unchecked(node)).is_ok());
        let _ = tree.first_mut();
    }
}

/// The climb of a rebalancing trusts a parent word that is not `None`:
/// `tests/misuse.rs` zeroes the root's link and meets "the climbing link is
/// on no tree".  Here the link of the root is overwritten by a copy of a
/// leaf's instead, which reads as linked and names a parent, a node that
/// does not have the root as a child; the climb then goes up into a place
/// it is not a child of.  One check of the parent's two child words, which
/// the climb reads next, tells.
#[test]
#[should_panic(
    expected = "wavl tree: the climbing link is not its parent's child"
)]
fn inserting_below_a_link_overwritten_by_a_copy_of_another_panics() {
    let mut nodes = [0, 1, 2, 3, 4, 5, 6].map(|key| Item {
        key: key * 2,
        link: Link::new(),
    });
    let mut late = Item {
        key: 7,
        link: Link::new(),
    };
    let base = NonNull::from(&mut nodes).cast::<Item>();
    let mut tree = WavlTree::<ItemLink>::new();
    // SAFETY: the nodes outlive the tree and are reached only through
    // `base` and the tree.  The overwrite breaks "nothing but the tree may
    // write its link", which this test is for: the node keyed 6 is the
    // root after inserting in ascending order, and takes the words of the
    // leaf keyed 0.
    unsafe {
        for i in 0..7 {
            assert!(tree.insert_ptr(base.add(i)).is_ok());
        }
        let root = base.add(3);
        assert!(ptr::eq(
            tree.first_ptr().unwrap().as_ptr().cast_const(),
            base.as_ptr()
        ));
        (&raw mut (*root.as_ptr()).link)
            .write(ptr::read(&raw const (*base.as_ptr()).link));
        let _ = tree.insert(&mut late);
    }
}
