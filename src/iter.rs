// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Walks over a tree in the order of its keys.

use super::adapter::{node_of, payload_of};
use super::raw::{self, LEFT, RIGHT};
use super::{Adapter, Link, Payload};
use core::fmt;
use core::iter::FusedIterator;
use core::marker::PhantomData;
use core::ptr::NonNull;

/// An iterator over the pointers the nodes of a
/// [`WavlTree`](crate::WavlTree) were inserted with, in the order of their
/// keys, from [`iter_ptr`](crate::WavlTree::iter_ptr).
///
/// Each step costs O(1) amortized and O(log n) at worst.
pub struct IterPtr<'tree, A: Adapter> {
    /// The links of the next node from the front and from the back, `None`
    /// once every node was yielded.
    ends: Option<(NonNull<Link>, NonNull<Link>)>,
    /// How many nodes are left.
    len: usize,
    nodes: PhantomData<&'tree A::Node>,
}

impl<A: Adapter> IterPtr<'_, A> {
    /// Returns an iterator over the `len` nodes from the first of `ends`
    /// to the second, which are `None` when `len` is zero.
    pub(crate) const fn new(
        ends: Option<(NonNull<Link>, NonNull<Link>)>,
        len: usize,
    ) -> Self {
        Self {
            ends,
            len,
            nodes: PhantomData,
        }
    }

    /// Yields the node at the front when `side` is [`RIGHT`], or at the
    /// back when it is [`LEFT`], and moves that end one node toward `side`.
    #[inline]
    fn step(&mut self, side: raw::Side) -> Option<NonNull<A::Node>> {
        let (front, back) = self.ends?;
        let at = if side == RIGHT { front } else { back };
        self.len = self.len.wrapping_sub(1);
        self.ends = if self.len == 0 {
            None
        } else {
            // SAFETY: the tree is borrowed, so its nodes are live and in
            // place, and `at` has a node after it toward `side`: one is left
            // to yield.
            let next = unsafe { raw::step(at, side) };
            Some(if side == RIGHT {
                (next, back)
            } else {
                (front, next)
            })
        };
        // SAFETY: as above.
        Some(unsafe { node_of::<A>(at) })
    }
}

impl<A: Adapter> Iterator for IterPtr<'_, A> {
    type Item = NonNull<A::Node>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.step(RIGHT)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }
}

impl<A: Adapter> DoubleEndedIterator for IterPtr<'_, A> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.step(LEFT)
    }
}

impl<A: Adapter> ExactSizeIterator for IterPtr<'_, A> {}

impl<A: Adapter> FusedIterator for IterPtr<'_, A> {}

impl<A: Adapter> Clone for IterPtr<'_, A> {
    #[inline]
    fn clone(&self) -> Self {
        Self::new(self.ends, self.len)
    }
}

impl<A: Adapter> fmt::Debug for IterPtr<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IterPtr")
            .field("ends", &self.ends)
            .field("len", &self.len)
            .finish()
    }
}

/// An iterator over the nodes of a [`WavlTree`](crate::WavlTree), in the
/// order of their keys, from [`iter`](crate::WavlTree::iter).
pub struct Iter<'tree, A: Adapter> {
    raw: IterPtr<'tree, A>,
}

impl<'tree, A: Adapter> Iter<'tree, A> {
    /// Returns an iterator over the nodes `raw` yields.
    pub(crate) const fn new(raw: IterPtr<'tree, A>) -> Self {
        Self { raw }
    }
}

impl<'tree, A: Adapter> Iterator for Iter<'tree, A> {
    type Item = &'tree A::Node;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        // SAFETY: the tree is borrowed for `'tree`, so its nodes are live.
        self.raw.next().map(|node| unsafe { node.as_ref() })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.raw.size_hint()
    }
}

impl<A: Adapter> DoubleEndedIterator for Iter<'_, A> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        // SAFETY: as for `next`.
        self.raw.next_back().map(|node| unsafe { node.as_ref() })
    }
}

impl<A: Adapter> ExactSizeIterator for Iter<'_, A> {}

impl<A: Adapter> FusedIterator for Iter<'_, A> {}

impl<A: Adapter> Clone for Iter<'_, A> {
    #[inline]
    fn clone(&self) -> Self {
        Self::new(self.raw.clone())
    }
}

impl<A: Adapter> fmt::Debug for Iter<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Iter").field(&self.raw).finish()
    }
}

// SAFETY: an `Iter` stands for the `&Node` of each node it has yet to
// yield, which moves threads when `Node: Sync`.  The walk only reads
// links, which nothing writes while the tree is borrowed.
#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "an `IterPtr` is not `Send` because it yields raw pointers, \
              and this yields references"
)]
unsafe impl<A: Adapter> Send for Iter<'_, A> where A::Node: Sync {}
// SAFETY: as for `Send`: a `&Iter` gives no more than a clone of it.
unsafe impl<A: Adapter> Sync for Iter<'_, A> where A::Node: Sync {}

/// An iterator over the pointers the nodes in a range of keys of a
/// [`WavlTree`](crate::WavlTree) were inserted with, in the order of their
/// keys, from [`range_ptr`](crate::WavlTree::range_ptr).
///
/// Each step costs O(1) amortized and O(log n) at worst.  The number of
/// nodes in the range is not known up front, so this is no
/// [`ExactSizeIterator`].
pub struct RangePtr<'tree, A: Adapter> {
    /// The links of the first and of the last node left, which are the same
    /// link when one node is left, `None` once every node was yielded.
    ends: Option<(NonNull<Link>, NonNull<Link>)>,
    nodes: PhantomData<&'tree A::Node>,
}

impl<A: Adapter> RangePtr<'_, A> {
    /// Returns an iterator over the nodes from the first of `ends` to the
    /// second, which are `None` when the range is empty.  The first must
    /// not lie after the second.
    pub(crate) const fn new(
        ends: Option<(NonNull<Link>, NonNull<Link>)>,
    ) -> Self {
        Self {
            ends,
            nodes: PhantomData,
        }
    }

    /// Yields the node at the front when `side` is [`RIGHT`], or at the
    /// back when it is [`LEFT`], and moves that end one node toward `side`.
    #[inline]
    fn step(&mut self, side: raw::Side) -> Option<NonNull<A::Node>> {
        let (front, back) = self.ends?;
        let at = if side == RIGHT { front } else { back };
        self.ends = if front == back {
            None
        } else {
            // SAFETY: the tree is borrowed, so its nodes are live and in
            // place, and the front lies before the back, so `at` has a node
            // after it toward `side`: the other end, at the nearest.
            let next = unsafe { raw::step(at, side) };
            Some(if side == RIGHT {
                (next, back)
            } else {
                (front, next)
            })
        };
        // SAFETY: as above.
        Some(unsafe { node_of::<A>(at) })
    }
}

impl<A: Adapter> Iterator for RangePtr<'_, A> {
    type Item = NonNull<A::Node>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.step(RIGHT)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.ends.is_some() {
            (1, None)
        } else {
            (0, Some(0))
        }
    }
}

impl<A: Adapter> DoubleEndedIterator for RangePtr<'_, A> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.step(LEFT)
    }
}

impl<A: Adapter> FusedIterator for RangePtr<'_, A> {}

impl<A: Adapter> Clone for RangePtr<'_, A> {
    #[inline]
    fn clone(&self) -> Self {
        Self::new(self.ends)
    }
}

impl<A: Adapter> fmt::Debug for RangePtr<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RangePtr")
            .field("ends", &self.ends)
            .finish()
    }
}

/// An iterator over the nodes in a range of keys of a
/// [`WavlTree`](crate::WavlTree), in the order of their keys, from
/// [`range`](crate::WavlTree::range).
pub struct Range<'tree, A: Adapter> {
    raw: RangePtr<'tree, A>,
}

impl<'tree, A: Adapter> Range<'tree, A> {
    /// Returns an iterator over the nodes `raw` yields.
    pub(crate) const fn new(raw: RangePtr<'tree, A>) -> Self {
        Self { raw }
    }
}

impl<'tree, A: Adapter> Iterator for Range<'tree, A> {
    type Item = &'tree A::Node;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        // SAFETY: the tree is borrowed for `'tree`, so its nodes are live.
        self.raw.next().map(|node| unsafe { node.as_ref() })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.raw.size_hint()
    }
}

impl<A: Adapter> DoubleEndedIterator for Range<'_, A> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        // SAFETY: as for `next`.
        self.raw.next_back().map(|node| unsafe { node.as_ref() })
    }
}

impl<A: Adapter> FusedIterator for Range<'_, A> {}

impl<A: Adapter> Clone for Range<'_, A> {
    #[inline]
    fn clone(&self) -> Self {
        Self::new(self.raw.clone())
    }
}

impl<A: Adapter> fmt::Debug for Range<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Range").field(&self.raw).finish()
    }
}

// SAFETY: as for `Iter`: a `Range` stands for the `&Node` of each node it
// has yet to yield, and only reads links, which nothing writes while the
// tree is borrowed.
#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "a `RangePtr` is not `Send` because it yields raw pointers, \
              and this yields references"
)]
unsafe impl<A: Adapter> Send for Range<'_, A> where A::Node: Sync {}
// SAFETY: as for `Send`: a `&Range` gives no more than a clone of it.
unsafe impl<A: Adapter> Sync for Range<'_, A> where A::Node: Sync {}

/// An iterator over the payloads of the nodes of a
/// [`WavlTree`](crate::WavlTree), in the order of their keys, from
/// [`iter_mut`](crate::WavlTree::iter_mut).
pub struct IterMut<'tree, A: Payload> {
    raw: IterPtr<'tree, A>,
    payloads: PhantomData<&'tree mut A::Payload>,
    /// The bytes of the tree's head, which no payload lent may cover.
    #[cfg(debug_assertions)]
    head: (*const u8, usize),
}

impl<'tree, A: Payload> IterMut<'tree, A> {
    /// Returns an iterator over the payloads of the nodes `raw` yields,
    /// of the tree whose head is the `size` bytes at `head`.
    pub(crate) const fn new(
        raw: IterPtr<'tree, A>,
        #[cfg(debug_assertions)] head: (*const u8, usize),
    ) -> Self {
        Self {
            raw,
            payloads: PhantomData,
            #[cfg(debug_assertions)]
            head,
        }
    }

    /// Debug check for a payload about to be lent: the head must lie
    /// outside it, as for [`first_mut`](crate::WavlTree::first_mut).
    ///
    /// # Panics
    ///
    /// In debug builds, when the head lies inside the payload.
    #[cfg(debug_assertions)]
    fn assert_the_head_is_outside(&self, payload: NonNull<A::Payload>) {
        assert!(
            !super::overlaps(
                self.head.0,
                self.head.1,
                payload.as_ptr().cast::<u8>(),
                size_of::<A::Payload>(),
            ),
            "wavl tree: the head is inside the payload it lends",
        );
    }
}

impl<'tree, A: Payload> Iterator for IterMut<'tree, A> {
    type Item = &'tree mut A::Payload;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let node = self.raw.next()?;
        // SAFETY: the tree is borrowed mutably for `'tree`, so its nodes are
        // live, each node is yielded once, and its payload lies apart from
        // the links and keys the walk reads.
        let mut payload = unsafe { payload_of::<A>(node) };
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside(payload);
        // SAFETY: as above.
        Some(unsafe { payload.as_mut() })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.raw.size_hint()
    }
}

impl<A: Payload> DoubleEndedIterator for IterMut<'_, A> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        let node = self.raw.next_back()?;
        // SAFETY: as for `next`.
        let mut payload = unsafe { payload_of::<A>(node) };
        #[cfg(debug_assertions)]
        self.assert_the_head_is_outside(payload);
        // SAFETY: as above.
        Some(unsafe { payload.as_mut() })
    }
}

impl<A: Payload> ExactSizeIterator for IterMut<'_, A> {}

impl<A: Payload> FusedIterator for IterMut<'_, A> {}

impl<A: Payload> fmt::Debug for IterMut<'_, A> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IterMut").field(&self.raw).finish()
    }
}

// SAFETY: an `IterMut` stands for the `&mut Payload` of each node it has
// yet to yield, which moves threads when `Payload: Send`, and reaches
// nothing else of the nodes but their links.  The walk only reads those,
// nothing writes them while the tree is borrowed, and they lie apart from
// the payloads already lent.
#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "an `IterPtr` is not `Send` because it yields raw pointers, \
              and this yields references"
)]
unsafe impl<A: Payload> Send for IterMut<'_, A> where A::Payload: Send {}
// SAFETY: a `&IterMut` reaches no payload; the bound is the one that
// `&mut Payload` has.
unsafe impl<A: Payload> Sync for IterMut<'_, A> where A::Payload: Sync {}
