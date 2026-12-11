# trexa

`trexa` 是 Rust 2024 的有序、稳定句柄容器。元素存放在一个 `Vec` 的槽位里，逻辑顺序由双向链维护，已删除的槽位通过侵入式 LIFO 链复用。持有 `Key` 时查找、删除和槽位复用是 O(1)；两端及相对插入均摊 O(1)；遍历、`clear` 和 `retain` 的时间为 O(n)。包名是 `trexa`，仓库目录名可以不同。

```toml
[package]
name = "trexa"
version = "0.1.0"
edition = "2024"
rust-version = "1.85"
```

- 无条件 `#![no_std]`，只依赖 `alloc`，没有 `std` feature。
- 禁止 `unsafe`；无运行时依赖，`slotmap` 仅作 dev-dependency 用于对照基准。
- 最低 Rust 1.85（Edition 2024 的要求）。

## 快速开始

```rust
use trexa::FastList;

let mut list = FastList::new();

let a = list.push_back("alpha");
let b = list.push_back("beta");
let c = list.insert_after(a, "gamma").expect("a 仍然有效");

// 逻辑顺序由链决定，与槽位物理顺序无关。
let values: Vec<_> = list.values().copied().collect();
assert_eq!(values, ["alpha", "gamma", "beta"]);
assert_eq!(list.next_key(a), Some(c));
assert_eq!(list.front_key(), Some(a));
assert_eq!(list.back_key(), Some(b));

assert_eq!(list[a], "alpha");

assert_eq!(list.remove(a), Some("alpha"));
assert!(list.get(a).is_none()); // 旧 Key 永久失效

// 相对插入只要求锚点仍然有效。
let d = list.insert_before(b, "delta").unwrap();
list[d] = "DELTA";
list.retain(|_, value| *value != "gamma");

let remaining: Vec<_> = list.values().copied().collect();
assert_eq!(remaining, ["DELTA", "beta"]);

let keys: Vec<_> = list.keys().collect();
assert_eq!(keys.len(), 2);
let owned: Vec<_> = list.into_iter().collect();
assert_eq!(owned, ["DELTA", "beta"]);

// 删除后旧 Key 永久失效，槽位之后可以被新插入复用。
let mut one = FastList::new();
let old = one.push_back("x");
assert_eq!(one.remove(old), Some("x"));
let new = one.push_back("y");
assert_eq!(one.get(old), None); // 槽位虽可复用，旧 Key 仍然失效
assert_eq!(one[new], "y");
```

主示例只断言值与链上关系，不假设多个槽位之间的分配顺序。示例中的 `Vec` 来自宿主 `std`，只用于收集结果。

## 结构

```text
slots:  [0] [1] [2] [3] ...          槽位索引，0 基
         |   |   |
live:   head <-> ... <-> tail        双向链表，表示逻辑顺序
free:   top -> next -> next -> ...   侵入式 LIFO 空闲链（只含可复用槽位）
```

- **存活链**：每个存活槽位保存前驱/后继索引，容器保存 `head`/`tail`。已知 `Key` 时，删除、相对插入和沿链遍历都不移动其他元素。
- **空闲链**：单链 LIFO，链接字段放在槽位内部，不额外分配。删除把槽位压栈，下一次插入优先弹出。
- 槽位从不从 `Vec` 中间移除，否则会改变索引并使已有 `Key` 失效。
- 已创建的槽位数 = 存活 + 可复用空闲 + 已退休；`len()` 只数存活元素，`capacity()` 是向量的分配容量。删除和 `clear` 都不释放历史槽位或降低 `capacity()`。

## Key 与 generation

`Key` 是不透明句柄，内部由 0 基槽位索引和非零 generation 组成；字段不可访问，具体表示与内存布局不是 ABI。`Key` 派生 `Copy, Clone, Debug, PartialEq, Eq, Hash`，可直接作为映射键；`Key` 与 `Option<Key>` 都是 8 字节，并有编译期断言保证。

- 槽位索引从 0 开始，但属于内部表示，没有公开的构造、索引或 generation 访问接口。
- `Key` 不含容器 ID、指针或生命周期。跨容器使用不会被检测：若目标容器在该索引上恰好有相同 generation，操作会静默命中后者的元素。
- 只有**删除**推进 generation，且使用 checked 递增：`remove`、`retain` 返回 false、`clear`、`pop_*` 及消费式遍历都算删除。
- 若删除时 generation 已是 `u32::MAX`，无法再递增，槽位**退休**：不再进入空闲链，内存保留到容器销毁。
- 同一实例内 generation 永不重置，`clear` 也不会让旧 `Key` 复活；新槽位从 generation 1 开始，第一次删除后变为 2。
- `Key` 的有效期从插入成功到元素被删除；删除后永久失效。

最多可编码 `u32::MAX` 个槽位，因此内部槽位索引的最大值是 `u32::MAX - 1`，实际还受 `Vec` 布局与分配上限限制。

## API

| 方法 | 说明 |
| --- | --- |
| `const fn new()` | 空表，不分配。 |
| `with_capacity(capacity)` | 预分配槽位；超过可编码上限时 panic。 |
| `const fn len()` / `const fn is_empty()` | 存活元素数 / 是否为空。 |
| `capacity()` | 槽位向量的分配容量（可容纳元素数的上限），不是可复用槽位数，也不是可插入次数。 |
| `reserve(additional)` | 为至少 `additional` 次插入预留空间，计入可复用与可追加槽位。 |
| `get` / `get_mut` / `contains_key` | 按 `Key` 访问；失效或退休的本容器 `Key` 返回 `None`/`false`。 |
| `front` / `back`（及 `_mut`） | 逻辑首/末元素。 |
| `front_key` / `back_key` / `next_key` / `prev_key` | 端点及链上邻居的 `Key`，O(1)。 |
| `push_front` / `push_back` | 头/尾插入，返回 `Key`，均摊 O(1)。 |
| `pop_front` / `pop_back` | 删除并返回头/尾元素，O(1)。 |
| `insert_before` / `insert_after` | 在有效锚点前/后插入；锚点失效返回 `None`，传入值被丢弃且容器不变。 |
| `remove(key)` | 删除并返回元素；generation 推进，旧 `Key` 失效。 |
| `clear()` | 删除全部存活元素，保留分配和历史槽位，不重置 generation；用 `pop_front` 逐个摘除并析构。 |
| `retain(f)` | 回调 `FnMut(Key, &mut T) -> bool`；为 false 的元素被删除。 |
| `iter()` | 双端迭代 `(Key, &T)`，按逻辑顺序。 |
| `keys()` / `values()` | 双端迭代 `Key` / `&T`。 |
| `Index<Key>` / `IndexMut<Key>` | `list[key]`，校验范围、占用与 generation，O(1)；无效 `Key` panic。 |

还实现了 `IntoIterator for FastList<T>`（`Item = T`，按逻辑顺序消费）、`IntoIterator for &FastList<T>`（`Item = (Key, &T)`，即 `iter()`）、`Extend<T>`、`FromIterator<T>`、`Default` 和 `Debug`。没有按位置索引的 `Index<usize>`。

## 复杂度

| 操作 | 复杂度 |
| --- | --- |
| `get` / `get_mut` / `contains_key` / `remove` / `Index<Key>` | O(1) |
| 空闲槽位复用 | O(1)，弹出栈顶 |
| `push_*` / `insert_before` / `insert_after` | 均摊 O(1)；仅在 `Vec` 扩容时复制 |
| `front*` / `back*` / `next_key` / `prev_key` / `pop_*` | O(1) |
| `iter` / `keys` / `values` / `into_iter` | 每步 O(1)，总计 O(n)，`n` 为存活元素数 |
| `clear` | O(n) 时间，O(1) 额外空间；`n` 为存活元素数 |
| `retain` | O(n)，`n` 为存活元素数 |

O(1) 均不含 `T` 的析构成本。遍历的每一步是 O(1)，总计 O(n) 只针对存活元素；空闲和退休槽位不参与遍历。容器析构时，槽位向量中**所有已初始化的槽位**都会被访问一次（只有占用中的槽位真正持有存活的 `T`），因此对需要 `Drop` 的 `T`，析构可能扫描 O(历史已初始化槽位) 个槽位。这与 `Vec` 的分配容量是两回事：未初始化的容量空位不会被访问。

## 容量与 `reserve`

`capacity()` 是槽位向量的分配容量，是可容纳元素数的上限：其中既有存活槽位，也可能有可复用空闲、退休槽位和尚未初始化的空位。因此 `capacity() - len()` 不能当作可插入次数。`reserve(additional)` 计入两处空间：`Vec` 当前容量中尚未使用的可追加槽位（受剩余可编码槽位限制），以及空闲链中的可复用槽位。

若可追加槽位已覆盖 `additional`，直接返回，不扫描空闲链。否则沿空闲链计数，最多查到满足所需为止，再决定是否扩容。实现**不缓存可复用槽位数量**，复杂度为 `O(min(additional, reusable_count))`，不把 `Vec` 扩容/复制计入该上界。`reserve(0)` 是空操作，不改变 `len`、顺序或 generation。

## 遍历与可变访问

`iter()` 按 head→tail 产生 `(Key, &T)`，`rev()` 反向；`keys()`/`values()` 是它的投影。`&FastList` 的 `IntoIterator` 等价于 `iter()`；`FastList` 自身的 `IntoIterator` 消费列表、按逻辑顺序产生 `T`，也支持双端。遍历只覆盖存活元素。

库**不提供 `IterMut`**。需要修改元素时用 `get_mut(key)`、`list[key]`（`IndexMut<Key>`）、`front_mut()`/`back_mut()`；整表可变遍历用 `retain`，回调同时拿到 `Key` 和 `&mut T`，返回 false 表示删除。这是不引入 `IterMut` 的折中。

## Panic 行为

- `get`、`get_mut`、`contains_key`、`remove`、相对插入和邻居查询对失效/退休 `Key` 返回 `None`/`false`，不 panic。跨容器 `Key` 不检测。
- `list[key]` / `list[key] = value` 在 `Key` 无效、槽位空闲或 generation 不匹配时 panic；需要可恢复行为时用 `get`/`get_mut`。
- `with_capacity`、`reserve` 或插入超过 `u32::MAX` 个可编码槽位时 panic；`usize` 溢出同样 panic。
- `clear` / `retain` 中 `T` 的析构或回调 panic 时，容器保持可用，但操作**不回滚**。`clear` 用 `pop_front` 按逻辑顺序逐个摘除并析构：已删除的前缀（包括正在析构并 panic 的那个值）的 `Key` 已失效，尚未触及的后缀仍完整链接且 `Key` 有效，可以直接继续使用；`retain` 回调 panic 时，尚未访问的元素同样保持原状。不要假设消费式迭代器在其析构 panic 后可恢复，也不要依赖具体的 `Drop` 顺序。
- 分配器在内存不足时的行为由平台决定，常见实现直接 abort。

## 限制

| 限制 | 说明 |
| --- | --- |
| 无容器身份 | 跨容器 `Key` 可能静默别名，库不检测。 |
| 不是序列化格式 | 没有从 index/generation 重建 `Key` 的公开构造函数；容器重建后旧 `Key` 无效。 |
| 稳定句柄不是稳定地址 | `Key` 在扩容后仍有效，`&T` 不是。 |
| 内存不随删除收缩 | 删除只入空闲链，退休槽位不复用，`clear` 不释放 `Vec`。 |
| 缓存局部性受限 | 逻辑顺序由链决定，复用会使物理顺序分散。 |
| 没有 `IterMut` | 只能单元素可变借用、`IndexMut<Key>` 或 `retain`。 |
| 非并发容器 | 需要外部同步。 |

适合需要稳定句柄、明确顺序、按句柄 O(1) 删除且能接受内存高水位的场景（实体表、事件队列、UI 行、撤销记录）；不适合要求连续内存扫描、可持久化句柄、地址稳定或删除即归还内存的场景。

## 验证

```bash
rustup target add thumbv7em-none-eabi
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check --target thumbv7em-none-eabi --lib
```

`cargo test` 在宿主运行；库仍是 `no_std`，测试 harness 使用宿主 `std`。嵌入式目标只做编译检查，运行还需全局分配器。`cargo tree -e normal` 应只列出 `trexa`。布局检查：`cargo test --locked --test keys key_layout_is_compact`，验证 `Key` 与 `Option<Key>` 均为 8 字节。

## 基准

```bash
cargo bench --bench fastlist                            # 全部组
cargo bench --bench fastlist -- insert                  # 只运行名称匹配的组/用例
cargo bench --bench fastlist -- --test                  # 冒烟：每个基准执行一次，不测量
```

使用 Criterion（`[[bench]] name = "fastlist", harness = false`）。组为 `insert`、`remove`、`lookup`、`iteration`、`mixed`，每组覆盖 100 和 10_000 两个规模，并用 `Throughput::Elements` 报告每个样本的逻辑元素数。`insert` 比较预分配后尾部插入（FastList 对照 `SlotMap`），`remove` 按预持存活 Key 的确定性非顺序逐个删除，`lookup` 用预建 Key 逐个查询，三者都与 `SlotMap` 对照；`mixed` 固定轮数执行“删除一个 Key、尾插一次、读取一个相邻 Key”，两种容器计相同的逻辑轮数；`iteration` 按逻辑顺序遍历 FastList 的 `values()`，对照相同输入的 `VecDeque`。

payload、容量、Key 与删除/混合顺序全部在计时区外准备。破坏性用例使用 `iter_batched_ref`，setup 与容器析构不计时，计时区只包含批内操作。

## 如何解读

- **位置 vs 稳定句柄**：`Vec`/`VecDeque` 用位置标识元素，插入/删除会使后续位置失效；`LinkedList` 的公开遍历也是位置性的。`FastList` 与 `SlotMap` 用稳定句柄，删除其他元素不影响句柄。比较删除成本时，要区分“已持有句柄”和“还需先查找”。
- **保序删除 vs `swap_remove`**：`Vec::swap_remove` 是 O(1) 但破坏顺序；`Vec::remove` 保序但 O(n)。`FastList::remove` 保序且 O(1)（不计析构）。
- **SlotMap**：同为稳定句柄容器，插入和按 key 删除都快，但迭代是无逻辑顺序的物理槽位遍历，也不支持“在某元素前后插入”。
- **LinkedList**：遍历位置性，无稳定句柄；按值查找 O(n)，只有已持有节点位置时插入删除才是 O(1)。
- **内存**：`Key`/`Option<Key>` 的 8 字节是契约的一部分；`Key` 的内部布局不对外承诺。槽位总大小还受 `T`、对齐和枚举标签影响。基准只报告吞吐，不测量内存或分配。
- **可比性**：同一 workload、`T`、初始容量和固定顺序下的数字可以直接并排比较；语义不同的操作（稳定句柄 vs 位置、保序 vs 交换删除、有序 vs 无序迭代）也各有数字可看，但必须同时说明它们的成本结构与提供的保证不同，不能当成同一操作的排名，也不能把不同工作量混为一谈。
