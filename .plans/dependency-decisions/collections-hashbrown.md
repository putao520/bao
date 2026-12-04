# Decision: collections / `hashbrown` overlap

- **Decision:** `justify-dual` (and currently multi-line) rather than force a global hashbrown change.
- **Evidence:** `scripts/dep-audit.py` reports 0.12.3, 0.14.5, 0.15.5, 0.16.1, and 0.17.1. The editable Bao declaration in `Cargo.toml`/`src/collections/Cargo.toml` selects 0.15.5, while other lines are kept by `indexmap`, `dashmap`, SWC, `hashlink`, `rsqlite-vfs`, and vendored Servo/Stylo consumers. `src/collections` is the Bao-owned high-level wrapper, not proof that every graph consumer can use its selected line.
- **Reuse ladder:** use `bun_collections` for Bao-owned collection APIs; retain the mature version required by upstream packages; do not introduce another collection implementation.
- **Blocker:** `hashbrown` major/minor lines expose incompatible raw-table and feature/API types. Vendor pins and external constraints dominate four of the five lines.
- **Safe follow-up:** profile the actual `src/collections` public surface and test a package-isolated line change before editing. A reduction is accepted only if lock delta and farm checks prove no new duplicate family.
- **Benchmark gate:** if a replacement is proposed, compare map/set operation throughput, memory footprint, and iteration behavior in `test-ci`.
