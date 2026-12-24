//! A doubly linked list with stable, reusable keys backed by a single [`Vec`].
//!
//! `FastList` stores every element in a slot of one contiguous vector and links
//! the slots together. Keys address slots by index and generation, so removing
//! an element or reordering the list never invalidates other keys. Removed
//! slots are recycled through an intrusive free list. Insertion takes amortized
//! O(1) time and removal takes O(1) time.
//!
//! # Complexity
//!
//! | Operation | Complexity |
//! | --- | --- |
//! | [`push_front`](FastList::push_front), [`push_back`](FastList::push_back) | O(1) amortized |
//! | [`pop_front`](FastList::pop_front), [`pop_back`](FastList::pop_back) | O(1) |
//! | [`insert_before`](FastList::insert_before), [`insert_after`](FastList::insert_after) | O(1) amortized |
//! | [`move_to_front`](FastList::move_to_front), [`move_to_back`](FastList::move_to_back) | O(1) |
//! | [`move_before`](FastList::move_before), [`move_after`](FastList::move_after) | O(1) |
//! | [`remove`](FastList::remove), [`delete`](FastList::delete), [`get`](FastList::get), [`get_mut`](FastList::get_mut) | O(1) |
//! | [`contains_key`](FastList::contains_key), [`next_key`](FastList::next_key), [`prev_key`](FastList::prev_key) | O(1) |
//! | [`front`](FastList::front), [`back`](FastList::back), [`front_key`](FastList::front_key), [`back_key`](FastList::back_key) | O(1) |
//! | indexing by key (`list[key]`) | O(1) |
//! | iterator steps | O(1) per step, O(n) total |
//! | [`clear`](FastList::clear), [`retain`](FastList::retain) | O(n) |
//! | [`reserve`](FastList::reserve) | O(1) plus vector reservation |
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
//! Each key pairs a zero-based slot index with the slot's generation. A fresh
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
//! forbids unsafe code. Allocation requests are limited to `u32::MAX` addressable
//! slots and `isize::MAX` bytes for the backing vector. Insertion panics if
//! no slot can be reused and adding a slot would exceed either limit.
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

mod iter;
mod key;
mod slot;

pub use iter::{IntoIter, Iter, Keys, Values};
pub use key::Key;

use alloc::vec::Vec;
use core::fmt;
use core::num::NonZeroU32;
use core::ops::{Index as IndexOp, IndexMut};
use key::{Index, Link};
use slot::{Slot, State};

const MAX_SLOTS: usize = if usize::BITS >= 32 {
    u32::MAX as usize
} else {
    usize::MAX
};

/// A doubly linked list with stable keys, amortized O(1) insertion, and O(1) removal.
///
/// See the [crate documentation](crate) for complexity and key semantics.
pub struct FastList<T> {
    slots: Vec<Slot<T>>,
    head: Link,
    tail: Link,
    retired: u32,
    free: Link,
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
            retired: 0,
        }
    }

    /// Creates an empty list with room for at least `capacity` elements.
    ///
    /// # Panics
    ///
    /// Panics if `capacity` exceeds `u32::MAX` slots or the backing vector
    /// would exceed `isize::MAX` bytes.
    #[track_caller]
    pub fn with_capacity(capacity: usize) -> Self {
        assert!(capacity <= MAX_SLOTS, "FastList capacity overflow");
        Self {
            slots: Vec::with_capacity(capacity),
            ..Self::new()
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
    /// positions are available, where `vacant` is the number of vacant slots.
    ///
    /// # Complexity
    ///
    /// O(1) plus the cost of the vector reservation.
    ///
    /// # Panics
    ///
    /// Panics if the request would require more than `u32::MAX` slots or
    /// more than `isize::MAX` bytes for the backing vector.
    #[track_caller]
    pub fn reserve(&mut self, additional: usize) {
        if additional == 0 {
            return;
        }

        let len = self.slots.len();
        let remaining_slots = MAX_SLOTS - len;
        let vacant = len - self.len() - self.retired as usize;
        let grow = additional.saturating_sub(vacant);
        assert!(grow <= remaining_slots, "FastList capacity overflow");
        self.slots.reserve(grow);
    }

    fn key_at(&self, index: Index) -> Key {
        Key {
            index,
            generation: self.slots[index.as_usize()].generation,
        }
    }

    fn state_for_key(&self, key: Key) -> Option<&State<T>> {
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
            State::Occupied { next, .. } => next.map(|next| self.key_at(next)),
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
            State::Occupied { prev, .. } => prev.map(|prev| self.key_at(prev)),
            _ => None,
        }
    }

    /// Returns a reference to the first element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn front(&self) -> Option<&T> {
        self.head.map(|index| self.slots[index.as_usize()].value())
    }

    /// Returns a mutable reference to the first element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn front_mut(&mut self) -> Option<&mut T> {
        self.head
            .map(|index| self.slots[index.as_usize()].value_mut())
    }

    /// Returns a reference to the last element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn back(&self) -> Option<&T> {
        self.tail.map(|index| self.slots[index.as_usize()].value())
    }

    /// Returns a mutable reference to the last element.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn back_mut(&mut self) -> Option<&mut T> {
        self.tail
            .map(|index| self.slots[index.as_usize()].value_mut())
    }

    /// Returns a reference to the element identified by `key`, or `None` if
    /// the key is stale or does not identify a live element of this list.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn get(&self, key: Key) -> Option<&T> {
        match self.state_for_key(key)? {
            State::Occupied { value, .. } => Some(value),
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
            State::Occupied { value, .. } if slot.generation == key.generation => Some(value),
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
    /// Panics if no reusable slot is available and adding a slot would exceed
    /// `u32::MAX` slots or `isize::MAX` bytes for the backing vector.
    #[track_caller]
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
    /// Panics if no reusable slot is available and adding a slot would exceed
    /// `u32::MAX` slots or `isize::MAX` bytes for the backing vector.
    #[track_caller]
    pub fn push_back(&mut self, value: T) -> Key {
        self.insert_between(self.tail, None, value)
    }

    /// Removes the first element and returns it.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn pop_front(&mut self) -> Option<T> {
        let (value, _, next) = self.take_at(self.head?);
        self.relink(None, next, None);
        Some(value)
    }

    /// Removes the last element and returns it.
    ///
    /// # Complexity
    ///
    /// O(1).
    pub fn pop_back(&mut self) -> Option<T> {
        let (value, prev, _) = self.take_at(self.tail?);
        self.relink(prev, None, None);
        Some(value)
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
    /// Panics if no reusable slot is available and adding a slot would exceed
    /// `u32::MAX` slots or `isize::MAX` bytes for the backing vector.
    #[track_caller]
    pub fn insert_before(&mut self, key: Key, value: T) -> Option<Key> {
        let prev = match self.state_for_key(key)? {
            State::Occupied { prev, .. } => *prev,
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
    /// Panics if no reusable slot is available and adding a slot would exceed
    /// `u32::MAX` slots or `isize::MAX` bytes for the backing vector.
    #[track_caller]
    pub fn insert_after(&mut self, key: Key, value: T) -> Option<Key> {
        let next = match self.state_for_key(key)? {
            State::Occupied { next, .. } => *next,
            _ => return None,
        };
        Some(self.insert_between(Some(key.index), next, value))
    }

    /// Moves `key` to the front in O(1) time, preserving all keys.
    ///
    /// Returns `false` for an invalid key and `true` even if already first.
    pub fn move_to_front(&mut self, key: Key) -> bool {
        self.move_between(key, None, self.head)
    }

    /// Moves `key` to the back in O(1) time, preserving all keys.
    ///
    /// Returns `false` for an invalid key and `true` even if already last.
    pub fn move_to_back(&mut self, key: Key) -> bool {
        self.move_between(key, self.tail, None)
    }

    /// Moves `key` immediately before `mark` in O(1) time, preserving all keys.
    ///
    /// Returns `false` without making changes if either key is invalid.
    /// Equal valid keys and elements already in position are successful no-ops.
    pub fn move_before(&mut self, key: Key, mark: Key) -> bool {
        let Some(State::Occupied { prev, .. }) = self.state_for_key(mark) else {
            return false;
        };
        self.move_between(key, *prev, Some(mark.index))
    }

    /// Moves `key` immediately after `mark` in O(1) time, preserving all keys.
    ///
    /// Returns `false` without making changes if either key is invalid.
    /// Equal valid keys and elements already in position are successful no-ops.
    pub fn move_after(&mut self, key: Key, mark: Key) -> bool {
        let Some(State::Occupied { next, .. }) = self.state_for_key(mark) else {
            return false;
        };
        self.move_between(key, Some(mark.index), *next)
    }

    // The destination links are adjacent before detaching the element.
    fn move_between(&mut self, key: Key, prev: Link, next: Link) -> bool {
        let Some(slot) = self.slots.get_mut(key.index.as_usize()) else {
            return false;
        };
        if slot.generation != key.generation {
            return false;
        }
        let State::Occupied {
            prev: old_prev,
            next: old_next,
            ..
        } = &mut slot.state
        else {
            return false;
        };
        // Detaching would invalidate the destination only in these no-op cases.
        let index = Some(key.index);
        if prev == index || next == index {
            return true;
        }
        let (left, right) = (*old_prev, *old_next);
        (*old_prev, *old_next) = (prev, next);
        self.relink(left, right, None);
        self.relink(prev, next, index);
        true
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
        match self.state_for_key(key)? {
            State::Occupied { .. } => Some(self.remove_at(key.index)),
            _ => None,
        }
    }

    /// Removes and drops the element identified by `key`, returning `true`.
    ///
    /// Returns `false` if `key` is stale or absent. Use [`remove`](Self::remove)
    /// to take ownership of the value. If its destructor panics, the key is
    /// already invalid and the remaining list is consistent.
    ///
    /// Keys from another list are not detected; see the [crate
    /// documentation](crate#keys-and-generations).
    ///
    /// # Complexity
    ///
    /// O(1), excluding the cost of dropping the value.
    pub fn delete(&mut self, key: Key) -> bool {
        let Some(State::Occupied { .. }) = self.state_for_key(key) else {
            return false;
        };
        let (value, prev, next) = self.take_at(key.index);
        self.relink(prev, next, None);
        drop(value);
        true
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
        if !core::mem::needs_drop::<T>() {
            while let Some(index) = self.head {
                let (_, _, next) = self.take_at(index);
                self.head = next;
            }
            self.tail = None;
            return;
        }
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
            let State::Occupied { value, next, .. } = &mut slot.state else {
                unreachable!("list links must point at occupied slots")
            };
            cursor = *next;
            if !keep(
                Key {
                    index,
                    generation: slot.generation,
                },
                value,
            ) {
                let (value, prev, next) = self.take_at(index);
                self.relink(prev, next, None);
                drop(value);
            }
        }
    }

    /// `prev` and `next` must be adjacent (or both `None` for an empty list).
    #[inline(always)]
    #[track_caller]
    fn insert_between(&mut self, prev: Link, next: Link, value: T) -> Key {
        let state = State::Occupied { value, prev, next };
        let (index, generation) = if let Some(index) = self.free {
            let slot = &mut self.slots[index.as_usize()];
            let State::Vacant { next: free_next } = slot.state else {
                unreachable!("free chain must only contain vacant slots");
            };
            self.free = free_next;
            slot.state = state;
            (index, slot.generation)
        } else {
            assert!(
                self.slots.len() < MAX_SLOTS,
                "FastList slot index exhausted (more than u32::MAX slots)"
            );
            let index = Index::new(self.slots.len() as u32)
                .expect("slot index below MAX_SLOTS must fit in Index");
            let generation = NonZeroU32::MIN;
            self.slots.push(Slot { generation, state });
            (index, generation)
        };
        self.relink(prev, next, Some(index));
        self.len += 1;

        Key { index, generation }
    }

    #[inline(always)]
    fn relink(&mut self, prev: Link, next: Link, replacement: Link) {
        if let Some(prev) = prev {
            let State::Occupied { next: link, .. } = &mut self.slots[prev.as_usize()].state else {
                unreachable!("list links must point at occupied slots");
            };
            *link = replacement.or(next);
        } else {
            self.head = replacement.or(next);
        }
        if let Some(next) = next {
            let State::Occupied { prev: link, .. } = &mut self.slots[next.as_usize()].state else {
                unreachable!("list links must point at occupied slots");
            };
            *link = replacement.or(prev);
        } else {
            self.tail = replacement.or(prev);
        }
    }

    fn remove_at(&mut self, index: Index) -> T {
        let (value, prev, next) = self.take_at(index);
        self.relink(prev, next, None);
        value
    }

    #[inline]
    fn take_at(&mut self, index: Index) -> (T, Link, Link) {
        let state = {
            let slot = &mut self.slots[index.as_usize()];
            let final_state = match slot.generation.checked_add(1) {
                Some(generation) => {
                    slot.generation = generation;
                    State::Vacant {
                        next: self.free.replace(index),
                    }
                }
                None => {
                    self.retired += 1;
                    State::Retired
                }
            };
            core::mem::replace(&mut slot.state, final_state)
        };
        let State::Occupied { value, prev, next } = state else {
            unreachable!("take_at requires an occupied slot");
        };
        self.len -= 1;
        (value, prev, next)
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
        let iter = iter.into_iter();
        let lower = iter.size_hint().0;
        let limit = MAX_SLOTS.min(isize::MAX as usize / size_of::<Slot<T>>());
        if lower <= limit - self.len() - self.retired as usize {
            self.reserve(lower);
        }
        for value in iter {
            self.push_back(value);
        }
    }
}

impl<T> FromIterator<T> for FastList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut list = Self::with_capacity(iter.size_hint().0);
        for value in iter {
            list.push_back(value);
        }
        list
    }
}

impl<T: fmt::Debug> fmt::Debug for FastList<T> {
    /// Formats the values in list order, like a slice.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values()).finish()
    }
}

#[cfg(test)]
mod tests;
