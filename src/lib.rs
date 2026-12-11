//! A doubly linked list with stable, reusable keys backed by a single [`Vec`].
//!
//! `FastList` stores every element in a slot of one contiguous vector and links
//! the slots together. Keys address slots by index and generation, so removing
//! an element or reordering the list never invalidates other keys. Removed
//! slots are recycled through an intrusive free list, which makes insertion and
//! removal O(1) once the backing vector has enough capacity and a slot is
//! reusable.
//!
//! # Complexity
//!
//! | Operation | Complexity |
//! | --- | --- |
//! | [`push_front`](FastList::push_front), [`push_back`](FastList::push_back) | O(1) amortized |
//! | [`pop_front`](FastList::pop_front), [`pop_back`](FastList::pop_back) | O(1) |
//! | [`insert_before`](FastList::insert_before), [`insert_after`](FastList::insert_after) | O(1) amortized |
//! | [`remove`](FastList::remove), [`get`](FastList::get), [`get_mut`](FastList::get_mut) | O(1) |
//! | [`contains_key`](FastList::contains_key), [`next_key`](FastList::next_key), [`prev_key`](FastList::prev_key) | O(1) |
//! | [`front`](FastList::front), [`back`](FastList::back), [`front_key`](FastList::front_key), [`back_key`](FastList::back_key) | O(1) |
//! | indexing by key (`list[key]`) | O(1) |
//! | iterator steps | O(1) per step, O(n) total |
//! | [`clear`](FastList::clear), [`retain`](FastList::retain) | O(n) |
//! | [`reserve`](FastList::reserve) | O(min(additional, vacant)) plus vector reservation |
//! | dropping the list or an owning iterator | O(historical initialized slots) worst case |
//!
//! Consuming iteration itself takes O(n) steps. The remaining values live in
//! the backing vector, so dropping a partially consumed [`IntoIter`] (or the
//! list) may visit every slot ever initialized, including vacant and retired
//! ones, which is O(historical initialized slots) worst case when `T` needs
//! dropping. A no-op drop is possible when `T` is trivially droppable because
//! the values then require no per-element work.
//!
//! # Keys and generations
//!
//! Each key stores a zero-based slot index and the slot's generation. A fresh
//! slot starts at generation `1`; removing an element advances it, so a stale
//! key never observes a newer element that reuses the slot. A slot is retired
//! (never reused again) only when an element whose generation is already
//! `u32::MAX` is removed; the generation never wraps.
//!
//! Keys are not tagged with their owning list. Passing a key from a different
//! list is not detected: if the index/generation pair happens to be live in the
//! receiving list, the operation silently accesses that list's element. Only
//! use keys with the `FastList` that produced them.
//!
//! # Feature and panic notes
//!
//! The crate is unconditionally `#![no_std]` and only requires `alloc`. It
//! forbids unsafe code. Constructors and [`reserve`](FastList::reserve) panic
//! on capacity overflow (more than `u32::MAX` slots), and insertion panics when
//! the slot index space is exhausted. See individual methods for details.
//!
//! # Example
//!
//! ```
//! use trexa::FastList;
//!
//! let mut list = FastList::new();
//! let a = list.push_back("a");
//! let b = list.push_back("b");
//! let c = list.insert_after(a, "c").unwrap();
//!
//! assert_eq!(list[a], "a");
//! assert_eq!(list.values().copied().collect::<Vec<_>>(), ["a", "c", "b"]);
//! assert_eq!(list.front_key(), Some(a));
//! assert_eq!(list.back_key(), Some(b));
//! assert_eq!(list.next_key(a), Some(c));
//!
//! assert_eq!(list.remove(a), Some("a"));
//! assert!(list.get(a).is_none());
//! assert_eq!(list.len(), 2);
//! ```
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod index;
use index::Index;
mod key;
pub use key::Key;

use alloc::vec::Vec;
use core::fmt;
use core::iter::FusedIterator;
use core::num::NonZeroU32;
use core::ops::{Index as IndexOp, IndexMut};

const MAX_SLOTS: usize = if usize::BITS >= 32 {
    u32::MAX as usize
} else {
    usize::MAX
};

enum SlotState<T> {
    Occupied {
        value: T,
        prev: Option<Index>,
        next: Option<Index>,
    },
    Vacant {
        next: Option<Index>,
    },
    Retired,
}

struct Slot<T> {
    generation: NonZeroU32,
    state: SlotState<T>,
}

/// A doubly linked list with stable keys and O(1) insertion and removal.
///
/// See the [crate documentation](crate) for complexity and key semantics.
pub struct FastList<T> {
    slots: Vec<Slot<T>>,
    free: Option<Index>,
    head: Option<Index>,
    tail: Option<Index>,
    len: usize,
}

impl<T> FastList<T> {
    /// Creates an empty list.
    ///
    /// # Example
    ///
    /// ```
    /// const EMPTY: trexa::FastList<u8> = trexa::FastList::new();
    /// assert!(EMPTY.is_empty());
    /// ```
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: None,
            head: None,
            tail: None,
            len: 0,
        }
    }

    /// Creates an empty list with room for at least `capacity` elements.
    ///
    /// # Panics
    ///
    /// Panics if `capacity` exceeds `u32::MAX`.
    pub fn with_capacity(capacity: usize) -> Self {
        assert!(capacity <= MAX_SLOTS, "FastList capacity overflow");
        Self {
            slots: Vec::with_capacity(capacity),
            free: None,
            head: None,
            tail: None,
            len: 0,
        }
    }

    /// Returns the number of elements in the list.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the list contains no elements.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the capacity of the backing slot vector.
    ///
    /// This includes vacant slots, which can be reused, as well as retired
    /// slots, which cannot. It is therefore an upper bound on the number of
    /// elements that fit without reallocating the slot vector.
    pub fn capacity(&self) -> usize {
        self.slots.capacity()
    }

    /// Reserves room for at least `additional` more elements.
    ///
    /// Capacity is counted as: unused space already allocated in the slot
    /// vector (limited by the `u32::MAX` slot index space), plus vacant slots
    /// reachable from the free list. Retired slots are never counted, because
    /// they can never store an element again. If those sources are not enough,
    /// the slot vector is grown so that `slots.len() + additional - vacant`
    /// positions are available, where `vacant` is the number of vacant slots
    /// consulted.
    ///
    /// # Complexity
    ///
    /// O(1) when the allocated vector already has enough unused capacity;
    /// otherwise O(min(additional, vacant slots)) to walk the free list, plus
    /// the cost of the vector reservation.
    ///
    /// # Panics
    ///
    /// Panics if the request would require more than `u32::MAX` slots.
    pub fn reserve(&mut self, additional: usize) {
        if additional == 0 {
            return;
        }

        let len = self.slots.len();
        let remaining_slots = MAX_SLOTS - len;
        let appendable = (self.slots.capacity() - len).min(remaining_slots);
        let needed = additional.saturating_sub(appendable);

        let mut vacant = 0usize;
        let mut cursor = self.free;
        while vacant < needed {
            let Some(index) = cursor else { break };
            vacant += 1;
            cursor = match &self.slots[index.as_usize()].state {
                SlotState::Vacant { next } => *next,
                SlotState::Occupied { .. } | SlotState::Retired => {
                    unreachable!("free chain must only contain vacant slots")
                }
            };
        }

        if vacant >= needed {
            return;
        }

        let grow = additional - vacant;
        assert!(grow <= remaining_slots, "FastList capacity overflow");
        self.slots.reserve(grow);
    }

    fn key_at(&self, index: Index) -> Key {
        Key {
            index,
            generation: self.slots[index.as_usize()].generation,
        }
    }

    fn state_for_key(&self, key: Key) -> Option<&SlotState<T>> {
        let position = usize::try_from(key.index.get()).ok()?;
        let slot = self.slots.get(position)?;
        (slot.generation == key.generation).then_some(&slot.state)
    }

    /// Returns the key of the first element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn front_key(&self) -> Option<Key> {
        self.head.map(|index| self.key_at(index))
    }

    /// Returns the key of the last element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn back_key(&self) -> Option<Key> {
        self.tail.map(|index| self.key_at(index))
    }

    /// Returns the key following `key`, or `None` if `key` is the last element
    /// or is not present in this list.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn next_key(&self, key: Key) -> Option<Key> {
        match self.state_for_key(key)? {
            SlotState::Occupied { next, .. } => next.map(|next| self.key_at(next)),
            _ => None,
        }
    }

    /// Returns the key preceding `key`, or `None` if `key` is the first
    /// element or is not present in this list.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn prev_key(&self, key: Key) -> Option<Key> {
        match self.state_for_key(key)? {
            SlotState::Occupied { prev, .. } => prev.map(|prev| self.key_at(prev)),
            _ => None,
        }
    }

    /// Returns a reference to the first element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn front(&self) -> Option<&T> {
        self.head
            .map(|index| match &self.slots[index.as_usize()].state {
                SlotState::Occupied { value, .. } => value,
                _ => unreachable!("list links must point at occupied slots"),
            })
    }

    /// Returns a mutable reference to the first element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn front_mut(&mut self) -> Option<&mut T> {
        self.head
            .map(|index| match &mut self.slots[index.as_usize()].state {
                SlotState::Occupied { value, .. } => value,
                _ => unreachable!("list links must point at occupied slots"),
            })
    }

    /// Returns a reference to the last element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn back(&self) -> Option<&T> {
        self.tail
            .map(|index| match &self.slots[index.as_usize()].state {
                SlotState::Occupied { value, .. } => value,
                _ => unreachable!("list links must point at occupied slots"),
            })
    }

    /// Returns a mutable reference to the last element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn back_mut(&mut self) -> Option<&mut T> {
        self.tail
            .map(|index| match &mut self.slots[index.as_usize()].state {
                SlotState::Occupied { value, .. } => value,
                _ => unreachable!("list links must point at occupied slots"),
            })
    }

    /// Returns a reference to the element identified by `key`, or `None` if
    /// the key is stale or does not identify a live element of this list.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn get(&self, key: Key) -> Option<&T> {
        match self.state_for_key(key)? {
            SlotState::Occupied { value, .. } => Some(value),
            _ => None,
        }
    }

    /// Returns a mutable reference to the element identified by `key`, or
    /// `None` if the key is stale or does not identify a live element of this
    /// list.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        let position = usize::try_from(key.index.get()).ok()?;
        let slot = self.slots.get_mut(position)?;
        match &mut slot.state {
            SlotState::Occupied { value, .. } if slot.generation == key.generation => Some(value),
            _ => None,
        }
    }

    /// Returns `true` if `key` identifies a live element of this list.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn contains_key(&self, key: Key) -> bool {
        self.get(key).is_some()
    }

    /// Inserts `value` at the front and returns its key.
    ///
    /// # Complexity
    ///
    /// O(1) amortized.
    ///
    /// # Panics
    ///
    /// Panics if the list already occupies `u32::MAX` slots.
    pub fn push_front(&mut self, value: T) -> Key {
        self.insert_between(None, self.head, value)
    }

    /// Inserts `value` at the back and returns its key.
    ///
    /// # Complexity
    ///
    /// O(1) amortized.
    ///
    /// # Panics
    ///
    /// Panics if the list already occupies `u32::MAX` slots.
    pub fn push_back(&mut self, value: T) -> Key {
        self.insert_between(self.tail, None, value)
    }

    /// Removes the first element and returns it.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn pop_front(&mut self) -> Option<T> {
        self.head.map(|index| self.remove_at(index))
    }

    /// Removes the last element and returns it.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn pop_back(&mut self) -> Option<T> {
        self.tail.map(|index| self.remove_at(index))
    }

    /// Inserts `value` immediately before `key`.
    ///
    /// Returns the new key, or `None` if `key` is stale or not present in this
    /// list, in which case `value` is dropped without being inserted.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1) amortized.
    ///
    /// # Panics
    ///
    /// Panics if the list already occupies `u32::MAX` slots.
    pub fn insert_before(&mut self, key: Key, value: T) -> Option<Key> {
        let prev = match self.state_for_key(key)? {
            SlotState::Occupied { prev, .. } => *prev,
            _ => return None,
        };
        Some(self.insert_between(prev, Some(key.index), value))
    }

    /// Inserts `value` immediately after `key`.
    ///
    /// Returns the new key, or `None` if `key` is stale or not present in this
    /// list, in which case `value` is dropped without being inserted.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1) amortized.
    ///
    /// # Panics
    ///
    /// Panics if the list already occupies `u32::MAX` slots.
    pub fn insert_after(&mut self, key: Key, value: T) -> Option<Key> {
        let next = match self.state_for_key(key)? {
            SlotState::Occupied { next, .. } => *next,
            _ => return None,
        };
        Some(self.insert_between(Some(key.index), next, value))
    }

    /// Removes and returns the element identified by `key`.
    ///
    /// Returns `None` if `key` is stale or not present in this list. The slot
    /// is recycled unless its generation is already `u32::MAX`, in which case
    /// it is retired and never reused.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn remove(&mut self, key: Key) -> Option<T> {
        self.get(key)?;
        Some(self.remove_at(key.index))
    }

    /// Removes all elements, dropping them in list order.
    ///
    /// Each value is unlinked before it is dropped, so the list remains
    /// consistent. If a destructor panics, the prefix up to and including the
    /// value whose destructor panicked has already been removed (its keys are
    /// stale), while the unvisited suffix is still linked, valid and usable.
    ///
    /// # Complexity
    ///
    /// O(n) time and O(1) auxiliary space.
    pub fn clear(&mut self) {
        while let Some(value) = self.pop_front() {
            drop(value);
        }
    }

    /// Keeps only the elements for which `keep` returns `true`, dropping the
    /// others in list order.
    ///
    /// `keep` receives the element's key and a mutable reference to its value,
    /// so retained values may be updated in place. Each removal is completed
    /// before its value is dropped, so a panicking destructor leaves the list
    /// consistent. If `keep` itself panics, elements not yet visited are left
    /// untouched.
    ///
    /// # Complexity
    ///
    /// O(n).
    pub fn retain<F>(&mut self, mut keep: F)
    where
        F: FnMut(Key, &mut T) -> bool,
    {
        let mut cursor = self.head;
        while let Some(index) = cursor {
            let slot = &mut self.slots[index.as_usize()];
            let generation = slot.generation;
            let (key, next, value) = match &mut slot.state {
                SlotState::Occupied { value, next, .. } => {
                    (Key { index, generation }, *next, value)
                }
                _ => unreachable!("list links must point at occupied slots"),
            };
            cursor = next;
            if !keep(key, value) {
                drop(self.remove_at(index));
            }
        }
    }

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
            remaining: self.len,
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

    /// `prev` and `next` must be adjacent (or both `None` for an empty list).
    fn insert_between(&mut self, prev: Option<Index>, next: Option<Index>, value: T) -> Key {
        let index = match self.free {
            Some(index) => {
                let state = core::mem::replace(
                    &mut self.slots[index.as_usize()].state,
                    SlotState::Occupied { value, prev, next },
                );
                self.free = match state {
                    SlotState::Vacant { next } => next,
                    SlotState::Occupied { .. } | SlotState::Retired => {
                        unreachable!("free chain must only contain vacant slots")
                    }
                };
                index
            }
            None => {
                assert!(
                    self.slots.len() < MAX_SLOTS,
                    "FastList slot index exhausted (more than u32::MAX slots)"
                );
                let position = u32::try_from(self.slots.len()).expect("slot position fits in u32");
                let index = Index::new(position).expect("slot position is representable");
                self.slots.push(Slot {
                    generation: NonZeroU32::MIN,
                    state: SlotState::Occupied { value, prev, next },
                });
                index
            }
        };

        self.relink_neighbors(prev, next, Some(index));
        self.len += 1;

        self.key_at(index)
    }

    fn relink_neighbors(
        &mut self,
        prev: Option<Index>,
        next: Option<Index>,
        replacement: Option<Index>,
    ) {
        match prev {
            Some(prev) => match &mut self.slots[prev.as_usize()].state {
                SlotState::Occupied {
                    next: prev_next, ..
                } => {
                    *prev_next = replacement.or(next);
                }
                _ => unreachable!("list links must point at occupied slots"),
            },
            None => self.head = replacement.or(next),
        }
        match next {
            Some(next) => match &mut self.slots[next.as_usize()].state {
                SlotState::Occupied {
                    prev: next_prev, ..
                } => {
                    *next_prev = replacement.or(prev);
                }
                _ => unreachable!("list links must point at occupied slots"),
            },
            None => self.tail = replacement.or(prev),
        }
    }

    fn remove_at(&mut self, index: Index) -> T {
        let state = {
            let slot = &mut self.slots[index.as_usize()];
            let final_state = match slot.generation.checked_add(1) {
                Some(generation) => {
                    slot.generation = generation;
                    SlotState::Vacant {
                        next: self.free.replace(index),
                    }
                }
                None => SlotState::Retired,
            };
            core::mem::replace(&mut slot.state, final_state)
        };
        let SlotState::Occupied { value, prev, next } = state else {
            unreachable!("remove_at requires an occupied slot");
        };
        self.relink_neighbors(prev, next, None);
        self.len -= 1;
        value
    }
}

impl<T> Default for FastList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> IndexOp<Key> for FastList<T> {
    type Output = T;

    /// Returns the element identified by `key`.
    ///
    /// # Panics
    ///
    /// Panics if `key` is stale or does not identify a live element of this
    /// list.
    ///
    /// # Complexity
    ///
    /// O(1).
    fn index(&self, key: Key) -> &T {
        self.get(key)
            .expect("FastList key does not identify a live element")
    }
}

impl<T> IndexMut<Key> for FastList<T> {
    /// Returns the element identified by `key`.
    ///
    /// # Panics
    ///
    /// Panics if `key` is stale or does not identify a live element of this
    /// list.
    ///
    /// # Complexity
    ///
    /// O(1).
    fn index_mut(&mut self, key: Key) -> &mut T {
        self.get_mut(key)
            .expect("FastList key does not identify a live element")
    }
}

impl<T> Extend<T> for FastList<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            self.push_back(value);
        }
    }
}

impl<T> FromIterator<T> for FastList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut list = Self::with_capacity(iter.size_hint().0);
        list.extend(iter);
        list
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
        IntoIter { list: self }
    }
}

impl<'a, T> IntoIterator for &'a FastList<T> {
    type Item = (Key, &'a T);
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

impl<T: fmt::Debug> fmt::Debug for FastList<T> {
    /// Formats the values in list order, like a slice.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values()).finish()
    }
}

/// Immutable iterator over a [`FastList`], yielding borrowed key/value pairs.
///
/// Created by [`FastList::iter`].
pub struct Iter<'a, T> {
    list: &'a FastList<T>,
    front: Option<Index>,
    back: Option<Index>,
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
            SlotState::Occupied { value, next, .. } => (value, *next),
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
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let index = self.back?;
        let slot = &self.list.slots[index.as_usize()];
        let (value, prev) = match &slot.state {
            SlotState::Occupied { value, prev, .. } => (value, *prev),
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
/// Created by [`FastList::into_iter`]. It pops from the front of the list, so
/// dropping the iterator drops the remaining elements.
pub struct IntoIter<T> {
    list: FastList<T>,
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.list.pop_front()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.list.len, Some(self.list.len))
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> {
        self.list.pop_back()
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {
    fn len(&self) -> usize {
        self.list.len
    }
}

impl<T> FusedIterator for IntoIter<T> {}
