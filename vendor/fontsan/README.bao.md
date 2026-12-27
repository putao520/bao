# vendor/fontsan (bao fork of fontsan 0.7.0)

Bao provenance + delta record for the vendored `fontsan` crate. This file is
not part of upstream fontsan.

## Provenance

- Upstream: `fontsan` 0.7.0 (crates.io, https://github.com/servo/fontsan)
- `Cargo.toml.orig` sha256 (registry original):
  `0ccb5121397decc4e576dd73aa37716de8c64a9c94f402ff2b6f46c668f9b6ec`
- `Cargo.toml` sha256 (registry normalized, the file copied into this tree
  before edits):
  `46086445d0f7324c1c7edb2cef2d68bcc5e8332aa10965bef885cf10272b1bd3`
- `build.rs` sha256: `4d014e4ab9b12d5bc85c147cde17cfe9792836ff3230dda5b3eb94caa6f16bf3`
  (identical to the registry copy, unchanged)
- Source files (`src/**`, `examples/**`, `tests/**`, `build.rs`,
  `CHANGELOG.md`, `LICENSE`, `README.md`) are pristine registry 0.7.0.

## Delta (single change, REQ-PURE-012)

1. `[dependencies.libz-rs-sys] version = "0.5.1"` -> `"0.6"` (keeping
   `features = ["export-symbols"]` and `optional = true`).
   Reason: unify with the tree's `libz-rs-sys` 0.6.x (used by
   `bao-mozjs-sys`) so both consumers resolve the same crate version and
   export the same unprefixed zlib symbols. `libz-sys` stays as an optional
   dependency for the non-default `libz-sys` feature; the default feature set
   of this fork (`libz-sys`, `woff2`) is untouched in the manifest — diet is
   controlled by consumers: `vendor/servo/components/fonts/Cargo.toml` switches
   to `default-features = false, features = ["libz-rs", "wuff"]`.
2. `Cargo.lock` and `Cargo.toml.orig` were deleted (single compile universe:
   one root `Cargo.lock`; the `.orig` file is registry normalization residue).
3. Header comment block added to `Cargo.toml` with provenance, delta and
   `@trace REQ-PURE-012`.

## Wiring

- Root `Cargo.toml`: `[patch.crates-io] fontsan = { path = "vendor/fontsan" }`
  and `vendor/fontsan` in `[workspace] exclude`. Package name stays `fontsan`
  (a `[patch]` replacement must keep the original package name).
- The bao workspace root manifest is authoritative; `vendor/servo` has no
  `Cargo.toml` of its own in this tree.

## Upstream sync replay

1. Re-copy the new registry `fontsan` release into `vendor/fontsan/`.
2. Delete the copied `Cargo.lock` and `Cargo.toml.orig`.
3. Set `libz-rs-sys` version req to match the tree's `libz-rs-sys` version
   (currently `0.6`) while keeping `features = ["export-symbols"]` and
   `optional = true`.
4. Re-add the provenance header block (update sha256s and version).
5. Verify no bao manifest enables `fontsan`'s `libz-sys` feature (search for
   `fontsan` in `Cargo.toml` files).
