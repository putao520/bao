# vendor/freetype-sys (bao fork of freetype-sys 0.23.0)

Bao provenance + delta record for the vendored `freetype-sys` crate. This
file is not part of upstream freetype-sys.

## Provenance

- Upstream: `freetype-sys` 0.23.0 (crates.io,
  https://github.com/PistonDevelopers/freetype-sys)
- `Cargo.toml.orig` sha256 (registry original):
  `5b586f88eeb07c2effb971615a13ebb80165a013c072fe4acde64c9892737cb8`
- `Cargo.toml` sha256 (registry normalized):
  `76fb3fcab8c3ecd91fbdf8b3e8c571f6d7475ccc64deeda580732306d84abf90`
- Copied verbatim from the registry 0.23.0 source: `build.rs`, `src/**`,
  `freetype2/**`, `libpng/**`, `README.md`, `LICENSE`. `Cargo.toml.orig` was
  copied to `Cargo.toml` and then edited (below).
- Not copied: `Cargo.lock`, the normalized `Cargo.toml`, `.cargo_vcs_info.json`,
  `.github/`, `.gitignore`, `.gitmodules` (registry/CI metadata) and
  `libpng/pnglibconf.h` (a build-derived file present in the extracted
  registry cache but absent from the `.crate` tarball; `build.rs` regenerates
  it from `libpng/scripts/pnglibconf.h.prebuilt`).

## Delta (REQ-PURE-012)

1. `Cargo.toml`: `libz-sys = "1.1.20"` becomes
   `libz-sys = { version = "1.1.20", optional = true }`, and `bundled = []`
   becomes `bundled = ["dep:libz-sys"]`. Every other field is unchanged from
   `Cargo.toml.orig`.
2. `build.rs`: header comment added; the code body is unchanged. The
   `bundled` path still includes `libz-sys/src/zlib` and emits
   `cargo:rustc-link-lib=z`.
3. Header comment block in `Cargo.toml` carries provenance, delta and
   `@trace REQ-PURE-012`.

## Honest boundary

The non-`bundled` path (bao production Linux default) probes system
`freetype2 >= 24.3.18` via pkg-config and never references libz. `bundled`
builds still compile C libpng against `libz-sys/src/zlib` headers and link C
zlib — bundling FreeType/libpng in C is out of scope for the pure-Rust
library program; bao does not enable `freetype-sys/bundled` (`fonts`
`bundled_freetype` feature is off by default). This delta removes `libz-sys`
from the default build graph; it does not make the optional bundled path
pure Rust.

## Wiring

- Root `Cargo.toml`: `[patch.crates-io] freetype-sys = { path = "vendor/freetype-sys" }`
  and `vendor/freetype-sys` in `[workspace] exclude`. Package name stays
  `freetype-sys` (a `[patch]` replacement must keep the original package
  name), so the existing `freetype-sys = ">=0.20.1, <0.24"` requirement in
  `vendor/servo/components/fonts/Cargo.toml` and `vendor/freetype-wrapper`
  resolves here.

## Upstream sync replay

1. Re-copy the new registry release (excluding `Cargo.lock`, normalized
   `Cargo.toml`, and any build-generated artifacts such as
   `libpng/pnglibconf.h`), using `Cargo.toml.orig` as the base manifest.
2. Re-apply the delta: make `libz-sys` optional and add `dep:libz-sys` to
   `bundled`.
3. Check whether upstream's `build.rs` gained any other libz reference; the
   pkg-config path must stay libz-free.
4. Update the provenance header (version + sha256s) and this file.
