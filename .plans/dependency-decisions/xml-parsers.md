# Decision: XML parser overlap

- **Decision:** `justify-dual`; retain upstream-selected parser versions and avoid adding a third XML implementation.
- **Evidence:** the audit baseline includes `roxmltree` 0.20.0/0.21.1. The prior dependency review identified fontdb/fontconfig-parser and usvg as separate owners with different version requirements. Their trees and output models are not interchangeable by a version edit alone.
- **Reuse ladder:** use the existing mature parser already selected by each Bao-owned consumer; reuse upstream parser types where the consumer is upstream-owned; do not hand-write a parser.
- **Blocker:** parser output and error/API types are consumer contracts. A global version bump requires an isolated compile and fixture-level parse/serialization comparison for each owner.
- **Benchmark gate:** if a future replacement is accepted, compare representative SVG/font/config fixtures, error classification, parse time, and allocations in `test-ci`.
