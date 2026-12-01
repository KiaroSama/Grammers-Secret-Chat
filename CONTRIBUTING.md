# Contributing

Use the compiler pinned in [rust-toolchain.toml](rust-toolchain.toml). The minimum supported Rust version is 1.95. Fetch the full lockfile before offline checks with `cargo fetch --locked`. See the [development checks](README.md#development-checks) for formatting, Clippy, and tests. Run release builds through GitHub Actions.

The `grammers-secret-chat` Cargo package enables `desktop-export` by default. Set `default-features = false` in your dependency for a pure-Rust headless build. Build the single maintenance CLI in GitHub Actions with `--features tools`, or use the signed release. From the repository root, use `bin/grammers-secret-chat.exe <subcommand>` on Windows or `bin/grammers-secret-chat <subcommand>` on Linux.

| Subcommand | Purpose |
| --- | --- |
| `prepare-sdk` | Prepare the bundled Grammers SDK for a consumer. |
| `generate-schema` | Generate or check the end-to-end TL schema outputs. |
| `migration-audit` | Check that the migration ledger covers the original cases. |
| `check-test-matrix` | Validate archived Python-baseline JUnit results. |
| `matrix-evidence` | Verify Rust CI test results against the case inventory. |

See [interoperability testing](docs/interop-testing.md) for offline CI coverage and the `Telegram-mcp` live test procedure.

Add a regression test for behavior changes and update [the current Rust case inventory](migration/current-rust-cases.json) when a test identity changes. Keep caller-specific data out of tests and logs. First-party Rust forbids `unsafe`.

Contributions use the project's [GPL-3.0-or-later license](LICENSE). Report security issues through [the private reporting process](SECURITY.md).
