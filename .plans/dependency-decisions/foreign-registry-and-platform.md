# Decision: registry and platform foreign-link families

- **Decision:** `keep` every listed family; none is an editable Bao manifest convergence in this change.
- **Registry compile families observed by the scanner:** `aws-lc-sys`, `ring` (TLS/browser security dependencies), `freetype-sys`, `harfbuzz-sys` (font stack), `libz-sys`, `zstd-sys`, `rav1e` (media/compression), `libsqlite3-sys`, `libffi-sys`, `psm`, `stacker`, `tikv-jemalloc-sys`, `libfuzzer-sys`, `sqlite-wasm-rs`, `glslopt`, `mozangle`, `fontsan`, `av-scenechange`, `iana-time-zone-haiku`. These are transitive dependencies selected by upstream/service crates; their manifests are not Bao-owned.
- **System-link families:** the GStreamer sys set is an explicitly opt-in desktop media packaging surface (`media-gstreamer` feature); wayland/X11/fontconfig sys crates are platform backends. Removing them would change a supported platform or packaging capability rather than trim a duplicate.
- **Reuse ladder:** retain the mature implementation required by each consumer; a future direct dependency replacement belongs to that consumer’s change. Registry-owned manifests are not edited from this repository.
- **Benchmark gate:** no `migrate` decision. If an upstream-owned dependency is later replaced, its owning change must define `test-ci` behavior and performance gates.
