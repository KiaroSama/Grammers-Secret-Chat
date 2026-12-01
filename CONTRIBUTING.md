# Contributing

Use the compiler pinned in [rust-toolchain.toml](rust-toolchain.toml). The minimum supported Rust version is 1.95. Fetch the full lockfile before offline checks with `cargo fetch --locked`. See the [development checks](README.md#development-checks) for formatting, Clippy, and tests. Run release builds through GitHub Actions.

Add a regression test for behavior changes and update [the current Rust case inventory](migration/current-rust-cases.json) when a test identity changes. Keep caller-specific data out of tests and logs. First-party Rust forbids `unsafe`.

Contributions use the project's [GPL-3.0-or-later license](LICENSE). Report security issues through [the private reporting process](SECURITY.md).
