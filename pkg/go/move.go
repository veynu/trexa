package trexa

func (l *FastList[T]) link(i, prev, next index) {
	s := &l.slots[i-1]
	s.prev, s.next = prev, next
	if prev == 0 {
		l.head = i
	} else {
		l.slots[prev-1].next = i
	}
	if next == 0 {
		l.tail = i
	} else {
		l.slots[next-1].prev = i
	}
}

func (l *FastList[T]) unlink(s *slot[T]) {
	prev, next := s.prev, s.next
	if prev == 0 {
		l.head = next
	} else {
		l.slots[prev-1].next = next
	}
	if next == 0 {
		l.tail = prev
	} else {
		l.slots[next-1].prev = prev
	}
}

// MoveToFront moves key to the front. It returns false if key is invalid
// and true even if key is already first.
func (l *FastList[T]) MoveToFront(key Key) bool {
	if !l.Has(key) {
		return false
	}
	if i := key.index; i != l.head {
		l.unlink(&l.slots[i-1])
		l.link(i, 0, l.head)
	}
	return true
}

// MoveToBack moves key to the back. It returns false if key is invalid
// and true even if key is already last.
func (l *FastList[T]) MoveToBack(key Key) bool {
	if !l.Has(key) {
		return false
	}
	if i := key.index; i != l.tail {
		l.unlink(&l.slots[i-1])
		l.link(i, l.tail, 0)
	}
	return true
}

// MoveBefore moves key immediately before mark. It returns false if either
// key is invalid. For valid keys it returns true, leaving the list unchanged
// if key equals mark or already immediately precedes it.
func (l *FastList[T]) MoveBefore(key, mark Key) bool {
	if !l.Has(key) || !l.Has(mark) {
		return false
	}
	i, m := key.index, mark.index
	prev := l.slots[m-1].prev
	if i != m && i != prev {
		l.unlink(&l.slots[i-1])
		l.link(i, prev, m)
	}
	return true
}

// MoveAfter moves key immediately after mark. It returns false if either
// key is invalid. For valid keys it returns true, leaving the list unchanged
// if key equals mark or already immediately follows it.
func (l *FastList[T]) MoveAfter(key, mark Key) bool {
	if !l.Has(key) || !l.Has(mark) {
		return false
	}
	i, m := key.index, mark.index
	next := l.slots[m-1].next
	if i != m && i != next {
		l.unlink(&l.slots[i-1])
		l.link(i, m, next)
	}
	return true
}
