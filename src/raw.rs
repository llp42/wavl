// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The paper's algorithms, on links: Haeupler, Sen and Tarjan,
//! "Rank-Balanced Trees", ACM Transactions on Algorithms 11(4), 2015,
//! sections 2 to 4, with bottom-up rebalancing.  The comments quote the
//! paper; `docs/research/wavl-paper.md` gives the pages.
//!
//! A node keeps its rank as its parity, the second of the paper's
//! one-bit representations (§3): "one can use a dummy node null, with a
//! rank of −1 and a rank parity of 1, to represent all missing nodes",
//! and a promotion or a demotion flips the bit.  Where a node's rank
//! difference is known to be 1 or 2, it is 1 when the parities of the node
//! and its parent differ and 2 when they match.  The one node that may
//! break the rank rule is told apart by where it is: during insertion
//! rebalancing `x` has a rank difference of 0 or 1, and during deletion
//! rebalancing one of 2 or 3, so there parity tells those two apart.
//!
//! Every function here takes links of live nodes that form a tree, as
//! [`WavlTree`](crate::WavlTree) keeps them, and none is generic, so every
//! tree type shares this code.

use crate::Link;
use core::ptr::{self, NonNull};

/// A link's address.
pub type Ptr = NonNull<Link>;

/// A side of a node: [`LEFT`] or [`RIGHT`], the index of its child there.
pub type Side = bool;

/// The left side.
pub const LEFT: Side = false;

/// The right side.
pub const RIGHT: Side = true;

/// The parent word of the root: an address no link can have, since a link
/// there would run past the end of the address space.  It is never
/// dereferenced, so nothing points into a tree's head.
// SAFETY: `usize::MAX` is not zero.
pub const ROOT: Ptr =
    unsafe { NonNull::new_unchecked(ptr::without_provenance_mut(usize::MAX)) };

/// Returns whether `word` is the parent word of the root.
#[inline]
fn is_root(word: Ptr) -> bool {
    word.as_ptr() == ROOT.as_ptr()
}

/// Returns the parent of `x`, or `None` for the root.
///
/// A rebalancing and a walk climb through here, where every node met is
/// linked: a parent word that is `None` is a link that was overwritten
/// (the root's holds the marker), which `insert_ptr` forbids ("nothing but
/// the tree may write its link").  `release_all`, which runs in `Drop` and
/// may meet a forgotten tree's stale links, reads the word itself.
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
pub unsafe fn parent(x: Ptr) -> Option<Ptr> {
    // SAFETY: the caller's.
    let word = unsafe { x.as_ref() }.parent.get();
    debug_assert!(word.is_some(), "wavl tree: the climbing link is on no tree");
    word.filter(|&word| !is_root(word))
}

/// Returns the parent of `x` as [`parent`] does, for a climb that reads the
/// parent next, and in debug builds checks that the parent has `x` as a
/// child, which a link overwritten by a copy of another's fails.  It reads
/// the parent's links, which [`remove`] must not do through the pointer a
/// node's child holds, since the node may be borrowed as `&mut` by a
/// `Drop` that removes it.
///
/// # Safety
///
/// `x` must be the link of a live node, and its parent a live node that the
/// caller may read.
#[inline]
unsafe fn climb(x: Ptr) -> Option<Ptr> {
    // SAFETY: the caller's.
    let word = unsafe { parent(x) };
    debug_assert!(
        // SAFETY: the caller's.
        word.is_none_or(|p| unsafe {
            child(p, LEFT) == Some(x) || child(p, RIGHT) == Some(x)
        }),
        "wavl tree: the climbing link is not its parent's child",
    );
    word
}

/// Returns both children of `x`, the left then the right, read at once, so
/// that a caller who picks one after a comparison does not wait for the
/// comparison to read it: the key may lie in another cache line than the
/// links.  The left is read volatile, which keeps the two reads apart: left to
/// itself, the compiler turns a pick of one of two reads into one read from a
/// computed place, which waits for the comparison.
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
pub unsafe fn children(x: Ptr) -> (Option<Ptr>, Option<Ptr>) {
    // SAFETY: the caller's; the word is a pointer or null, which is how an
    // `Option<NonNull>` is laid out, read in place.
    unsafe {
        let link = x.as_ref();
        let left = core::ptr::read_volatile(
            link.children[0].as_ptr().cast::<*mut Link>(),
        );
        (NonNull::new(left), link.children[1].get())
    }
}

/// Returns the child of `x` on `side`.
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
pub unsafe fn child(x: Ptr, side: Side) -> Option<Ptr> {
    // SAFETY: the caller's.
    unsafe { x.as_ref() }.children[usize::from(side)].get()
}

/// Makes `c` the child of `x` on `side`.
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
unsafe fn set_child(x: Ptr, side: Side, c: Option<Ptr>) {
    // SAFETY: the caller's.
    unsafe { x.as_ref() }.children[usize::from(side)].set(c);
}

/// Sets the parent word of `x`, if `x` is a node.
///
/// # Safety
///
/// `x` must be `None` or the link of a live node.
#[inline]
unsafe fn set_parent(x: Option<Ptr>, word: Option<Ptr>) {
    if let Some(x) = x {
        // SAFETY: the caller's.
        unsafe { x.as_ref() }.parent.set(word);
    }
}

/// Returns the rank parity of `x`: odd for the missing node, whose rank is
/// −1 (§3).
///
/// # Safety
///
/// `x` must be `None` or the link of a live node.
#[inline]
pub unsafe fn odd(x: Option<Ptr>) -> bool {
    // SAFETY: the caller's.
    x.is_none_or(|x| unsafe { x.as_ref() }.odd.get())
}

/// Promotes or demotes `x`: "A promotion of a node increases its rank by
/// one; a demotion decreases it by one" (§4), and either flips the parity.
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
unsafe fn flip(x: Ptr) {
    // SAFETY: the caller's.
    let link = unsafe { x.as_ref() };
    link.odd.set(!link.odd.get());
}

/// Returns whether `x` is a leaf: "A node with ... two missing children is
/// ... a leaf" (§2).
///
/// # Safety
///
/// `x` must be the link of a live node.
#[inline]
unsafe fn is_leaf(x: Ptr) -> bool {
    // SAFETY: the caller's.
    unsafe { child(x, LEFT).is_none() && child(x, RIGHT).is_none() }
}

/// Returns the side of `p` that its child `x` is on.
///
/// # Safety
///
/// `p` must be the link of a live node.
#[inline]
unsafe fn side_of(p: Ptr, x: Ptr) -> Side {
    // SAFETY: the caller's.
    unsafe { child(p, RIGHT) }.is_some_and(|c| c == x)
}

/// Puts `new` in the place of `old`, whose parent word is `word`: in the
/// root slot for the root.
///
/// # Safety
///
/// `word` must be the parent word of `old`, a node of the tree whose root
/// slot is `root`.
#[inline]
unsafe fn replace(
    root: &mut Option<Ptr>,
    word: Option<Ptr>,
    old: Ptr,
    new: Option<Ptr>,
) {
    match word.filter(|&word| !is_root(word)) {
        // SAFETY: a node's parent is live.
        Some(p) => unsafe { set_child(p, side_of(p, old), new) },
        None => *root = new,
    }
}

/// Rotates at `x`: "a rotation at a left child x with parent y makes y the
/// right child of x while preserving symmetric order; a rotation at a
/// right child is symmetric" (§2, Fig. 1).  Ranks do not change.
///
/// # Safety
///
/// `x` must be a node of the tree whose root slot is `root`, other than
/// its root.
#[inline]
unsafe fn rotate(root: &mut Option<Ptr>, x: Ptr) {
    // SAFETY: the caller's: `x` has a parent, and the nodes reached are
    // live.
    unsafe {
        let y = parent(x).unwrap_unchecked();
        let side = side_of(y, x);
        let inner = child(x, !side);
        let word = y.as_ref().parent.get();
        replace(root, word, y, Some(x));
        x.as_ref().parent.set(word);
        set_child(x, !side, Some(y));
        y.as_ref().parent.set(Some(x));
        set_child(y, side, inner);
        set_parent(inner, Some(y));
    }
    #[cfg(test)]
    crate::tests::record(crate::tests::Step::Rotation);
}

/// Links `x` as a new leaf, the root of an empty tree when `parent` is
/// `None` and otherwise the child of `parent` on `side`, which is missing,
/// then rebalances bottom-up (§4, Fig. 2).
///
/// # Safety
///
/// `root` must be the root slot of a tree, `parent` `None` when the tree
/// is empty and otherwise a node of it with no child on `side`, and `x`
/// the link of a live node on no tree.
pub unsafe fn insert(
    root: &mut Option<Ptr>,
    parent: Option<Ptr>,
    side: Side,
    x: Ptr,
) {
    // "When inserting a new node x into a wavl tree, we give it a rank of
    // 0, making it 1,1."
    // SAFETY: the caller's.
    let link = unsafe { x.as_ref() };
    link.children[0].set(None);
    link.children[1].set(None);
    link.odd.set(false);
    let Some(p) = parent else {
        // "Either the tree was previously empty; ..."
        link.parent.set(Some(ROOT));
        *root = Some(x);
        return;
    };
    link.parent.set(Some(p));
    // SAFETY: the caller's.
    unsafe {
        set_child(p, side, Some(x));
        rebalance_after_insert(root, x);
    }
}

/// "or the parent of the new node was previously a 1,2 unary node, now a
/// 1,1 binary node; or the parent of the new node was previously a
/// 1,1-leaf, now a 0,1 unary node.  The third case violates the rank rule:
/// the new node is a 0-child.  In this case we rebalance the tree as
/// follows" (§4).
///
/// # Safety
///
/// `x` must be a node of the tree whose root slot is `root`, the only one
/// that may break the rank rule, with a rank difference of 0 or 1.
unsafe fn rebalance_after_insert(root: &mut Option<Ptr>, mut x: Ptr) {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        // "While p(x) ≠ null and p(x) is 0,1, repeat the following step:"
        let (z, side) = loop {
            let Some(p) = climb(x) else { return };
            // x's rank difference is 0 or 1, so 0 when the parities match.
            if odd(Some(x)) != odd(Some(p)) {
                // x is a 1-child: the rank rule holds.
                return;
            }
            let side = side_of(p, x);
            // x's sibling keeps the rule, so its rank difference is 1 or 2.
            if odd(child(p, !side)) == odd(Some(p)) {
                // "Now either the rank rule holds or p(x) is 0,2."
                break (p, side);
            }
            // "Promote: Promote p(x).  Replace x by p(x)."
            flip(p);
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::Promote);
            x = p;
        };
        // "If the rank rule does not hold (x is a 0-child), proceed as
        // follows.  Assume x = left(p(x)); the other possibility is
        // symmetric.  Let z = p(x) and y = right(x)."  x keeps the rule
        // below it, so y's rank difference is 1 or 2.
        let y = child(x, !side);
        if let Some(y) = y.filter(|&y| odd(Some(y)) != odd(Some(x))) {
            // "Double Rotate: y is a 1-child.  Rotate at y twice, making x
            // its left child and z its right child.  Promote y and demote x
            // and z.  This restores the rank rule."
            rotate(root, y);
            rotate(root, y);
            flip(y);
            flip(x);
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::InsertDoubleRotate);
        } else {
            // "Rotate: y is null or a 2-child.  Rotate at x and demote z.
            // This restores the rank rule."
            rotate(root, x);
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::InsertRotate);
        }
        // Both steps demote z.
        flip(z);
    }
}

/// Unlinks `n` and rebalances bottom-up (§2, and §4, Fig. 3), leaving its
/// link as on no tree.
///
/// # Safety
///
/// `n` must be a node of the tree whose root slot is `root`.
pub unsafe fn remove(root: &mut Option<Ptr>, n: Ptr) {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        let link = n.as_ref();
        let word = link.parent.get();
        debug_assert!(
            word.is_some(),
            "wavl tree: the leaving link is on no tree",
        );
        debug_assert!(
            !word.is_some_and(is_root) || *root == Some(n),
            "wavl tree: the leaving node is another tree's root",
        );
        debug_assert!(
            word.filter(|&word| !is_root(word)).is_none_or(|p| {
                child(p, LEFT) == Some(n) || child(p, RIGHT) == Some(n)
            }),
            "wavl tree: the leaving node is not its parent's child",
        );
        let (left, right) = (child(n, LEFT), child(n, RIGHT));
        // The place that leaves: its parent, `None` for the root, the side
        // of the parent it is on, and whether it was a 2-child.
        let (parent, side, two) =
            if let (Some(left), Some(right)) = (left, right) {
                // "If neither child of the node x containing the item is
                // missing, we find either the next item or the previous item
                // ... We swap the item to be deleted with the item found.  Now
                // the item to be deleted is in either a leaf or a unary node"
                // (§2).  This takes the next item, as every implementation
                // read does.  Items cannot move between nodes here, so the
                // next node `s` takes the place and the rank of `n`, which
                // leaves places and ranks as the paper's swap leaves them, and
                // the place of `s`, with no left child, leaves.
                let s = extreme(right, LEFT);
                // The parent of `s`, or `n` itself, by the pointer given: the
                // one that `s` holds may not reach a node that its owner
                // borrows as `&mut`, as a `Drop` that removes it does.
                let q = parent(s).filter(|&q| q != n).unwrap_or(n);
                let c = child(s, RIGHT);
                // The rank difference of `s`, against the rank its parent's
                // place keeps: that of `n` when `q` is `n`.
                let two = odd(Some(s)) == odd(Some(q));
                let place = if q == n {
                    // `c` stays the right child of `s`, now in the place of
                    // `n`.
                    (s, RIGHT)
                } else {
                    set_child(q, LEFT, c);
                    set_parent(c, Some(q));
                    set_child(s, RIGHT, Some(right));
                    right.as_ref().parent.set(Some(s));
                    (q, LEFT)
                };
                set_child(s, LEFT, Some(left));
                left.as_ref().parent.set(Some(s));
                replace(root, word, n, Some(s));
                s.as_ref().parent.set(word);
                s.as_ref().odd.set(link.odd.get());
                (Some(place.0), place.1, two)
            } else {
                // "In the former case, we replace the leaf by a missing node; in
                // the latter case, we replace the unary node by its non-missing
                // child" (§2).
                let c = left.or(right);
                let parent = parent(n);
                let (side, two) = parent.map_or((LEFT, false), |p| {
                    (side_of(p, n), odd(Some(n)) == odd(Some(p)))
                });
                replace(root, word, n, c);
                set_parent(c, word);
                (parent, side, two)
            };
        release(link);
        if let Some(p) = parent {
            rebalance_after_remove(root, p, side, two);
        }
    }
}

/// Restores the rank rule after the node on `side` of `p` left, replaced
/// by its child or by the missing node.  `two` says whether the node that
/// left was a 2-child.
///
/// # Safety
///
/// `p` must be a node of the tree whose root slot is `root`, which kept the
/// rank rule before the node left.
unsafe fn rebalance_after_remove(
    root: &mut Option<Ptr>,
    mut p: Ptr,
    mut side: Side,
    two: bool,
) {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        // "Deletion of a leaf or a unary node in a wavl tree can violate the
        // rank rule, either by creating a 2,2-leaf or by creating a
        // 3-child.  The former happens if the deleted node is a leaf that
        // is a 1-child of a unary node: the unary node becomes a 2,2-leaf.
        // The latter happens if the deleted node is a 2-child: the node
        // replacing it becomes a 3-child, which is null if the deleted node
        // was a leaf."
        if !two {
            // A node whose 1-child leaves keeps its rank, so it is a
            // 2,2-leaf exactly when it is now a leaf.
            if !is_leaf(p) {
                return;
            }
            // "In the former case we begin the rebalancing by demoting the
            // 2,2-leaf, which either finishes the rebalancing or makes the
            // demoted node a 3-child."
            flip(p);
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::LeafDemote);
            let Some(g) = climb(p) else { return };
            // p's rank difference was 1 or 2 and is now 2 or 3: 3 when the
            // parities differ.
            if odd(Some(p)) == odd(Some(g)) {
                return;
            }
            side = side_of(g, p);
            p = g;
        }
        // "To finish the rebalancing in this case, and to do the
        // rebalancing in the case of a deletion that produces a 3-child,
        // let x be the 3-child, let y be its sibling, and proceed as
        // follows": x is the child of p on `side`, perhaps the missing node.
        loop {
            // x's rank difference is 3, so p's rank is at least 2, and y,
            // whose rank difference is 1 or 2, has a rank of at least 0: it
            // is a node.
            let y = child(p, !side).unwrap_unchecked();
            // "While x is a 3-child and y is a 2-child or 2,2, repeat the
            // following step: Demote: If y is a 2-child, demote p(x);
            // otherwise, demote both y and p(x)."
            if odd(Some(y)) == odd(Some(p)) {
                flip(p);
                #[cfg(test)]
                crate::tests::record(crate::tests::Step::Demote);
            } else if odd(child(y, LEFT)) == odd(Some(y))
                && odd(child(y, RIGHT)) == odd(Some(y))
            {
                flip(y);
                flip(p);
                #[cfg(test)]
                crate::tests::record(crate::tests::Step::DoubleDemote);
            } else {
                // "Now either the rank rule holds, or p(x) is 1,3 and y is
                // not 2,2."
                rotate_after_remove(root, p, side, y);
                return;
            }
            // "In either case, let x = p(x), and let y be the sibling of
            // x."  x's rank difference was 1 or 2 and is now 2 or 3.
            let Some(g) = climb(p) else { return };
            if odd(Some(p)) == odd(Some(g)) {
                return;
            }
            side = side_of(g, p);
            p = g;
        }
    }
}

/// The last step of deletion rebalancing, with `z`, p(x) in the paper, a
/// 1,3 node whose 3-child is on `side` and whose 1-child `y` is not 2,2.
///
/// # Safety
///
/// `z` and `y` must be nodes of the tree whose root slot is `root`, as
/// above.
unsafe fn rotate_after_remove(
    root: &mut Option<Ptr>,
    z: Ptr,
    side: Side,
    y: Ptr,
) {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        // "Assume x = left(p(x)); the other possibility is symmetric.  Let
        // z = p(x), v = left(y), and w = right(y)."  y is 1,1 or 1,2, so
        // the rank differences of v and w are 1 or 2.
        let v = child(y, side);
        let w = child(y, !side);
        if odd(w) == odd(Some(y)) {
            // "Double Rotate: w is a 2-child (so v is a 1-child).  Rotate at
            // v twice, making z its left child and y its right child.
            // Promote v twice, demote y once, and demote z twice.  This
            // restores the rank rule."  Two promotions or two demotions
            // leave a parity as it was.  v is a 1-child, so a node.
            let v = v.unwrap_unchecked();
            rotate(root, v);
            rotate(root, v);
            flip(y);
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::DeleteDoubleRotate);
        } else {
            // "Rotate: w is a 1-child.  Rotate at y, promote y, and demote
            // z.  If z is a leaf, demote it again.  This restores the rank
            // rule."
            rotate(root, y);
            flip(y);
            flip(z);
            if is_leaf(z) {
                flip(z);
                #[cfg(test)]
                crate::tests::record(crate::tests::Step::DeleteRotateLeaf);
            }
            #[cfg(test)]
            crate::tests::record(crate::tests::Step::DeleteRotate);
        }
    }
}

/// Marks `link` as on no tree: all its fields zero, as [`Link::new`] makes
/// them.
#[inline]
fn release(link: &Link) {
    link.parent.set(None);
    link.children[0].set(None);
    link.children[1].set(None);
    link.odd.set(false);
}

/// Returns the last node down from `x` toward `side`: the first node of
/// the subtree at `x` in symmetric order for [`LEFT`], the last for
/// [`RIGHT`].
///
/// # Safety
///
/// `x` must be a node of a tree.
#[inline]
pub unsafe fn extreme(mut x: Ptr, side: Side) -> Ptr {
    // SAFETY: the caller's; every node reached is in the tree.
    while let Some(c) = unsafe { child(x, side) } {
        x = c;
    }
    x
}

/// Returns the node next to `x` in symmetric order toward `side`: the
/// next for [`RIGHT`], the previous for [`LEFT`].
///
/// # Safety
///
/// `x` must be a node of a tree, with a node after it toward `side`.
#[inline]
pub unsafe fn step(x: Ptr, side: Side) -> Ptr {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        if let Some(c) = child(x, side) {
            return extreme(c, !side);
        }
        // The next node is the nearest ancestor that `x` lies on the other
        // side of; there is one, since a node follows `x` — a caller that
        // removes a node the walk has not yielded yet leaves that promise
        // unmet.
        let mut x = x;
        loop {
            let p = parent(x);
            debug_assert!(
                p.is_some(),
                "wavl tree: the walk found no node after the one it yielded",
            );
            // SAFETY: the promise above, which the assertion checks.
            let p = p.unwrap_unchecked();
            if side_of(p, x) != side {
                return p;
            }
            x = p;
        }
    }
}

/// Returns the node next to `x` in symmetric order toward `side`, or
/// `None` when `x` is the last one that way: [`step`] for a caller that
/// does not know whether a node follows.
///
/// # Safety
///
/// `x` must be a node of a tree.
#[inline]
pub unsafe fn neighbor(x: Ptr, side: Side) -> Option<Ptr> {
    // SAFETY: the caller's; every node reached is in the tree.
    unsafe {
        if let Some(c) = child(x, side) {
            return Some(extreme(c, !side));
        }
        // The nearest ancestor that `x` lies on the other side of, or none
        // when the climb reaches the root from that side.
        let mut x = x;
        loop {
            let p = parent(x)?;
            if side_of(p, x) != side {
                return Some(p);
            }
            x = p;
        }
    }
}

/// Marks every link of the tree whose root is `root` as on no tree, in
/// O(n), with no stack: it unlinks a leaf at a time.
///
/// # Safety
///
/// `root` must be `None` or the root of a tree whose nodes are live.
/// `strict` makes debug builds panic on a link that was overwritten.
pub unsafe fn release_all(root: Option<Ptr>, strict: bool) {
    let mut at = root;
    while let Some(x) = at {
        // SAFETY: the caller's; every node reached is in the tree.
        unsafe {
            if let Some(c) = child(x, LEFT).or_else(|| child(x, RIGHT)) {
                at = Some(c);
                continue;
            }
            // The word itself: `Drop` passes `strict` as false, since a panic
            // there would abort, and it may meet a forgotten tree's stale
            // links.  `clear` checks that a leaf without a parent is the
            // root, which an overwritten link is not.
            let word = x.as_ref().parent.get();
            let p = word.filter(|&word| !is_root(word));
            debug_assert!(
                !strict
                    || p.is_some()
                    || (word == Some(ROOT) && Some(x) == root),
                "wavl tree: the walk that frees the tree met a link with no parent that is not the root's",
            );
            if let Some(p) = p {
                set_child(p, side_of(p, x), None);
            }
            release(x.as_ref());
            at = p;
        }
    }
}

/// Returns the root of the tree `x` is on, walking up the parent words, or
/// `None` when `x` is on no tree.
///
/// # Safety
///
/// `x` must be the link of a live node, and the links up from it those of
/// live nodes.
#[cfg(debug_assertions)]
pub unsafe fn root_of(mut x: Ptr) -> Option<Ptr> {
    loop {
        // SAFETY: the caller's.
        match unsafe { x.as_ref() }.parent.get() {
            None => return None,
            Some(word) if is_root(word) => return Some(x),
            Some(p) => x = p,
        }
    }
}
