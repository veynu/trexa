# trexa Go

A doubly linked list for Go with stable handles. Inserting or removing other elements does not invalidate a handle.

[English](README.md) | [简体中文](README.zh-CN.md) | [Project home](../../README.md)

Lookup and removal by `Key` take O(1) time. Insertion at either end or next to an existing element takes amortized O(1) time.

## Installation

```sh
go get github.com/veynu/trexa/pkg/go
```

## Quick Start

The zero value of `FastList` is ready to use. Do not copy a list after first use. If any goroutine writes to a shared list, synchronize all reads and writes.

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

## Usage rules

- Use a `Key` only with the list that created it. Removing the element invalidates its key. `Remove` returns the removed value and a success flag. `Delete` returns only the flag.
- `All` and `Backward` yield `(key, value)` pairs in forward and reverse order, respectively. Both allow `Set` and `Reserve`. The only structural change allowed during iteration is removing the current element.
- The `Retain` callback must not change the list structure.

Run benchmarks from `pkg/go`.

```sh
go test -bench=. -benchmem
```

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](https://github.com/veynu/trexa/blob/main/LICENSE).
