# WAVL trees: the paper, and the implementations checked against it

Research notes for this crate. Every design decision is meant to follow Haeupler, Sen and Tarjan, "Rank-Balanced
Trees". This file records what the paper says, what the known implementations do, and where they differ.

Three kinds of statement are kept apart:

- **Paper:** what the paper says, with section, page, figure or theorem, and a short verbatim quote in double quotes
  where the wording matters.
- **Impl:** what an implementation's source does, cited by file and line at a pinned commit. Section 9 is all of
  this kind except where labelled Inferred.
- **Inferred:** my own reasoning or derivation. Every such statement is labelled "Inferred".

Citation keys: [HST15] is the 2015 journal version, the authority here; [HST09] is the 2009 conference version. Page
numbers are those printed in the copies I read; see section 1 for how they map to the published page numbers.

## 1. Sources

### 1.1 The paper

- **[HST15]** Bernhard Haeupler, Siddhartha Sen, Robert E. Tarjan. "Rank-Balanced Trees". ACM Transactions on
  Algorithms 11(4), June 2015, Article 30, 26 pages. DOI [10.1145/2689412][hst15-doi].
  - Crossref confirms the DOI, the title, the authors, volume 11, issue 4, pages 1–26 and the date 2015-06-02
    ([Crossref record][crossref]). The article number 30 comes from the citations in the FreeBSD and Fuchsia headers
    ([FreeBSD][fb-head], [Fuchsia][fx-notes]); Crossref does not carry it.
  - **Copy read:** the authors' manuscript, [rb-trees-talg.pdf][hst15-pdf], linked from the paper's
    [Microsoft Research page][hst15-msr] and from Sen's [home page][sen-home]. It is 23 pages, built 2014-11-17, set
    in the ACM TALG template with page labels "0:1" to "0:23" and the placeholder "Vol. 0, No. 0, Article 0,
    Publication date: 2014". SHA-256 `c055a5e40edf435f51abba1568e3c4294c28e3f4a77c90dc9d40d129fa165d88`.
  - **Not read:** the published ACM version. `dl.acm.org` answered HTTP 403, and OpenAlex lists the article as closed
    access. A Princeton repository copy ([ark link][oar], cited by `cordyceps_wavl`) answered HTTP 401. So the page
    numbers below, written "p. 0:N", are the manuscript's; the published pages (30:1–30:26) differ, and I could not
    check whether the published text differs from the manuscript.
- **[HST09]** Bernhard Haeupler, Siddhartha Sen, Robert E. Tarjan. "Rank-Balanced Trees". In Algorithms and Data
  Structures (WADS 2009), LNCS 5664, pp. 351–362. DOI [10.1007/978-3-642-03367-4_31][hst09-doi] (confirmed via
  Crossref).
  - **Copy read:** the authors' copy, [rb-trees-wads09.pdf][hst09-pdf], linked from Sen's home page; 12 pages, built
    2009-05-21. It is byte-identical (SHA-256 `b9c92e717a7eba21b7a65bf9d956580248cc956b307519a8b3837746d606779c`) to
    the [Princeton COS 521 handout][hst09-princeton]. Page numbers "p. N" are this copy's 1–12. Inferred: copy page N
    is LNCS page 350 + N, since both run 12 pages.
  - **Not read:** the Springer version (the PDF link returned an HTML paywall page).
- [HST15, §1, p. 0:2] calls itself "a rewritten, improved, and expanded version" of [HST09].

### 1.2 Author code

The authors published no code that I could find. The paper links none. Sen's [home page][sen-home] lists the TALG
and WADS PDFs for this paper and nothing else: no code, no slides. I did not search Haeupler's or Tarjan's pages in
depth, and a web search for an author implementation found none.

### 1.3 Implementations read

All are pinned to a commit; line numbers below refer to that commit.

| Name             | Language | Pinned commit                                  | Cites the paper |
|------------------|----------|------------------------------------------------|-----------------|
| FreeBSD `tree.h` | C macros | `freebsd-src` `c44d2663a790` (2025-10-15)      | yes             |
| Fuchsia `fbl`    | C++      | `fuchsia` `2de0dac37a94` (2026-11-27)          | yes             |
| `wavltree`       | Rust     | `k23` `6a3d130f43e8` (2025-07-11), crate 0.0.8 | yes             |
| pvachon          | C        | `wavl_tree` `32eeff3d0484` (2022-08-27)        | yes             |
| `cordyceps_wavl` | Rust     | `cordyceps_wavl` `df834e1f442f` (2023-08-03)   | yes             |
| MaskRay          | C++      | `weak-avl-tree` `668fd6d7940d` (2025-12-18)    | not in the repo |

- The `wavltree` crate 0.0.8 from crates.io records `path_in_vcs` `libs/wavltree` and commit
  `6a3d130f43e817749dd9475f7fbfbe43f084a7ad` of `JonasKruckenberg/k23`; its `lib.rs`, `utils.rs` and `README.md` have
  the same git blob hashes as that commit, so the links below go to GitHub ([crate page][wt-crate]).
- MaskRay's repository README describes the paper's results but does not cite it; it links a blog write-up, which I
  did not read ([README][mr-readme]). I include it because it is the only implementation found that stores the rank
  parity in the low bit of the parent pointer, as this crate's README planned before decision 8 kept the parity in
  a field of its own.
- Many student WAVL implementations exist on GitHub (mostly Java coursework). I did not review them.

## 2. Definitions and the rank rule

**Paper.** From [HST15]; the location is given with each item.

- **Tree:** "A binary tree is an ordered tree in which each node x has a left child left(x) and a right child
  right(x), either or both of which may be missing. We denote a missing node by null. A node with no missing children,
  one missing child, or two missing children is binary, unary, or a leaf, respectively." (§2, p. 0:3)
- **Height:** "h(x) = −1 if x is a missing node, h(x) = max{h(left(x)), h(right(x))}+1 otherwise." (§2, p. 0:3)
- **Rank:** "A ranked binary tree is a binary tree each of whose nodes x has a non-negative integer rank r(x)."
  (§3, p. 0:4)
- **Rank of a missing node:** "We adopt the convention that missing nodes have rank −1." (§3, p. 0:4)
- **Rank difference:** "If x is a node with parent p(x), the rank difference of x is r(p(x)) − r(x)." (§3, p. 0:4)
- **i-child:** "A non-root node is an i-child if its rank difference is i." (§3, p. 0:4)
- **i,j-node:** "A node is i,j if its left and right children have rank differences i and j, respectively. The
  definition of an i,j-node does not distinguish between left and right children, and it allows children to be
  missing. For example, a leaf of rank zero is 1,1." (§3, p. 0:4)
- **Promotion and demotion:** "A promotion of a node increases its rank by one; a demotion decreases it by one."
  (§4, p. 0:6)
- **The rule:** "Weak AVL Rule: All rank differences are 1 or 2 and every leaf has rank 0." (§3, p. 0:6) A tree that
  obeys it is a "weak AVL tree or wavl tree". "The wavl trees with no 2,2-nodes are exactly the AVL trees." (§3,
  p. 0:6) It is AVL relaxed by allowing "non-leaf 2,2-nodes" (§3, p. 0:6).
- **Why leaves must have rank 0:** "The reason we have disallowed 2,2-leaves is that deleting a 2,2-leaf that is a
  2-child creates a 4-child. Rebalancing after such a deletion takes up to four rotations in the worst case, not two."
  (§4, p. 0:9)
- **Rank of a rebalancing step, of an update:** "The rank of a rebalancing step (a promote, rotate or double rotate)
  is the rank of p(x) just before the step. The rank of an insertion is the rank of the last rebalancing step, or zero
  if there is no rebalancing." (§4, p. 0:7; the same for deletions on p. 0:9)

**Inferred** consequences of the rule, used below:

- A leaf has rank 0 and is 1,1, since its missing children have rank −1.
- A unary node has rank 1 and is 1,2: its missing child has rank −1, so its rank is at most 1; its present child is
  non-negative, so its rank is at least 1. The present child is then a leaf of rank 0 and a 1-child. [HST15, §4,
  p. 0:6] uses this when it speaks of "a 1,2 unary node".
- Whenever x is a 3-child its sibling exists: r(p(x)) ≥ 2, and the sibling's rank difference is at most 2, so its rank
  is at least 0. Fuchsia states and asserts the same ([FixLR3Child][fx-3child], comment at lines 1820–1830).

## 3. Insertion

**Paper** [HST15, §4, pp. 0:6–0:7, Fig. 2].

- The new node gets rank 0: "When inserting a new node x into a wavl tree, we give it a rank of 0, making it 1,1.
  Either the tree was previously empty; or the parent of the new node was previously a 1,2 unary node, now a 1,1 binary
  node; or the parent of the new node was previously a 1,1-leaf, now a 0,1 unary node." Only the third case violates
  the rule: "the new node is a 0-child".
- The steps, verbatim:
  - "While p(x) ≠ null and p(x) is 0,1, repeat the following step:"
  - "Promote: Promote p(x). Replace x by p(x)."
  - "Now either the rank rule holds or p(x) is 0,2. If the rank rule does not hold (x is a 0-child), proceed as
    follows. Assume x = left(p(x)); the other possibility is symmetric. Let z = p(x) and y = right(x). Apply the
    appropriate one of the following two steps:"
  - "Rotate: y is null or a 2-child. Rotate at x and demote z. This restores the rank rule."
  - "Double Rotate: y is a 1-child. Rotate at y twice, making x its left child and z its right child. Promote y and
    demote x and z. This restores the rank rule."
- Invariant and termination: "During rebalancing there is exactly one violation of the rank rule: x is a 0-child. The
  rebalancing process, if it occurs, walks up the path from the newly inserted node, doing one or more promote steps
  followed by at most one rotate or double rotate step. After the first promote step, x is always 1,2." (p. 0:7)
- Rotation: "a rotation at a left child x with parent y makes y the right child of x while preserving symmetric order;
  a rotation at a right child is symmetric." (§2, p. 0:4, Fig. 1)
- "Insertion with bottom-up rebalancing does not create any 2,2-nodes (but it can destroy them). Thus a wavl tree
  built by starting with an empty tree and doing a sequence of insertions with bottom-up rebalancing is an AVL tree."
  (p. 0:7) "our bottom-up insertion algorithm for wavl trees is exactly the original insertion algorithm for AVL trees"
  (§8, p. 0:20).
- Fig. 2 caption: "Numbers next to edges are rank differences. The promote step may repeat. All cases have mirror
  images."

**Rank changes per step.** Inferred: my arithmetic from Fig. 2, with k = r(z) = r(x) just before the terminal step.

| Step          | When                          | Ranks                     | Result                       |
|---------------|-------------------------------|---------------------------|------------------------------|
| Promote       | p(x) is 0,1                   | p(x) +1                   | p(x) 1,2; repeat at p(x)     |
| Rotate        | p(x) 0,2, y null or a 2-child | z k→k−1                   | x and z 1,1; done            |
| Double rotate | p(x) 0,2, y a 1-child         | y k−1→k, x k→k−1, z k→k−1 | y 1,1; x, z 1,1 or 1,2; done |

**Pseudocode.** Mine. Comments in double quotes are verbatim from [HST15, §4]; everything else, including the
structure, is my rendering.

```text
insert(n):
    attach n at the missing node where the search for its key ends     # §2
    r(n) := 0                                   # "we give it a rank of 0"
    x := n
    while p(x) != null and p(x) is 0,1:         # "While p(x) ≠ null and p(x) is 0,1"
        promote p(x)                            # "Promote p(x). Replace x by p(x)."
        x := p(x)
    if p(x) == null or x is not a 0-child:      # "Now either the rank rule holds or p(x) is 0,2"
        return
    # mirror everything below when x is a right child
    z := p(x); y := right(x)                    # "Let z = p(x) and y = right(x)."
    if y == null or y is a 2-child:             # "Rotate: y is null or a 2-child."
        rotate at x                             # x takes z's place; z becomes right(x)
        demote z
    else:                                       # "Double Rotate: y is a 1-child."
        rotate at y; rotate at y                # x = left(y), z = right(y), y takes z's place
        promote y; demote x; demote z
```

Inferred: in the Rotate step, y is null only when x has rank 1, since a missing y has rank −1 and x is 1,2 by then.
A missing y is then a 2-child under the rank −1 convention, so "y is null" is a special case of "y is a 2-child";
[HST09] does not list it separately (section 8.2).

## 4. Deletion

### 4.1 A node with two children

**Paper** [HST15, §2, p. 0:3]: "If neither child of the node x containing the item is missing, we find either the
next item or the previous item, by walking down through left, respectively right children of the right, respectively
left child of x until reaching a node with a missing left, respectively right child. We swap the item to be deleted
with the item found. Now the item to be deleted is in either a leaf or a unary node. In the former case, we replace
the leaf by a missing node; in the latter case, we replace the unary node by its non-missing child."

So the paper allows either the successor or the predecessor and does not prefer one. [HST09, §2, p. 3] says the same.
It swaps items, not nodes. Inferred: an intrusive tree cannot move items between nodes, so it must relink the found
node into the deleted node's position and give it the deleted node's rank; positions and ranks then match the paper's
item swap exactly. Every implementation in section 9 does this, and every one picks the successor.

### 4.2 Rebalancing

**Paper** [HST15, §4, pp. 0:7–0:9, Fig. 3].

- The violations: "Deletion of a leaf or a unary node in a wavl tree can violate the rank rule, either by creating a
  2,2-leaf or by creating a 3-child. The former happens if the deleted node is a leaf that is a 1-child of a unary
  node: the unary node becomes a 2,2-leaf. The latter happens if the deleted node is a 2-child: the node replacing it
  becomes a 3-child, which is null if the deleted node was a leaf." (pp. 0:7–0:8)
- The 2,2-leaf: "In the former case we begin the rebalancing by demoting the 2,2-leaf, which either finishes the
  rebalancing or makes the demoted node a 3-child." (p. 0:8)
- The steps, verbatim (p. 0:8):
  - "let x be the 3-child, let y be its sibling, and proceed as follows"
  - "While x is a 3-child and y is a 2-child or 2,2, repeat the following step:"
  - "Demote: If y is a 2-child, demote p(x); otherwise, demote both y and p(x). In either case, let x = p(x), and let
    y be the sibling of x."
  - "Now either the rank rule holds, or p(x) is 1,3 and y is not 2,2. If the rank rule does not hold (x is a 3-child),
    proceed as follows. Assume x = left(p(x)); the other possibility is symmetric. Let z = p(x), v = left(y), and
    w = right(y). Apply the appropriate one of the following two steps:"
  - "Rotate: w is a 1-child. Rotate at y, promote y, and demote z. If z is a leaf, demote it again. This restores the
    rank rule."
  - "Double Rotate: w is a 2-child (so v is a 1-child). Rotate at v twice, making z its left child and y its right
    child. Promote v twice, demote y once, and demote z twice. This restores the rank rule."
- Fig. 3 caption: "The demote step may repeat. All cases have mirror images. In Rotate, if z becomes a leaf, it is
  demoted again, making it a 1,1 node and making y a 2,2 node." Fig. 3 draws only the non-leaf Rotate case; the leaf
  case is in the text and the caption.
- Names: "We call a demote step a single demote if it demotes only p(x), a double demote if it demotes both y and
  p(x)." (p. 0:9)
- Invariant: "During deletion rebalancing there is exactly one violation of the rank rule: x is a 3-child." (p. 0:9)
- Case count: "the sibling can be in one of four states: 1,1, or 1,2 with a left or right 1-child, or 2,2. The rotate
  step actually handles two cases" (p. 0:9), namely y is 1,1 or y is 1,2 with w its 1-child.

**Rank changes per step.** Inferred: my arithmetic from Fig. 3, with k = r(p(x)) before the step; in Rotate and
Double Rotate, z = p(x).

| Step           | When                           | Ranks                       | Result                          |
|----------------|--------------------------------|-----------------------------|---------------------------------|
| Leaf demote    | the parent became a 2,2-leaf   | leaf 1→0                    | 1,1 leaf; it may be a 3-child   |
| Single demote  | x 3-child, y 2-child           | p(x) k→k−1                  | p(x) 1,2; repeat at p(x)        |
| Double demote  | x 3-child, y 1-child and 2,2   | y k−1→k−2, p(x) k→k−1       | p(x) 1,2, y 1,1; repeat at p(x) |
| Rotate         | p(x) 1,3, y not 2,2, w 1-child | y k−1→k, z k→k−1            | y 1,2; z 1,2 or 2,2; done       |
| Rotate, leaf z | as above, z ends as a leaf     | y 1→2, z 2→0                | y 2,2; z a 1,1 leaf; done       |
| Double rotate  | p(x) 1,3, y not 2,2, w 2-child | v k−2→k, y k−1→k−2, z k→k−2 | v 2,2; y, z 1,1 or 1,2; done    |

Inferred: z can become a leaf in Rotate only when x and v are both null, which forces k = 2.

**Pseudocode.** Mine, as for insertion; comments in double quotes are verbatim from [HST15, §2 and §4].

```text
delete(n):
    if n has two children:              # "either the next item or the previous item"
        s := successor (or predecessor) of n
        put s in n's place with n's rank; n is now in s's old place    # intrusive relink, inferred
    q := p(n); c := the child of n, or null
    was_2_child := q != null and n is a 2-child      # read before unlinking
    replace n by c
    if q == null: return
    if was_2_child:
        x := c                          # "the node replacing it becomes a 3-child"
    else if q is now a leaf:            # n was the leaf 1-child of unary q: q is a 2,2-leaf
        demote q                        # "demoting the 2,2-leaf"
        if p(q) == null or q is not a 3-child: return
        x := q
    else:
        return                          # the rank rule holds
    loop:                               # "While x is a 3-child and y is a 2-child or 2,2"
        y := sibling of x               # never null here (section 2)
        if y is a 2-child: demote p(x)                   # single demote
        else if y is 2,2: demote y; demote p(x)          # double demote
        else: break
        x := p(x)
        if p(x) == null or x is not a 3-child: return
    # "p(x) is 1,3 and y is not 2,2"; mirror everything below when x is a right child
    z := p(x); v := left(y); w := right(y)
    if w is a 1-child:                  # "Rotate: w is a 1-child."
        rotate at y; promote y; demote z
        if z is a leaf: demote z        # "If z is a leaf, demote it again."
    else:                               # "Double Rotate: w is a 2-child (so v is a 1-child)."
        rotate at v; rotate at v        # z = left(v), y = right(v), v takes z's place
        promote v twice; demote y; demote z twice
```

### 4.3 Rotation bound and termination

**Paper.** "Rebalancing after an insertion or deletion takes at most two rotations and O(log n) rank changes in the
worst case. In a red-black tree, insertion rebalancing takes at most two rotations in the worst case, but deletion
rebalancing can take three. Indeed, we know of no other kind of balanced binary tree in which rebalancing after a
deletion takes at most two rotations." [HST15, §4, p. 0:9]

**Paper.** The deletion process "walks up the path from the original x, doing one or more demote steps followed by at
most one rotate or double rotate step." [HST15, §4, p. 0:9]

Inferred: "one or more" is too strong for deletion. Take z of rank 2 with a leaf 2-child x and a unary 1-child y of
rank 1 whose only child is a leaf. Deleting x makes null a 3-child; y is a 1-child and 1,2, not 2,2, so no demote
step applies and the first step is Rotate (if y's child is on the side away from x) or Double Rotate.
[HST09, §3, p. 6] says "zero or more demotion and double demotion steps", which is right. For insertion "one or
more promote steps" is right, because the first violation is always a 0,1 parent.

## 5. Representation and node structure

### 5.1 Balance information

**Paper** [HST15, §3, p. 0:6], verbatim: "We can represent ranks in a wavl tree using one bit per node. The most
straightforward way to do this is to use the bit in a node to indicate whether its rank difference is 1 or 2. In this
representation the root does not need a bit, since it does not have a rank difference. An alternative suggested by
Uri Zwick (private communication, 2013) is to store in each node the parity of its rank. Storing rank parities
instead of rank differences has at least two possible advantages: increasing or decreasing the rank of a node by one
can be done with a single bit flip, and one can use a dummy node null, with a rank of −1 and a rank parity of 1, to
represent all missing nodes."

**Paper.** For AVL trees the paper gives the rank-difference bit as Brown's representation: "we can store a bit in
each child indicating whether its rank difference is 1 or 2. This pushes the balance information down a level,
thereby reducing the storage needed from a trit to a bit per node." [HST15, §3, p. 0:5]

**Paper.** [HST09, §3, p. 3 and p. 5] gives only the rank-difference bit: "One bit per non-root node still suffices
to encode the rank differences." The rank-parity option is new in [HST15].

The paper does not say how to recover a rank difference from parities, or where to keep the bit. Inferred:

- With parities, the rank difference of a child c of p is 1 when parity(c) ≠ parity(p) and 2 when they are equal,
  provided the difference is known to be 1 or 2. A missing child has parity 1, per the paper's dummy null.
- During rebalancing the violating node is a 0-child (insertion) or a 3-child (deletion). Parity cannot tell a
  0-child from a 2-child, or a 3-child from a 1-child, so the algorithm must know from context which node may be the
  violator. Fuchsia says exactly this: "Without this knowledge, it is not possible to detect a 3 child using only rank
  parity" ([FixLR3Child][fx-3child], lines 1783–1787). A FreeBSD reviewer noted the analogous ambiguity for
  rank-difference bits: "during rebalancing, a 0-child's rank difference is even, but the child is not red"
  ([D25480][fb-d25480]).
- With one rank-difference bit stored in each node about itself, a missing child has no node to hold its bit. Its
  difference follows from the parent when the rule holds (1 under a leaf, 2 under a unary node), but that needs care
  mid-rebalance. This is presumably why FreeBSD keeps two bits per node, one per child, null children included (see
  section 9.1).

### 5.2 Parent pointers, a path stack, or a safe node

**Paper.** The base model has child pointers only: "by a binary tree we mean an internal binary search tree, with
each node having pointers to its children." [HST15, §2, p. 0:4]

**Paper** [HST15, §4, p. 0:11]: "The rebalancing process needs access to the affected nodes on the search path. There
are several ways to provide such access. One is to add parent pointers to the tree. This uses extra space, three
pointers per node instead of two, and increases the cost of rotations by a constant factor: six pointers change per
rotation instead of three." It also offers a two-pointer representation [Fredman et al. 1986] ("This saves space but
costs time"), and: "we can store the search path as the search proceeds from the root, either in a separate stack or
by reversing child pointers along the path." A third method keeps a "safe node", "the topmost node that will be
affected by rebalancing", and then does "appropriately modified rebalancing steps top-down starting from the safe
node"; it "needs only O(1) extra space" and "can avoid the need for parent pointers or a stack".

So the paper permits parent pointers and does not require them. Every implementation in section 9 uses parent
pointers. Inferred: an intrusive tree that removes a node given by reference, without a key search, needs parent
pointers; the stack and safe-node methods both assume the operation starts with a search from the root.

## 6. Keys and search

**Paper** [HST15, §2, p. 0:3]: "A binary search tree stores a set of items, each of which has a key selected from a
totally ordered universe. We shall assume that each item has a distinct key; if not, we break ties by item
identifier. In an internal binary search tree, each node contains an item, and the items are arranged in symmetric
order: the key of the item in node x is greater, respectively less than those of all items in its left, respectively
right subtree."

- The order is strict, so the tree as defined holds distinct keys. Equal keys are allowed only by making them
  distinct: "we break ties by item identifier". The paper says nothing more about duplicates. [HST09, §2, p. 2] has
  the same sentence.
- Search: "If they are equal, we have found the desired item. If the search key is less, respectively greater than
  that of the item in the root, we search recursively in the left, respectively right subtree of the root." (§2,
  p. 0:3) Insertion searches for the key and replaces the missing node it reaches.
- For external trees only, "We allow a non-leaf node to have the same key as a leaf", and on equality "the search
  proceeds in the left subtree" (§2, p. 0:3). The paper's algorithms are stated for internal trees: "Henceforth by a
  binary tree we mean an internal binary search tree" (§2, p. 0:4).
- Inferred: in an intrusive tree, the node's address is a natural "item identifier", which would give a total order
  on (key, address). The paper does not say what the identifier is.

## 7. Bounds

**Paper.** Theorem statements, verbatim, from [HST15]. m and d count insertions and deletions from an empty tree,
and n = m − d (§2, p. 0:4). φ is the golden ratio, lg is log₂.

- **AVL height, for comparison:** "k ≤ logφ n ≤ 1.4404 lg n" for an AVL tree of rank k (§3, p. 0:5).
- **Theorem 3.1** (p. 0:6): "If k, h, and n are the rank, height, and size of a wavl tree, respectively, then
  h ≤ k ≤ 2h, and k ≤ 2 lg n." So the height is at most 2 lg n, with or without deletions.
- **Without deletions** (§4, p. 0:10): "a wavl tree built from an empty tree by doing only insertions is an AVL tree;
  hence its height is at most logφ n".
- **Theorem 4.1** (p. 0:9): "In a wavl tree with bottom-up rebalancing, there are at most d demote steps over all
  deletions, where d is the number of deletions."
- **Theorem 4.2** (p. 0:9): "In a wavl tree with bottom-up rebalancing, there are at most 3m + 2d ≤ 5m promote steps
  over all insertions, where m and d are the number of insertions and deletions, respectively."
- **Amortized summary** (§4, p. 0:9): "Although rebalancing after an insertion or deletion takes O(log n) rank changes
  in the worst case, it takes only O(1) amortized." And "the total deletion rebalancing time in wavl trees is linear
  in the number of deletions, independent of the number of insertions. This is not true in red-black trees".
- **Theorem 4.3** (p. 0:10): "With bottom-up rebalancing, a wavl tree has height at most logφ m, where m is the
  number of insertions and φ is the golden ratio." It follows that "if d ≤ (1 − ε)m, then h ≤ logφ n + logφ(1/ε)"
  (p. 0:10). The proof's count is "history-based" (p. 0:10). Combined: the height bound is "min{logφ m, 2 lg n}"
  (§8, p. 0:20).
- **Theorem 4.3 needs bottom-up rebalancing without the variants.** It fails for top-down rebalancing: "the proof of
  Theorem 4.3 is no longer valid: the induction does not apply to the 2,2-nodes created by forced resets during
  insertions" (§5, p. 0:12). Rebalancing with promotion "invalidates the proof of Theorem 4.3" (§7, p. 0:17).
- **Theorem 5.1** (top-down, p. 0:12): with "a forced reset during insertion at the fifth 1,1-node in a row and during
  deletion at the third node in a row that is 2,2, or 1,2 with a 1-child that is 2,2, then the number of rebalancing
  steps is O(m + d)".
- **Theorem 6.1** (p. 0:13, due to Mehlhorn and Tsakalidis): "In a wavl tree with bottom-up rebalancing and no
  deletions, the number of insertion rebalancing steps of rank k is O(m/φ^k)".
- **Theorem 6.2** (p. 0:14): "In a wavl tree with bottom-up rebalancing, the number of deletion rebalancing steps of
  rank k is O(d/b₁^k), where d is the number of deletions and b₁ is the plastic constant", b₁ = 1.3247..., "the
  unique real root of b₁³ − b₁ − 1 = 0" (p. 0:13).
- **Theorem 6.3** (p. 0:14): "the number of insertion rebalancing steps of rank k is O(m/b₁^k)".
- **Theorem 6.4** (top-down, p. 0:16): "the number of rebalancing steps of rank k is O(m/b₂^k)", b₂ = 1.053....
- **Theorems 7.1–7.4** (rebalancing with promotion, pp. 0:18–0:19): at most "3m+d ≤ 4m promote steps"; O(d/√2^k)
  deletion and O(m/√2^k) insertion rebalancing steps of rank k bottom-up; O(m/b₃^k), b₃ = 1.150..., top-down.
- **Theorems 8.1–8.5** (pp. 0:19–0:20): ignoring ranks, wavl trees are a proper subset of red-black trees; a red-black
  tree can be re-ranked into a wavl tree "if and only if it does not contain a lopsided node".
- **Theorem 9.1** (p. 0:21): "the number of rebalancing steps at a node of size s or more is O(m/s^(lg b₁))".

Inferred: per update, the bottom-up algorithm does at most one rotate or double rotate (so at most two rotations),
plus promote or demote steps whose total over a sequence is at most 3m + 2d + d by Theorems 4.1 and 4.2, so O(1)
amortized rebalancing steps per update.

## 8. Other operations, variants, version differences and errata

### 8.1 Variants in [HST15]

- **Safe-node rebalancing** (§4, p. 0:11): bottom-up steps run top-down from a safe node found during the search;
  O(1) extra space; supports locking. The safe node for insertion and deletion is defined on p. 0:11.
- **Top-down rebalancing with fixed look-ahead** (§5, pp. 0:11–0:12): "force a reset of the safe node after O(1) search
  steps"; "the worst-case number of rotations per update becomes Θ(log n)". Its point is concurrency: "the critical
  section of an insertion encompasses only O(1) nodes at any time." Other look-ahead trade-offs are in §9, p. 0:22.
- **Rebalancing with promotion** (§7, p. 0:17, Fig. 4): "at the end of a double rotate step during deletion, if node z
  is a non-leaf 1,1 node, we promote it; otherwise, if y is a non-leaf 1,1 node, we promote it." Drawbacks: "it is
  slightly more complicated than the original, and it invalidates the proof of Theorem 4.3". It improves the constants
  of Theorems 4.2, 6.2, 6.3 and 6.4 (Theorems 7.1–7.4).
- **External search trees** (§2, p. 0:3): "Our results extend to external binary search trees" (p. 0:4).
- The paper defines no other operations (no join, split, rank or select).

### 8.2 Differences between [HST09] and [HST15] that matter

- **Name.** [HST09] calls the structure "rank-balanced trees or rb-trees" (§3, p. 5); [HST15] calls it the "weak AVL
  tree, abbreviated wavl tree" and uses "rank-balanced" for the framework.
- **The rule's wording.** [HST09, §3, p. 5]: "we relax the rank rule to allow non-leaf 2,2-nodes as well as 1,1- and
  1,2-nodes; leaves must still be 1,1-nodes." [HST15, §3, p. 0:6]: "All rank differences are 1 or 2 and every leaf has
  rank 0." Inferred: equivalent, since a 1,1-leaf has rank 0. [HST09] says "integer rank"; [HST15] says "non-negative".
- **Representation.** [HST09] gives only a rank-difference bit per non-root node; [HST15] adds the rank-parity
  alternative (section 5.1).
- **Insertion.** Same cases. [HST09, §3, p. 4] phrases them as a repeated step with a Stop case, and its Rotation
  condition is "Node t is a 2-child" without the "null" of [HST15]. Inferred: equivalent under the rank −1 convention.
- **Deletion.** Same cases, but [HST09, §3, p. 6] folds the 2,2-leaf into the loop ("Stop: Node p is null, or q is
  not a 3-child and p is not a 2,2-node of rank 1"; "Demotion: Node s is a 2-child. Demote p."). Its Rotation says
  "If t is missing, demote p again. (In this case q is also missing, and p is now a leaf, whose rank must be zero.)"
  [HST15] says "If z is a leaf, demote it again". Inferred: equivalent, since t (v in [HST15]) missing forces q (x)
  missing. [HST09] takes q as a right child; [HST15] takes x as a left child.
- **Promotion variant.** [HST09, §5, p. 11]: "promote p if it is a 1,1-node after the step, or promote s if it but not
  p is a 1,1-node after the step", with no "non-leaf" condition. [HST15, §7] adds "non-leaf", and Fig. 4 notes "if z is
  a leaf, it is not promoted". Inferred: without it a leaf could be promoted to rank 1, breaking the leaf rule.
- **Theorems.** [HST09] Theorem 2: "The total number of rebalancing steps is at most 3m + 6d" (p. 8). [HST15] splits
  this into Theorems 4.1 and 4.2 (d demotes; 3m + 2d promotes). [HST09] Theorem 5 has base 2^(1/3) (p. 11); [HST15]
  has the plastic constant (Theorems 6.2, 6.3). Top-down look-ahead differs: [HST09] Theorem 6 resets "after six
  search steps in an insertion, four in a deletion" (p. 11); [HST15] Theorem 5.1 resets at the fifth and third nodes.
- **Typos fixed in [HST15].** [HST09, p. 3] has "φ = (1 + √2)/2"; [HST15, p. 0:5] has "(1 + √5)/2". [HST09]
  Theorem 3 writes "lgφ m" (p. 8) for logφ m.

### 8.3 Errata and known issues

No erratum or corrigendum was found: a web search returned none, and the ACM page, where one would be linked, was not
readable (section 1.1). These inconsistencies are in the [HST15] manuscript I read; whether the published version
fixes them is unverified:

- §4, p. 0:9: deletion does "one or more demote steps"; it can do none (section 4.3).
- §6, p. 0:14: Theorem 6.2 states O(d/b₁^k), but its proof ends "there are O(m/b₁^k) deletion rebalancing steps of
  rank k".
- §6, p. 0:16: the proof of Theorem 6.4 says "the third node in a row that is 2,2, or 1,2 with a 1-child that is 1,1",
  while the theorem says "with a 1-child that is 2,2".
- §8, p. 0:20: the proof of Theorem 8.3 ends "r′(p(x)) = r′(x) + 2 if x is black"; from context it should read "if
  p(x) is black" (inferred).
- Fig. 3 draws the Rotate step only for a non-leaf z; the leaf case is in the text and caption. FreeBSD's author
  cites this figure as the reason for his deviation (section 9.1).

## 9. Implementations compared to the paper

### 9.0 Summary

| Implementation   | Balance information                | Delete swap | Equal keys            | Cases vs paper |
|------------------|------------------------------------|-------------|-----------------------|----------------|
| FreeBSD `tree.h` | 2 rank-diff bits in parent pointer | successor   | rejected              | Rotate differs |
| Fuchsia `fbl`    | `bool` rank parity field           | successor   | assert, find, replace | match          |
| `wavltree`       | `bool` rank parity field           | successor   | panic                 | match          |
| pvachon          | `bool` rank parity field           | successor   | error code            | match          |
| `cordyceps_wavl` | `i8` full rank                     | successor   | replace               | match          |
| MaskRay          | rank parity bit in parent pointer  | successor   | allowed, go left      | match          |

All use parent pointers and bottom-up rebalancing; none implements the top-down, safe-node or promotion variants.

### 9.1 FreeBSD `sys/sys/tree.h`

- **The switch to weak AVL.** Commit [e605dcc][fb-commit-wavl] by Doug Moore, 2020-07-23, review
  [D25480][fb-d25480] "Change from red-black to wavl balancing for RB trees" (Phabricator revision rS363450). The
  commit message's rationale, verbatim: "Removing a node from a wavl tree never requires more than two rotations,
  which is better than either red-black or AVL trees. Inserting a node into a wavl tree never requires more than two
  rotations, which matches red-black and AVL trees. The only disadvantage of wavl trees to red-black trees is that
  more insertions are likely to adjust the tree a bit. That's the cost of keeping the tree more balanced." And:
  "Testing has shown that for the cases where red-black trees do worst, wavl trees better balance leads to faster
  lookups, so that if lookups outnumber insertions by a nontrivial amount, lookup time saved exceeds the extra cost of
  balancing." The review page records the author's timings: sorted inserts and removals 20.8 s (red-black) against
  16.1 s (wavl); random ones 19.8 s against 20.5 s; sorted with 100 lookups per removal 28.8 s against 22.8 s. I did
  not reproduce them.
- **Groundwork.** Two earlier commits dropped the color field and moved the balance bits into the parent pointer:
  [36ba4b3][fb-commit-bits1] (D25105) and [3a50975][fb-commit-bits2] (D25418).
- **Balance information.** `RB_ENTRY` holds `rbe_link[3]`: up, left, right ([lines 320–354][fb-entry]). The low two
  bits of a node's own up pointer say whether its left (`_RB_L` = 1) and right (`_RB_R` = 2) child edges have rank
  difference 2, which FreeBSD calls "red"; this needs 4-byte alignment (comment at lines 325–331). So each node stores
  two rank-difference bits about its children, null children included, and none about itself. This is neither of the
  paper's one-bit options. The man page: "Rank differences are stored in each tree node" ([tree.3][fb-man-rb]).
- **Rank numbering differs.** The header says "The rank of the null node is -1" and lists the conditions "every
  rank-difference is 1 or 2" and "the rank of any leaf is 1" ([lines 52–71][fb-head]). With null at −1 a leaf has
  rank 0 or 1, so "1" contradicts both the paper's "every leaf has rank 0" and the header's own null rank. The
  diagnostic `RB_RANK` returns 0 for `NULL` and rejects a leaf with two long edges ([lines 497–522][fb-rank]), so in
  code the ranks are the paper's plus one. Moore wrote in D25480: "I'm adding 1 to the definition of rank used in the
  paper." Inferred: only the numbering differs; "no 2,2-leaf" is the same rule.
- **Insertion** ([lines 527–631][fb-ins]): the paper's promote loop, then Rotate or Double Rotate. Inferred, from
  tracing the bit updates for each case: the resulting ranks match Fig. 2 exactly. It differs only in mechanics: it
  flips the sibling edge's bit before choosing between Promote and a rotation, since both need that flip, and the
  Double Rotate's second rotation is the Rotate step's code.
- **Deletion, two children** ([lines 775–826][fb-remove]): relinks the successor ("leftmost of right subtree") into
  the removed node's place; the successor takes over the removed node's up pointer, bits included, and so its rank.
- **Deletion rebalancing** ([lines 644–766][fb-rem-color]). The 2,2-leaf demote, the no-violation exit, the single and
  double demote ([lines 652–686][fb-rem-leaf]) and Double Rotate ([lines 687–716][fb-rem-dbl]) match the paper
  (inferred, from tracing the bits).
- **Deviation: the Rotate step** ([lines 717–763][fb-rem-rot]). When v is a 2-child of y, FreeBSD by default always
  demotes z twice, to rank k − 2, so z is 1,1 and y is 2,2. The paper demotes z once, so z is 2,2 at rank k − 1 and y
  is 1,2, and demotes z again only if z is a leaf. The header explains ([lines 633–642][fb-strict]): "This
  implementation always has the parent in its new position with lower rank, to avoid the leaf check. Define
  RB_STRICT_HST to 1 to get the behavior that HST describes." `RB_STRICT_HST` defaults to 0. Moore in D25480:
  "doing exactly what the picture shows would create a leaf with rank 1, an no-no. So, I'm demoting z to keep that
  from happening." The paper's text already covers that leaf case; only Fig. 3 omits it. The option was added by
  commit [2120d7f][fb-commit-strict] (review [D35524][fb-d35524]), whose message calls the default "still correct, but
  slightly more efficient".
- **Inferred, on the deviation:** both outcomes satisfy the rank rule. The proofs of Theorems 4.1 and 4.2 appear to
  survive: the step still adds at most one 2,2-node and at most one non-leaf 1,1-node, and it happens at most once per
  deletion. For Theorem 4.3, y ends with z's old rank and total count, which the paper's own proof accepts ("This is
  also true of y in a rotate step if z is demoted twice"), and z ends 1,1 over two children that satisfy the
  inequality. I have not written this out as a proof.
- **Equal keys.** `RB_INSERT` returns the existing element with an equal key and does not insert ([lines
  851–871][fb-insert]); the man page: "return a pointer to the element with the colliding key"
  ([tree.3][fb-man-ret]). `RB_INSERT_NEXT` and `RB_INSERT_PREV` insert next to a given element without a search, and
  with `DIAGNOSTIC` kernels assert strict order (`cmp < 0`) ([lines 932–994][fb-next]). `RB_FIND` returns the equal
  element; `RB_NFIND` returns the least element not less than the key ([lines 873–912][fb-find]).
- **Not in the paper.** Augmentation hooks `RB_AUGMENT` and `RB_AUGMENT_CHECK` ([lines 361–381][fb-aug]); insertion
  next to a known element; `RB_REINSERT`. The head holds only the root, with no count ([lines 307–318][fb-headstruct]).
  `RB_REMOVE` leaves the removed element's links as they were, so there is no "unlinked" marker (inferred from lines
  775–826).

### 9.2 Fuchsia `fbl::WAVLTree` (`intrusive_wavl_tree.h`)

- **Cites** the paper with DOI and Article 30, and the [HST15] manuscript URL ([notes, line 20 on][fx-notes]).
- **Balance information.** The node state holds `parent_`, `left_`, `right_` and `rank_` ([line 77 on][fx-state]).
  By default `rank_` is a `bool` rank parity: "By default, we just use a bool to record the rank parity of a node.
  During testing, however, we actually use a specialized version of the node state in which the rank is stored as an
  int32_t" ([internal header, line 138 on][fx-ranktype]). Promote and demote flip the bit; double promote and double
  demote are no-ops ([line 126 on][fx-parity]). This is the paper's rank-parity option, kept in its own field rather
  than in a pointer.
- **Insertion** ([BalancePostInsert, line 1635 on][fx-postins]; [PostInsertFixupLR, line 1568 on][fx-fixup]): the
  paper's promote loop, with "our parent is now a 0,1 node iff `(!N * !P * S) + (N * P * !S)`" over the parities of
  node, parent and sibling, then Rotate when "(Y is null) or (Y is a 2-child)", else Double Rotate (promote Y,
  demote X and Z). Matches the paper.
- **Deletion, two children** ([internal_erase, line 990 on][fx-ierase]): "swap it with the left-most node of the
  right-hand sub-tree", that is the successor; the swap exchanges `rank_` too ([SwapWithRightDescendant, line 1257
  on][fx-swap]).
- **Deletion rebalancing.** If the removed node was a 1-child, check for a 2,2-leaf and demote it
  ([Fix22Leaf, line 1732 on][fx-22leaf]); if it was a 2-child, run the 3-child loop, which follows "While X is a
  3-child and Y is a 2-child, or a 2,2 node" ([FixLR3Child, line 1771 on][fx-3child]); then Rotate with "If Z is a
  leaf, demote it twice." and "else demote Z once.", or Double Rotate with "Promote V twice.", "Demote Y once." and
  "Demote Z twice." ([DoRotations, line 1911 on][fx-rot]). Matches the paper, including the leaf case.
- **Equal keys.** `insert()` must not collide: "This is only allowed during an insert_or_find operation (collision is
  non-null). Assert this in debug builds." ([line 927 on][fx-collide]). Inferred from lines 928–929: in a release
  build `insert()` then writes through its null default `collision` pointer. `insert_or_find` returns the colliding
  element, and `insert_or_replace` swaps the new element into the old one's place and returns the old one ([public
  API, line 343 on][fx-api]).
- **Unlinked marker.** `InContainer()` is `parent_ != nullptr` ([line 77 on][fx-state], lines 97–98). The root's
  parent, and the outermost child links, hold a sentinel, the tree's address with bit 0 set ([internal_insert, line
  884 on][fx-iins], lines 894–897; [sentinel notes][fx-sentinel]), so even a one-node tree's root reads as linked.
- **Not in the paper.** Cached leftmost and rightmost nodes and a size counter (`SizeOrder::Constant` by default)
  ([tree state, line 1981 on][fx-size]); observer hooks for augmentation and for counting promotions, demotions and
  rotations in tests ([observer, line 19 on][fx-observer]); `upper_bound` and `lower_bound`.

### 9.3 `wavltree` crate (k23)

- **Cites** the paper (the [HST15] manuscript URL) and names pvachon and Fuchsia as further references
  ([README, lines 133–154][wt-readme]).
- **Balance information.** `LinksInner` holds `rank_parity: bool` and `up`, `left`, `right`; debug builds add a full
  `rank: usize` to check the rule ([lines 1448–1529][wt-links]). A missing node counts as parity 1, since it "has
  rank -1 and therefore parity 1" ([utils.rs, lines 56–63][wt-parity]).
- **Insertion** ([lines 1083–1180][wt-ins-bal]): the Fuchsia parity formulation of the paper's steps. Matches.
- **Deletion** ([lines 1009–1081][wt-remove]): successor (`find_minimum(right)`); then the 3-child loop and rotations
  ([lines 1182–1273][wt-rem-3]), including the second demotion of z under `z_links.is_leaf()`, and the 2,2-leaf case
  ([lines 1275–1296][wt-rem-22]). Matches.
- **Equal keys.** `insert` panics with "already inserted" ([lines 677–725][wt-insert], line 697).
- **Unlinked marker.** `is_linked()` is true when any of `up`, `left`, `right` is set ([lines 1448–1529][wt-links],
  lines 1512–1516). Inferred: the only node of a one-node tree has all three unset, so it reports itself unlinked, and
  the `assert!(!ptr_links.is_linked())` in `insert` would not catch inserting it into a second tree.
- **Not in the paper.** Augmentation hooks (`after_insert`, `after_remove`, `after_rotate`), cursors, entry API, size
  counter.

### 9.4 pvachon `wavl_tree` (C)

- **Cites** [HST15] ([README][pv-readme], line 52) and says it uses "the rebalancing weak AVL algorithm described in
  [Haeupler et. al]" (line 3).
- **Balance information.** `struct wavl_tree_node` has `left`, `right`, `parent` and `bool rp`, "Rank parity"
  ([wavltree_priv.h, lines 113–128][pv-node]); a `NULL` node has parity `true` ([wavltree.c, lines 62–127][pv-parity]).
  The README notes the bit "could fairly easily be encoded as a high-order bit in one of these pointers"
  ([README][pv-readme], lines 22–29).
- **Insertion** ([lines 358–443][pv-insbal]) and **deletion** ([3-child, lines 635–739][pv-del3];
  [2,2-leaf, lines 741–765][pv-del22]): match the paper, including the second demotion of z under
  `__wavl_tree_node_is_leaf(z)` in Rotate. Deletion of a binary node uses "the successor (next) node" ([lines 768–888][pv-remove]).
- **Equal keys.** `wavl_tree_insert` leaves the tree unchanged and returns `WAVL_ERR_TREE_DUPE`
  ([lines 446–516][pv-insert]).
- **Unlinked marker.** `wavl_tree_remove` clears the removed node's links and parity (lines 883–885); there is no
  query for it. No size counter.

### 9.5 `cordyceps_wavl` (Rust)

- **Cites** "the paper [Rank-Balanced Trees] by Haeupler, Sen and Tarjan" and uses its notation ([lines 1–24][cw-head]).
- **Balance information.** Stores the full rank as `Rank(i8)`; in release builds the rank tests compare parities, in
  debug builds exact differences ([lines 104–206][cw-rank]). Not one bit.
- **Deletion** ([lines 862–942][cw-remove]): successor; then the 3-child loop and rotations, with `demote_twice(z)`
  when `is_leaf(z)` and `demote(z)` otherwise ([lines 1044–1102][cw-rebal]). Matches.
- **Equal keys.** `insert` replaces the existing element with the new one, giving the new one the old rank, and
  returns the old one ([lines 655–713][cw-insert]).
- **Unlinked marker.** Same rule as `wavltree`, any link set ([lines 1281–1285][cw-linked]); inferred, with the same
  one-node-tree gap.

### 9.6 MaskRay `weak-avl-tree` (C++)

- **Balance information.** `abs_rank.cc` keeps the rank parity in bit 0 of `par_and_flg`, the parent pointer
  ([lines 11–21][mr-node]); `child_rank_diff.cc` keeps two child rank-difference bits there instead, as FreeBSD does
  ([README][mr-readme]).
- **Insertion** ([lines 58–92][mr-insbal]) and **deletion** ([lines 192–249][mr-remove], successor, and "if
  (!p->ch[0] && !p->ch[1]) p->flip();" for the leaf case of Rotate): match the paper (inferred, from reading
  `abs_rank.cc` only).
- **Equal keys are allowed.** Insertion descends with `d = *p < *x` ([lines 94–116][mr-insert]), and `operator<`
  compares the key `i` ([line 30][mr-cmp]), so an equal key goes left. Inferred: a new element lands before all
  existing equal ones. This is not the paper's tie-break by identifier; it relies on removal by node pointer, never by
  key.

## 10. What the paper dictates for the crate

Each item is forced by the paper as cited; items marked "inferred" follow from it by my reasoning.

1. **Ranks and the rule.** Missing nodes have rank −1; a new node gets rank 0; every rank difference is 1 or 2; every
   leaf has rank 0 (§3, p. 0:6; §4, p. 0:6).
2. **Bottom-up insertion** exactly as in §4: promote while the parent is 0,1; then Rotate if y is null or a 2-child
   (demote z), else Double Rotate (promote y, demote x and z). It is AVL insertion (§8, p. 0:20).
3. **Bottom-up deletion** exactly as in §4: demote a 2,2-leaf; single demote while y is a 2-child, double demote while
   y is 2,2; then Rotate if w is a 1-child (promote y, demote z, demote z again if it is a leaf), else Double Rotate
   (promote v twice, demote y once, z twice). Following the paper strictly means not taking FreeBSD's default Rotate
   (section 9.1): z is demoted twice only when it is a leaf.
4. **No variants**, if the bounds are to be the paper's headline ones (inferred from §5 and §7): top-down
   rebalancing loses the two-rotation worst case and Theorem 4.3; rebalancing with promotion loses Theorem 4.3.
   Bottom-up gives at most two rotations per update (§4, p. 0:9), O(1) amortized rank changes (Theorems 4.1, 4.2),
   height at most min{logφ m, 2 lg n} (Theorems 3.1, 4.3), and logφ n with no deletions (§4, p. 0:10).
5. **A node with two children** is replaced by its successor or its predecessor (§2, p. 0:3). The paper allows either,
   so either choice follows it; all six implementations take the successor.
6. **One bit per node suffices** (§3, p. 0:6), and the rank parity is one of the paper's two options (Zwick's), with
   null treated as parity 1. The README's choice of the rank parity therefore follows the paper. Where the bit lives
   is not dictated (section 11).
7. **Distinct keys, or ties broken by item identifier** (§2, p. 0:3). A tree that admits equal keys without a
   tie-break is outside the paper's model (inferred).
8. **Parent pointers are allowed** (§4, p. 0:11) but not required; for removal by node reference they are needed
   (inferred, section 5.2).
9. **Rotations** are the single rotation of Fig. 1 (§2, p. 0:4); a double rotation is two of them at the same node
   (§4).

README check as of 2026-11-28, before later rewording (the README is not modified here). Its claims then matched
the paper: at most two rotations per insertion or removal (§4, p. 0:9); O(1) amortized rank changes (§4, p. 0:9);
AVL height while there are no removals (§4, p. 0:10); never more than 2 lg n (Theorem 3.1); one bit, the rank
parity (§3, p. 0:6). Storing that bit in the low bit of the parent pointer was then the crate's own choice (now
decision 8 keeps it in a field of its own); the paper does not mention placement. The README of that check also
said the tree is "after FreeBSD's `sys/tree.h`": FreeBSD's default Rotate step does not follow the paper (item 3).

## 11. What the paper leaves open, and what implementations chose

- **Where the balance bit lives.** Paper: one bit per node, rank difference or rank parity (§3, p. 0:6), nothing
  about placement. FreeBSD: two child rank-difference bits in the low bits of the node's parent pointer. MaskRay: rank
  parity in bit 0 of the parent pointer (once this crate's plan, before decision 8). Fuchsia, `wavltree`,
  pvachon: a separate `bool`.
  `cordyceps_wavl`: a full `i8` rank.
- **Successor or predecessor.** Paper: either (§2, p. 0:3). All six: successor.
- **How keys are ordered in the API.** Paper: keys from "a totally ordered universe" (§2, p. 0:3). FreeBSD: a
  `cmp(a, b)` returning a signed value. Fuchsia: `KeyTraits` with `GetKey`, `LessThan`, `EqualTo`. `wavltree` and
  `cordyceps_wavl`: `Ord` on a key type, with `Borrow` lookups in `wavltree`. pvachon: key-to-node and node-to-node
  callbacks. MaskRay: `operator<` on nodes.
- **Duplicates.** Paper: assume distinct, "if not, we break ties by item identifier" (§2, p. 0:3), and nothing else.
  FreeBSD: reject and return the existing element. Fuchsia: assertion in `insert`, plus `insert_or_find` and
  `insert_or_replace`. `wavltree`: panic. pvachon: error code. `cordyceps_wavl`: replace. MaskRay: allowed, the new
  element goes before existing equals. None breaks ties by identifier.
- **How "unlinked" is marked.** Paper: silent (it has no notion of a node outside the tree). FreeBSD: no marker.
  Fuchsia: null parent, with a tagged sentinel as the root's parent, so a lone root is still "linked". `wavltree` and
  `cordyceps_wavl`: all links null, which misreports a lone root (inferred). pvachon: links cleared, no query.
- **Counting.** Paper: n, m, d appear only in the analysis. FreeBSD: no count. Fuchsia: a size counter by default.
  `wavltree` and `cordyceps_wavl`: a size counter. pvachon: none. MaskRay: a subtree size in every node, for order
  statistics.
- **Parent pointers, stack, or safe node.** Paper: any of them (§4, p. 0:11). All six: parent pointers.
- **Mirror cases.** Paper: "All cases have mirror images" (Fig. 2, Fig. 3). FreeBSD: direction bits and XOR.
  Fuchsia: `LRTraits` templates. `wavltree`, `cordyceps_wavl`, MaskRay: a direction value. pvachon: duplicated code.
- **Augmentation, ordered iteration, bounds, insertion next to a known node.** Not in the paper. FreeBSD, Fuchsia
  and `wavltree` offer augmentation hooks, and MaskRay keeps a built-in subtree size and sum. All but pvachon (insert,
  find, remove only) offer ordered iteration. FreeBSD offers `RB_INSERT_NEXT` and `RB_INSERT_PREV`.

## 12. Not verified

- The published [HST15] text and page numbers (ACM, closed access) and the published [HST09] (Springer). Whether the
  inconsistencies in section 8.3 survive into the published version.
- The article number 30, which I took from the FreeBSD and Fuchsia citations because Crossref omits it.
- Haeupler's and Tarjan's home pages for code (only Sen's page was checked, plus a web search).
- The benchmark figures in D25480, and the FreeBSD and MaskRay case analyses beyond reading the code. No code was
  built or run.
- The full text of MaskRay's blog post and of `child_rank_diff.cc`.

[hst15-doi]: https://doi.org/10.1145/2689412
[hst15-pdf]: https://sidsen.azurewebsites.net/papers/rb-trees-talg.pdf
[hst15-msr]: https://www.microsoft.com/en-us/research/publication/rank-balanced-trees-2/
[crossref]: https://api.crossref.org/works/10.1145/2689412
[oar]: http://arks.princeton.edu/ark:/88435/pr1nz5z
[hst09-doi]: https://doi.org/10.1007/978-3-642-03367-4_31
[hst09-pdf]: https://sidsen.azurewebsites.net/papers/rb-trees-wads09.pdf
[hst09-princeton]: https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/WADSrb-trees.pdf
[sen-home]: https://sidsen.azurewebsites.net/
[fb-head]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L52-L71
[fb-entry]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L320-L354
[fb-rank]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L497-L522
[fb-ins]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L527-L631
[fb-strict]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L633-L642
[fb-rem-color]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L644-L766
[fb-rem-leaf]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L652-L686
[fb-rem-dbl]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L687-L716
[fb-rem-rot]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L717-L763
[fb-remove]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L775-L826
[fb-insert]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L851-L871
[fb-find]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L873-L912
[fb-next]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L932-L994
[fb-aug]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L361-L381
[fb-headstruct]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/sys/sys/tree.h#L307-L318
[fb-man-rb]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/share/man/man3/tree.3#L380-L398
[fb-man-ret]: https://github.com/freebsd/freebsd-src/blob/c44d2663a790b31bc1cd08958b45a661487c0287/share/man/man3/tree.3#L780-L810
[fb-commit-wavl]: https://github.com/freebsd/freebsd-src/commit/e605dcc939848312a201b4aa53bd7bb67d862b18
[fb-d25480]: https://reviews.freebsd.org/D25480
[fb-commit-strict]: https://github.com/freebsd/freebsd-src/commit/2120d7f57aa0ee48d0be7a4309072bb332d568dd
[fb-d35524]: https://reviews.freebsd.org/D35524
[fb-commit-bits1]: https://github.com/freebsd/freebsd-src/commit/36ba4b393ff710c0dd8c222ab4f4eeae9fd34f96
[fb-commit-bits2]: https://github.com/freebsd/freebsd-src/commit/3a509754ded1408eb5a28fd11f1e549846356c76
[fx-notes]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#20
[fx-state]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#77
[fx-parity]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#126
[fx-ranktype]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree_internal.h#138
[fx-observer]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree_internal.h#19
[fx-sentinel]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_container_utils.h#444
[fx-api]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#343
[fx-iins]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#884
[fx-collide]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#927
[fx-ierase]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#990
[fx-swap]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1257
[fx-fixup]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1568
[fx-postins]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1635
[fx-22leaf]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1732
[fx-3child]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1771
[fx-rot]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1911
[fx-size]: https://fuchsia.googlesource.com/fuchsia/+/2de0dac37a94878c8c50ff76c578afd4a0ab4aa6/zircon/system/ulib/fbl/include/fbl/intrusive_wavl_tree.h#1981
[wt-crate]: https://crates.io/crates/wavltree
[wt-readme]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/README.md#L133-L154
[wt-insert]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L677-L725
[wt-remove]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L1009-L1081
[wt-ins-bal]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L1083-L1180
[wt-rem-3]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L1182-L1273
[wt-rem-22]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L1275-L1296
[wt-links]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/lib.rs#L1448-L1529
[wt-parity]: https://github.com/JonasKruckenberg/k23/blob/6a3d130f43e817749dd9475f7fbfbe43f084a7ad/libs/wavltree/src/utils.rs#L56-L63
[pv-readme]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/README.md
[pv-node]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree_priv.h#L113-L128
[pv-parity]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L62-L127
[pv-insbal]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L358-L443
[pv-insert]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L446-L516
[pv-del3]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L635-L739
[pv-del22]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L741-L765
[pv-remove]: https://github.com/pvachon/wavl_tree/blob/32eeff3d0484321515977f80972992157639af21/wavltree.c#L768-L888
[cw-head]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L1-L24
[cw-rank]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L104-L206
[cw-insert]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L655-L713
[cw-remove]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L862-L942
[cw-rebal]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L1044-L1102
[cw-linked]: https://github.com/dataphract/cordyceps_wavl/blob/df834e1f442f248f4e7408d93531f8b9fe70b67f/src/lib.rs#L1281-L1285
[mr-readme]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/README.md
[mr-node]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/abs_rank.cc#L11-L21
[mr-cmp]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/abs_rank.cc#L30
[mr-insbal]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/abs_rank.cc#L58-L92
[mr-insert]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/abs_rank.cc#L94-L116
[mr-remove]: https://github.com/MaskRay/weak-avl-tree/blob/668fd6d7940d6ce2050fbd457c2c62c3ba0a0cc3/abs_rank.cc#L192-L249
