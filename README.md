# trexa

A doubly linked list for Rust and Go with stable handles. Inserting or removing other elements does not invalidate a handle.

[English](README.md) | [简体中文](README.zh-CN.md)

Lookup and removal by `Key` take O(1) time. Insertion at either end or next to an existing element takes amortized O(1) time.

## Guides

- [Rust](pkg/rust/README.md) — Rust 1.90+, `no_std` + `alloc`
- [Go](pkg/go/README.md) — Go 1.23+

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](LICENSE).
