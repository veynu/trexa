use crate::{FastList, Key, Slot, State, key::Link};
use alloc::vec::Vec;
use core::iter::FusedIterator;

impl<T> FastList<T> {
    /// Iterates over key/value pairs from front to back.
    ///
    /// # Example
    ///
    /// ```
    /// let mut list = trexa::FastList::new();
    /// let a = list.push_back(1);
    /// let b = list.push_back(2);
    /// let pairs: Vec<_> = list.iter().map(|(k, v)| (k == a, *v)).collect();
    /// assert_eq!(pairs, [(true, 1), (false, 2)]);
    /// assert_eq!(list.front_key(), Some(a));
    /// assert_eq!(list.back_key(), Some(b));
    /// ```
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            list: self,
            front: self.head,
            back: self.tail,
            remaining: self.len(),
        }
    }

    /// Iterates over keys in list order.
    ///
    /// # Example
    ///
    /// ```
    /// let mut list = trexa::FastList::new();
    /// let a = list.push_back("a");
    /// let b = list.push_back("b");
    /// let keys: Vec<_> = list.keys().collect();
    /// assert_eq!(keys, [a, b]);
    /// ```
    pub fn keys(&self) -> Keys<'_, T> {
        Keys { iter: self.iter() }
    }

    /// Iterates over values in list order.
    ///
    /// # Example
    ///
    /// ```
    /// let mut list = trexa::FastList::new();
    /// list.push_back(1);
    /// list.push_back(2);
    /// let values: Vec<_> = list.values().collect();
    /// assert_eq!(values, [&1, &2]);
    /// ```
    pub fn values(&self) -> Values<'_, T> {
        Values { iter: self.iter() }
    }
}

impl<T> IntoIterator for FastList<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    /// Consumes the list, yielding values from front to back.
    ///
    /// # Example
    ///
    /// ```
    /// let mut list = trexa::FastList::new();
    /// list.push_back(1);
    /// list.push_back(2);
    /// let values: Vec<_> = list.into_iter().collect();
    /// assert_eq!(values, [1, 2]);
    /// ```
    fn into_iter(self) -> IntoIter<T> {
        IntoIter {
            slots: self.slots,
            front: self.head,
            back: self.tail,
            remaining: self.len,
        }
    }
}

impl<'a, T> IntoIterator for &'a FastList<T> {
    type Item = (Key, &'a T);
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

/// Immutable iterator over a [`FastList`], yielding borrowed key/value pairs.
///
/// Created by [`FastList::iter`].
pub struct Iter<'a, T> {
    list: &'a FastList<T>,
    front: Link,
    back: Link,
    remaining: usize,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = (Key, &'a T);

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let index = self.front?;
        let slot = &self.list.slots[index.as_usize()];
        let (value, next) = match &slot.state {
            State::Occupied { value, next, .. } => (value, *next),
            _ => unreachable!("list links must point at occupied slots"),
        };
        self.front = next;
        self.remaining -= 1;
        Some((
            Key {
                index,
                generation: slot.generation,
            },
            value,
        ))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
    fn count(self) -> usize {
        self.len()
    }
    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let index = self.back?;
        let slot = &self.list.slots[index.as_usize()];
        let (value, prev) = match &slot.state {
            State::Occupied { value, prev, .. } => (value, *prev),
            _ => unreachable!("list links must point at occupied slots"),
        };
        self.back = prev;
        self.remaining -= 1;
        Some((
            Key {
                index,
                generation: slot.generation,
            },
            value,
        ))
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<T> FusedIterator for Iter<'_, T> {}

/// Iterator over the keys of a [`FastList`] in list order.
///
/// Created by [`FastList::keys`].
pub struct Keys<'a, T> {
    iter: Iter<'a, T>,
}

impl<T> Iterator for Keys<'_, T> {
    type Item = Key;

    fn next(&mut self) -> Option<Key> {
        self.iter.next().map(|(key, _)| key)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn count(self) -> usize {
        self.len()
    }
    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }
}

impl<T> DoubleEndedIterator for Keys<'_, T> {
    fn next_back(&mut self) -> Option<Key> {
        self.iter.next_back().map(|(key, _)| key)
    }
}

impl<T> ExactSizeIterator for Keys<'_, T> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<T> FusedIterator for Keys<'_, T> {}

/// Iterator over the values of a [`FastList`] in list order.
///
/// Created by [`FastList::values`].
pub struct Values<'a, T> {
    iter: Iter<'a, T>,
}

impl<'a, T> Iterator for Values<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        self.iter.next().map(|(_, value)| value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
    fn count(self) -> usize {
        self.len()
    }
    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }
}

impl<'a, T> DoubleEndedIterator for Values<'a, T> {
    fn next_back(&mut self) -> Option<&'a T> {
        self.iter.next_back().map(|(_, value)| value)
    }
}

impl<T> ExactSizeIterator for Values<'_, T> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<T> FusedIterator for Values<'_, T> {}

/// Owning iterator over a [`FastList`], yielding values from front to back.
///
/// Created by [`FastList::into_iter`]. Dropping the iterator drops the remaining elements.
pub struct IntoIter<T> {
    slots: Vec<Slot<T>>,
    front: Link,
    back: Link,
    remaining: usize,
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        if self.remaining == 0 {
            return None;
        }
        let index = self.front?;
        let slot = &mut self.slots[index.as_usize()];
        let State::Occupied { value, next, .. } =
            core::mem::replace(&mut slot.state, State::Retired)
        else {
            unreachable!("list links must point at occupied slots")
        };
        self.front = next;
        self.remaining -= 1;
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> {
        if self.remaining == 0 {
            return None;
        }
        let index = self.back?;
        let slot = &mut self.slots[index.as_usize()];
        let State::Occupied { value, prev, .. } =
            core::mem::replace(&mut slot.state, State::Retired)
        else {
            unreachable!("list links must point at occupied slots")
        };
        self.back = prev;
        self.remaining -= 1;
        Some(value)
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<T> FusedIterator for IntoIter<T> {}
