// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! A const parameter that another parameter follows: the rule that reads
//! `const N: usize ,` and goes on to the next parameter.

use wavl::{Link, WavlTree};

struct Node<const N: usize, T> {
    link: Link,
    key: u64,
    extra: [T; N],
}

wavl::adapter!(ConstThenType<const N: usize, T> = Node<N, T> { link, key key: u64 });

struct Pair<T, const N: usize, const M: usize> {
    link: Link,
    key: u64,
    extra: ([T; N], [T; M]),
}

wavl::adapter!(TypeThenConsts<T, const N: usize, const M: usize> = Pair<T, N, M> { link, key key: u64 });

#[test]
fn a_const_parameter_followed_by_another_parameter_declares_an_adapter() {
    let mut nodes = [2, 1].map(|key| Node {
        link: Link::new(),
        key,
        extra: [0_u8; 3],
    });
    let mut tree = WavlTree::<ConstThenType<3, u8>>::new();
    for node in &mut nodes {
        assert!(tree.insert(node).is_ok());
    }
    assert_eq!(tree.first().map(|node| node.key), Some(1));
    assert_eq!(tree.len(), 2);
    assert!(tree.iter().all(|node| node.extra == [0; 3]));
}

#[test]
fn consts_after_a_type_parameter_declare_an_adapter() {
    let mut node = Pair {
        link: Link::new(),
        key: 5,
        extra: ([1_u8; 2], [2_u8; 1]),
    };
    let mut tree = WavlTree::<TypeThenConsts<u8, 2, 1>>::new();
    assert!(tree.insert(&mut node).is_ok());
    assert_eq!(tree.first().map(|node| node.key), Some(5));
    assert!(tree.iter().all(|node| node.extra == ([1; 2], [2; 1])));
}
