# Changelog

## [0.2.0]

### New Features

- [`82a25b0`](https://github.com/veynu/trexa/commit/82a25b09f94aa3fa4f278fa31ebfd5e0506f94a9) Introduce `trexa`, a new ordered container that stores elements in a `Vec` of slots and keeps logical order in an intrusive doubly linked list.
    
    - Stable generational `Key` handles: lookups, removals and slot reuse are O(1) by key, and stale keys stay invalid after removal or slot reuse.
    - Unconditional `#![no_std]` with only an `alloc` dependency, no runtime dependencies and no `unsafe`.
