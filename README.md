# wavl

An intrusive, sorted, balanced binary search tree for Rust: a weak AVL (WAVL) tree, after Haeupler, Sen and Tarjan,
"Rank-Balanced Trees" (ACM Transactions on Algorithms 11(4), 2015). The links live inside caller-owned nodes, so the
tree never allocates or frees. The crate is `no_std` and needs no `alloc`.

Every algorithmic decision follows the paper. [`docs/research/wavl-paper.md`](docs/research/wavl-paper.md) records
what it says, and how other implementations compare with it; [`docs/decisions.md`](docs/decisions.md) lists each
decision and the part of the paper behind it.

- The paper's bottom-up insertion and deletion, case for case: at most two rotations per update, O(1) amortized rank
  changes, and a height of at most `min(logφ m, 2 lg n)` for a tree of n nodes, after m insertions since it was empty.
- A four-word link: the parent, the two children and the rank's parity, the paper's one bit per node. A two-word
  head: the root and the number of nodes, so `len()` is O(1).
- Distinct keys, as the paper assumes: `insert` hands back a node whose key is already in the tree. Lookups take a
  borrowed form of the key, as `BTreeMap`'s do.
- Queries by position, as `BTreeMap` has them: `lower_bound`, `upper_bound`, `floor` (the greatest key not above the
  one given, in one descent), `range` (O(log n) to set up, then a step of `iter` a node; a start past the end is
  empty, not a panic), `next_ptr` and `prev_ptr` from a node known by pointer (debug builds check that the node is on
  this tree), and `insert_or_get`, which hands back the node in the way as well as the one that did not fit.
- `Link::is_linked()` in every build. A link of all zero bytes is unlinked, a lone root reads as linked, and a head
  of all zero bytes is an empty tree. Nothing points into a head, so it moves freely.
- Nodes lent as `&'nodes mut Node` are handed back the same way when they leave, so the borrow checker keeps a linked
  node alive, in place and on one tree at a time. The `_ptr` operations work on raw pointers instead, and
  `remove_node_ptr` unlinks a node known by pointer without a search.
- A payload adapter, `adapter!(TimerLink = Timer { link, key deadline: u64, mut info: Info })`, lends each linked
  node's payload as `&mut Info` through `get_mut`, `first_mut`, `last_mut` and `iter_mut`, and checks at compile
  time that the payload lies apart from the link and the key.
- No locks and no atomics. A tree is `Send` when its nodes are, and `Sync` when they are both; a walk goes where the
  references it yields may.
- Debug builds check that an inserted node is aligned and its link on no tree, that a node removed by pointer is on
  this tree, that a node that leaves is its parent's child, that a query lies outside the node or payload that is
  handed out, that the head does too, that a walk finds a node after the one it yielded, and, where one comparison
  tells, that the link of a linked node was not overwritten.

```rust
use wavl::{Link, WavlTree};

struct Timer {
    deadline: u64,
    link: Link,
}

wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });

let mut timers = [30, 10, 20].map(|deadline| Timer { deadline, link: Link::new() });
let mut tree = WavlTree::<TimerLink>::new();
for timer in &mut timers {
    assert!(tree.insert(timer).is_ok());
}
let soonest = tree.pop_first().map(|timer| timer.deadline);
assert_eq!(soonest, Some(10));
assert_eq!(tree.len(), 2);
```

## Tests against the paper

`src/tests.rs` holds a second implementation of the paper, written from its text with whole ranks rather than
parities. Random sequences of insertions and removals run on both; after each operation the tree must have the
model's shape, keys and ranks, must have taken the same rebalancing steps, and must keep the paper's bounds: at most
two rotations per update, Theorems 4.1 and 4.2 on demote and promote steps, and Theorems 3.1 and 4.3 on height.
Insertions alone must build an AVL tree, and every case of the paper's Figures 2 and 3 must run, among them a Rotate
that leaves its z a 2,2 node, where FreeBSD's default would demote it twice.

## Why a WAVL tree

An intrusive container gives each element exactly one node, embedded in the element. A B-tree cannot work that way:
one of its nodes holds many keys, so the tree would have to allocate its nodes, and keys move between nodes as they
split and merge, so an element could not stay where its owner put it. B-trees are fast because keys sit packed
together, and intrusive elements sit wherever their owners put them, so that advantage is gone anyway. Intrusive
sorted trees are binary trees: Linux's `rbtree`, NetBSD's `rbtree(3)`, Boost.Intrusive, Fuchsia's `fbl::WAVLTree`
and FreeBSD's `sys/tree.h`.

Among the binary trees, the weak-AVL rules of Haeupler, Sen and Tarjan ("Rank-Balanced Trees", ACM Transactions on
Algorithms 11(4), 2015) take at most two rotations per insertion or removal, where a red-black removal can take
three, and O(1) amortized rank changes. They keep the tree shorter: an AVL tree's height, about 1.44 log₂ n, while
there are no removals, and never more than a red-black tree's 2 log₂ n. One bit of balance per node suffices.

## Minimum supported Rust version

Rust 1.99. The crate is written in the 2024 edition.

## Development

CI runs these checks on each PR. Every test binary runs through `.github/limit.sh`, the runner `.cargo/config.toml`
names, which allows it 512 MiB of data memory and a timeout after cargo builds it without the limit; `tests/limits.rs`
fails when a test runs without it. Miri runs its own runner, so it runs under `limit.sh` as a whole:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked --release
python3 -I .github/check_workflows.py
cargo doc --no-deps --locked
cargo build --locked --target x86_64-unknown-none
cargo test --locked
cargo test --locked --release
nightly=+nightly-2026-10-04
miri=".github/limit.sh cargo $nightly miri test --locked"
strict=-Zmiri-strict-provenance
cargo $nightly miri setup  # Miri's sysroot, built without the limit, which it outgrows
cargo $nightly test --locked --doc
MIRIFLAGS="$strict -Zmiri-symbolic-alignment-check" $miri
MIRIFLAGS="$strict -Zmiri-tree-borrows" $miri
MIRIFLAGS=$strict $miri --release
MIRIFLAGS=$strict $miri --target i686-unknown-linux-gnu
MIRIFLAGS="$strict -Zmiri-tree-borrows" $miri --target s390x-unknown-linux-gnu
```

`Cargo.toml` denies every warning, and Clippy's pedantic, nursery and cargo groups, so these checks need no flags. CI
runs them on the toolchains pinned in `.github/actions/setup-rust` and `.github/workflows/test.yml`.
The no_std build needs its target: `rustup target add x86_64-unknown-none`. The doctests run on nightly as well,
because only nightly rustdoc checks the error code of a `compile_fail` block. Miri runs on a 32-bit and a big-endian
target too.

Coverage must be complete: every code region of `src/` runs in the tests, in some instantiation of its generic code.
`.github/coverage.py` checks it on the JSON of `cargo llvm-cov report --json`, after the tests ran under
`cargo llvm-cov show-env`.

`src/tests.rs` checks the tree against the paper, as above; `tests/tree.rs` checks the public interface,
`tests/threads.rs` what is `Send` and `Sync` and what is not, `tests/misuse.rs` the misuse that debug builds catch,
`tests/quotes.rs` what `src/lib.rs` quotes from the paper's §2, `tests/documentation.rs` what
`.github/workflows/lint.yml` promises of its documentation build, and `tests/checks.rs` the adapter's compile-time
checks, run at run time so that coverage reaches them. The `compile_fail` doctests in `src/adapter.rs` hold what must
not compile.

CI also packages the crate, builds the library on Rust 1.99.0, the minimum, and lints the Markdown with
markdownlint-cli2.

## License

MIT, see [LICENSE](LICENSE).
