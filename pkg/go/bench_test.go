package trexa

import (
	"fmt"
	"math/rand"
	"runtime"
	"testing"
)

func benchCheckSum(b *testing.B, sum, perBatch uint64) {
	b.Helper()
	if want := uint64(b.N) * perBatch; sum != want {
		b.Fatalf("sum = %d, want %d", sum, want)
	}
}

func benchCheckKeys[T comparable](b *testing.B, l *FastList[T], keys []Key, values []T) {
	b.Helper()
	if l.Len() != len(keys) {
		b.Fatalf("length = %d, want %d", l.Len(), len(keys))
	}
	for i, key := range keys {
		if v, ok := l.Get(key); !ok || v != values[i] {
			b.Fatalf("invalid key or value at %d", i)
		}
	}
}

func benchSizes(b *testing.B, run func(*testing.B, int)) {
	for _, n := range []int{8, 64, 4096} {
		b.Run(fmt.Sprintf("N=%d", n), func(b *testing.B) { run(b, n) })
	}
}

func benchStart(b *testing.B) {
	b.Helper()
	b.ReportAllocs()
	b.ResetTimer()
}

func benchFinish(b *testing.B, n int) {
	b.StopTimer()
	b.ReportMetric(float64(n), "items/op")
	b.ReportMetric(float64(b.Elapsed().Nanoseconds())/float64(b.N)/float64(n), "ns/item")
}

func benchValues(n int) []uint64 {
	values := make([]uint64, n)
	for i := range values {
		values[i] = uint64(i + 1)
	}
	return values
}

func benchList[T any](values []T) (*FastList[T], []Key) {
	l := New[T](len(values))
	keys := make([]Key, len(values))
	for i, v := range values {
		keys[i] = l.PushBack(v)
	}
	return l, keys
}

func BenchmarkPushBackClear(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		values := benchValues(n)
		l := New[uint64](n)
		benchStart(b)
		for range b.N {
			for _, v := range values {
				l.PushBack(v)
			}
			l.Clear()
		}
		benchFinish(b, n)
		runtime.KeepAlive(l)
	})
}

func BenchmarkAppend(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		values := benchValues(n)
		b.Run("Natural", func(b *testing.B) {
			var l FastList[uint64]
			benchStart(b)
			for range b.N {
				l = FastList[uint64]{}
				l.Append(values...)
			}
			benchFinish(b, n)
			runtime.KeepAlive(l)
		})
		b.Run("Reserved", func(b *testing.B) {
			var l FastList[uint64]
			benchStart(b)
			for range b.N {
				l = FastList[uint64]{}
				l.Reserve(n)
				l.Append(values...)
			}
			benchFinish(b, n)
			runtime.KeepAlive(l)
		})
	})
}

func BenchmarkGet(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		l, keys := benchList(benchValues(n))
		var sum uint64
		benchStart(b)
		for range b.N {
			for _, key := range keys {
				v, _ := l.Get(key)
				sum += v
			}
		}
		benchFinish(b, n)
		benchCheckSum(b, sum, uint64(n*(n+1)/2))
	})
}

func benchReinsert[T comparable](b *testing.B, values []T) {
	b.Run("Delete", func(b *testing.B) {
		l, keys := benchList(values)
		benchStart(b)
		for range b.N {
			for i, key := range keys {
				l.Delete(key)
				keys[i] = l.PushBack(values[i])
			}
		}
		benchFinish(b, len(keys))
		benchCheckKeys(b, l, keys, values)
	})
	b.Run("RemoveDiscard", func(b *testing.B) {
		l, keys := benchList(values)
		benchStart(b)
		for range b.N {
			for i, key := range keys {
				l.Remove(key)
				keys[i] = l.PushBack(values[i])
			}
		}
		benchFinish(b, len(keys))
		benchCheckKeys(b, l, keys, values)
	})
	b.Run("Remove", func(b *testing.B) {
		l, keys := benchList(values)
		benchStart(b)
		for range b.N {
			for i, key := range keys {
				v, _ := l.Remove(key)
				keys[i] = l.PushBack(v)
			}
		}
		benchFinish(b, len(keys))
		benchCheckKeys(b, l, keys, values)
	})
}

func BenchmarkReinsert(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		b.Run("Uint64", func(b *testing.B) { benchReinsert(b, benchValues(n)) })
		b.Run("Bytes256", func(b *testing.B) {
			values := make([][256]byte, n)
			for i := range values {
				values[i][0] = byte(i)
			}
			benchReinsert(b, values)
		})
	})
}

func BenchmarkMoveToBack(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		l, keys := benchList(benchValues(n))
		benchStart(b)
		for range b.N {
			for _, key := range keys {
				l.MoveToBack(key)
			}
		}
		benchFinish(b, n)
		runtime.KeepAlive(l)
	})
}

func benchTraverse(b *testing.B, l *FastList[uint64]) {
	b.Run("Forward", func(b *testing.B) {
		var sum uint64
		benchStart(b)
		for range b.N {
			for _, v := range l.All() {
				sum += v
			}
		}
		benchFinish(b, l.Len())
		n := l.Len()
		benchCheckSum(b, sum, uint64(n*(n+1)/2))
	})
	b.Run("Backward", func(b *testing.B) {
		var sum uint64
		benchStart(b)
		for range b.N {
			for _, v := range l.Backward() {
				sum += v
			}
		}
		benchFinish(b, l.Len())
		n := l.Len()
		benchCheckSum(b, sum, uint64(n*(n+1)/2))
	})
}

func BenchmarkTraverse(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		values := benchValues(n)
		l, keys := benchList(values)
		b.Run("Contiguous", func(b *testing.B) { benchTraverse(b, l) })
		b.Run("Fragmented", func(b *testing.B) {
			for _, i := range rand.New(rand.NewSource(7)).Perm(n) {
				l.Delete(keys[i])
			}
			l.Append(values...)
			benchTraverse(b, l)
		})
	})
}

func BenchmarkMixed(b *testing.B) {
	benchSizes(b, func(b *testing.B, n int) {
		l, keys := benchList(benchValues(n))
		var sum uint64
		benchStart(b)
		for range b.N {
			for i, key := range keys {
				switch i % 4 {
				case 0:
					v, _ := l.Get(key)
					sum += v
				case 1:
					l.Set(key, uint64(i))
				case 2:
					l.MoveToFront(key)
				case 3:
					l.Delete(key)
					keys[i] = l.PushBack(uint64(i + 1))
				}
			}
		}
		benchFinish(b, n)
		want := benchValues(n)
		var perBatch uint64
		for i := 0; i < n; i += 4 {
			perBatch += want[i]
			want[i+1] = uint64(i + 1)
		}
		benchCheckSum(b, sum, perBatch)
		benchCheckKeys(b, l, keys, want)
		if l.FrontKey() != keys[n-2] || l.BackKey() != keys[n-1] {
			b.Fatal("unexpected mixed endpoints")
		}
	})
}
