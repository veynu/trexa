package trexa

import (
	"math"
	"slices"
	"testing"
)

func checkValues(t *testing.T, l *FastList[int], want ...int) {
	t.Helper()
	if got := slices.Collect(l.Values()); l.Len() != len(want) || !slices.Equal(got, want) {
		t.Fatalf("Len = %d, Values = %v, want %v", l.Len(), got, want)
	}
}

func TestZeroValue(t *testing.T) {
	var zero FastList[int]
	for _, l := range []*FastList[int]{&zero, New[int](0)} {
		if l.Cap() != 0 || l.Len() != 0 || !l.FrontKey().IsZero() || !l.BackKey().IsZero() {
			t.Fatal("unexpected initial state")
		}
		for _, read := range []func() (int, bool){l.Front, l.Back, l.PopFront, l.PopBack} {
			if v, ok := read(); ok || v != 0 {
				t.Fatalf("empty read = (%d, %t)", v, ok)
			}
		}
		k := l.PushBack(0)
		if v, ok := l.Get(k); !ok || v != 0 || k.IsZero() {
			t.Fatal("stored zero value missing")
		}
	}
}

func TestCapacityBounds(t *testing.T) {
	l := New[int](1)
	l.PushBack(1)
	cases := map[string]func(){
		"negative New":     func() { New[int](-1) },
		"negative Reserve": func() { l.Reserve(-1) },
		"integer overflow": func() { l.Reserve(math.MaxInt) },
	}
	if limit := uint64(math.MaxUint32); limit < math.MaxInt {
		cases["index overflow"] = func() { l.needed(int(limit)) }
	}
	for name, fn := range cases {
		t.Run(name, func(t *testing.T) {
			defer func() {
				if recover() != "trexa: capacity out of range" {
					t.Fatal("expected capacity panic")
				}
			}()
			fn()
		})
	}
	checkValues(t, l, 1)
}

func TestReserveAppendClear(t *testing.T) {
	l := New[int](3)
	if l.Cap() != 3 {
		t.Fatalf("initial capacity = %d", l.Cap())
	}
	k := l.PushFront(1)
	l.Append(2, 3)
	l.PopBack()
	l.Reserve(1)
	l.Append(4)
	if l.Cap() != 3 {
		t.Fatal("failed to reuse free slot")
	}
	l.Reserve(2)
	c := l.Cap()
	if c < 5 {
		t.Fatal("Reserve omitted existing values")
	}
	l.Append(5, 6)
	l.Append()
	if l.Cap() != c || l.FrontKey() != k {
		t.Fatal("append changed reserved capacity or front key")
	}
	checkValues(t, l, 1, 2, 4, 5, 6)
	l.Clear()
	checkValues(t, l)
	l.Append(7, 8)
	if l.Has(k) || l.Cap() != c {
		t.Fatal("Clear retained a key or lost capacity")
	}
	l.Append(9, 10, 11, 12)
	checkValues(t, l, 7, 8, 9, 10, 11, 12)
}

func TestNeighborsAndRemoval(t *testing.T) {
	var l FastList[int]
	b := l.PushFront(2)
	a := l.InsertBefore(b, 1)
	c := l.InsertAfter(b, 3)
	if l.FrontKey() != a || l.BackKey() != c ||
		l.Next(a) != b || l.Prev(c) != b || l.Next(b) != c || l.Prev(b) != a ||
		!l.Prev(a).IsZero() || !l.Next(c).IsZero() {
		t.Fatal("incorrect neighbors")
	}
	if v, ok := l.Front(); !ok || v != 1 {
		t.Fatal("incorrect front")
	}
	if v, ok := l.Back(); !ok || v != 3 {
		t.Fatal("incorrect back")
	}
	if v, ok := l.Remove(b); !ok || v != 2 || l.Next(a) != c || l.Prev(c) != a {
		t.Fatal("middle removal failed")
	}
	if v, ok := l.PopFront(); !ok || v != 1 || l.Has(a) {
		t.Fatal("PopFront failed")
	}
	if v, ok := l.PopBack(); !ok || v != 3 || l.Has(c) {
		t.Fatal("PopBack failed")
	}
	checkValues(t, &l)
}

func TestInvalidKeys(t *testing.T) {
	var l FastList[int]
	old := l.PushBack(1)
	if !l.Delete(old) || l.Delete(old) {
		t.Fatal("Delete must succeed exactly once")
	}
	live := l.PushBack(2)
	for _, k := range []Key{{}, old, {index: math.MaxUint32, generation: 1}} {
		if l.Has(k) || l.Set(k, 3) || l.Delete(k) || !l.Prev(k).IsZero() || !l.Next(k).IsZero() {
			t.Fatalf("accepted invalid key %v", k)
		}
		if v, ok := l.Get(k); ok || v != 0 {
			t.Fatalf("Get(%v) = (%d,%t)", k, v, ok)
		}
		if v, ok := l.Remove(k); ok || v != 0 {
			t.Fatalf("Remove(%v) = (%d,%t)", k, v, ok)
		}
		if !l.InsertBefore(k, 4).IsZero() || !l.InsertAfter(k, 5).IsZero() {
			t.Fatal("insert accepted invalid key")
		}
		if l.MoveBefore(k, live) || l.MoveBefore(live, k) ||
			l.MoveAfter(k, live) || l.MoveAfter(live, k) ||
			l.MoveToFront(k) || l.MoveToBack(k) {
			t.Fatal("move accepted invalid key")
		}
	}
	checkValues(t, &l, 2)
}

func TestFreeListAndRetirement(t *testing.T) {
	l := New[*int](3)
	a := l.PushBack(new(int))
	b := l.PushBack(new(int))
	c := l.PushBack(new(int))
	c.generation = math.MaxUint32
	l.slots[c.index-1].generation = c.generation
	if !l.Delete(a) || !l.Delete(b) || !l.Delete(c) || l.Has(c) || l.retired != 1 {
		t.Fatal("retirement failed")
	}
	for i, s := range l.slots {
		if s.value != nil {
			t.Fatalf("slot %d retained pointer", i)
		}
	}
	l.Reserve(3)
	if l.Cap() < 4 {
		t.Fatal("Reserve counted retired slot as available")
	}
	for _, old := range []Key{b, a} {
		k := l.PushBack(new(int))
		if k.index != old.index || k.generation != old.generation+1 {
			t.Fatalf("reused %v after %v", k, old)
		}
	}
	if k := l.PushBack(new(int)); k.index == c.index {
		t.Fatal("reused retired slot")
	}
	l.Clear()
	for i, s := range l.slots {
		if s.value != nil {
			t.Fatalf("Clear retained pointer at %d", i)
		}
	}
}
