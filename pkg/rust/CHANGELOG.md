# Changelog

## [0.5.0]

### New Features

- [`7a70a01`](https://github.com/veynu/trexa/commit/7a70a01f00e9d69d76c23d12e9fe71f2c9f9720e) Add `FastList::move_to_front`, `move_to_back`, `move_before`, and `move_after` to reorder elements in O(1) time without invalidating any keys. The methods return `false` for invalid keys and `true` when the element is already in place.

### Performance Improvements

- [`7a70a01`](https://github.com/veynu/trexa/commit/7a70a01f00e9d69d76c23d12e9fe71f2c9f9720e) Speed up `FastList::push_front` when reusing slots freed by earlier removals.

## [0.4.0]

### New Features

- [`f4b4383`](https://github.com/veynu/trexa/commit/f4b438361065c5a8f1dc2df2f16a725f34bee3de) Add `FastList::delete` to remove an element by key without returning its value.

### Breaking Changes

- [`e6dcbfd`](https://github.com/veynu/trexa/commit/e6dcbfd0da2888ed3dc479a8ff503f4939af8781) The Rust crate moved to `pkg/rust`, and the repository root is now a virtual Cargo workspace. Update local path dependencies to point to `pkg/rust`. Users of crates.io need no changes.

## [0.3.0]

### Breaking Changes

- [`ec794dd`](https://github.com/veynu/trexa/commit/ec794ddaa1d6671b6e73523bdc57cb4b1860227d) **Trexa now requires Rust 1.90 or newer and changes its license from MIT to MITNC 1.0 (MIT + NO CLAUDE).**
    
    Section 2 excludes Anthropic, its affiliates and other defined parties. Downstream redistributions, sublicenses and derivative works must retain these restrictions. Licensees may not transfer or knowingly provide the work or its derivatives to excluded parties. See LICENSE for details.
    
    This release also optimizes slot reuse and iteration and reports the caller’s location on capacity overflow.

## [0.2.0]

### New Features

- [`5d21878`](https://github.com/veynu/trexa/commit/5d21878b0e5534728a9899fd434289e33646d5fe) Introduce `trexa`, a new ordered container that stores elements in a `Vec` of slots and keeps logical order in an intrusive doubly linked list.
    
    - Stable generational `Key` handles: lookups, removals and slot reuse are O(1) by key, and stale keys stay invalid after removal or slot reuse.
    - Unconditional `#![no_std]` with only an `alloc` dependency, no runtime dependencies and no `unsafe`.
