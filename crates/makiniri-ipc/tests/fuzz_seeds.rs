// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every committed `ipc_json` fuzz seed, replayed through the fuzz target's
//! own check function so regressions fail the gate without a fuzzer installed.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::path::Path;

#[test]
fn every_ipc_json_seed_keeps_the_invariants() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ipc_json");
    let mut seeds: Vec<_> = std::fs::read_dir(&dir)
        .expect("seed directory")
        .map(|e| e.expect("entry").path())
        .collect();
    seeds.sort();
    assert!(seeds.len() >= 3, "seeds missing from {}", dir.display());
    for seed in seeds {
        let input = std::fs::read(&seed).expect("seed readable");
        assert_eq!(makiniri_ipc::json::check(&input), Ok(()), "{}", seed.display());
    }
    let oversized = vec![b'a'; makiniri_ipc::MAX_LINE + 2];
    assert_eq!(makiniri_ipc::json::check(&oversized), Ok(()));
}
