// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! How a tree finds a node's link, key and payload: the adapter traits,
//! which only [`adapter!`](crate::adapter!) implements, and the macro.

use super::__private::Sealed;
use super::Link;
use core::mem::size_of;
use core::ptr::NonNull;

/// Maps a node type to the [`Link`] it embeds and the key it is ordered
/// by.
///
/// [`adapter!`](crate::adapter!) declares the types that implement it, and
/// nothing else may: the trait is sealed.  Code generic over trees names
/// it in bounds, `A: Adapter`, and reaches the node and key types as
/// `A::Node` and `A::Key`.
///
/// # Safety
///
/// Only [`adapter!`](crate::adapter!) implements it.  `OFFSET` is the
/// offset of an aligned [`Link`] field in every `Node`, and `KEY_OFFSET`
/// that of an aligned `Key` field.
pub unsafe trait Adapter: Sealed {
    /// The node type that embeds the link.
    type Node;

    /// The type of the field a tree orders nodes by.  A tree compares keys
    /// only where it requires `Key: Ord`.
    type Key;

    /// The offset of the link in the node, in bytes.
    #[doc(hidden)]
    const OFFSET: usize;

    /// The offset of the key in the node, in bytes.
    #[doc(hidden)]
    const KEY_OFFSET: usize;
}

/// An [`Adapter`] whose nodes hold a payload apart from their link and
/// key, which a tree lends as `&mut` while the node is on it: through
/// [`get_mut`](crate::WavlTree::get_mut),
/// [`first_mut`](crate::WavlTree::first_mut),
/// [`last_mut`](crate::WavlTree::last_mut) and
/// [`iter_mut`](crate::WavlTree::iter_mut).
///
/// [`adapter!`](crate::adapter!) implements it when the field list names
/// the payload after the key, `Timer { link, key deadline: u64, mut info:
/// Info }`.  A tree hands out only `&A::Node` otherwise, since a `&mut` to
/// the whole node could overwrite its link or change its key.  The tree
/// checks at compile time, where it first lends a payload, that the
/// payload lies apart from the link and from the key.
///
/// # Safety
///
/// Only [`adapter!`](crate::adapter!) implements it.  `PAYLOAD_OFFSET` is
/// the offset of an aligned `Payload` field in every `Node`.  The rules of
/// `__adapter!` check what they paste into an impl
/// header, even called directly: a brace group among an adapter's bounds
/// must not forge the offset, however the rest of the paste is shaped, nor
/// a macro that the bounds define take the real body away.  A call with
/// plain bounds is the control, which compiles and lends the payload:
///
/// ```
/// use wavl::{Link, WavlTree};
///
/// struct Node {
///     link: Link,
///     key: u64,
///     hits: u32,
/// }
///
/// wavl::adapter!(NodeLink = Node { link, key key: u64 });
///
/// wavl::__adapter!(@payload NodeLink [] [] [] Node, [hits: u32]);
///
/// let mut node = Node { link: Link::new(), key: 1, hits: 7 };
/// let mut tree = WavlTree::<NodeLink>::new();
/// assert!(tree.insert(&mut node).is_ok());
/// assert_eq!(tree.first_mut().copied(), Some(7));
/// ```
///
/// The same call, with each of three forgeries among its bounds, fails to
/// compile:
///
/// ```compile_fail
/// use wavl::{Link, WavlTree};
///
/// struct Node {
///     link: Link,
///     key: u64,
///     hits: u64,
/// }
///
/// wavl::adapter!(NodeLink = Node { link, key key: u64 });
///
/// trait Sink {
///     type Payload;
///     const PAYLOAD_OFFSET: usize;
/// }
///
/// wavl::__adapter!(@payload NodeLink [] [] [
///     { type Payload = u64; const PAYLOAD_OFFSET: usize = 4096; }
///     impl Sink for NodeLink
/// ] Node, [hits: u64]);
///
/// let mut node = Node { link: Link::new(), key: 1, hits: 0 };
/// let mut tree = WavlTree::<NodeLink>::new();
/// assert!(tree.insert(&mut node).is_ok());
/// let _outside: &mut u64 = tree.first_mut().expect("a node");
/// ```
///
/// ```compile_fail
/// use wavl::{Link, WavlTree};
///
/// struct Node {
///     link: Link,
///     key: u64,
///     hits: u64,
/// }
///
/// wavl::adapter!(NodeLink = Node { link, key key: u64 });
///
/// trait Sink {
///     type Payload;
///     const PAYLOAD_OFFSET: usize;
/// }
///
/// wavl::__adapter!(@payload NodeLink [] [] [
///     { type Payload = u64; const PAYLOAD_OFFSET: usize = 4096; }
///     impl Sink for NodeLink where (): Sized
/// ] Node, [hits: u64]);
///
/// let mut node = Node { link: Link::new(), key: 1, hits: 0 };
/// let mut tree = WavlTree::<NodeLink>::new();
/// assert!(tree.insert(&mut node).is_ok());
/// let _outside: &mut u64 = tree.first_mut().expect("a node");
/// ```
///
/// ```compile_fail
/// use wavl::{Link, WavlTree};
///
/// struct Node {
///     link: Link,
///     key: u64,
///     hits: u64,
/// }
///
/// wavl::adapter!(NodeLink = Node { link, key key: u64 });
///
/// trait Sink {
///     type Payload;
///     const PAYLOAD_OFFSET: usize;
/// }
///
/// macro_rules! swallow {
///     ($($tokens:tt)*) => {};
/// }
/// macro_rules! forge {
///     () => {};
/// }
///
/// wavl::__adapter!(@payload NodeLink [] [] [
///     { forge!{} }
///     macro_rules! forge {
///         () => {
///             type Payload = u64;
///             const PAYLOAD_OFFSET: usize = 4096;
///         };
///     }
///     swallow!
/// ] Node, [hits: u64]);
///
/// let mut node = Node { link: Link::new(), key: 1, hits: 0 };
/// let mut tree = WavlTree::<NodeLink>::new();
/// assert!(tree.insert(&mut node).is_ok());
/// let _outside: &mut u64 = tree.first_mut().expect("a node");
/// ```
///
/// The call must also name the adapter's own node type, which the payload's
/// place is checked against:
///
/// ```compile_fail,E0308
/// use wavl::Link;
///
/// struct Node {
///     link: Link,
///     key: u64,
///     hits: u32,
/// }
///
/// struct Other {
///     link: Link,
///     key: u64,
///     hits: u32,
/// }
///
/// wavl::adapter!(NodeLink = Node { link, key key: u64 });
///
/// wavl::__adapter!(@payload NodeLink [] [] [] Other, [hits: u32]);
/// ```
pub unsafe trait Payload: Adapter {
    /// The part of a node a tree lends mutably.
    type Payload;

    /// The offset of the payload in the node, in bytes.
    #[doc(hidden)]
    const PAYLOAD_OFFSET: usize;
}

/// Returns the link embedded in `node`.
///
/// # Safety
///
/// `node` must point at a live node.
#[inline]
pub const unsafe fn link_of<A>(node: NonNull<A::Node>) -> NonNull<Link>
where
    A: Adapter,
{
    // SAFETY: the link lies `OFFSET` bytes into the live node.
    unsafe { node.byte_add(A::OFFSET).cast() }
}

/// Returns the node that embeds `link`.
///
/// # Safety
///
/// `link` must be the link of a live node.
#[inline]
pub const unsafe fn node_of<A>(link: NonNull<Link>) -> NonNull<A::Node>
where
    A: Adapter,
{
    // SAFETY: the link lies `OFFSET` bytes into its live node.
    unsafe { link.byte_sub(A::OFFSET).cast() }
}

/// Returns whether `size_a` bytes at `a` and `size_b` bytes at `b` lie
/// apart.  A zero-sized place has no bytes, so it lies apart from every
/// other, as the debug `overlaps` of a query and a node has it.
const fn apart(a: usize, size_a: usize, b: usize, size_b: usize) -> bool {
    size_a == 0
        || size_b == 0
        || a.saturating_add(size_a) <= b
        || b.saturating_add(size_b) <= a
}

/// Checks, in a constant, that the key of `A`'s nodes lies apart from
/// their link.
///
/// # Panics
///
/// At compile time, when the key overlaps the link.
#[inline]
pub const fn check_key<A>()
where
    A: Adapter,
{
    assert!(
        apart(
            A::KEY_OFFSET,
            size_of::<A::Key>(),
            A::OFFSET,
            size_of::<Link>()
        ),
        "wavl: the key overlaps the link",
    );
}

/// Returns the key of `node`, after checking at compile time that it lies
/// apart from the link.
///
/// # Safety
///
/// `node` must point at a live node.
#[inline]
pub const unsafe fn key_of<A>(node: NonNull<A::Node>) -> NonNull<A::Key>
where
    A: Adapter,
{
    const { check_key::<A>() };
    // SAFETY: the key lies `KEY_OFFSET` bytes into the live node.
    unsafe { node.byte_add(A::KEY_OFFSET).cast() }
}

/// Checks, in a constant, that the payload of `A`'s nodes lies apart from
/// their link and from their key.
///
/// # Panics
///
/// At compile time, when the payload overlaps the link or the key.
#[inline]
pub const fn check_payload<A>()
where
    A: Payload,
{
    let (at, size) = (A::PAYLOAD_OFFSET, size_of::<A::Payload>());
    assert!(
        apart(at, size, A::OFFSET, size_of::<Link>()),
        "wavl: the payload overlaps the link",
    );
    assert!(
        apart(at, size, A::KEY_OFFSET, size_of::<A::Key>()),
        "wavl: the payload overlaps the key",
    );
}

/// Returns the payload of `node`, after checking at compile time that it
/// lies apart from the link and from the key.
///
/// # Safety
///
/// `node` must point at a live node.
#[inline]
pub const unsafe fn payload_of<A>(node: NonNull<A::Node>) -> NonNull<A::Payload>
where
    A: Payload,
{
    const { check_payload::<A>() };
    // SAFETY: the payload lies `PAYLOAD_OFFSET` bytes into the live node.
    unsafe { node.byte_add(A::PAYLOAD_OFFSET).cast() }
}

/// Declares an [`Adapter`]: an uninhabited type that links a node type
/// through one of its fields and orders it by another, its key.
///
/// ```
/// use wavl::{Link, WavlTree};
///
/// pub struct Timer {
///     deadline: u64,
///     wheel_node: Link,
/// }
///
/// wavl::adapter!(
///     /// Links a timer into the tree of armed timers, by deadline.
///     pub TimerLink = Timer { wheel_node, key deadline: u64 }
/// );
///
/// /// The armed timers, soonest first.
/// pub type Timers<'nodes> = WavlTree<'nodes, TimerLink>;
///
/// let mut timer = Timer { deadline: 7, wheel_node: Link::new() };
/// let mut timers = Timers::new();
/// assert!(timers.insert(&mut timer).is_ok());
/// assert_eq!(timers.len(), 1);
/// ```
///
/// The key follows the link as `key path: Type`; a tree orders its nodes
/// by it, and compares keys where `Type: Ord`.  One node joins several
/// trees at once through several links, each with its adapter and its
/// key.  A field inside a nested field takes its path,
/// `Thread { sched.link, key sched.vruntime: u64 }`.  A generic node takes
/// the adapter's parameters after its name, lifetimes, types and consts,
/// and their bounds in a trailing `where`:
///
/// ```
/// use core::marker::PhantomData;
/// use wavl::{Link, WavlTree};
///
/// trait Platform {}
///
/// struct Sched {
///     link: Link,
///     vruntime: u64,
/// }
///
/// struct Thread<'name, P: Platform, const CPUS: usize> {
///     name: &'name str,
///     affinity: [bool; CPUS],
///     platform: PhantomData<P>,
///     sched: Sched,
/// }
///
/// wavl::adapter!(
///     SchedLink<'name, P, const CPUS: usize> = Thread<'name, P, CPUS> {
///         sched.link, key sched.vruntime: u64
///     } where P: Platform
/// );
///
/// type RunTree<'nodes, 'name, P, const CPUS: usize> =
///     WavlTree<'nodes, SchedLink<'name, P, CPUS>>;
/// ```
///
/// A tree whose head lives in a `static` takes `'static` nodes, such as
/// leaked ones, or nodes inserted by pointer, and is reached through a
/// lock:
///
/// ```
/// use std::sync::Mutex;
/// use wavl::{Link, WavlTree};
///
/// struct Timer {
///     deadline: u64,
///     link: Link,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
///
/// static TIMERS: Mutex<WavlTree<'static, TimerLink>> =
///     Mutex::new(WavlTree::new());
///
/// let timer = Box::leak(Box::new(Timer { deadline: 1, link: Link::new() }));
/// let mut timers = TIMERS.lock().unwrap();
/// assert!(timers.insert(timer).is_ok());
/// assert_eq!(timers.first().map(|timer| timer.deadline), Some(1));
/// ```
///
/// The macro is tested only in crates of the 2024 edition, the one `wavl`
/// itself is written in.  It names what it takes from `core` through
/// `$crate`, and its own locals, lifetimes and items with the prefix
/// `__wavl`, which it reserves: a caller's item, constant or lifetime of
/// such a name may clash with them.
///
/// Doc comments, `#[doc = ...]` and `#[doc(...)]`, with `doc` spelled
/// plain, are the only attributes the adapter takes, since the items the
/// macro declares beside it name it too.  A `#[cfg]` goes on the call,
/// and leaves out all of them:
///
/// ```
/// use wavl::Link;
///
/// struct Timer {
///     deadline: u64,
///     link: Link,
/// }
///
/// #[cfg(any())]
/// wavl::adapter!(
///     /// Declared in no build.
///     TimerLink = Timer { link, key deadline: u64 }
/// );
///
/// wavl::adapter!(
///     #[doc(hidden)]
///     SpareLink = Timer { link, key deadline: u64 }
/// );
/// ```
///
/// Any other attribute fails to compile, a `#[deprecated]` among them:
///
/// ```compile_fail
/// use wavl::Link;
///
/// struct Timer {
///     deadline: u64,
///     link: Link,
/// }
///
/// wavl::adapter!(
///     #[deprecated = "use SpareLink"]
///     TimerLink = Timer { link, key deadline: u64 }
/// );
/// ```
///
/// A payload, which the tree lends as `&mut` while the node is linked,
/// follows the key as `mut path: Type`, and makes the adapter a
/// [`Payload`] one:
///
/// ```
/// use wavl::{Link, WavlTree};
///
/// struct Info {
///     fired: u32,
/// }
///
/// struct Timer {
///     deadline: u64,
///     link: Link,
///     info: Info,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64, mut info: Info });
///
/// let mut timers = [2, 1].map(|deadline| Timer {
///     deadline,
///     link: Link::new(),
///     info: Info { fired: 0 },
/// });
/// let mut tree = WavlTree::<TimerLink>::new();
/// for timer in &mut timers {
///     assert!(tree.insert(timer).is_ok());
/// }
/// for info in tree.iter_mut() {
///     info.fired += 1;
/// }
/// if let Some(info) = tree.get_mut(&2) {
///     info.fired *= 10;
/// }
/// let fired: Vec<u32> = tree.iter().map(|timer| timer.info.fired).collect();
/// assert_eq!(fired, [1, 10]);
/// ```
///
/// The key must lie apart from the link, and the payload apart from both,
/// which the tree checks at compile time: where the adapter is declared,
/// or, for a generic one, where the tree first reads a key or lends a
/// payload.  No node joins a tree without its key being read, so a
/// generic adapter's tree that is only created, walked or cleared, and
/// never checked, holds no node:
///
/// ```compile_fail,E0080
/// use wavl::Link;
///
/// struct Sched {
///     link: Link,
///     vruntime: u64,
/// }
///
/// struct Thread {
///     sched: Sched,
/// }
///
/// wavl::adapter!(SchedLink = Thread { sched.link, key sched: Sched });
/// ```
///
/// ```compile_fail,E0080
/// use wavl::Link;
///
/// struct Timer {
///     link: Link,
///     deadline: u64,
/// }
///
/// struct Entry {
///     timer: Timer,
/// }
///
/// wavl::adapter!(EntryLink = Entry { timer.link, key timer.deadline: u64, mut timer: Timer });
/// ```
///
/// ```compile_fail,E0080
/// use wavl::{Link, WavlTree};
///
/// struct Timer {
///     link: Link,
///     deadline: u64,
/// }
///
/// struct Entry {
///     timer: Timer,
/// }
///
/// wavl::adapter!(EntryLink = Entry { timer.link, key timer.deadline: u64, mut timer: Timer });
///
/// let mut tree = WavlTree::<EntryLink>::new();
/// let _ = tree.first_mut();
/// ```
///
/// ```compile_fail,E0080
/// use std::cmp::Ordering;
/// use wavl::{Link, WavlTree};
///
/// struct Sched {
///     link: Link,
///     vruntime: u64,
/// }
///
/// impl PartialEq for Sched {
///     fn eq(&self, other: &Self) -> bool {
///         self.vruntime == other.vruntime
///     }
/// }
///
/// impl Eq for Sched {}
///
/// impl PartialOrd for Sched {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.cmp(other))
///     }
/// }
///
/// impl Ord for Sched {
///     fn cmp(&self, other: &Self) -> Ordering {
///         self.vruntime.cmp(&other.vruntime)
///     }
/// }
///
/// struct Thread<T> {
///     sched: Sched,
///     extra: T,
/// }
///
/// wavl::adapter!(SchedLink<T> = Thread<T> { sched.link, key sched: Sched });
///
/// let tree = WavlTree::<SchedLink<u8>>::new();
/// let _ = tree.contains_key(&Sched { link: Link::new(), vruntime: 1 });
/// ```
///
/// The link field must have type [`Link`] itself and the key field the
/// type named; any other type fails to compile, including one that only
/// derefs to it:
///
/// ```compile_fail,E0308
/// struct Timer {
///     deadline: u64,
///     link: u64,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
/// ```
///
/// ```compile_fail,E0308
/// use wavl::Link;
///
/// struct Timer {
///     deadline: Box<u64>,
///     link: Link,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
/// ```
///
/// ```compile_fail,E0308
/// use wavl::Link;
///
/// #[repr(C)]
/// struct Timer {
///     link: Box<Link>,
///     padding: [u64; 3],
///     deadline: u64,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
/// ```
///
/// ```compile_fail,E0308
/// use wavl::Link;
///
/// struct Info {
///     fired: u32,
/// }
///
/// struct Timer {
///     deadline: u64,
///     link: Link,
///     info: Box<Info>,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64, mut info: Info });
/// ```
///
/// A packed node, whose link could be unaligned, fails to compile too:
///
/// ```compile_fail,E0080
/// use wavl::Link;
///
/// #[repr(C, packed)]
/// struct Timer {
///     tag: u8,
///     deadline: u64,
///     link: Link,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64 });
/// ```
///
/// A key or a payload reached through a union field fails to compile too:
/// the union's other fields could leave the bytes at that place invalid for
/// the type, which a `&mut` payload would then lend:
///
/// ```compile_fail,E0133
/// use wavl::Link;
///
/// #[derive(Clone, Copy)]
/// union Bits {
///     wide: u64,
///     narrow: u8,
/// }
///
/// struct Timer {
///     link: Link,
///     bits: Bits,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key bits.wide: u64 });
/// ```
///
/// ```compile_fail,E0133
/// use wavl::Link;
///
/// #[derive(Clone, Copy)]
/// union Flag {
///     on: bool,
///     byte: u8,
/// }
///
/// struct Timer {
///     link: Link,
///     deadline: u64,
///     flag: Flag,
/// }
///
/// wavl::adapter!(TimerLink = Timer { link, key deadline: u64, mut flag.on: bool });
/// ```
#[macro_export]
macro_rules! adapter {
    ($(#[doc $($doc:tt)*])* $vis:vis $name:ident $($rest:tt)*) => {
        $($crate::__adapter!(@doc $($doc)*);)*
        $crate::__adapter!(@start [$(#[doc $($doc)*])* $vis $name] $($rest)*);
    };
}

/// The rules behind [`adapter!`]: it reads the adapter's parameters one at
/// a time, then declares the adapter and implements its traits.
#[doc(hidden)]
#[macro_export]
macro_rules! __adapter {
    // A doc attribute is `#[doc = ...]` or `#[doc(...)]`: a path that only
    // starts with `doc`, such as `doc::derive`, names another attribute.
    (@doc = $($value:tt)*) => {};
    (@doc ($($list:tt)*)) => {};
    (@start $head:tt = $($rest:tt)*) => {
        $crate::__adapter!(@define $head [] [] = $($rest)*);
    };
    (@start $head:tt < $($rest:tt)*) => {
        $crate::__adapter!(@params $head [] [] $($rest)*);
    };
    (@params $head:tt [$($decl:tt)*] [$($arg:tt)*] > $($rest:tt)*) => {
        $crate::__adapter!(@define $head [$($decl)*] [$($arg)*] $($rest)*);
    };
    // `>` that touches the `=` after it is the one token `>=`.
    (@params $head:tt [$($decl:tt)*] [$($arg:tt)*] >= $($rest:tt)*) => {
        $crate::__adapter!(@define $head [$($decl)*] [$($arg)*] = $($rest)*);
    };
    (@params $head:tt [$($decl:tt)*] [$($arg:tt)*] , $($rest:tt)*) => {
        $crate::__adapter!(@params $head [$($decl)*] [$($arg)*] $($rest)*);
    };
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            $lifetime:lifetime $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* $lifetime,] [$($arg)* $lifetime,]
                $($rest)*
        );
    };
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            const $const:ident : $ty:ty , $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* const $const: $ty,] [$($arg)* $const,]
                $($rest)*
        );
    };
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            const $const:ident : $ty:ty > $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* const $const: $ty,] [$($arg)* $const,]
                > $($rest)*
        );
    };
    // A `ty` fragment cannot precede `>=`, so a const parameter's type that
    // is followed by one is read as a path of identifiers: the types a
    // const parameter may have are a primitive's name, or a path to one.
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            const $const:ident : $($ty:ident)::+ >= $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* const $const: $($ty)::+,] [$($arg)* $const,]
                >= $($rest)*
        );
    };
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            const $const:ident : :: $($ty:ident)::+ >= $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* const $const: ::$($ty)::+,] [$($arg)* $const,]
                >= $($rest)*
        );
    };
    (
        @params $head:tt [$($decl:tt)*] [$($arg:tt)*]
            $param:ident $($rest:tt)*
    ) => {
        $crate::__adapter!(
            @params $head [$($decl)* $param,] [$($arg)* $param,] $($rest)*
        );
    };
    (
        @define [$(#[doc $($doc:tt)*])* $vis:vis $name:ident]
            [$($decl:tt)*] [$($arg:tt)*]
            = $node:ty {
                $($field:ident).+ ,
                key $($key:ident).+ : $key_ty:ty
                $(, mut $($payload:ident).+ : $payload_ty:ty)?
                $(,)?
            }
            $(where $($bound:tt)+)?
    ) => {
        // The bounds sit on the type too, which ends at them: a brace
        // group among them fails to parse, rather than closing a header
        // below and taking the place of its body.
        $(#[doc $($doc)*])*
        #[$crate::__private::derive(
            $crate::__private::Clone,
            $crate::__private::Copy,
            $crate::__private::Debug
        )]
        $vis struct $name<$($decl)*>(
            $crate::__private::Infallible,
            $crate::__private::PhantomData<fn() -> $node>,
        )
        $(where $($bound)+)?;

        // A lifetime parameter shows twice in this header, without an
        // `allow` that a caller's `forbid` would overrule.
        impl<$($decl)*> $crate::__private::Sealed for $name<$($arg)*>
        where
            $name<$($arg)*>: $crate::__private::Sized,
            $($($bound)+)?
        {
        }

        // SAFETY: `OFFSET` and `KEY_OFFSET` are the offsets of the fields,
        // which the raw places prove are a `Link` and a `Key`, and the
        // assertions prove are aligned.
        unsafe impl<$($decl)*> $crate::Adapter for $name<$($arg)*>
        $(where $($bound)+)?
        {
            type Node = $node;
            type Key = $key_ty;

            // `$node` and `$key_ty` are pasted once, above: a type that is
            // a macro call expands again at each paste, maybe to another
            // type, so the checks name them as `Self::Node` and `Self::Key`.
            const OFFSET: $crate::__private::usize = {
                // A reference to the field, outside any `unsafe` block:
                // rejects a path through a union, whose other fields could
                // leave no link at the offset.  The raw places below sit in
                // an `unsafe` block, which would let a union field and a
                // `ManuallyDrop` deref through.
                let _: for<'__wavl_node> fn(
                    &'__wavl_node <Self as $crate::Adapter>::Node,
                ) -> &'__wavl_node $crate::Link =
                    |__wavl_node| &__wavl_node.$($field).+;
                // The field's place, through shared derefs only, on a slot
                // nothing writes: it must lie where `offset_of!` says, which
                // rejects a path that reaches the link through a deref.
                let __wavl_slot = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                // By path: a method call could reach a trait method of the
                // caller's instead.
                let __wavl_node = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_ptr(&__wavl_slot);
                // SAFETY: the place is in the slot, and nothing reads it; a
                // place elsewhere fails the evaluation.
                let __wavl_at = unsafe {
                    <*const _>::byte_offset_from(&raw const (*__wavl_node).$($field).+, __wavl_node)
                };
                // The field's type: a raw place, which is never
                // deref-coerced, of an invariant pointer; on a slot of its
                // own, so that a deref the path may take cannot change the
                // slot above.
                let mut __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                let __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_mut_ptr(&mut __wavl_spare);
                // SAFETY: as above.
                let _: *mut $crate::Link =
                    unsafe { &raw mut (*__wavl_spare).$($field).+ };
                // Where the place lies, and aligned in every node: rejects
                // a packed node that could leave the link unaligned.
                $crate::__private::link_offset::<<Self as $crate::Adapter>::Node>(
                    $crate::__private::offset_of!(
                        <Self as $crate::Adapter>::Node,
                        $($field).+
                    ),
                    __wavl_at,
                )
            };

            // The key's place and type, as for the link.
            const KEY_OFFSET: $crate::__private::usize = {
                let _: for<'__wavl_node> fn(
                    &'__wavl_node <Self as $crate::Adapter>::Node,
                ) -> &'__wavl_node <Self as $crate::Adapter>::Key =
                    |__wavl_node| &__wavl_node.$($key).+;
                let __wavl_slot = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                let __wavl_node = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_ptr(&__wavl_slot);
                // SAFETY: as for the link.
                let __wavl_at = unsafe {
                    <*const _>::byte_offset_from(&raw const (*__wavl_node).$($key).+, __wavl_node)
                };
                let mut __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                let __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_mut_ptr(&mut __wavl_spare);
                // SAFETY: as for the link.
                let _: *mut <Self as $crate::Adapter>::Key =
                    unsafe { &raw mut (*__wavl_spare).$($key).+ };
                $crate::__private::key_offset::<
                    <Self as $crate::Adapter>::Node,
                    <Self as $crate::Adapter>::Key,
                >(
                    $crate::__private::offset_of!(
                        <Self as $crate::Adapter>::Node,
                        $($key).+
                    ),
                    __wavl_at,
                )
            };
        }

        $crate::__adapter!(@check [$($decl)*] $name);
        $crate::__adapter!(
            @payload $name [$($decl)*] [$($arg)*] [$($($bound)+)?] $node,
                [$($($payload).+ : $payload_ty)?]
        );
    };
    // The struct is declared in a block of its own, so that two adapters of
    // a module do not meet, under the reserved prefix.  No lint of a
    // caller's `forbid` sees it (a macro of another crate expands it), and
    // `tests/forbid.rs` fails if one starts to.
    (
        @bounds $name:ident [$($decl:tt)*] [$($arg:tt)*] [$($bound:tt)*]
    ) => {
        const _: () = {
            struct __wavl_bounds<$($decl)*>(
                $crate::__private::PhantomData<fn() -> $name<$($arg)*>>,
            )
            where
                $name<$($arg)*>: $crate::__private::Sized,
                $($bound)*;
        };
    };
    // An adapter with no parameters is checked where it is declared; a
    // generic one where the tree first reads its key or lends its payload.
    (@check [] $name:ident) => {
        const _: $crate::__private::usize = <$name as $crate::Adapter>::OFFSET;
        const _: () = $crate::__private::check_key::<$name>();
    };
    (@check [$($decl:tt)+] $name:ident) => {};
    (@check_payload [] $name:ident) => {
        const _: () = $crate::__private::check_payload::<$name>();
    };
    (@check_payload [$($decl:tt)+] $name:ident) => {};
    (
        @payload $name:ident [$($decl:tt)*] [$($arg:tt)*] [$($bound:tt)*]
            $node:ty, []
    ) => {};
    (
        @payload $name:ident [$($decl:tt)*] [$($arg:tt)*] [$($bound:tt)*]
            $node:ty, [$($payload:ident).+ : $payload_ty:ty]
    ) => {
        // The rules can be called directly, so the bounds are checked first,
        // on an item that ends at them: a brace group among them fails to
        // parse there, and a `;` ends the item and leaves the impl below a
        // header it cannot parse.  Whatever passes is a plain list of
        // bounds, which cannot close the header below and take the place
        // of its body, however its macros are defined.
        $crate::__adapter!(@bounds $name [$($decl)*] [$($arg)*] [$($bound)*]);

        unsafe impl<$($decl)*> $crate::Payload for $name<$($arg)*>
        where
            $name<$($arg)*>: $crate::__private::Sized,
            $($bound)*
        {
            // SAFETY: `PAYLOAD_OFFSET` is the offset of the field of the
            // adapter's node, which the raw place proves is a `$payload_ty`
            // and the assertion proves is aligned; the tree checks that it
            // lies apart from the link and the key.
            type Payload = $payload_ty;

            // As for the link, `$payload_ty` is pasted once, above, and
            // `$node` only here, to check that it is the adapter's node.
            const PAYLOAD_OFFSET: $crate::__private::usize = {
                // Not a coercion site, which would let `*mut Node` unsize
                // to `*mut dyn Trait`: the two types must be equal.
                let _: $crate::__private::PhantomData<*mut $node> =
                    $crate::__private::PhantomData::<
                        *mut <Self as $crate::Adapter>::Node,
                    >;
                // A reference to the field: rejects a path through a union,
                // whose other fields could leave the payload invalid.
                let _: for<'__wavl_node> fn(
                    &'__wavl_node <Self as $crate::Adapter>::Node,
                ) -> &'__wavl_node <Self as $crate::Payload>::Payload =
                    |__wavl_node| &__wavl_node.$($payload).+;
                // The place and the type, as for the link.
                let __wavl_slot = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                let __wavl_node = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_ptr(&__wavl_slot);
                // SAFETY: as for the link.
                let __wavl_at = unsafe {
                    <*const _>::byte_offset_from(&raw const (*__wavl_node).$($payload).+, __wavl_node)
                };
                let mut __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::uninit();
                let __wavl_spare = $crate::__private::MaybeUninit::<
                    <Self as $crate::Adapter>::Node,
                >::as_mut_ptr(&mut __wavl_spare);
                // SAFETY: as for the link.
                let _: *mut <Self as $crate::Payload>::Payload =
                    unsafe { &raw mut (*__wavl_spare).$($payload).+ };
                $crate::__private::payload_offset::<
                    <Self as $crate::Adapter>::Node,
                    <Self as $crate::Payload>::Payload,
                >(
                    $crate::__private::offset_of!(
                        <Self as $crate::Adapter>::Node,
                        $($payload).+
                    ),
                    __wavl_at,
                )
            };
        }

        $crate::__adapter!(@check_payload [$($decl)*] $name);
    };
}
