// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Leonardo Lopes Pereira <leonardolopespereira@outlook.com>

//! Every intra-doc link resolves, in the comments of private items too:
//! `assert_the_head_is_outside_the_payload` once linked a method that is not
//! in scope there without `Self::`.  CI documents public items only, so only
//! `--document-private-items` sees it.

#![cfg(all(target_os = "linux", not(miri)))]

use std::env;
use std::path::Path;
use std::process::Command;

#[test]
fn private_docs_have_no_broken_intra_doc_link() {
    let at = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("doc-private-{}", std::process::id()));
    let docs =
        Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .args([
                "doc",
                "--no-deps",
                "--document-private-items",
                "--manifest-path",
            ])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &at)
            .env("RUSTDOCFLAGS", "-D warnings")
            .output()
            .unwrap();
    let _ = std::fs::remove_dir_all(&at);
    assert!(
        docs.status.success(),
        "{}",
        String::from_utf8_lossy(&docs.stderr),
    );
}
