package trexa

import (
	"math/rand"
	"slices"
	"testing"
)

func TestMoves(t *testing.T) {
	var l FastList[int]
	a := l.PushBack(1)
	b := l.PushBack(2)
	c := l.PushBack(3)
	if !l.MoveBefore(b, b) || !l.MoveAfter(b, b) || !l.MoveBefore(a, b) || !l.MoveAfter(c, b) || !l.MoveToFront(a) || !l.MoveToBack(c) {
		t.Fatal("valid no-op rejected")
	}
	checkValues(t, &l, 1, 2, 3)
	if !l.MoveBefore(c, a) {
		t.Fatal("MoveBefore failed")
	}
	checkValues(t, &l, 3, 1, 2)
	if !l.MoveAfter(c, b) {
		t.Fatal("MoveAfter failed")
	}
	checkValues(t, &l, 1, 2, 3)
	if !l.MoveToBack(a) {
		t.Fatal("MoveToBack failed")
	}
	checkValues(t, &l, 2, 3, 1)
	if !l.MoveToFront(a) {
		t.Fatal("MoveToFront failed")
	}
	checkValues(t, &l, 1, 2, 3)
}

func TestRandomizedModel(t *testing.T) {
	type entry struct {
		key   Key
		value int
	}
	r := rand.New(rand.NewSource(42))
	var l FastList[int]
	var model []entry
	for step := 1; step <= 10000; step++ {
		n := len(model)
		op := r.Intn(10)
		if n == 0 {
			op = 0
		}
		if n >= 64 {
			op = 3
		}
		i := r.Intn(max(n, 1))
		var k Key
		if n > 0 {
			k = model[i].key
		}
		switch op {
		case 0, 1, 2:
			var added Key
			switch op {
			case 0:
				i = n
				added = l.PushBack(step)
			case 1:
				added = l.InsertBefore(k, step)
			case 2:
				i++
				added = l.InsertAfter(k, step)
			}
			model = slices.Insert(model, i, entry{added, step})
		case 3, 4, 5:
			if v, ok := l.Remove(k); !ok || v != model[i].value || l.Has(k) {
				t.Fatalf("step %d: Remove(%v) = (%d,%t)", step, k, v, ok)
			}
			model = slices.Delete(model, i, i+1)
		default:
			j := r.Intn(n)
			mark := model[j].key
			var ok bool
			switch op {
			case 6:
				ok = l.MoveBefore(k, mark)
				if i < j {
					j--
				}
			case 7:
				ok = l.MoveAfter(k, mark)
				if i > j {
					j++
				}
			case 8:
				ok = l.MoveToFront(k)
				j = 0
			case 9:
				ok = l.MoveToBack(k)
				j = n - 1
			}
			if !ok {
				t.Fatalf("step %d: move %d rejected", step, op)
			}
			moving := model[i]
			model = slices.Delete(model, i, i+1)
			model = slices.Insert(model, j, moving)
		}
		p := 0
		for h, v := range l.All() {
			if p >= len(model) || model[p] != (entry{h, v}) || !l.Has(h) {
				t.Fatalf("step %d op %d: unexpected entry %v=%d at %d, want %v", step, op, h, v, p, model)
			}
			p++
		}
		if p != len(model) || l.Len() != p {
			t.Fatalf("step %d: visited %d, Len %d, want %d", step, p, l.Len(), len(model))
		}
		for h, v := range l.Backward() {
			p--
			if p < 0 || model[p] != (entry{h, v}) {
				t.Fatalf("step %d: unexpected reverse entry %v=%d at %d", step, h, v, p)
			}
		}
		if p != 0 {
			t.Fatalf("step %d: backward missed %d entries", step, p)
		}
	}
}
