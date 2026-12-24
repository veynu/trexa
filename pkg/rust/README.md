# trexa Rust

A doubly linked list for Rust with stable handles. Inserting or removing other elements does not invalidate a handle.

[English](https://github.com/veynu/trexa/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/trexa/blob/main/pkg/rust/README.zh-CN.md) | [Project home](https://github.com/veynu/trexa)

## Features

- O(1) lookup and removal by `Key`.
- Amortized O(1) insertion at either end or next to an existing element.
- Move an element to either end or next to another element in O(1) while preserving all keys.
- 8-byte `Key` and `Option<Key>`, with iteration in either direction.
- Safe Rust, `no_std` + `alloc`, and no runtime dependencies.

## Installation

The library requires Rust 1.90 or newer.

```sh
cargo add trexa
```

## Quick Start

```rust
use trexa::FastList;

let mut list = FastList::new();
let a = list.push_back("a");
list.push_back("c");
let b = list.insert_after(a, "b").unwrap();

assert_eq!(list.values().copied().collect::<Vec<_>>(), ["a", "b", "c"]);
assert_eq!(list.remove(a), Some("a"));
assert!(list.get(a).is_none());
assert_eq!(list[b], "b");
```

Use a `Key` only with the list that created it. Cross-list use is not checked. Removing an element invalidates its key even if the slot is reused.

Benchmarks: `cargo bench --locked --bench fastlist`.

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](https://github.com/veynu/trexa/blob/main/LICENSE).
