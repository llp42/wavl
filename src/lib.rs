// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! An intrusive WAVL tree: a sorted, balanced binary search tree whose
//! links live inside caller-owned nodes, so the tree never allocates or
//! frees.  The crate is `no_std` and needs no `alloc`.
//!
//! ```
//! use wavl::{Link, WavlTree};
//!
//! struct Timer {
//!     deadline: u64,
//!     link: Link,
//! }
//!
//! wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
//! type Timers<'nodes> = WavlTree<'nodes, TimerLink>;
//!
//! let mut timers = [30, 10, 20].map(|deadline| Timer { deadline, link: Link::new() });
//! let mut late = Timer { deadline: 10, link: Link::new() };
//! let mut tree = Timers::new();
//! for timer in &mut timers {
//!     assert!(tree.insert(timer).is_ok());
//! }
//! // Keys are distinct: a node whose key is already there comes back.
//! assert!(tree.insert(&mut late).is_err());
//!
//! let deadlines: Vec<u64> = tree.iter().map(|timer| timer.deadline).collect();
//! assert_eq!(deadlines, [10, 20, 30]);
//! assert_eq!(tree.get(&20).map(|timer| timer.deadline), Some(20));
//!
//! let first = tree.pop_first();
//! assert!(first.is_some_and(|timer| timer.deadline == 10 && !timer.link.is_linked()));
//! assert_eq!(tree.len(), 2);
//! ```
//!
//! [`adapter!`] declares the [`Adapter`] that links a node type through
//! one of its fields and orders it by another, its key, and a tree type
//! names it; one node joins several trees at once through several links.
//!
//! The balance follows the weak AVL rule of Haeupler, Sen and Tarjan,
//! "Rank-Balanced Trees" (ACM Transactions on Algorithms 11(4), 2015),
//! with the paper's bottom-up rebalancing, case for case: every rank
//! difference is 1 or 2 and every leaf has rank 0.  An insertion or a
//! removal rebalances with at most two rotations and O(1) amortized rank
//! changes, and after m insertions into an empty tree that now holds n
//! nodes, the height is at most `min(logφ m, 2 lg n)`: an AVL tree's
//! height while there have been no removals, and never more than a
//! red-black tree's.  `docs/decisions.md` in the repository lists each
//! design decision and the part of the paper behind it.
//!
//! A [`Link`] holds the node's parent, its two children and the parity
//! of its rank, the paper's one bit per node.  The head holds the root and
//! the number of nodes, so [`len`](WavlTree::len) is O(1).  Nothing
//! points into the head: the root's parent is a marker that is never
//! dereferenced, so a head moves freely, full or empty.  A link of all
//! zero bytes is on no tree, and a head of all zero bytes is an empty
//! tree, so nodes and heads in zeroed memory need no initialisation.
//!
//! Keys are distinct, as the paper assumes:
//! [`insert`](WavlTree::insert) hands back a node whose key is already in
//! the tree and leaves the tree as it was.  The key's [`Ord`] must be a
//! total order, and lookups by a borrowed form of the key need the two
//! orders to agree, as for [`BTreeMap`]; an order that does not, or a key
//! that changes while its node is linked, makes the tree's answers
//! unspecified, though never unsound.  A comparison that panics leaves the
//! tree as it was.
//!
//! Nodes are caller-owned and embed a [`Link`].  A tree
//! `WavlTree<'nodes, A>`, with `A` the [`Adapter`] that finds the link and
//! the key, takes each node as `&'nodes mut A::Node` and hands it back the
//! same way when it leaves, so the borrow checker keeps a linked node
//! alive, in place, reached only through the tree, and on one tree at a
//! time.  The `_ptr` operations take and return raw pointers instead, for
//! nodes whose lifetime no `'nodes` describes; the pointers they return
//! are the ones the nodes were inserted with.  The ones that take a
//! pointer are `unsafe` and their callers keep the tree's promises by
//! hand.
//!
//! Nothing locks, and nothing is atomic.  A tree is [`Send`] when its
//! nodes are, and [`Sync`] when they are both, since a `&WavlTree` only
//! reads; a change takes a `&mut WavlTree`, so threads that change one
//! tree take turns by a means of their own.  An [`Iter`] goes where a
//! `&A::Node` may, and an [`IterMut`] where a `&mut A::Payload` may, while
//! an [`IterPtr`], like the pointers it yields, is neither `Send` nor
//! `Sync`.
//!
//! A node is on a tree from the insertion that links it until it leaves:
//! by removal, by [`clear`](WavlTree::clear), or by the tree being
//! dropped.  Leaving marks the link as on no tree, which
//! [`Link::is_linked`] reads; a tree that is forgotten, or overwritten
//! without being dropped, leaves its nodes marked as linked.  Debug builds
//! check that an inserted node is aligned and its link on no tree, that a
//! node removed by pointer is on this tree, that a node that leaves is its
//! parent's child, that a query lies outside the node or payload that is
//! handed out, that the head does too, that a walk finds a node after the
//! one it yielded, and, where one comparison tells, that the link of a
//! linked node was not overwritten.
//!
//! [`BTreeMap`]: https://doc.rust-lang.org/std/collections/struct.BTreeMap.html

#![no_std]
// Every public item carries a doc comment: a missing one fails the build,
// as `.github/workflows/lint.yml` says of its documentation job.
#![deny(missing_docs)]

#[cfg(test)]
extern crate std;

#[doc(hidden)]
pub mod __private;
mod adapter;
mod iter;
mod raw;
#[cfg(test)]
mod tests;

/// The README's example, run as a doctest so that it cannot rot.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

pub use adapter::{Adapter, Payload};
use adapter::{key_of, link_of, node_of, payload_of};
pub use iter::{Iter, IterMut, IterPtr, Range, RangePtr};
use raw::{LEFT, RIGHT};

use core::borrow::Borrow;
use core::cell::Cell;
use core::cmp::Ordering;
use core::fmt;
use core::marker::PhantomData;
use core::mem::size_of;
use core::ops::{Bound, RangeBounds};
use core::ptr::NonNull;

/// The field a node embeds to join one [`WavlTree`].
///
/// The links of the node's parent and of its two children, and the
/// parity of the node's rank: the paper's one bit per node (§3), in a
/// field of its own, so four words with padding where a pointer is
/// aligned to its size.  A link of all zero bytes
/// is on no tree, as is the one [`new`](Self::new) returns, whose fields
/// are all zero, though its padding may be uninitialised.
#[repr(C)]
#[derive(Debug)]
pub struct Link {
    /// The parent's link, or a marker for the root; `None` while on no
    /// tree.
    parent: Cell<Option<NonNull<Self>>>,
    /// The left and the right child's links.
    children: [Cell<Option<NonNull<Self>>>; 2],
    /// Whether the node's rank is odd.
    odd: Cell<bool>,
}

impl Link {
    /// Returns a link for a node that is on no tree.
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            parent: Cell::new(None),
            children: [Cell::new(None), Cell::new(None)],
            odd: Cell::new(false),
        }
    }

    /// Returns whether the link is on a tree.  The root of a tree is
    /// linked too, though it has no parent.
    ///
    /// A link left on a tree that was forgotten, or overwritten without
    /// being dropped, still reads as linked.
    #[must_use]
    #[inline]
    pub const fn is_linked(&self) -> bool {
        self.parent.get().is_some()
    }
}

impl Default for Link {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: a link's words are private to this crate.  The tree holding its
// node writes them only under `&mut WavlTree`, which excludes every
// reference the tree handed out; reads through other references, as
// `is_linked` and `Debug` make, are ordered with those writes by that
// borrow, or, for a node inserted by pointer, by the insertion contract.
unsafe impl Send for Link {}
// SAFETY: as for `Send`: shared access only reads the words, and every
// write is ordered with it.
unsafe impl Sync for Link {}

const _: () = assert!(
    size_of::<Link>() <= 4 * size_of::<usize>(),
    "a link is at most four words",
);

/// The head of a WAVL tree of `A::Node`s borrowed for `'nodes`, ordered by
/// their `A::Key`.
///
/// Nothing points into a head, so it moves freely, full or empty.  A head
/// of all zero bytes is an empty tree.  It is `repr(C)`: the root's link,
/// then the number of nodes, two words.
///
/// Dropping a head marks the links of the nodes still on it as on no
/// tree, so those nodes must be live then; assigning over a head drops the
/// old one too.  A head whose nodes may be gone or overwritten wholesale
/// when it goes belongs in a [`ManuallyDrop`](core::mem::ManuallyDrop),
/// which leaves them marked as linked.
#[repr(C)]
pub struct WavlTree<'nodes, A: Adapter> {
    /// The root's link, `None` when empty.
    root: Option<NonNull<Link>>,
    /// The number of nodes.
    len: usize,
    nodes: PhantomData<(A, &'nodes mut A::Node)>,
}

impl<'nodes, A: Adapter> WavlTree<'nodes, A> {
    /// Returns an empty tree.
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            root: None,
            len: 0,
            nodes: PhantomData,
        }
    }

    /// Returns whether the tree holds no nodes.
    #[must_use]
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// Returns how many nodes the tree holds, in O(1).
    #[must_use]
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Empties the tree in O(n), marking every node's link as on no tree.
    /// The nodes inserted as `&'nodes mut` stay borrowed until `'nodes`
    /// ends.
    ///
    /// # Panics
    ///
    /// Debug builds panic when the walk that frees the tree meets a link
    /// that was overwritten while linked.  Dropping the tree does not
    /// check: a panic in `drop` while another unwinds aborts.
    #[inline]
    pub fn clear(&mut self) {
        self.release(true);
    }

    #[inline]
    fn release(&mut self, strict: bool) {
        let root = self.root.take();
        self.len = 0;
        // SAFETY: the nodes of this tree are live.
        unsafe { raw::release_all(root, strict) };
    }

    /// Returns the node with the least key, or `None` when empty, in
    /// O(log n).
    #[must_use]
    #[inline]
    pub fn first(&self) -> Option<&A::Node> {
        // SAFETY: a node stays live while it is on the tree.
        self.first_ptr().map(|node| unsafe { node.as_ref() })
    }

    /// Returns the node with the greatest key, or `None` when empty, in
    /// O(log n).
    #[must_use]
    #[inline]
    pub fn last(&self) -> Option<&A::Node> {
        // SAFETY: a node stays live while it is on the tree.
        self.last_ptr().map(|node| unsafe { node.as_ref() })
    }

    /// Returns the pointer the node with the least key was inserted with,
    /// or `None` when empty, in O(log n).
    ///
    /// It names the node only while the node is on the tree.  It may write
    /// the node wherever its insertion allowed it, except the link, and
    /// only while no reference the tree handed out to the node is alive.
    #[must_use]
    #[inline]
    pub fn first_ptr(&self) -> Option<NonNull<A::Node>> {
        self.end(LEFT)
    }

    /// Returns the pointer the node with the greatest key was inserted
    /// with, or `None` when empty, in O(log n), as
    /// [`first_ptr`](Self::first_ptr) does.
    #[must_use]
    #[inline]
    pub fn last_ptr(&self) -> Option<NonNull<A::Node>> {
        self.end(RIGHT)
    }

    /// Returns the pointer the node after `node` in the order of the keys
    /// was inserted with, or `None` when `node` has the greatest key, in
    /// O(1) amortized and O(log n) at worst: each step of a walk costs what
    /// one step of [`iter_ptr`](Self::iter_ptr) does.
    ///
    /// # Panics
    ///
    /// In debug builds, when the link of `node` is on no tree, or on
    /// another one, as for [`remove_node_ptr`](Self::remove_node_ptr).
    ///
    /// # Safety
    ///
    /// `node` must point at a node that is on this tree, as for
    /// [`remove_node_ptr`](Self::remove_node_ptr).  The nodes of the tree
    /// must be live and their links unwritten by anything but the tree.
    #[must_use]
    #[inline]
    pub unsafe fn next_ptr(
        &self,
        node: NonNull<A::Node>,
    ) -> Option<NonNull<A::Node>> {
        #[cfg(debug_assertions)]
        // SAFETY: the caller's.
        unsafe {
            self.assert_the_node_is_on_this_tree(node);
        }
        // SAFETY: the caller's.
        unsafe { Self::neighbor(node, RIGHT) }
    }

    /// Returns the pointer the node before `node` in the order of the keys
    /// was inserted with, or `None` when `node` has the least key, as
    /// [`next_ptr`](Self::next_ptr) does for the node after.
    ///
    /// # Panics
    ///
    /// As for [`next_ptr`](Self::next_ptr).
    ///
    /// # Safety
    ///
    /// As for [`next_ptr`](Self::next_ptr).
    #[must_use]
    #[inline]
    pub unsafe fn prev_ptr(
        &self,
        node: NonNull<A::Node>,
    ) -> Option<NonNull<A::Node>> {
        #[cfg(debug_assertions)]
        // SAFETY: the caller's.
        unsafe {
            self.assert_the_node_is_on_this_tree(node);
        }
        // SAFETY: the caller's.
        unsafe { Self::neighbor(node, LEFT) }
    }

    /// Returns the node next to `node` toward `side`, or `None`.
    ///
    /// # Safety
    ///
    /// As for [`next_ptr`](Self::next_ptr).
    #[inline]
    unsafe fn neighbor(
        node: NonNull<A::Node>,
        side: raw::Side,
    ) -> Option<NonNull<A::Node>> {
        // SAFETY: the caller's.
        let link = unsafe { link_of::<A>(node) };
        // SAFETY: as above; the node is on this tree.
        unsafe { raw::neighbor(link, side).map(|x| node_of::<A>(x)) }
    }

    /// Returns the node at the end of the tree toward `side`.
    #[inline]
    fn end(&self, side: raw::Side) -> Option<NonNull<A::Node>> {
        // SAFETY: the nodes of this tree are live.
        self.root
            .map(|root| unsafe { node_of::<A>(raw::extreme(root, side)) })
    }

    /// Unlinks the node with the least key and returns it, or `None` when
    /// empty, in O(log n).
    ///
    /// A node inserted by pointer leaves as a `&'nodes mut`, which must then
    /// be the only way to the node for as long as it is used;
    /// [`pop_first_ptr`](Self::pop_first_ptr) hands back the pointer
    /// instead.
    ///
    /// # Panics
    ///
    /// Debug builds panic when the head lies inside the node that leaves,
    /// or when the walk meets a link that was overwritten while linked.
    #[must_use]
    #[inline]
    pub fn pop_first(&mut self) -> Option<&'nodes mut A::Node> {
        let mut node = self.first_ptr()?;
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside(node);
        // SAFETY: the node has left the tree, which held it as
        // `&'nodes mut` or under the contract of a `_ptr` insertion.
        unsafe {
            self.unlink(link_of::<A>(node));
            Some(node.as_mut())
        }
    }

    /// Unlinks the node with the greatest key and returns it, or `None`
    /// when empty, in O(log n), as [`pop_first`](Self::pop_first) does.
    ///
    /// # Panics
    ///
    /// Debug builds panic when the head lies inside the node that leaves,
    /// or when the walk meets a link that was overwritten while linked.
    #[must_use]
    #[inline]
    pub fn pop_last(&mut self) -> Option<&'nodes mut A::Node> {
        let mut node = self.last_ptr()?;
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside(node);
        // SAFETY: as for `pop_first`.
        unsafe {
            self.unlink(link_of::<A>(node));
            Some(node.as_mut())
        }
    }

    /// Unlinks the node with the least key and returns the pointer it was
    /// inserted with, or `None` when empty, in O(log n).
    ///
    /// # Panics
    ///
    /// Debug builds panic when the walk meets a link that was overwritten
    /// while linked.
    #[must_use]
    #[inline]
    pub fn pop_first_ptr(&mut self) -> Option<NonNull<A::Node>> {
        let node = self.first_ptr()?;
        // SAFETY: the node is on this tree.
        unsafe { self.unlink(link_of::<A>(node)) };
        Some(node)
    }

    /// Unlinks the node with the greatest key and returns the pointer it
    /// was inserted with, or `None` when empty, in O(log n).
    ///
    /// # Panics
    ///
    /// Debug builds panic when the walk meets a link that was overwritten
    /// while linked.
    #[must_use]
    #[inline]
    pub fn pop_last_ptr(&mut self) -> Option<NonNull<A::Node>> {
        let node = self.last_ptr()?;
        // SAFETY: the node is on this tree.
        unsafe { self.unlink(link_of::<A>(node)) };
        Some(node)
    }

    /// Unlinks the node at `node` in O(log n), with O(1) amortized
    /// rebalancing.  The node is not handed back: the caller already holds
    /// a pointer to it.
    ///
    /// # Panics
    ///
    /// In debug builds, when the node's link is on no tree or on another
    /// tree, which costs O(log n) to tell, when the node is not its
    /// parent's child, or when the walk meets a link that was overwritten
    /// while linked.
    ///
    /// # Safety
    ///
    /// `node` must be on this tree, and derived from the pointer it was
    /// inserted with, as the pointers the tree returns are, with access to
    /// read and write the node's link, which this does through `node`: a
    /// pointer taken from a `&mut A::Payload` the tree lent reaches only
    /// the payload and will not do, while one taken from a `&A::Node` will,
    /// since a link's words are cells.
    #[inline]
    pub unsafe fn remove_node_ptr(&mut self, node: NonNull<A::Node>) {
        // SAFETY: the caller puts the node on this tree.
        unsafe {
            let link = link_of::<A>(node);
            #[cfg(debug_assertions)]
            assert!(
                self.root.is_some() && raw::root_of(link) == self.root,
                "wavl tree: the node is not on this tree",
            );
            self.unlink(link);
        }
    }

    /// Unlinks the node whose link is `link`.
    ///
    /// # Safety
    ///
    /// `link` must be the link of a node on this tree.
    #[inline]
    unsafe fn unlink(&mut self, link: NonNull<Link>) {
        // SAFETY: the caller's.
        unsafe { raw::remove(&mut self.root, link) };
        self.len = self.len.wrapping_sub(1);
    }

    /// Returns an iterator over the nodes in the order of their keys;
    /// reversed, from the greatest key down.  To write a node found by a
    /// walk, walk [`iter_ptr`](Self::iter_ptr) instead: a pointer made
    /// from a `&A::Node` may not write the node.
    #[must_use]
    #[inline]
    pub fn iter(&self) -> Iter<'_, A> {
        Iter::new(self.iter_ptr())
    }

    /// Returns an iterator over the pointers the nodes were inserted with,
    /// in the order of their keys; reversed, from the greatest key down,
    /// each as [`first_ptr`](Self::first_ptr) returns it.
    #[must_use]
    #[inline]
    pub fn iter_ptr(&self) -> IterPtr<'_, A> {
        // SAFETY: the nodes of this tree are live.
        let ends = self.root.map(|root| unsafe {
            (raw::extreme(root, LEFT), raw::extreme(root, RIGHT))
        });
        IterPtr::new(ends, self.len)
    }
}

impl<'nodes, A: Adapter> WavlTree<'nodes, A>
where
    A::Key: Ord,
{
    /// Inserts `node` in O(log n), with O(1) amortized rebalancing.
    ///
    /// # Errors
    ///
    /// Hands `node` back, and leaves the tree as it was, when a node with
    /// an equal key is already on the tree.
    ///
    /// # Panics
    ///
    /// In debug builds, when the node's link is marked as on a tree, or
    /// when the walk meets a link that was overwritten while linked.  When
    /// a comparison of keys panics, the tree is as it was.
    #[inline]
    pub fn insert(
        &mut self,
        node: &'nodes mut A::Node,
    ) -> Result<(), &'nodes mut A::Node> {
        // SAFETY: the `'nodes` borrow keeps the node live, unmoved and
        // reached only through the tree, a `&mut` allows writes to all of
        // it, and it is on no other tree.  A node handed back is one the
        // tree did not take.
        unsafe { self.insert_ptr(NonNull::from(node)) }
            .map_err(|mut node| unsafe { node.as_mut() })
    }

    /// Inserts `node` as [`insert`](Self::insert) does, and when a node with
    /// an equal key is already on the tree, hands back both: `node`, and a
    /// reference to the node in the way, in O(log n) like the insertion.
    ///
    /// # Errors
    ///
    /// Gives `(node, in_the_way)`, and leaves the tree as it was, when a
    /// node with an equal key is already on the tree.
    ///
    /// # Panics
    ///
    /// As for [`insert`](Self::insert).
    #[inline]
    pub fn insert_or_get(
        &mut self,
        node: &'nodes mut A::Node,
    ) -> Result<(), (&'nodes mut A::Node, &A::Node)> {
        // SAFETY: as for `insert`.  The two nodes handed back differ, the
        // one in the way is on the tree, and its reference lasts as long as
        // the borrow of the tree.
        unsafe { self.insert_or_get_ptr(NonNull::from(node)) }.map_err(
            |(mut node, in_the_way)| unsafe {
                (node.as_mut(), in_the_way.as_ref())
            },
        )
    }

    /// Inserts the node at `node` in O(log n), with O(1) amortized
    /// rebalancing.
    ///
    /// # Errors
    ///
    /// Hands `node` back, and leaves the tree as it was, when a node with
    /// an equal key is already on the tree.
    ///
    /// # Panics
    ///
    /// In debug builds, when `node` is not aligned, when its link is marked
    /// as on a tree, when the node with an equal key is this one, whose
    /// link was overwritten, or when the walk meets a link that was
    /// overwritten while linked.  When a comparison of keys panics, the tree
    /// is as it was.
    ///
    /// # Safety
    ///
    /// `node` must point at a live, aligned node whose link is on no tree,
    /// and it must be valid for reads and writes of the whole node.  Until
    /// the node leaves the tree, or, if the tree is never dropped, as in a
    /// [`ManuallyDrop`](core::mem::ManuallyDrop), until the tree's last
    /// use, and in either case until the last use of every reference the
    /// tree handed out to the node:
    ///
    /// - it must stay live and unmoved, and `node` must stay valid for it:
    ///   the node may be reached only through `node` and pointers derived
    ///   from it, such as those the tree returns or ones taken from the
    ///   references it hands out, never through what `node` was made from,
    ///   and a node on several trees is inserted into each with the same
    ///   pointer;
    /// - nothing but the tree may write its link, and no read of the link
    ///   through another reference, as [`Link::is_linked`] makes, may race
    ///   with the tree's writes;
    /// - no write of its key may race with the tree's operations, which
    ///   read it, and a key that changes leaves the tree's answers
    ///   unspecified;
    /// - no access to the node may conflict with the references the tree
    ///   hands out to it: `&A::Node`, and `&mut A::Payload` from a
    ///   [`Payload`] adapter;
    /// - unless `A::Node` is [`Sync`], the trees that share the node must
    ///   not be used on two threads at once, nor the references and the
    ///   iterators they hand out, though each tree is [`Send`] when
    ///   `A::Node` is; and no other access to the node may race with this
    ///   tree's, or with one through a reference it handed out.
    ///
    /// If the tree is dropped while it holds the node, the node must still
    /// be live then.  A node that leaves as `&'nodes mut A::Node` becomes
    /// that reference, so then `node` must have been made from a `&mut` or
    /// `*mut` to the whole node, the node must stay live for all of
    /// `'nodes`, as the reference's lifetime says, and nothing else may
    /// access the node for as long as the reference is used.
    #[inline]
    pub unsafe fn insert_ptr(
        &mut self,
        node: NonNull<A::Node>,
    ) -> Result<(), NonNull<A::Node>> {
        // SAFETY: the caller keeps the insertion contract.
        unsafe { self.insert_or_get_ptr(node) }.map_err(|(node, _)| node)
    }

    /// Inserts the node at `node` as [`insert_ptr`](Self::insert_ptr) does,
    /// and when a node with an equal key is already on the tree, hands back
    /// both: `node`, and the pointer the node in the way was inserted with,
    /// in O(log n) like the insertion.
    ///
    /// # Errors
    ///
    /// Gives `(node, in_the_way)`, and leaves the tree as it was, when a
    /// node with an equal key is already on the tree.
    ///
    /// # Panics
    ///
    /// As for [`insert_ptr`](Self::insert_ptr).
    ///
    /// # Safety
    ///
    /// As for [`insert_ptr`](Self::insert_ptr).
    #[expect(
        clippy::type_complexity,
        reason = "the two pointers of a failed insertion, named in the docs"
    )]
    #[inline]
    pub unsafe fn insert_or_get_ptr(
        &mut self,
        node: NonNull<A::Node>,
    ) -> Result<(), (NonNull<A::Node>, NonNull<A::Node>)> {
        debug_assert!(node.is_aligned(), "wavl tree: the node is not aligned");
        // SAFETY: the caller keeps the insertion contract.
        let link = unsafe { link_of::<A>(node) };
        #[cfg(debug_assertions)]
        assert!(
            // SAFETY: as above.
            !unsafe { link.as_ref() }.is_linked(),
            "wavl tree: the link is already on a tree",
        );
        // SAFETY: as above; the comparisons read keys only, and change
        // nothing.
        let key = unsafe { key_of::<A>(node).as_ref() };
        // "To insert a new item into such a tree, we first do a search on
        // its key.  When the search reaches a missing node, we replace this
        // node with a node containing the new item" (§2).
        let mut place = None;
        let mut side = LEFT;
        let mut at = self.root;
        while let Some(x) = at {
            // SAFETY: the nodes of this tree are live.
            let (left, right) = unsafe { raw::children(x) };
            // SAFETY: as above.
            let other = unsafe { key_of::<A>(node_of::<A>(x)).as_ref() };
            let order = key.cmp(other);
            if order == Ordering::Equal {
                debug_assert!(
                    x != link,
                    "wavl tree: the node is already on this tree",
                );
                // SAFETY: as above.
                return Err((node, unsafe { node_of::<A>(x) }));
            }
            // As in `find`: the side, and the child on it, are selected,
            // not branched on.
            let greater = order == Ordering::Greater;
            side = if greater { RIGHT } else { LEFT };
            place = Some(x);
            at = core::hint::select_unpredictable(greater, right, left);
        }
        // SAFETY: `place` is the last node the search reached, whose child
        // on `side` is missing, and the node's link is on no tree.
        unsafe { raw::insert(&mut self.root, place, side, link) };
        self.len = self.len.wrapping_add(1);
        Ok(())
    }

    /// Returns the node whose key equals `key`, or `None`, in O(log n).
    #[must_use]
    #[inline]
    pub fn get<Q>(&self, key: &Q) -> Option<&A::Node>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: a node stays live while it is on the tree.
        self.get_ptr(key).map(|node| unsafe { node.as_ref() })
    }

    /// Returns the pointer the node whose key equals `key` was inserted
    /// with, or `None`, in O(log n), as [`first_ptr`](Self::first_ptr)
    /// does.
    #[must_use]
    #[inline]
    pub fn get_ptr<Q>(&self, key: &Q) -> Option<NonNull<A::Node>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: the nodes of this tree are live.
        self.find(key).map(|link| unsafe { node_of::<A>(link) })
    }

    /// Returns whether a node's key equals `key`, in O(log n).
    #[must_use]
    #[inline]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        self.find(key).is_some()
    }

    /// Returns the node with the least key that is not less than `key`, or
    /// `None` when every key is less, in O(log n).
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.
    #[must_use]
    #[inline]
    pub fn lower_bound<Q>(&self, key: &Q) -> Option<&A::Node>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: a node stays live while it is on the tree.
        self.lower_bound_ptr(key)
            .map(|node| unsafe { node.as_ref() })
    }

    /// Returns the pointer the node with the least key that is not less
    /// than `key` was inserted with, or `None`, in O(log n), as
    /// [`first_ptr`](Self::first_ptr) does.
    #[must_use]
    #[inline]
    pub fn lower_bound_ptr<Q>(&self, key: &Q) -> Option<NonNull<A::Node>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: the nodes of this tree are live.
        self.seek(key, RIGHT, false)
            .map(|link| unsafe { node_of::<A>(link) })
    }

    /// Returns the node with the least key that is greater than `key`, or
    /// `None` when no key is, in O(log n).
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.
    #[must_use]
    #[inline]
    pub fn upper_bound<Q>(&self, key: &Q) -> Option<&A::Node>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: a node stays live while it is on the tree.
        self.upper_bound_ptr(key)
            .map(|node| unsafe { node.as_ref() })
    }

    /// Returns the pointer the node with the least key that is greater than
    /// `key` was inserted with, or `None`, in O(log n), as
    /// [`first_ptr`](Self::first_ptr) does.
    #[must_use]
    #[inline]
    pub fn upper_bound_ptr<Q>(&self, key: &Q) -> Option<NonNull<A::Node>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: the nodes of this tree are live.
        self.seek(key, RIGHT, true)
            .map(|link| unsafe { node_of::<A>(link) })
    }

    /// Returns the node with the greatest key that is not greater than
    /// `key`, or `None` when every key is greater, in O(log n): the search
    /// from the right that [`lower_bound`](Self::lower_bound) makes from the
    /// left, in one descent where `range(..=key).next_back()` makes two.
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.
    ///
    /// ```
    /// # use wavl::{Link, WavlTree};
    /// struct Region {
    ///     start: u64,
    ///     link: Link,
    /// }
    /// wavl::adapter!(RegionLink = Region { link, key start: u64 });
    ///
    /// let mut regions = [0x1000, 0x8000].map(|start| Region {
    ///     start,
    ///     link: Link::new(),
    /// });
    /// let mut tree = WavlTree::<RegionLink>::new();
    /// for region in &mut regions {
    ///     assert!(tree.insert(region).is_ok());
    /// }
    /// // The region that holds an address starts at or before it.
    /// assert_eq!(tree.floor(&0x8a00).map(|r| r.start), Some(0x8000));
    /// assert_eq!(tree.floor(&0x0fff).map(|r| r.start), None);
    /// ```
    #[must_use]
    #[inline]
    pub fn floor<Q>(&self, key: &Q) -> Option<&A::Node>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: a node stays live while it is on the tree.
        self.floor_ptr(key).map(|node| unsafe { node.as_ref() })
    }

    /// Returns the pointer the node with the greatest key that is not
    /// greater than `key` was inserted with, or `None`, in O(log n), as
    /// [`first_ptr`](Self::first_ptr) does.
    #[must_use]
    #[inline]
    pub fn floor_ptr<Q>(&self, key: &Q) -> Option<NonNull<A::Node>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: the nodes of this tree are live.
        self.seek(key, LEFT, false)
            .map(|link| unsafe { node_of::<A>(link) })
    }

    /// Returns an iterator over the nodes whose keys lie in `range`, in the
    /// order of their keys, in O(log n) to set up and O(1) amortized for
    /// each node it yields.
    ///
    /// A range that holds no key is empty, and so is one whose start lies
    /// after its end: unlike [`BTreeMap::range`], this does not panic.
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.
    ///
    /// ```
    /// use wavl::{Link, WavlTree};
    ///
    /// struct Job { at: u32, link: Link }
    /// wavl::adapter!(JobLink = Job { link, key at: u32 });
    ///
    /// let mut jobs = [5, 10, 15, 20].map(|at| Job { at, link: Link::new() });
    /// let mut tree = WavlTree::<JobLink>::new();
    /// for job in &mut jobs {
    ///     assert!(tree.insert(job).is_ok());
    /// }
    /// let due: Vec<u32> = tree.range(8..=15).map(|job| job.at).collect();
    /// assert_eq!(due, [10, 15]);
    /// // The last one before 10, and the first from 10 on.
    /// assert_eq!(tree.range(..10).next_back().map(|job| job.at), Some(5));
    /// assert_eq!(tree.range(10..).next().map(|job| job.at), Some(10));
    /// ```
    ///
    /// [`BTreeMap::range`]: https://doc.rust-lang.org/std/collections/struct.BTreeMap.html#method.range
    #[must_use]
    #[inline]
    pub fn range<Q, R>(&self, range: R) -> Range<'_, A>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
        R: RangeBounds<Q>,
    {
        Range::new(self.range_ptr(range))
    }

    /// Returns an iterator over the pointers the nodes whose keys lie in
    /// `range` were inserted with, as [`range`](Self::range) does for the
    /// nodes.
    #[must_use]
    #[inline]
    pub fn range_ptr<Q, R>(&self, range: R) -> RangePtr<'_, A>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
        R: RangeBounds<Q>,
    {
        let first = match range.start_bound() {
            Bound::Included(key) => self.seek(key, RIGHT, false),
            Bound::Excluded(key) => self.seek(key, RIGHT, true),
            Bound::Unbounded => self.root.map(|root| {
                // SAFETY: the nodes of this tree are live.
                unsafe { raw::extreme(root, LEFT) }
            }),
        };
        let last = match range.end_bound() {
            Bound::Included(key) => self.seek(key, LEFT, false),
            Bound::Excluded(key) => self.seek(key, LEFT, true),
            Bound::Unbounded => self.root.map(|root| {
                // SAFETY: as above.
                unsafe { raw::extreme(root, RIGHT) }
            }),
        };
        // The range is empty when a side has no node in it, and when the
        // first node it reaches lies after the last: a start past the end,
        // or two bounds with no key between them.
        let ends = first.zip(last).filter(|&(first, last)| {
            // SAFETY: the nodes of this tree are live.
            let (first, last) = unsafe {
                (
                    key_of::<A>(node_of::<A>(first)).as_ref(),
                    key_of::<A>(node_of::<A>(last)).as_ref(),
                )
            };
            first.cmp(last) != Ordering::Greater
        });
        RangePtr::new(ends)
    }

    /// Unlinks the node whose key equals `key` and returns it, or `None`,
    /// in O(log n), as [`pop_first`](Self::pop_first) does.
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.  Debug
    /// builds also panic when the query's bytes lie in the node that
    /// leaves, when the head lies inside it, or when the walk meets a link
    /// that was overwritten while linked.
    #[must_use]
    #[inline]
    pub fn remove<Q>(&mut self, key: &Q) -> Option<&'nodes mut A::Node>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let link = self.find(key)?;
        #[cfg(debug_assertions)]
        {
            // SAFETY: the node is on this tree.
            let node = unsafe { node_of::<A>(link) };
            assert!(
                !overlaps(
                    core::ptr::from_ref(key).cast::<u8>(),
                    core::mem::size_of_val(key),
                    node.as_ptr().cast::<u8>(),
                    size_of::<A::Node>(),
                ),
                "wavl tree: the key lies in the node that leaves",
            );
            self.assert_the_head_is_outside(node);
        }
        // SAFETY: as for `pop_first`.
        unsafe {
            self.unlink(link);
            let mut node = node_of::<A>(link);
            Some(node.as_mut())
        }
    }

    /// Unlinks the node whose key equals `key` and returns the pointer it
    /// was inserted with, or `None`, in O(log n).
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.  Debug
    /// builds also panic when the walk meets a link that was overwritten
    /// while linked.
    #[must_use]
    #[inline]
    pub fn remove_ptr<Q>(&mut self, key: &Q) -> Option<NonNull<A::Node>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let link = self.find(key)?;
        // SAFETY: the node is on this tree.
        unsafe {
            self.unlink(link);
            Some(node_of::<A>(link))
        }
    }

    /// Returns the link of the node whose key equals `key`, comparing it
    /// with the root's key first: "If they are equal, we have found the
    /// desired item.  If the search key is less, respectively greater than
    /// that of the item in the root, we search recursively in the left,
    /// respectively right subtree of the root" (§2).
    #[inline]
    fn find<Q>(&self, key: &Q) -> Option<NonNull<Link>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let mut at = self.root;
        while let Some(x) = at {
            // SAFETY: the nodes of this tree are live.
            let (left, right) = unsafe { raw::children(x) };
            // SAFETY: as above.
            let other = unsafe { key_of::<A>(node_of::<A>(x)).as_ref() };
            let order = key.cmp(other.borrow());
            if order == Ordering::Equal {
                return Some(x);
            }
            // Unequal keys go to the right when the search key is the
            // greater and to the left when it is the lesser: a select of
            // the two children read above, not a branch, since which one it
            // is, in a search of keys that arrive in no order, is a guess
            // either way.
            at = core::hint::select_unpredictable(
                order == Ordering::Greater,
                right,
                left,
            );
        }
        None
    }

    /// Returns the link of the node nearest to `key` toward `toward`: for
    /// [`RIGHT`] the least key not less than `key`, or greater than it when
    /// `strict`, and for [`LEFT`] the greatest key not greater than `key`,
    /// or less than it when `strict`.
    ///
    /// The walk is that of `find`, which it leaves at the first equal key
    /// unless `strict`, and which ends below the last node it reached, on
    /// the side `key` lies on.  That node is the answer when `key` lies on
    /// the far side of it from `toward`, and its neighbor toward `toward`
    /// is when it lies on the near side: the walk keeps nothing but that
    /// node and the side, so each level costs what one of `find` does.
    fn seek<Q>(
        &self,
        key: &Q,
        toward: raw::Side,
        strict: bool,
    ) -> Option<NonNull<Link>>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let mut place = None;
        // Whether `key` lies to the right of `place`, where the walk went.
        let mut right_of = false;
        let mut at = self.root;
        while let Some(x) = at {
            // SAFETY: the nodes of this tree are live.
            let (left, right) = unsafe { raw::children(x) };
            // SAFETY: as above.
            let other = unsafe { key_of::<A>(node_of::<A>(x)).as_ref() };
            let order = key.cmp(other.borrow());
            if order == Ordering::Equal && !strict {
                return Some(x);
            }
            // An equal key, which is `strict`'s to skip, is skipped toward
            // `toward`: to the right when that is [`RIGHT`].  A select, as
            // in `find`.
            right_of = if toward == RIGHT {
                order != Ordering::Less
            } else {
                order == Ordering::Greater
            };
            place = Some(x);
            at = core::hint::select_unpredictable(right_of, right, left);
        }
        let place = place?;
        if right_of == (toward == LEFT) {
            Some(place)
        } else {
            // SAFETY: `place` is a node of this tree.
            unsafe { raw::neighbor(place, toward) }
        }
    }
}

impl<A: Payload> WavlTree<'_, A> {
    /// Returns the payload of the node with the least key, or `None` when
    /// empty, in O(log n).
    ///
    /// # Panics
    ///
    /// Debug builds panic when the head lies inside the payload it lends.
    #[must_use]
    #[inline]
    pub fn first_mut(&mut self) -> Option<&mut A::Payload> {
        // SAFETY: the node is live, and the payload lies apart from its
        // link and key; the `&mut self` borrow lends it alone.
        let mut payload = unsafe { payload_of::<A>(self.first_ptr()?) };
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside_the_payload(payload);
        // SAFETY: as above.
        Some(unsafe { payload.as_mut() })
    }

    /// Returns the payload of the node with the greatest key, or `None`
    /// when empty, in O(log n).
    ///
    /// # Panics
    ///
    /// Debug builds panic when the head lies inside the payload it lends.
    #[must_use]
    #[inline]
    pub fn last_mut(&mut self) -> Option<&mut A::Payload> {
        // SAFETY: as for `first_mut`.
        let mut payload = unsafe { payload_of::<A>(self.last_ptr()?) };
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside_the_payload(payload);
        // SAFETY: as for `first_mut`.
        Some(unsafe { payload.as_mut() })
    }

    /// Returns an iterator over the nodes' payloads, in the order of their
    /// keys; reversed, from the greatest key down.
    ///
    /// # Panics
    ///
    /// Debug builds panic, when the iterator yields a payload, if the head
    /// lies inside it.
    #[must_use]
    #[inline]
    pub fn iter_mut(&mut self) -> IterMut<'_, A> {
        IterMut::new(
            self.iter_ptr(),
            #[cfg(debug_assertions)]
            (core::ptr::from_ref(self).cast::<u8>(), size_of::<Self>()),
        )
    }
}

impl<A: Payload> WavlTree<'_, A>
where
    A::Key: Ord,
{
    /// Returns the payload of the node whose key equals `key`, or `None`,
    /// in O(log n).
    ///
    /// # Panics
    ///
    /// When a comparison of keys panics, the tree is as it was.  Debug
    /// builds also panic when the query's bytes lie in the payload it
    /// lends, or when the head lies inside it.
    #[must_use]
    #[inline]
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut A::Payload>
    where
        A::Key: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        // SAFETY: the node is on this tree.
        let mut payload =
            unsafe { payload_of::<A>(node_of::<A>(self.find(key)?)) };
        #[cfg(debug_assertions)]
        assert!(
            !overlaps(
                core::ptr::from_ref(key).cast::<u8>(),
                core::mem::size_of_val(key),
                payload.as_ptr().cast::<u8>(),
                size_of::<A::Payload>(),
            ),
            "wavl tree: the key lies in the payload it lends",
        );
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside_the_payload(payload);
        // SAFETY: as for `first_mut`.
        Some(unsafe { payload.as_mut() })
    }
}

/// Returns whether the `size` bytes at `at` overlap the `len` bytes at
/// `place`; a zero-sized place has no bytes, so it overlaps nothing.  A call that hands out a reference to a node must find its
/// own argument outside the bytes it hands out, since the reference must
/// then be the only way to them.
#[cfg(debug_assertions)]
fn overlaps(place: *const u8, len: usize, at: *const u8, size: usize) -> bool {
    let (a, b) = (place.addr(), at.addr());
    len != 0 && size != 0 && a < b.wrapping_add(size) && b < a.wrapping_add(len)
}

impl<A: Adapter> WavlTree<'_, A> {
    /// Debug check for a call that takes a node by pointer and promises
    /// that it is on this tree, as `remove_node_ptr` does: the link must
    /// be on a tree, and walking up from it must end at this tree's root.
    ///
    /// # Panics
    ///
    /// In debug builds, when the link of `node` is on no tree, or on
    /// another one.
    ///
    /// # Safety
    ///
    /// `node` must point at a live node, and the nodes up from it must be
    /// live.
    #[cfg(debug_assertions)]
    unsafe fn assert_the_node_is_on_this_tree(&self, node: NonNull<A::Node>) {
        // SAFETY: the caller's.
        let link = unsafe { link_of::<A>(node) };
        assert!(
            // SAFETY: as above.
            unsafe { link.as_ref() }.is_linked(),
            "wavl tree: the node is on no tree",
        );
        assert!(
            // SAFETY: as above.
            unsafe { raw::root_of(link) } == self.root,
            "wavl tree: the node is not on this tree",
        );
    }

    /// Debug check for a call that hands out a `&'nodes mut` to `node`:
    /// the head must lie outside the node, as `pop_first` promises ("a
    /// `&'nodes mut` ... the only way to the node for as long as it is
    /// used").
    ///
    /// # Panics
    ///
    /// In debug builds, when the head lies inside the node.
    #[cfg(debug_assertions)]
    fn assert_the_head_is_outside(&self, node: NonNull<A::Node>) {
        assert!(
            !overlaps(
                core::ptr::from_ref(self).cast::<u8>(),
                size_of::<Self>(),
                node.as_ptr().cast::<u8>(),
                size_of::<A::Node>(),
            ),
            "wavl tree: the head is inside the node that leaves",
        );
    }
}

impl<A: Payload> WavlTree<'_, A> {
    /// Debug check for a call that hands out a `&mut` to a node's
    /// payload: the head must lie outside the payload, for the reason
    /// [`Self::assert_the_head_is_outside`] gives of the whole node.
    ///
    /// # Panics
    ///
    /// In debug builds, when the head lies inside the payload.
    #[cfg(debug_assertions)]
    fn assert_the_head_is_outside_the_payload(
        &self,
        payload: NonNull<A::Payload>,
    ) {
        assert!(
            !overlaps(
                core::ptr::from_ref(self).cast::<u8>(),
                size_of::<Self>(),
                payload.as_ptr().cast::<u8>(),
                size_of::<A::Payload>(),
            ),
            "wavl tree: the head is inside the payload it lends",
        );
    }
}

impl<A: Adapter> Default for WavlTree<'_, A> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Adapter> Drop for WavlTree<'_, A> {
    /// Marks the links of the nodes still on the tree as on no tree.
    #[inline]
    fn drop(&mut self) {
        // No check of the links: a panic here, while another unwinds,
        // aborts.
        self.release(false);
    }
}

impl<'tree, A: Adapter> IntoIterator for &'tree WavlTree<'_, A> {
    type Item = &'tree A::Node;
    type IntoIter = Iter<'tree, A>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'tree, A: Payload> IntoIterator for &'tree mut WavlTree<'_, A> {
    type Item = &'tree mut A::Payload;
    type IntoIter = IterMut<'tree, A>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<A: Adapter> fmt::Debug for WavlTree<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WavlTree")
            .field("root", &self.root)
            .field("len", &self.len)
            .finish()
    }
}

// SAFETY: the tree stands for the `&'nodes mut Node` of each of its nodes,
// which moves threads when `Node: Send`: nothing else reaches the node, or,
// for a node inserted by pointer, the insertion contract keeps what does
// from racing with the tree.  No reference the tree handed out outlives
// its move.
unsafe impl<A: Adapter> Send for WavlTree<'_, A> where A::Node: Send {}
// SAFETY: `&WavlTree` only reads the head, the links and the keys, and
// yields `&Node`, which `Node: Sync` lets several threads hold at once.
unsafe impl<A: Adapter> Sync for WavlTree<'_, A> where A::Node: Send + Sync {}
