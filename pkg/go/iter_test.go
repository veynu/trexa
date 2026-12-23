package trexa

import "testing"

func TestIteratorEarlyStop(t *testing.T) {
	var l FastList[int]
	l.Append(1, 2, 3)
	for k, v := range l.All() {
		if k != l.FrontKey() || v != 1 {
			t.Fatal("wrong first pair")
		}
		break
	}
	for k, v := range l.Backward() {
		if k != l.BackKey() || v != 3 {
			t.Fatal("wrong last pair")
		}
		break
	}
	for k := range l.Keys() {
		if k != l.FrontKey() {
			t.Fatal("wrong first key")
		}
		break
	}
	for v := range l.Values() {
		if v != 1 {
			t.Fatal("wrong first value")
		}
		break
	}
	checkValues(t, &l, 1, 2, 3)
}

func TestIteratorDeleteCurrent(t *testing.T) {
	for _, name := range []string{"All", "Backward", "Keys", "Values"} {
		t.Run(name, func(t *testing.T) {
			l := New[int](4)
			l.Append(1, 2, 3, 4)
			count := 0
			visit := func(k Key, v int) {
				count++
				want := count
				if name == "Backward" {
					want = 5 - count
				}
				if v != want || !l.Delete(k) {
					t.Fatalf("visit %d: key %v, value %d, want %d", count, k, v, want)
				}
				l.Reserve(l.Cap() + 1)
			}
			switch name {
			case "All":
				for k, v := range l.All() {
					visit(k, v)
				}
			case "Backward":
				for k, v := range l.Backward() {
					visit(k, v)
				}
			case "Keys":
				for k := range l.Keys() {
					v, _ := l.Get(k)
					visit(k, v)
				}
			case "Values":
				for v := range l.Values() {
					visit(l.FrontKey(), v)
				}
			}
			if count != 4 || l.Len() != 0 {
				t.Fatalf("visited %d, remaining %d", count, l.Len())
			}
		})
	}
}

func TestRetainSet(t *testing.T) {
	var l FastList[int]
	l.Append(1, 2, 3, 4)
	l.Retain(func(k Key, v int) bool {
		l.Reserve(l.Cap() + 1)
		if !l.Set(k, v*10) {
			t.Fatalf("Set rejected %v", k)
		}
		return v%2 == 0
	})
	checkValues(t, &l, 20, 40)
}

func TestRetainPanic(t *testing.T) {
	var l FastList[int]
	l.Append(1, 2, 3, 4)
	func() {
		defer func() {
			if got := recover(); got != "stop" {
				t.Fatalf("recovered %v, want stop", got)
			}
		}()
		l.Retain(func(_ Key, v int) bool {
			if v == 3 {
				panic("stop")
			}
			return v != 1
		})
	}()
	checkValues(t, &l, 2, 3, 4)
	l.PushFront(1)
	checkValues(t, &l, 1, 2, 3, 4)
}
