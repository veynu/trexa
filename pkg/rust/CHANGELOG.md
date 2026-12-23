# Changelog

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
