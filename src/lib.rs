// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! An intrusive WAVL tree: a sorted, balanced binary search tree whose
//! links live inside caller-owned nodes, so the tree never allocates or
//! frees.  The crate is `no_std` and needs no `alloc`.
//!
//! The balance follows the weak-AVL rules of Haeupler, Sen and Tarjan,
//! "Rank-Balanced Trees" (ACM Transactions on Algorithms 11(4), 2015),
//! with the paper's bottom-up rebalancing.
//!
//! Nothing is implemented yet.

#![no_std]
