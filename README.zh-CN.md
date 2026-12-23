# trexa

带稳定句柄的 Rust 和 Go 双向链表。插入或删除其他元素，不会让已有元素的句柄失效。

[English](README.md) | [简体中文](README.zh-CN.md)

按 `Key` 查找和删除元素的时间复杂度为 O(1)，在两端或已有元素前后插入的均摊时间复杂度为 O(1)。

## 使用指南

- [Rust](pkg/rust/README.zh-CN.md) — Rust 1.90+, `no_std` + `alloc`
- [Go](pkg/go/README.zh-CN.md) — Go 1.23+

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](LICENSE)。
