// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! The tree's operations, through its public interface.

use std::cmp::Ordering;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::ptr::{self, NonNull};
use wavl::{Link, WavlTree};

/// A node ordered by `key`, with a payload.
struct Item {
    key: u32,
    link: Link,
    hits: u32,
}

impl Item {
    const fn new(key: u32) -> Self {
        Self {
            key,
            link: Link::new(),
            hits: 0,
        }
    }
}

wavl::adapter!(ItemLink = Item { link, key key: u32, mut hits: u32 });

type Tree<'nodes> = WavlTree<'nodes, ItemLink>;

/// Returns the keys of `tree`, in order.
fn keys(tree: &Tree<'_>) -> Vec<u32> {
    tree.iter().map(|item| item.key).collect()
}

/// Returns nodes keyed `keys`.
fn items(keys: impl IntoIterator<Item = u32>) -> Vec<Item> {
    keys.into_iter().map(Item::new).collect()
}

#[test]
fn an_empty_tree_holds_nothing() {
    let mut tree = Tree::new();
    assert!(tree.is_empty());
    assert_eq!(tree.len(), 0);
    assert!(tree.first().is_none() && tree.last().is_none());
    assert!(tree.first_ptr().is_none() && tree.last_ptr().is_none());
    assert!(tree.pop_first().is_none() && tree.pop_last().is_none());
    assert!(tree.pop_first_ptr().is_none() && tree.pop_last_ptr().is_none());
    assert!(tree.get(&1).is_none() && tree.get_ptr(&1).is_none());
    assert!(!tree.contains_key(&1));
    assert!(tree.remove(&1).is_none() && tree.remove_ptr(&1).is_none());
    assert!(tree.first_mut().is_none() && tree.last_mut().is_none());
    assert!(tree.get_mut(&1).is_none());
    assert_eq!(tree.iter().len(), 0);
    assert!(tree.iter().next().is_none() && tree.iter().next_back().is_none());
    assert!(
        tree.iter_mut().next().is_none()
            && tree.iter_mut().next_back().is_none()
    );
    assert_eq!(tree.iter_ptr().size_hint(), (0, Some(0)));
    tree.clear();
    assert!(Tree::default().is_empty());
}

#[test]
fn nodes_come_out_in_the_order_of_their_keys() {
    let mut nodes = items([5, 3, 8, 1, 4, 7, 9, 2, 6]);
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    assert_eq!(tree.len(), 9);
    assert_eq!(keys(&tree), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let back: Vec<u32> = tree.iter().rev().map(|item| item.key).collect();
    assert_eq!(back, [9, 8, 7, 6, 5, 4, 3, 2, 1]);
    assert_eq!(tree.first().map(|item| item.key), Some(1));
    assert_eq!(tree.last().map(|item| item.key), Some(9));
    assert_eq!(tree.get(&4).map(|item| item.key), Some(4));
    assert!(tree.contains_key(&7) && !tree.contains_key(&10));
    let all: Vec<u32> = (&tree).into_iter().map(|item| item.key).collect();
    assert_eq!(all, keys(&tree));
}

#[test]
fn an_equal_key_comes_back_and_leaves_the_tree_alone() {
    let mut first = Item::new(1);
    let mut second = Item::new(1);
    let mut tree = Tree::new();
    assert!(tree.insert(&mut first).is_ok());
    let back = tree.insert(&mut second).expect_err("the key is there");
    assert!(!back.link.is_linked());
    back.hits = 3;
    assert_eq!(tree.len(), 1);
    let only = tree.first().expect("a node");
    assert_eq!((only.key, only.hits), (1, 0));
    let pointer = NonNull::from(back);
    // SAFETY: the node is live, on no tree, and reached only through
    // `pointer` while the tree lives.
    let refused = unsafe { tree.insert_ptr(pointer) };
    assert_eq!(refused, Err(pointer));
}

#[test]
fn leaving_marks_a_link_as_on_no_tree() {
    let mut nodes = items(0..6);
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let first = tree.pop_first().expect("a node");
    assert!(first.key == 0 && !first.link.is_linked());
    let last = tree.pop_last().expect("a node");
    assert!(last.key == 5 && !last.link.is_linked());
    let middle = tree.remove(&3).expect("a node");
    assert!(middle.key == 3 && !middle.link.is_linked());
    assert!(tree.remove(&3).is_none());
    assert_eq!(keys(&tree), [1, 2, 4]);
    assert!(tree.iter().all(|item| item.link.is_linked()));
}

#[test]
fn a_lone_root_is_linked() {
    let mut node = Item::new(1);
    let mut tree = Tree::new();
    assert!(tree.insert(&mut node).is_ok());
    assert!(tree.first().is_some_and(|root| root.link.is_linked()));
    let node = tree.pop_first().expect("the root");
    assert!(!node.link.is_linked());
    assert!(tree.is_empty());
}

#[test]
fn clearing_or_dropping_unlinks_every_node() {
    let mut nodes = items(0..100);
    {
        let mut tree = Tree::new();
        for node in &mut nodes {
            assert!(tree.insert(node).is_ok());
        }
        tree.clear();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
    }
    assert!(nodes.iter().all(|item| !item.link.is_linked()));
    {
        let mut tree = Tree::new();
        for node in &mut nodes {
            assert!(tree.insert(node).is_ok());
        }
    }
    assert!(nodes.iter().all(|item| !item.link.is_linked()));
}

#[test]
fn pointers_are_the_ones_inserted() {
    let mut nodes = items([4, 2, 6, 1, 3, 5, 7]);
    let base = nodes.as_mut_ptr();
    let at = |i: usize| {
        // SAFETY: `i` is in bounds.
        NonNull::new(unsafe { base.add(i) }).expect("not null")
    };
    let mut tree = Tree::new();
    for i in 0..nodes.len() {
        // SAFETY: the nodes outlive the tree, and are reached only through
        // these pointers while it lives.
        assert!(unsafe { tree.insert_ptr(at(i)) }.is_ok());
    }
    assert_eq!(tree.first_ptr(), Some(at(3)));
    assert_eq!(tree.last_ptr(), Some(at(6)));
    assert_eq!(tree.get_ptr(&2), Some(at(1)));
    let order: Vec<NonNull<Item>> = tree.iter_ptr().collect();
    assert_eq!(order, [3, 1, 4, 0, 5, 2, 6].map(at));
    assert_eq!(tree.remove_ptr(&4), Some(at(0)));
    assert_eq!(tree.pop_first_ptr(), Some(at(3)));
    assert_eq!(tree.pop_last_ptr(), Some(at(6)));
    // SAFETY: the node is on this tree, reached through its pointer.
    unsafe { tree.remove_node_ptr(at(5)) };
    assert_eq!(keys(&tree), [2, 3, 6]);
    // SAFETY: as above.
    unsafe { tree.remove_node_ptr(at(1)) };
    // SAFETY: as above.
    unsafe { tree.remove_node_ptr(at(2)) };
    // SAFETY: as above.
    unsafe { tree.remove_node_ptr(at(4)) };
    assert!(tree.is_empty());
    drop(tree);
    assert!(nodes.iter().all(|item| !item.link.is_linked()));
}

#[test]
fn payloads_are_lent_mutably() {
    let mut nodes = items([3, 1, 2]);
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    tree.iter_mut().for_each(|hits| *hits += 1);
    for hits in &mut tree {
        *hits *= 10;
    }
    *tree.first_mut().expect("a node") += 1;
    *tree.last_mut().expect("a node") += 3;
    *tree.get_mut(&2).expect("a node") += 2;
    if let Some(hits) = tree.iter_mut().next_back() {
        *hits += 100;
    }
    let hits: Vec<(u32, u32)> =
        tree.iter().map(|item| (item.key, item.hits)).collect();
    assert_eq!(hits, [(1, 11), (2, 12), (3, 113)]);
    assert_eq!(tree.iter_mut().len(), 3);
}

#[test]
fn walks_meet_from_both_ends() {
    let mut nodes = items(1..=5);
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let mut walk = tree.iter();
    assert_eq!(walk.size_hint(), (5, Some(5)));
    assert_eq!(walk.next().map(|item| item.key), Some(1));
    assert_eq!(walk.next_back().map(|item| item.key), Some(5));
    let copy = walk.clone();
    assert_eq!(walk.next().map(|item| item.key), Some(2));
    assert_eq!(walk.next_back().map(|item| item.key), Some(4));
    assert_eq!(walk.len(), 1);
    assert_eq!(walk.next_back().map(|item| item.key), Some(3));
    assert!(walk.next().is_none() && walk.next_back().is_none());
    assert!(walk.next().is_none());
    let rest: Vec<u32> = copy.map(|item| item.key).collect();
    assert_eq!(rest, [2, 3, 4]);
    let mut pointers = tree.iter_ptr();
    let second = pointers.clone().nth(1);
    assert_eq!(pointers.nth(1), second);
    assert_eq!(pointers.next_back(), tree.last_ptr());
    let mut payloads = tree.iter_mut();
    assert_eq!(payloads.size_hint(), (5, Some(5)));
    assert!(payloads.next().is_some());
    assert!(format!("{payloads:?}").starts_with("IterMut"));
}

#[test]
fn keys_are_looked_up_by_a_borrowed_form() {
    struct Named {
        name: String,
        link: Link,
    }
    wavl::adapter!(NamedLink = Named { link, key name: String });
    let mut nodes = ["delta", "alpha", "charlie", "bravo"].map(|name| Named {
        name: name.to_owned(),
        link: Link::new(),
    });
    let mut tree = WavlTree::<NamedLink>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    assert!(tree.contains_key("charlie"));
    assert_eq!(
        tree.get("bravo").map(|node| node.name.as_str()),
        Some("bravo")
    );
    assert_eq!(tree.remove("alpha").map(|node| node.name.len()), Some(5));
    let names: Vec<&str> = tree.iter().map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["bravo", "charlie", "delta"]);
}

#[test]
fn a_head_moves_freely() {
    let mut nodes = items(0..50);
    let (even, odd): (Vec<&mut Item>, Vec<&mut Item>) =
        nodes.iter_mut().partition(|item| item.key % 2 == 0);
    let mut tree = Tree::new();
    for node in even {
        assert!(tree.insert(node).is_ok());
    }
    let mut boxed = Box::new(tree);
    let mut moved = Vec::new();
    for node in odd {
        assert!(boxed.insert(node).is_ok());
    }
    moved.push(*boxed);
    let mut tree = moved.pop().expect("the tree");
    let mut other = Tree::new();
    mem::swap(&mut tree, &mut other);
    assert!(tree.is_empty());
    assert_eq!(keys(&other), (0..50).collect::<Vec<u32>>());
    assert!(other.remove(&25).is_some());
    assert_eq!(other.len(), 49);
}

#[test]
fn zeroed_memory_is_an_empty_tree_and_unlinked_nodes() {
    // SAFETY: a head and a node of all zero bytes are valid: an empty tree,
    // and a node whose link is on no tree.
    let mut node: Item = unsafe { mem::zeroed() };
    assert!(!node.link.is_linked());
    // SAFETY: as above.
    let mut tree: Tree<'_> = unsafe { mem::zeroed() };
    assert!(tree.is_empty());
    node.key = 9;
    assert!(tree.insert(&mut node).is_ok());
    assert_eq!(keys(&tree), [9]);
}

#[test]
fn a_node_joins_several_trees_through_several_links() {
    struct Task {
        id: u32,
        deadline: u64,
        by_id: Link,
        by_deadline: Link,
    }
    wavl::adapter!(ById = Task { by_id, key id: u32 });
    wavl::adapter!(ByDeadline = Task { by_deadline, key deadline: u64 });
    let mut tasks: Vec<Task> = [(1, 30), (2, 10), (3, 20)]
        .into_iter()
        .map(|(id, deadline)| Task {
            id,
            deadline,
            by_id: Link::new(),
            by_deadline: Link::new(),
        })
        .collect();
    // One pointer to the buffer: indexing would reborrow all of it, and
    // invalidate the pointers already inserted.
    let base = tasks.as_mut_ptr();
    let mut ids = WavlTree::<ById>::new();
    let mut deadlines = WavlTree::<ByDeadline>::new();
    for i in 0..tasks.len() {
        // SAFETY: `i` is in bounds.
        let task = NonNull::new(unsafe { base.add(i) }).expect("not null");
        // SAFETY: the tasks outlive both trees, are inserted into each with
        // the same pointer, and reached only through the trees meanwhile.
        unsafe {
            assert!(ids.insert_ptr(task).is_ok());
            assert!(deadlines.insert_ptr(task).is_ok());
        }
    }
    let order: Vec<u32> = deadlines.iter().map(|task| task.id).collect();
    assert_eq!(order, [2, 3, 1]);
    let soonest = deadlines.pop_first_ptr().expect("a task");
    // SAFETY: the task is on `ids`, reached through its pointer.
    unsafe { ids.remove_node_ptr(soonest) };
    let left: Vec<u32> = ids.iter().map(|task| task.id).collect();
    assert_eq!(left, [1, 3]);
}

/// A key whose comparison panics when told to.
struct Touchy {
    value: u32,
    panics: bool,
}

impl PartialEq for Touchy {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Touchy {}

impl PartialOrd for Touchy {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Touchy {
    fn cmp(&self, other: &Self) -> Ordering {
        assert!(!self.panics && !other.panics, "a comparison panics");
        self.value.cmp(&other.value)
    }
}

#[test]
fn a_comparison_that_panics_leaves_the_tree_as_it_was() {
    struct Node {
        key: Touchy,
        link: Link,
    }
    wavl::adapter!(NodeLink = Node { link, key key: Touchy });
    let mut nodes: Vec<Node> = (0..20)
        .map(|value| Node {
            key: Touchy {
                value,
                panics: false,
            },
            link: Link::new(),
        })
        .collect();
    let mut bad = Node {
        key: Touchy {
            value: 7,
            panics: true,
        },
        link: Link::new(),
    };
    let mut tree = WavlTree::<NodeLink>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let pointer = NonNull::from(&mut bad);
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the node is live and on no tree, and stays so: the
        // insertion panics before it links anything.
        let _ = unsafe { tree.insert_ptr(pointer) };
    }));
    assert!(caught.is_err());
    assert!(!bad.link.is_linked());
    let probe = Touchy {
        value: 3,
        panics: true,
    };
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        let _ = tree.remove(&probe);
    }));
    assert!(caught.is_err());
    assert_eq!(tree.len(), 20);
    let values: Vec<u32> = tree.iter().map(|node| node.key.value).collect();
    assert_eq!(values, (0..20).collect::<Vec<u32>>());
}

/// A key whose order is no order at all: each comparison takes the next
/// answer from a fixed cycle.
struct Fickle;

thread_local! {
    static ANSWERS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl PartialEq for Fickle {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl Eq for Fickle {}

impl PartialOrd for Fickle {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Fickle {
    fn cmp(&self, _: &Self) -> Ordering {
        ANSWERS.with(|answers| {
            let next = answers.get().wrapping_add(1);
            answers.set(next);
            [
                Ordering::Less,
                Ordering::Greater,
                Ordering::Equal,
                Ordering::Greater,
            ][usize::try_from(next % 4).expect("small")]
        })
    }
}

#[test]
fn an_order_that_is_no_order_gives_answers_but_stays_sound() {
    struct Node {
        key: Fickle,
        link: Link,
    }
    wavl::adapter!(NodeLink = Node { link, key key: Fickle });
    let mut nodes: Vec<Node> = (0..64)
        .map(|_| Node {
            key: Fickle,
            link: Link::new(),
        })
        .collect();
    let mut tree = WavlTree::<NodeLink>::new();
    let mut inserted = 0;
    for node in &mut nodes {
        if tree.insert(node).is_ok() {
            inserted += 1;
        }
    }
    assert_eq!(tree.len(), inserted);
    assert_eq!(tree.iter().count(), inserted);
    for _ in 0..64 {
        let _ = tree.remove(&Fickle);
    }
    assert_eq!(tree.iter().count(), tree.len());
    while tree.pop_last().is_some() {}
    assert!(tree.is_empty());
    drop(tree);
    assert!(nodes.iter().all(|node| !node.link.is_linked()));
}

/// A task owned by pointer, which leaves its tree when it is dropped.
struct Task {
    key: u32,
    link: Link,
    /// The tree the task may be on, reached by pointer.
    tree: *mut WavlTree<'static, TaskLink>,
}

wavl::adapter!(TaskLink = Task { link, key key: u32 });

impl Drop for Task {
    fn drop(&mut self) {
        if self.link.is_linked() {
            let task = NonNull::from(&mut *self);
            // SAFETY: the tree outlives every task and holds this one, and
            // `task` comes from the `Box` rebuilt from the pointer the task
            // was inserted with.
            unsafe { (*self.tree).remove_node_ptr(task) };
        }
    }
}

/// A node can take itself off its tree while it is borrowed as `&mut`, as
/// its `Drop` borrows it: `remove_node_ptr` reaches its link only through
/// the pointer given, never through one that another node holds.  Here
/// each task of trees of every size up to eight is freed through the `Box`
/// rebuilt from its insertion pointer while it is linked, and the others
/// stay in order: leaves, unary nodes, and nodes whose successor is their
/// right child or lies deeper, the root among them.
#[test]
fn a_node_borrowed_by_its_drop_leaves_its_tree() {
    for (len, at) in (1..=8).flat_map(|len| (0..len).map(move |at| (len, at))) {
        let mut head = WavlTree::<'static, TaskLink>::new();
        let tree = ptr::from_mut(&mut head);
        let tasks: Vec<NonNull<Task>> = (0..len)
            .map(|key| {
                let link = Link::new();
                NonNull::from(Box::leak(Box::new(Task { key, link, tree })))
            })
            .collect();
        // SAFETY: each task is live, on no tree when inserted, and reached
        // only through its insertion pointer until the `Box` rebuilt from
        // it frees it; the tree is reached only through `tree`.
        unsafe {
            for &task in &tasks {
                assert!((*tree).insert_ptr(task).is_ok());
            }
            let gone = tasks[usize::try_from(at).expect("a small index")];
            drop(Box::from_raw(gone.as_ptr()));
            let left: Vec<u32> = (*tree).iter().map(|task| task.key).collect();
            assert!(left.iter().copied().eq((0..len).filter(|&key| key != at)));
            while let Some(task) = (*tree).pop_first_ptr() {
                drop(Box::from_raw(task.as_ptr()));
            }
        }
    }
}

#[test]
fn links_and_trees_show_and_default() {
    let link = Link::default();
    assert!(!link.is_linked());
    assert!(format!("{link:?}").starts_with("Link"));
    let mut node = Item::new(1);
    let mut tree = Tree::new();
    assert!(tree.insert(&mut node).is_ok());
    let shown = format!("{tree:?}");
    assert!(shown.starts_with("WavlTree") && shown.contains("len: 1"));
    assert!(format!("{:?}", tree.iter()).starts_with("Iter"));
    assert!(format!("{:?}", tree.iter_ptr()).starts_with("IterPtr"));
}

#[test]
fn trees_move_between_threads() {
    fn send<T: Send>() {}
    fn sync<T: Sync>() {}
    send::<Tree<'static>>();
    sync::<Tree<'static>>();
    send::<Link>();
    sync::<Link>();
    let mut nodes = items(0..10);
    let mut tree = Tree::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    let total = std::thread::scope(|scope| {
        scope
            .spawn(|| tree.iter().map(|item| item.key).sum::<u32>())
            .join()
            .expect("the thread")
    });
    assert_eq!(total, 45);
}

thread_local! {
    /// The comparisons an order has made.
    static COMPARISONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A key that counts its comparisons, to find a node's depth by looking it
/// up.
#[derive(Debug)]
struct Counted(u32);

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Counted {}

impl PartialOrd for Counted {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Counted {
    fn cmp(&self, other: &Self) -> Ordering {
        COMPARISONS.set(COMPARISONS.get() + 1);
        self.0.cmp(&other.0)
    }
}

/// A node ordered by a [`Counted`] key.
struct Measured {
    key: Counted,
    link: Link,
}

impl Measured {
    const fn new(key: u32) -> Self {
        Self {
            key: Counted(key),
            link: Link::new(),
        }
    }
}

wavl::adapter!(MeasuredLink = Measured { link, key key: Counted });

/// The README promises "a height of at most `min(logφ m, 2 lg n)` for a
/// tree of n nodes, after m insertions since it was empty": Theorems 3.1
/// and 4.3 of the paper together.  Every workload starts from an empty
/// tree, counts each insertion in `m`, and leaves `n` nodes: the height
/// must stay under both bounds, the AVL one of `logφ m` and the red-black
/// one of `2 lg n`.  Only safe code runs.
#[test]
fn height_stays_below_the_readmes_bound() {
    // Returns the height of `tree`, a leaf's being 0: a lookup compares
    // the key with each node down to the one it finds.
    fn height(tree: &WavlTree<'_, MeasuredLink>) -> u32 {
        let depth = |node: &Measured| {
            COMPARISONS.set(0);
            assert!(tree.contains_key(&node.key));
            COMPARISONS.get()
        };
        tree.iter().map(depth).max().map_or(0, |nodes| nodes - 1)
    }

    // Inserts `insertions`, removes `removals`, and checks the height of
    // what stays against `min(logφ m, 2 lg n)`.
    fn workload(insertions: &[u32], removals: &[u32]) {
        let mut nodes: Vec<Measured> =
            insertions.iter().copied().map(Measured::new).collect();
        let mut free: Vec<&mut Measured> = nodes.iter_mut().collect();
        let mut tree = WavlTree::<MeasuredLink>::new();
        let mut m = 0;
        for &key in insertions {
            let at = free
                .iter()
                .position(|node| node.key.0 == key)
                .expect("a node on no tree");
            let node = free.remove(at);
            assert!(tree.insert(node).is_ok());
            m += 1;
        }
        for &key in removals {
            let node = tree.remove(&Counted(key)).expect("a node in the tree");
            assert!(!node.link.is_linked());
            free.push(node);
        }
        let n = u32::try_from(tree.len()).expect("a small tree");
        if n == 0 {
            return;
        }
        let phi = f64::midpoint(1.0, 5.0_f64.sqrt());
        let bound = f64::from(m).log(phi).min(2.0 * f64::from(n).log2());
        let high = height(&tree);
        assert!(
            f64::from(high) <= bound + 1e-9,
            "height {high} of {n} nodes after {m} insertions, bound {bound}",
        );
    }

    // Shuffles `keys` by a fixed sequence of swaps: the workloads also
    // need an order that is neither sorted nor its reverse.
    fn shuffled(keys: &[u32]) -> Vec<u32> {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut keys = keys.to_vec();
        for at in (1..keys.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            keys.swap(at, usize::try_from(state >> 33).unwrap() % (at + 1));
        }
        keys
    }

    // 63 under Miri and 511 outside it: enough nodes for a height.
    let count = if cfg!(miri) { 63 } else { 511 };
    let half = count / 2 + 1;
    workload(&(0..count).collect::<Vec<u32>>(), &[]);
    workload(&(0..count).rev().collect::<Vec<u32>>(), &[]);
    workload(&shuffled(&(0..count).collect::<Vec<u32>>()), &[]);
    workload(
        &(0..count).collect::<Vec<u32>>(),
        &(0..count).filter(|key| key % 2 == 0).collect::<Vec<u32>>(),
    );
    workload(
        &(0..count)
            .chain((count..count * 2).rev())
            .collect::<Vec<u32>>(),
        &(0..half).collect::<Vec<u32>>(),
    );
    workload(&[0], &[]);
    workload(&[0, 1, 2], &[1]);
}
