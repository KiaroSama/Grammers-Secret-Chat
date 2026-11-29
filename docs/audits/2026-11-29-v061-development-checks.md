# v0.6.1 development-check prerequisite recheck

## Scope and finding R02

Baseline: `273bbc64740709105d0f7b2d0bd4a263200f51fe`, after the owner merged
PR #55 and prepared v0.6.1. R01's durable-ingress implementation and all 13
regressions are unchanged and remain closed. This finding concerns the local
development instructions, not a new secret-chat runtime or cryptographic defect.

**R02: the README omits a dependency-cache prerequisite for its test command.**
In a newly initialized Cargo cache, compiling the root's host-native tests does
not necessarily download the broader dependency graph inspected by the SDK
compatibility canaries. Their helper intentionally runs:

```text
cargo metadata --offline --locked --format-version 1
```

The README previously listed formatting, Clippy, and `cargo test --locked`
without first fetching that graph. A successful root build cannot guarantee an
offline metadata query succeeds. The workspace's `default-members = ["."]`
selects the root package, while the vendored session member defaults to its
SQLite dependency subtree. Root's session dependency disables those defaults.
`--all-targets` selects build target kinds for the selected packages; it does not
fetch every workspace member's or platform's dependency subtree.

## Actual reproduction and remedy

A local all-target run at the baseline compiled successfully with Rust 1.100.1.
Its `rust_grammers_canary` target executed **9 cases: 6 passed and 3 failed**:

- `all_referenced_tl_requests_and_types_compile_on_one_graph`
- `independent_kdf_oracle_still_exists`
- `supported_grammers_version_and_revision_are_stated`

Each failure came from `tests/support_compat/mod.rs` while initializing the
shared metadata query:

```text
locked Cargo metadata failed: error: failed to download `aho-corasick v1.1.5`
Caused by:
  attempting to make an HTTP request, but --offline was specified
```

These diagnostics do not demonstrate that the TL types, KDF oracle, or pinned
Grammers version are wrong. The prerequisite query prevented those assertions
from completing. The relevant locked subtree is
`grammers-session -> libsql -> libsql-sys -> libsql-ffi -> bindgen -> regex -> aho-corasick`.

The following sequence then completed using the same checkout, lockfile, and
cache, without changing any source or assertion:

```powershell
cargo fetch --locked
cargo test --locked --test rust_grammers_canary -- --test-threads=2
```

Result: **9 passed, 0 failed, 0 ignored, 0 filtered out**. The documented
`cargo fmt --all --check` command also passed. The earlier build-space exhaustion
observed in this audit is a separate local environment limit and is not R02's
reproducer.

## Complete correction and acceptance

The README now starts its development sequence with `cargo fetch --locked` and
explains why compatibility tests need the full locked graph cached. Repeat that
fetch after changing `Cargo.lock` or starting with an empty cache. Do not restrict
the fetch to the host with `--target`: Cargo's default fetch covers every target's
dependencies, which is appropriate for the unfiltered metadata query.

The main CI already fetches locked dependencies before these tests. Preserve
that ordering and the canaries' `--offline --locked` contract. No production-code,
dependency, test-identity, platform-exclusion, or CI change is necessary. Adding
a test that merely searches the README for the new command would not provide
better evidence than the observed failing canaries and their successful rerun.

The finite closure gate is:

1. Confirm the README contains the complete prerequisite and sequence.
2. Retain the existing nine canary assertions and all 13 R01 regressions.
3. Verify the exact final PR head through the normal native, vendor, scanner,
   distribution, CodeQL, and Gitleaks gates.
4. Keep the tag badge dynamic and preserve the daily Dependabot schedules.
5. Finish the owner's Rules-based review and PR disposition without reopening
   R01 or repeating an empty-cache bootstrap after this cause is established.

The audit assistant may open/update this PR but may not merge or close it.
The owner's integration agent must follow the actual Rules, AGENTS, hooks, and
configured SpecKit chain, preserve the required human author/committer email,
and resolve all PRs according to those Rules. The broader history-identity
discrepancy remains separately documented; this documentation fix does not
pretend to rewrite published Git history.

## Primary references

- [Cargo fetch](https://doc.rust-lang.org/cargo/commands/cargo-fetch.html)
- [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)
- [Cargo target and package selection](https://doc.rust-lang.org/cargo/commands/cargo-test.html)
- [Compatibility metadata helper](../../tests/support_compat/mod.rs)
- [Existing compatibility canaries](../../tests/rust_grammers_canary.rs)
- [Main CI fetch ordering](../../.github/workflows/rust.yml)
- [Previously completed R01 repair](2026-11-28-v060-readiness.md)
