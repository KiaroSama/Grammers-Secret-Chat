# ADR 0008: One owner for each protocol and export operation

Status: Proposed. This change shares a few internal operations. Public deprecations and removals still need maintainer approval.

## Context

The crate exposes both the original Rust compatibility stack and the managed Rust API. They sometimes implement the same operation independently. Recent fixes to frame limits, gap custody and JPEG decoding showed how easily those implementations can diverge. At the same time, callers can use public `protocol`, `ported`, storage and export paths directly. The two encrypted stores, plaintext and encrypted histories, and legacy JSON checkpoint formats cannot be treated as interchangeable.

## Decision

Keep compatibility signatures at their current paths. Move an operation only when the adapter can preserve its accepted inputs, output, errors, custody behavior and on-disk format.

| Surface | Canonical owner and compatibility boundary |
| --- | --- |
| Errors | `src/error.rs` owns managed errors. Keep `src/errors.rs` variants and fields at the compatibility boundary; map errors where an operation is shared. |
| Crypto, DH, framing, sequence and rekey | `src/crypto.rs`, `src/dh.rs`, `src/framing.rs`, `src/sequence.rs` and `src/rekey.rs` own managed protocol primitives. Keep validation and return-value translation in the `protocol::SecretChat` and `ported` adapters. Legacy zero-exponent DH and signed integer inputs remain unchanged. |
| Protocol and managers | `protocol::Protocol` and `manager::SecretChatManager` own managed protocol effects. `protocol::SecretChat` and `runtime_modes` retain their state, events and lifecycle contracts until adapters can demonstrate parity. |
| Storage | `src/storage/` owns strict identity decoding. `src/storage.rs` and `src/storage_backend/` keep their existing interfaces, format versions, locks and publication semantics. |
| Auto-save | `src/autosave/` owns history policy. `AutoSave` and `AutoSaveStore` retain separate plaintext and encrypted custody contracts. Reuse serialization guards, not storage formats or key policies. |
| Media | `src/media/` owns shared encrypted media operations. `media::v4` keeps its public types and return contracts while it adopts matching internal helpers. |
| Export | `src/export/` owns Telegram Desktop encoding and rendering reference behavior. `src/export_archive/` keeps its archive model, stages and publication rules. Both can use the native JPEG implementation without changing the public legacy oracle. |

## Internal convergence

The strict map helper retains the caller's original diagnostics and the point at which it checks duplicates. In particular, the legacy protocol checkpoint parses a duplicate value before rejecting the key; the other stores refuse a duplicate key before parsing its value. This changes neither serialized formats nor the 13 retained service-action representations.

The compatibility protocol uses the canonical key fingerprint after retaining its existing key-length validation. Frame encryption/decryption, DH and runtime rekey/sequence adapters are deferred to v0.8. They require proof for error order, padding and frame limits, signed values, zero-exponent behavior, and legacy checkpoint replay. Complete media facade convergence and any additional HTML escaping changes are deferred to v0.8 pending byte-level parity proof.

`ported::temporary`, `ported::async_seam_proof`, `ported::tdexport_qt_jpeg` and `ported::tdexport_qt_scale` stay for source compatibility and live callers. Retirement is deferred to v0.8 behind deprecation. The remaining candidate removals are `ported::{crypto,dh,handshake,rekey,framing,sequence,actions,errors}` and the remaining `ported::tdexport_*` adapters, one at a time after their production and parity callers have migrated. Desktop ports remain available with default features and are omitted only when Desktop export is disabled explicitly.

## Consequences

Use exact-SHA CI and the existing MTProto/TDLib and Desktop byte oracles before claiming parity. Preserve public signatures, persisted format readers, and test identities during internal convergence. A future release may deprecate aliases after checking downstream imports, including the Telegram MCP consumer. Removing a public facade or changing a persisted format needs a separate maintainer decision and an explicit migration; no removal schedule is approved here.

This decision preserves the explicit backend (ADR 0001), decryption failure events (0002), the MTProto 2.0 layer boundary (0003), two-key rekey retention (0004), serialized sends (0005), forwarding custody (0006), and transient payload refusal (0007).
