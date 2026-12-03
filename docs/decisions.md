# Design decisions

Each decision cites the part of Haeupler, Sen and Tarjan, "Rank-Balanced Trees" (ACM Transactions on Algorithms
11(4), 2015) that settles it, or says that the paper leaves it open. Section numbers in the form "notes §N" point into
[`research/wavl-paper.md`](research/wavl-paper.md), which quotes the paper and compares six implementations. A
deviation from the paper needs the owner's explicit agreement and an entry here.

## Forced by the paper

### 1. Rank rule

Missing nodes have rank −1, a new node gets rank 0, every rank difference is 1 or 2, and every leaf has rank 0 (paper
§3–§4; notes §2).

### 2. Insertion

The paper's bottom-up rebalancing, case for case: promote while the parent is 0,1; then Rotate if y is null or a
2-child (demote z), else Double Rotate (promote y, demote x and z) (paper §4, Fig. 2; notes §3).

### 3. Deletion

The paper's bottom-up rebalancing, case for case: demote a 2,2-leaf; single demote while y is a 2-child, double
demote while y is 2,2; then Rotate if w is a 1-child (promote y, demote z, and demote z again only if it is a leaf),
else Double Rotate (promote v twice, demote y once, demote z twice) (paper §4, Fig. 3; notes §4). FreeBSD's default
Rotate, which always demotes z twice when v is a 2-child, is not followed (notes §9.1).

### 4. No variants

No top-down rebalancing, which loses the two-rotation worst case and the height bound of Theorem 4.3 (paper §5), and no
rebalancing with promotion, which loses Theorem 4.3 (paper §7; notes §7, §8.1). The safe-node variant (paper §4) keeps
the bounds but starts from a search from the root, which removing a node by reference does not make (decision 6; notes
§5.2, §8.1).

## Left open by the paper, decided here

### 5. A node with two children is replaced by its successor

The paper allows the successor or the predecessor (paper §2); every implementation read takes the successor (notes
§4.1, §9). Since the tree cannot move items between nodes, the successor is relinked into the removed node's place
and takes its rank, which matches the paper's item swap.

### 6. Parent pointers

The paper allows parent pointers, a path stack or a safe node (paper §4); removing a node by reference, without a
search from the root, needs parent pointers (notes §5.2).

### 7. Distinct keys only

The paper assumes distinct keys (paper §2: "We shall assume that each item has a distinct key"). Inserting a node
whose key is already in the tree leaves the tree unchanged and hands the node back; `insert_or_get` hands back the node
in the way too, which the search has reached by then, so it costs nothing. The paper's alternative, breaking
ties by item identifier, is not offered. Decided 2026-11-28.

### 8. The balance bit is the rank parity, in a field of its own

The paper's one-bit options are a rank-difference bit and the rank parity (paper §3, p. 0:6); this is the parity, so
a promotion or demotion flips it, and a missing node counts as parity 1. It is a separate field rather than a tagged
pointer bit, as in Fuchsia, `wavltree` and pvachon (notes §11); padding makes a link four words. Decided 2026-11-28.

### 9. The tree always counts its nodes

The head holds the count, and `len()` is O(1). The paper keeps no count (notes §11). Decided 2026-11-28.

### 10. A link of all zero bytes is unlinked

The root's parent word holds a fixed marker that is never dereferenced, so a lone root still reads as linked, and the
head holds no address that a link points to, so it moves freely, as in `tailq`. Fuchsia marks the root the same way,
with the tree's address instead of a fixed marker (notes §9.2). The paper has no notion of an unlinked node. Decided
2026-11-28.

### 11. No locks: `Send` and `Sync` follow the nodes

Nothing locks and nothing is atomic: `Send` and `Sync` are marker implementations, from `core`. A tree is `Send` when
its nodes are, and `Sync` when they are both, since a shared tree is only read. An `Iter` and a `Range` are `Send` and
`Sync` when the nodes are `Sync`; an `IterMut` is each when the payloads are; an `IterPtr` and a `RangePtr` yield raw
pointers and are neither. A
node that is not `Sync` can be on several trees, inserted by pointer, and those trees can each move; the insertion
contract forbids using them on two threads at once. The paper's safe-node and top-down
rebalancing are made for concurrency, and decisions 4 and 6 leave them out (paper §4, §5; notes §8.1). Decided 2026-11-28.

### 12. Queries by position: bounds, ranges and neighbors

The paper searches for one key only (§2). `lower_bound`, `upper_bound` and `floor` (the greatest key not above the one
given) are that search, which ends below the last node it reached: that node or its neighbor is the answer, so a level
costs what one of `get` does. `range` is two of them, one for each end of the range, so it is O(log n) to set up and a
step of `iter` for each node after. A range whose start lies after its end is empty, where `BTreeMap::range` panics: a
tree that may sit in a kernel has no use for a panic over a bound that came from outside. The iterator ends when its two
ends meet, not after a count, since the count of a range is not known without walking it; a `Range` is no
`ExactSizeIterator`. `next_ptr` and `prev_ptr` take a node by pointer, as `remove_node_ptr` does, and are `unsafe` for
the same reason: the node must be on this tree, which nothing in a pointer tells; debug builds check it as
`remove_node_ptr` does, by walking up to the root. They climb as `iter` does, so a walk costs O(1) amortized a step.
Rebalancing, and so the paper's bounds, are untouched. Decided 2026-12-03; `floor` added the same day.
