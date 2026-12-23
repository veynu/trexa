# trexa Go

带稳定句柄的 Go 双向链表。插入或删除其他元素，不会让已有元素的句柄失效。

[English](README.md) | [简体中文](README.zh-CN.md) | [项目首页](../../README.zh-CN.md)

按 `Key` 查找和删除元素的时间复杂度为 O(1)，在两端或已有元素前后插入的均摊时间复杂度为 O(1)。

## 安装

```sh
go get github.com/veynu/trexa/pkg/go
```

## 快速开始

`FastList` 的零值可直接使用。首次使用后请勿复制链表。并发访问时，只要有写操作，就要同步所有读写。

```go
package main

import (
	"fmt"

	"github.com/veynu/trexa/pkg/go"
)

func main() {
	var list trexa.FastList[string]
	key := list.PushBack("a")
	value, ok := list.Remove(key)
	fmt.Println(value, ok) // a true
}
```

## 使用约束

- `Key` 仅适用于生成它的链表，元素删除后即失效。`Remove` 返回被删除的值和是否删除成功，`Delete` 只返回是否删除成功。
- `All` 和 `Backward` 分别按正序和逆序返回 `(key, value)`。遍历时可调用 `Set` 和 `Reserve`，结构性修改仅限于删除当前元素。
- `Retain` 的回调不得修改链表结构。

在 `pkg/go` 目录中运行基准测试。

```sh
go test -bench=. -benchmem
```

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](https://github.com/veynu/trexa/blob/main/LICENSE)。
