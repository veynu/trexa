package trexa

type index uint32

// Key identifies an element in the [FastList] that issued it. The zero key
// is invalid. A key survives moves and changes to the value, and becomes stale
// when the element is removed. Use keys only with their issuing list. A key
// from another list can match an unrelated element without detection.
type Key struct {
	index      index
	generation uint32
}

// IsZero reports whether k is the zero key. Use [FastList.Has] to check
// whether a nonzero key still identifies an element.
func (k Key) IsZero() bool { return k == Key{} }

func (l *FastList[T]) key(i index) Key {
	if i == 0 {
		return Key{}
	}
	return Key{i, l.slots[i-1].generation}
}

// Has reports whether k identifies a live element in the list.
func (l *FastList[T]) Has(k Key) bool {
	i := k.index
	if i == 0 || i > index(len(l.slots)) {
		return false
	}
	s := &l.slots[i-1]
	return s.prev != i && s.generation == k.generation
}

// Get returns the value identified by k and true, or the zero value of T
// and false if k is invalid.
func (l *FastList[T]) Get(k Key) (T, bool) {
	if !l.Has(k) {
		var zero T
		return zero, false
	}
	return l.slots[k.index-1].value, true
}

// Set replaces the value identified by k without changing its key or position.
// It returns false and leaves the list unchanged if k is invalid.
func (l *FastList[T]) Set(k Key, value T) bool {
	if !l.Has(k) {
		return false
	}
	l.slots[k.index-1].value = value
	return true
}

// FrontKey returns the first element's key, or the zero [Key] if empty.
func (l *FastList[T]) FrontKey() Key { return l.key(l.head) }

// BackKey returns the last element's key, or the zero [Key] if empty.
func (l *FastList[T]) BackKey() Key { return l.key(l.tail) }

// Next returns the key following k, or the zero [Key] if k is invalid or last.
func (l *FastList[T]) Next(k Key) Key {
	if !l.Has(k) {
		return Key{}
	}
	return l.key(l.slots[k.index-1].next)
}

// Prev returns the key preceding k, or the zero [Key] if k is invalid or first.
func (l *FastList[T]) Prev(k Key) Key {
	if !l.Has(k) {
		return Key{}
	}
	return l.key(l.slots[k.index-1].prev)
}
