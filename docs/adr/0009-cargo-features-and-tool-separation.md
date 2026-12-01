# 0009. Desktop export is optional; maintenance binaries stay available

- Status: accepted for v0.7.0
- Date: 2026-11-30

`desktop-export` is a default feature so existing applications retain Desktop-compatible HTML/JSON export and the bundled assets. Consumers that need only the headless library can disable default features. Secret-chat protocol, encrypted media, storage, and key visualization are independent of Desktop archive export.

Optional dependency trimming and tools/binary gating are deferred to v0.8. In v0.7.0, `desktop-export = []` controls API availability without changing dependencies. The `CARGO_BIN_EXE_*` integration tests depend on default-built binaries, so the build script still bundles SDK files for `prepare-sdk` and all four release targets keep the same tools. CI runs full-feature native tests and separately checks the library with `--no-default-features --lib`.
