# trexa Rust

带稳定句柄的 Rust 双向链表。插入或删除其他元素，不会让已有元素的句柄失效。

[English](https://github.com/veynu/trexa/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/trexa/blob/main/pkg/rust/README.zh-CN.md) | [项目首页](https://github.com/veynu/trexa/blob/main/README.zh-CN.md)

## 特性

- 按 `Key` 查找和删除，时间复杂度为 O(1)。
- 在两端或已有元素前后插入，均摊 O(1)。
- 将元素移至两端或其他元素前后，时间复杂度为 O(1)，所有句柄保持有效。
- `Key` 和 `Option<Key>` 均为 8 字节，支持正向和反向遍历。
- 使用安全 Rust，支持 `no_std` + `alloc`，无运行时依赖。

## 安装

库最低支持 Rust 1.90。

```sh
cargo add trexa
```

## 快速开始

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

请只在生成 `Key` 的列表中使用它。库不会检测跨列表使用。删除元素后，即使槽位被复用，旧 `Key` 也不会重新生效。

运行基准：`cargo bench --locked --bench fastlist`。

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](https://github.com/veynu/trexa/blob/main/LICENSE)。
