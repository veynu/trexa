// Package trexa provides a generic ordered list with stable keys and constant-time lookup.
package trexa

import (
	"math"
	"slices"
)

type slot[T any] struct {
	value      T
	prev, next index
	generation uint32
}

// FastList is a doubly linked list backed by a slice of slots. Its zero value
// is an empty list ready for use. A FastList must not be copied after first use.
// Synchronize concurrent access whenever any goroutine writes to the list.
//
// Lookup, removal of one element, and moves take constant time. Inserting one
// element takes amortized constant time. Growing the backing slice copies the
// initialized slots. Insertion panics if no slot can be allocated or reused.
// When an element at the maximum generation is removed, its slot is permanently
// retired so that a stale [Key] cannot become valid again.
type FastList[T any] struct {
	slots            []slot[T]
	head, tail, free index
	length, retired  uint32
}

// New returns an empty [FastList] with space for capacity elements.
// It panics if capacity is negative or exceeds the uint32 slot limit.
func New[T any](capacity int) *FastList[T] {
	l := new(FastList[T])
	l.Reserve(capacity)
	return l
}

// Len returns the number of elements in the list.
func (l *FastList[T]) Len() int { return int(l.length) }

// Cap returns the capacity of the backing slice in slots, including retired slots.
func (l *FastList[T]) Cap() int { return cap(l.slots) }

func (l *FastList[T]) needed(additional int) int {
	used := int(l.length) + int(l.retired)
	if additional < 0 || additional > math.MaxInt-used || uint64(additional) > math.MaxUint32-uint64(used) {
		panic("trexa: capacity out of range")
	}
	return used + additional
}

// Reserve ensures space for additional insertions without growing the backing
// slice. It counts reusable slots and excludes retired ones. It panics if
// additional is negative or if the sum of additional, the list length, and
// the retired slot count exceeds the maximum int or uint32 value.
func (l *FastList[T]) Reserve(additional int) {
	needed := l.needed(additional)
	if needed <= cap(l.slots) {
		return
	}
	slots := make([]slot[T], len(l.slots), needed)
	copy(slots, l.slots)
	l.slots = slots
}

// Clear removes all elements in front-to-back order, invalidates their keys,
// and clears references held by their slots. It retains the backing storage
// and takes time proportional to the number of elements.
func (l *FastList[T]) Clear() {
	for i := l.head; i != 0; {
		next := l.slots[i-1].next
		l.recycle(i)
		i = next
	}
	l.head, l.tail = 0, 0
}

func (l *FastList[T]) insert(prev, next index, value T) Key {
	i := l.free
	if i == 0 {
		if uint64(len(l.slots)) == math.MaxUint32 {
			panic("trexa: list full")
		}
		l.slots = append(l.slots, slot[T]{generation: 1})
		i = index(len(l.slots))
	} else {
		l.free = l.slots[i-1].next
	}
	l.slots[i-1].value = value
	l.link(i, prev, next)
	l.length++
	return l.key(i)
}

// PushFront inserts value at the front and returns its key.
func (l *FastList[T]) PushFront(value T) Key { return l.insert(0, l.head, value) }

// PushBack inserts value at the back and returns its key.
func (l *FastList[T]) PushBack(value T) Key { return l.insert(l.tail, 0, value) }

// InsertBefore inserts value immediately before key and returns the new key.
// If key is invalid, it returns the zero [Key] without changing the list.
func (l *FastList[T]) InsertBefore(key Key, value T) Key {
	if !l.Has(key) {
		return Key{}
	}
	return l.insert(l.slots[key.index-1].prev, key.index, value)
}

// InsertAfter inserts value immediately after key and returns the new key.
// If key is invalid, it returns the zero [Key] without changing the list.
func (l *FastList[T]) InsertAfter(key Key, value T) Key {
	if !l.Has(key) {
		return Key{}
	}
	return l.insert(key.index, l.slots[key.index-1].next, value)
}

// Append adds values to the back in argument order.
func (l *FastList[T]) Append(values ...T) {
	if needed := l.needed(len(values)); needed > cap(l.slots) {
		l.slots = slices.Grow(l.slots, needed-len(l.slots))
	}
	for _, v := range values {
		l.PushBack(v)
	}
}

func (l *FastList[T]) remove(i index) {
	l.unlink(&l.slots[i-1])
	l.recycle(i)
}

func (l *FastList[T]) recycle(i index) {
	s := &l.slots[i-1]
	var zero T
	s.value = zero
	s.prev = i
	l.length--
	if s.generation == math.MaxUint32 {
		l.retired++
		s.next = 0
		return
	}
	s.generation++
	s.next = l.free
	l.free = i
}

// Delete removes the element identified by key and reports whether it existed.
// It avoids copying the removed value for return. Use [FastList.Remove] to retrieve it.
func (l *FastList[T]) Delete(key Key) bool {
	if !l.Has(key) {
		return false
	}
	l.remove(key.index)
	return true
}

// Remove removes and returns the value identified by key.
// If key is invalid, it returns the zero value of T and false.
func (l *FastList[T]) Remove(key Key) (T, bool) {
	v, ok := l.Get(key)
	if ok {
		l.remove(key.index)
	}
	return v, ok
}

func (l *FastList[T]) at(i index) (T, bool) {
	if i == 0 {
		var zero T
		return zero, false
	}
	return l.slots[i-1].value, true
}

func (l *FastList[T]) pop(i index) (T, bool) {
	v, ok := l.at(i)
	if ok {
		l.remove(i)
	}
	return v, ok
}

// Front returns the first value and true, or the zero value of T and false if empty.
func (l *FastList[T]) Front() (T, bool) { return l.at(l.head) }

// Back returns the last value and true, or the zero value of T and false if empty.
func (l *FastList[T]) Back() (T, bool) { return l.at(l.tail) }

// PopFront removes and returns the first value and true.
// If the list is empty, it returns the zero value of T and false.
func (l *FastList[T]) PopFront() (T, bool) { return l.pop(l.head) }

// PopBack removes and returns the last value and true.
// If the list is empty, it returns the zero value of T and false.
func (l *FastList[T]) PopBack() (T, bool) { return l.pop(l.tail) }
