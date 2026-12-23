---
"trexa": minor:breaking
---

The Rust crate moved to `pkg/rust`, and the repository root is now a virtual Cargo workspace. Update local path dependencies to point to `pkg/rust`. Users of crates.io need no changes.
