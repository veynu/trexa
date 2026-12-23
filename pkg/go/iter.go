package trexa

import "iter"

// All returns an iterator over keys and values from front to back.
// The loop may stop early with break. During iteration, callers may read the
// list, call [FastList.Set] or [FastList.Reserve], and remove the current
// element. No other structural changes are supported.
func (l *FastList[T]) All() iter.Seq2[Key, T] {
	return func(yield func(Key, T) bool) {
		for i := l.head; i != 0; {
			s := &l.slots[i-1]
			key := Key{i, s.generation}
			i = s.next
			if !yield(key, s.value) {
				return
			}
		}
	}
}

// Backward returns an iterator over keys and values from back to front.
// The early exit and mutation rules of [FastList.All] apply.
func (l *FastList[T]) Backward() iter.Seq2[Key, T] {
	return func(yield func(Key, T) bool) {
		for i := l.tail; i != 0; {
			s := &l.slots[i-1]
			key := Key{i, s.generation}
			i = s.prev
			if !yield(key, s.value) {
				return
			}
		}
	}
}

// Keys returns an iterator over keys from front to back.
// The early exit and mutation rules of [FastList.All] apply.
func (l *FastList[T]) Keys() iter.Seq[Key] {
	return func(yield func(Key) bool) {
		for i := l.head; i != 0; {
			s := &l.slots[i-1]
			key := Key{i, s.generation}
			i = s.next
			if !yield(key) {
				return
			}
		}
	}
}

// Values returns an iterator over values from front to back.
// The early exit and mutation rules of [FastList.All] apply.
func (l *FastList[T]) Values() iter.Seq[T] {
	return func(yield func(T) bool) {
		for i := l.head; i != 0; {
			s := &l.slots[i-1]
			i = s.next
			if !yield(s.value) {
				return
			}
		}
	}
}

// Retain visits elements from front to back and removes each element for
// which keep returns false. The remaining elements keep their relative order.
// The callback may read the list and call [FastList.Set] or [FastList.Reserve],
// but must not make structural changes. If keep panics, the panic propagates
// and earlier removals remain in effect.
func (l *FastList[T]) Retain(keep func(Key, T) bool) {
	for key, value := range l.All() {
		if !keep(key, value) {
			l.Delete(key)
		}
	}
}
