// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The tree against the paper.  [`Model`] is a second implementation of
//! the paper's bottom-up insertion and deletion (§2, §4), written from its
//! text with whole ranks in an arena: every condition is the paper's, on
//! rank differences, where the tree reads parities.  After each operation
//! of a random sequence the tree must have the model's shape, keys and
//! ranks, must have taken the same rebalancing steps, and must keep the
//! paper's bounds: at most two rotations per update (§4), at most d demote
//! steps (Theorem 4.1) and 3m + 2d promote steps (Theorem 4.2), and a
//! height of at most 2 lg n (Theorem 3.1) and `logφ m` (Theorem 4.3).

use crate::adapter::{key_of, link_of, node_of};
use crate::raw::{self, LEFT, Ptr, RIGHT, Side};
use crate::{Link, WavlTree};
use core::ptr::NonNull;
use std::cell::Cell;
use std::vec::Vec;

/// A rebalancing step, as the paper names it, counted by the tree in
/// tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// An insertion's "Promote".
    Promote,
    /// An insertion's "Rotate".
    InsertRotate,
    /// An insertion's "Double Rotate".
    InsertDoubleRotate,
    /// A deletion's demotion of a 2,2-leaf.
    LeafDemote,
    /// A deletion's single "Demote".
    Demote,
    /// A deletion's double "Demote".
    DoubleDemote,
    /// A deletion's "Rotate".
    DeleteRotate,
    /// A deletion's "Rotate" that demotes `z` again, a leaf.
    DeleteRotateLeaf,
    /// A deletion's "Double Rotate".
    DeleteDoubleRotate,
    /// A single rotation (§2, Fig. 1); a double rotation counts two.
    Rotation,
}

/// How many kinds of [`Step`] there are.
const STEPS: usize = 10;

/// The steps of each kind, in [`Step`] order.
type Counts = [u64; STEPS];

std::thread_local! {
    /// The steps this thread's tree took since [`take`].
    static COUNTS: Cell<Counts> = const { Cell::new([0; STEPS]) };
}

/// Counts a step the tree took.
pub fn record(step: Step) {
    COUNTS.with(|counts| {
        let mut all = counts.get();
        all[step as usize] += 1;
        counts.set(all);
    });
}

/// Returns the steps the tree took since the last call, and starts over.
fn take() -> Counts {
    COUNTS.with(|counts| counts.replace([0; STEPS]))
}

/// A node of the tests' trees.
struct Item {
    key: u32,
    link: Link,
}

crate::adapter!(ItemLink = Item { link, key key: u32 });

/// A node of the model.
#[derive(Clone, Debug)]
struct Node {
    key: u32,
    rank: i64,
    children: [Option<usize>; 2],
    parent: Option<usize>,
}

/// The paper's algorithms with whole ranks, in an arena whose slots are
/// never reused.
#[derive(Default)]
struct Model {
    nodes: Vec<Node>,
    root: Option<usize>,
    len: usize,
    /// The steps taken, in [`Step`] order.
    steps: Counts,
    /// The "Rotate" steps after which `z`, not a leaf, is 2,2: the case
    /// in which FreeBSD's default, which demotes `z` twice, would leave it
    /// 1,1 instead.
    rotate_two_two: u64,
}

impl Model {
    /// "We adopt the convention that missing nodes have rank −1" (§3).
    fn rank(&self, x: Option<usize>) -> i64 {
        x.map_or(-1, |x| self.nodes[x].rank)
    }

    /// "If x is a node with parent p(x), the rank difference of x is
    /// r(p(x)) − r(x)" (§3); for the missing child of `p` too.
    fn diff(&self, x: Option<usize>, p: usize) -> i64 {
        self.nodes[p].rank - self.rank(x)
    }

    fn child(&self, x: usize, side: Side) -> Option<usize> {
        self.nodes[x].children[usize::from(side)]
    }

    fn side_of(&self, p: usize, x: usize) -> Side {
        self.child(p, RIGHT) == Some(x)
    }

    /// "A node is i,j if its left and right children have rank
    /// differences i and j, respectively.  The definition of an i,j-node
    /// does not distinguish between left and right children, and it allows
    /// children to be missing" (§3).
    fn is(&self, x: usize, i: i64, j: i64) -> bool {
        let pair = (
            self.diff(self.child(x, LEFT), x),
            self.diff(self.child(x, RIGHT), x),
        );
        pair == (i, j) || pair == (j, i)
    }

    fn is_leaf(&self, x: usize) -> bool {
        self.nodes[x].children == [None, None]
    }

    fn count(&mut self, step: Step) {
        self.steps[step as usize] += 1;
    }

    /// Puts `new` in the place of `old` under `old`'s parent.
    fn replace(&mut self, old: usize, new: Option<usize>) {
        let parent = self.nodes[old].parent;
        match parent {
            Some(p) => {
                let side = self.side_of(p, old);
                self.nodes[p].children[usize::from(side)] = new;
            }
            None => self.root = new,
        }
        if let Some(new) = new {
            self.nodes[new].parent = parent;
        }
    }

    /// "a rotation at a left child x with parent y makes y the right child
    /// of x while preserving symmetric order; a rotation at a right child
    /// is symmetric" (§2, Fig. 1).
    fn rotate(&mut self, x: usize) {
        let y = self.nodes[x].parent.expect("a rotation at the root");
        let side = self.side_of(y, x);
        let inner = self.child(x, !side);
        self.replace(y, Some(x));
        self.nodes[x].children[usize::from(!side)] = Some(y);
        self.nodes[y].parent = Some(x);
        self.nodes[y].children[usize::from(side)] = inner;
        if let Some(inner) = inner {
            self.nodes[inner].parent = Some(y);
        }
        self.count(Step::Rotation);
    }

    /// Returns the node whose key is `key`.
    fn find(&self, key: u32) -> Option<usize> {
        let mut at = self.root;
        while let Some(x) = at {
            match key.cmp(&self.nodes[x].key) {
                core::cmp::Ordering::Less => at = self.child(x, LEFT),
                core::cmp::Ordering::Greater => at = self.child(x, RIGHT),
                core::cmp::Ordering::Equal => return Some(x),
            }
        }
        None
    }

    /// Inserts `key`, or returns `false` when it is there (§2, §4).
    fn insert(&mut self, key: u32) -> bool {
        let (mut place, mut side, mut at) = (None, LEFT, self.root);
        while let Some(x) = at {
            side = match key.cmp(&self.nodes[x].key) {
                core::cmp::Ordering::Less => LEFT,
                core::cmp::Ordering::Greater => RIGHT,
                core::cmp::Ordering::Equal => return false,
            };
            place = Some(x);
            at = self.child(x, side);
        }
        // "When inserting a new node x into a wavl tree, we give it a rank
        // of 0".
        let mut x = self.nodes.len();
        self.nodes.push(Node {
            key,
            rank: 0,
            children: [None, None],
            parent: place,
        });
        self.len += 1;
        match place {
            Some(p) => self.nodes[p].children[usize::from(side)] = Some(x),
            None => self.root = Some(x),
        }
        // "While p(x) ≠ null and p(x) is 0,1, repeat the following step:
        // Promote: Promote p(x).  Replace x by p(x)."
        while let Some(p) = self.nodes[x].parent {
            if !self.is(p, 0, 1) {
                break;
            }
            self.nodes[p].rank += 1;
            self.count(Step::Promote);
            x = p;
        }
        // "Now either the rank rule holds or p(x) is 0,2.  If the rank rule
        // does not hold (x is a 0-child), proceed as follows."
        let Some(z) = self.nodes[x].parent else {
            return true;
        };
        if self.diff(Some(x), z) != 0 {
            return true;
        }
        assert!(self.is(z, 0, 2), "p(x) is 0,2");
        // "Assume x = left(p(x)); the other possibility is symmetric.  Let
        // z = p(x) and y = right(x)."
        let side = self.side_of(z, x);
        let y = self.child(x, !side);
        if y.is_none_or(|y| self.diff(Some(y), x) == 2) {
            // "Rotate: y is null or a 2-child.  Rotate at x and demote z."
            self.rotate(x);
            self.nodes[z].rank -= 1;
            self.count(Step::InsertRotate);
        } else {
            // "Double Rotate: y is a 1-child.  Rotate at y twice, making x
            // its left child and z its right child.  Promote y and demote x
            // and z."
            let y = y.expect("y is a 1-child");
            self.rotate(y);
            self.rotate(y);
            self.nodes[y].rank += 1;
            self.nodes[x].rank -= 1;
            self.nodes[z].rank -= 1;
            self.count(Step::InsertDoubleRotate);
        }
        true
    }

    /// Deletes `key`, or returns `false` when it is not there (§2, §4).
    #[expect(
        clippy::many_single_char_names,
        reason = "the paper's names: n, q, c, p, x, y, z, v and w"
    )]
    fn delete(&mut self, key: u32) -> bool {
        let Some(mut n) = self.find(key) else {
            return false;
        };
        // "If neither child of the node x containing the item is missing,
        // we find either the next item ... We swap the item to be deleted
        // with the item found."  The next, as the tree takes it.
        if let (Some(_), Some(right)) =
            (self.child(n, LEFT), self.child(n, RIGHT))
        {
            let mut s = right;
            while let Some(left) = self.child(s, LEFT) {
                s = left;
            }
            let (a, b) = (self.nodes[n].key, self.nodes[s].key);
            self.nodes[n].key = b;
            self.nodes[s].key = a;
            n = s;
        }
        // "In the former case, we replace the leaf by a missing node; in the
        // latter case, we replace the unary node by its non-missing child."
        let q = self.nodes[n].parent;
        let side = q.is_some_and(|q| self.side_of(q, n));
        let c = self.child(n, LEFT).or_else(|| self.child(n, RIGHT));
        self.replace(n, c);
        self.len -= 1;
        let Some(q) = q else {
            return true;
        };
        // x is the child of `place.0` on `place.1`, perhaps missing.
        // "In the former case we begin the rebalancing by demoting the
        // 2,2-leaf, which either finishes the rebalancing or makes the
        // demoted node a 3-child."
        let mut place = if self.is_leaf(q) && self.is(q, 2, 2) {
            self.nodes[q].rank -= 1;
            self.count(Step::LeafDemote);
            let Some(g) = self.nodes[q].parent else {
                return true;
            };
            (g, self.side_of(g, q))
        } else {
            (q, side)
        };
        // "let x be the 3-child, let y be its sibling, and proceed as
        // follows ... While x is a 3-child and y is a 2-child or 2,2, repeat
        // the following step:"
        let y = loop {
            let (p, side) = place;
            if self.diff(self.child(p, side), p) != 3 {
                return true;
            }
            let y = self.child(p, !side).expect("a 3-child's sibling");
            // "Demote: If y is a 2-child, demote p(x); otherwise, demote
            // both y and p(x).  In either case, let x = p(x), and let y be
            // the sibling of x."
            if self.diff(Some(y), p) == 2 {
                self.nodes[p].rank -= 1;
                self.count(Step::Demote);
            } else if self.is(y, 2, 2) {
                self.nodes[y].rank -= 1;
                self.nodes[p].rank -= 1;
                self.count(Step::DoubleDemote);
            } else {
                break y;
            }
            let Some(g) = self.nodes[p].parent else {
                return true;
            };
            place = (g, self.side_of(g, p));
        };
        // "Now either the rank rule holds, or p(x) is 1,3 and y is not 2,2.
        // ... Assume x = left(p(x)); the other possibility is symmetric.
        // Let z = p(x), v = left(y), and w = right(y)."
        let (z, side) = place;
        assert!(self.is(z, 1, 3) && !self.is(y, 2, 2), "p(x) is 1,3");
        let v = self.child(y, side);
        let w = self.child(y, !side);
        if self.diff(w, y) == 1 {
            // "Rotate: w is a 1-child.  Rotate at y, promote y, and demote
            // z.  If z is a leaf, demote it again."
            self.rotate(y);
            self.nodes[y].rank += 1;
            self.nodes[z].rank -= 1;
            if self.is_leaf(z) {
                self.nodes[z].rank -= 1;
                self.count(Step::DeleteRotateLeaf);
            } else if self.is(z, 2, 2) {
                self.rotate_two_two += 1;
            }
            self.count(Step::DeleteRotate);
        } else {
            // "Double Rotate: w is a 2-child (so v is a 1-child).  Rotate at
            // v twice, making z its left child and y its right child.
            // Promote v twice, demote y once, and demote z twice."
            let v = v.expect("v is a 1-child");
            self.rotate(v);
            self.rotate(v);
            self.nodes[v].rank += 2;
            self.nodes[y].rank -= 1;
            self.nodes[z].rank -= 2;
            self.count(Step::DeleteDoubleRotate);
        }
        true
    }

    /// Checks the weak AVL rule, "All rank differences are 1 or 2 and every
    /// leaf has rank 0" (§3), symmetric order and the parent links, and
    /// returns the height, "h(x) = −1 if x is a missing node,
    /// h(x) = max{h(left(x)), h(right(x))}+1 otherwise" (§2).
    fn check(&self, x: Option<usize>, parent: Option<usize>) -> i64 {
        let Some(x) = x else {
            return -1;
        };
        let node = &self.nodes[x];
        assert_eq!(node.parent, parent, "the parent link of {}", node.key);
        if self.is_leaf(x) {
            assert_eq!(node.rank, 0, "the leaf {} has rank 0", node.key);
        }
        let mut height = 0;
        for side in [LEFT, RIGHT] {
            let c = self.child(x, side);
            let d = self.diff(c, x);
            assert!(d == 1 || d == 2, "rank difference {d} under {}", node.key);
            if let Some(c) = c {
                assert_eq!(self.nodes[c].key < node.key, side == LEFT, "order");
            }
            height = height.max(self.check(c, Some(x)) + 1);
        }
        height
    }

    /// Returns how many nodes are 2,2.
    fn two_twos(&self, x: Option<usize>) -> usize {
        x.map_or(0, |x| {
            usize::from(self.is(x, 2, 2))
                + self.two_twos(self.child(x, LEFT))
                + self.two_twos(self.child(x, RIGHT))
        })
    }
}

/// Returns the key of the node whose link is `x`.
fn key(x: Ptr) -> u32 {
    // SAFETY: the tests' nodes outlive their trees.
    unsafe { *key_of::<ItemLink>(node_of::<ItemLink>(x)).as_ref() }
}

/// Checks that the tree at `x` has the shape, keys and ranks of the model
/// at `m`, that its parent words match, and returns its rank, rebuilt from
/// the parities: the rank difference of a child is 1 when its parity and
/// its parent's differ, 2 when they match.
fn same(model: &Model, x: Option<Ptr>, m: Option<usize>, parent: Ptr) -> i64 {
    assert_eq!(x.is_some(), m.is_some(), "the shapes differ");
    let (Some(x), Some(m)) = (x, m) else {
        return -1;
    };
    let node = &model.nodes[m];
    assert_eq!(key(x), node.key, "the key in this place");
    // SAFETY: as above.
    let word = unsafe { x.as_ref() }.parent.get();
    assert_eq!(word, Some(parent), "the parent word of {}", node.key);
    let mut ranks = [0; 2];
    for side in [LEFT, RIGHT] {
        // SAFETY: as above.
        let c = unsafe { raw::child(x, side) };
        let rank = same(model, c, model.child(m, side), x);
        // SAFETY: as above.
        let one = unsafe { raw::odd(c) != raw::odd(Some(x)) };
        ranks[usize::from(side)] = rank + if one { 1 } else { 2 };
    }
    assert_eq!(ranks[0], ranks[1], "both children agree on {}", node.key);
    assert_eq!(ranks[0], node.rank, "the rank of {}", node.key);
    ranks[0]
}

/// Checks the tree against the model, and the model against the rule.
/// Returns the model's height and the root's rank.
fn compare(tree: &WavlTree<'_, ItemLink>, model: &Model) -> (i64, i64) {
    let height = model.check(model.root, None);
    let rank = same(model, tree.root, model.root, raw::ROOT);
    assert_eq!(tree.len(), model.len);
    assert_eq!(tree.is_empty(), model.root.is_none());
    (height, rank)
}

/// A small, fixed pseudo-random sequence: `SplitMix64`.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(self.next() % u64::from(n)).unwrap()
    }
}

/// Runs `ops` random operations on keys below `keys` against the tree and
/// the model, and checks both after each.  `insert_only` runs insertions
/// alone.  Returns the steps the model took, and how often `z` stayed 2,2
/// after a "Rotate".
#[expect(
    clippy::too_many_lines,
    reason = "one random operation per arm, each checked against the model"
)]
fn run(seed: u64, ops: usize, keys: u32, insert_only: bool) -> (Counts, u64) {
    let mut items: Vec<Item> = (0..keys)
        .map(|key| Item {
            key,
            link: Link::new(),
        })
        .collect();
    // A second node for each key, which the tree must refuse while the
    // first is in.
    let mut doubles: Vec<Item> = (0..keys)
        .map(|key| Item {
            key,
            link: Link::new(),
        })
        .collect();
    let mut free: Vec<Option<&mut Item>> = items.iter_mut().map(Some).collect();
    let mut doubles: Vec<Option<&mut Item>> =
        doubles.iter_mut().map(Some).collect();
    let mut tree = WavlTree::<ItemLink>::new();
    let mut model = Model::default();
    let mut rng = Rng(seed);
    let (mut m, mut d) = (0_u64, 0_u64);
    let _ = take();
    for _ in 0..ops {
        let key = rng.below(keys);
        let at = usize::try_from(key).unwrap();
        let before = model.steps;
        let action = if insert_only { 0 } else { rng.below(6) };
        match action {
            0 | 1 => {
                let inserted = model.insert(key);
                if let Some(node) = free[at].take() {
                    assert!(inserted);
                    assert!(tree.insert(node).is_ok());
                    m += 1;
                } else {
                    assert!(!inserted);
                    let double = doubles[at].take().expect("a double");
                    let back = tree.insert(double).expect_err("a double");
                    assert!(!back.link.is_linked());
                    doubles[at] = Some(back);
                }
            }
            2 => {
                let deleted = model.delete(key);
                let node = tree.remove(&key);
                assert_eq!(node.is_some(), deleted);
                if let Some(node) = node {
                    assert!(!node.link.is_linked() && node.key == key);
                    free[at] = Some(node);
                    d += 1;
                }
            }
            3 => {
                let first = tree.first().map(|node| node.key);
                let node = tree.pop_first();
                assert_eq!(node.as_ref().map(|node| node.key), first);
                if let Some(node) = node {
                    assert!(model.delete(node.key));
                    let at = usize::try_from(node.key).unwrap();
                    free[at] = Some(node);
                    d += 1;
                }
            }
            4 => {
                let last = tree.last().map(|node| node.key);
                let node = tree.pop_last();
                assert_eq!(node.as_ref().map(|node| node.key), last);
                if let Some(node) = node {
                    assert!(model.delete(node.key));
                    let at = usize::try_from(node.key).unwrap();
                    free[at] = Some(node);
                    d += 1;
                }
            }
            _ => {
                if let Some(mut node) = tree.get_ptr(&key) {
                    // SAFETY: the node is on this tree, which took it as a
                    // `&mut` borrowed for the test, and hands it back so.
                    unsafe { tree.remove_node_ptr(node) };
                    assert!(model.delete(key));
                    // SAFETY: as above.
                    free[at] = Some(unsafe { node.as_mut() });
                    d += 1;
                }
            }
        }
        let steps = take();
        let mut taken = model.steps;
        for (all, earlier) in taken.iter_mut().zip(before) {
            *all -= earlier;
        }
        assert_eq!(steps, taken, "the tree and the model rebalance alike");
        assert!(
            steps[Step::Rotation as usize] <= 2,
            "at most two rotations per update (§4)"
        );
        let (height, rank) = compare(&tree, &model);
        bounds(&model, height, rank, m, d);
        if insert_only {
            assert_eq!(model.two_twos(model.root), 0, "an AVL tree (§4)");
        }
    }
    let keys_in: Vec<u32> = tree.iter().map(|node| node.key).collect();
    let mut expected: Vec<u32> = model
        .nodes
        .iter()
        .filter(|node| model.find(node.key).is_some())
        .map(|node| node.key)
        .collect();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(keys_in, expected);
    (model.steps, model.rotate_two_two)
}

/// Checks the paper's bounds on a tree of height `height` and rank `rank`
/// after `m` insertions and `d` deletions from empty.
fn bounds(model: &Model, height: i64, rank: i64, m: u64, d: u64) {
    let steps = &model.steps;
    let demotes =
        steps[Step::Demote as usize] + steps[Step::DoubleDemote as usize];
    assert!(demotes <= d, "Theorem 4.1: at most d demote steps");
    assert!(
        steps[Step::Promote as usize] <= 3 * m + 2 * d,
        "Theorem 4.2: at most 3m + 2d promote steps"
    );
    if model.len == 0 {
        return;
    }
    // Theorem 3.1: "h ≤ k ≤ 2h, and k ≤ 2 lg n".
    assert!(
        height <= rank && rank <= 2 * height,
        "Theorem 3.1: h ≤ k ≤ 2h"
    );
    let n = float(model.len);
    assert!(
        float(rank) <= 2.0 * n.log2() + 1e-9,
        "Theorem 3.1: k ≤ 2 lg n"
    );
    // Theorem 4.3: "a wavl tree has height at most logφ m".
    let phi = f64::midpoint(1.0, 5.0_f64.sqrt());
    let limit = float(m).ln() / phi.ln();
    assert!(float(height) <= limit + 1e-9, "Theorem 4.3: h ≤ logφ m");
}

/// Returns `n` as a float, exactly: the tests' counts are small.
fn float<N: TryInto<u32>>(n: N) -> f64 {
    f64::from(n.try_into().ok().expect("a small count"))
}

/// Under Miri, which runs each operation a thousand times slower, a
/// fiftieth of the operations.  A constant, so that no branch is left
/// that coverage, which does not run under Miri, never takes.
#[cfg(miri)]
const SCALE: usize = 50;
/// Outside Miri, every operation.
#[cfg(not(miri))]
const SCALE: usize = 1;

/// The nodes of the sorted run, whose checks cost the square of their
/// number: fewer under Miri.
#[cfg(miri)]
const SORTED: u32 = 48;
/// Outside Miri, 256.
#[cfg(not(miri))]
const SORTED: u32 = 256;

#[test]
fn the_tree_rebalances_as_the_paper_does() {
    let mut all = [0; STEPS];
    let mut two_twos = 0;
    for seed in 0..8 {
        let (steps, rotate_two_two) = run(seed, 4000 / SCALE, 64, false);
        for (sum, count) in all.iter_mut().zip(steps) {
            *sum += count;
        }
        two_twos += rotate_two_two;
    }
    // Every case of Fig. 2 and Fig. 3 ran, in the tree as in the model.
    for (step, count) in all.iter().enumerate() {
        assert!(*count > 0, "step {step} never ran");
    }
    assert!(two_twos > 0, "a Rotate that leaves z 2,2 never ran");
}

#[test]
fn insertions_alone_build_an_avl_tree() {
    for seed in 0..4 {
        let _ = run(seed, 600 / SCALE, 1000, true);
    }
}

#[test]
fn a_tree_of_few_keys_rebalances_as_the_paper_does() {
    for seed in 0..32 {
        let _ = run(seed, 400 / SCALE, 6, false);
    }
}

#[test]
fn sorted_insertions_and_removals_keep_the_bounds() {
    let mut items: Vec<Item> = (0..SORTED)
        .map(|key| Item {
            key,
            link: Link::new(),
        })
        .collect();
    let mut tree = WavlTree::<ItemLink>::new();
    let mut model = Model::default();
    let (mut m, mut d) = (0, 0);
    for item in &mut items {
        assert!(model.insert(item.key));
        assert!(tree.insert(item).is_ok());
        m += 1;
        let (height, rank) = compare(&tree, &model);
        bounds(&model, height, rank, m, d);
    }
    let _ = take();
    while let Some(node) = tree.pop_first() {
        assert!(model.delete(node.key));
        d += 1;
        let (height, rank) = compare(&tree, &model);
        bounds(&model, height, rank, m, d);
    }
}

/// [`Link::new`] returns one whose fields are all zero: no parent, no
/// children, and an even rank.  Its padding may be uninitialised, so
/// nothing here reads the bytes of the whole link; what the docs promise
/// of a link of all zero bytes is in `tests/tree.rs`, as a node and a head
/// in zeroed memory.
#[test]
fn a_new_link_has_all_zero_fields() {
    let link = Link::new();
    assert!(link.parent.get().is_none());
    assert!(link.children[0].get().is_none());
    assert!(link.children[1].get().is_none());
    assert!(!link.odd.get());
}

/// The docs promise that `clear` and `Drop` run "in O(n), with no stack":
/// `raw::release_all` unlinks a leaf at a time, and the walks (`extreme`,
/// `step`) are loops too, so a tree as deep as a chain of 200 000 nodes,
/// which no rebalancing makes but a link-level builder can, needs no
/// stack deeper than a few frames: a recursive walk, at a few dozen bytes
/// a frame, overflows the 2 MiB of a test thread.
#[test]
fn walks_and_clearing_need_no_stack_however_deep_the_tree() {
    const DEPTH: usize = if cfg!(miri) { 500 } else { 200_000 };
    /// Links the items as a chain down the left children, the first item
    /// the root, and returns the root's link.
    fn chain(items: &mut [Item]) -> Ptr {
        let nodes: Vec<NonNull<Item>> =
            items.iter_mut().map(NonNull::from).collect();
        // SAFETY: the nodes are live, and the links are the items'.
        unsafe {
            let links: Vec<Ptr> = nodes
                .iter()
                .map(|&node| link_of::<ItemLink>(node))
                .collect();
            for (at, link) in links.iter().enumerate() {
                let parent = if at == 0 { raw::ROOT } else { links[at - 1] };
                link.as_ref().parent.set(Some(parent));
                link.as_ref().children[0].set(links.get(at + 1).copied());
            }
            links[0]
        }
    }
    // The keys run backwards, so the walk from the front climbs the whole
    // chain.
    let mut items: Vec<Item> = (0..DEPTH)
        .map(|at| Item {
            key: u32::try_from(DEPTH - at).expect("a small key"),
            link: Link::new(),
        })
        .collect();
    let mut tree = WavlTree::<ItemLink>::new();
    tree.root = Some(chain(&mut items));
    tree.len = DEPTH;
    assert_eq!(tree.iter().count(), DEPTH);
    assert_eq!(tree.iter().rev().count(), DEPTH);
    assert_eq!(tree.first().map(|item| item.key), Some(1));
    assert_eq!(
        tree.last().map(|item| item.key),
        Some(u32::try_from(DEPTH).expect("a small depth")),
    );
    tree.clear();
    assert!(tree.is_empty());
    drop(tree);
    assert!(items.iter().all(|item| !item.link.is_linked()));
    // Dropping walks the same way.
    let mut tree = WavlTree::<ItemLink>::new();
    tree.root = Some(chain(&mut items));
    tree.len = DEPTH;
    drop(tree);
    assert!(items.iter().all(|item| !item.link.is_linked()));
}
