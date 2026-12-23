use core::num::NonZeroU32;

/// A stable handle to an element in its originating [`FastList`](crate::FastList).
///
/// A key pairs a logical zero-based slot index with a generation. The index
/// is encoded as the slot number plus one, as shown in debug output.
/// Removing the element permanently invalidates the key in that list, even
/// if the slot is reused. Keys carry no list identity, so a key from another
/// list can match an unrelated element with the same index and generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub(crate) index: Index,
    pub(crate) generation: NonZeroU32,
}

const _: () = {
    use core::mem::size_of;

    assert!(size_of::<Key>() == 8);
    assert!(size_of::<Option<Key>>() == 8);
};

pub(crate) type Link = Option<Index>;

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Index(NonZeroU32);

impl Index {
    #[inline]
    pub(crate) fn new(index: u32) -> Option<Self> {
        NonZeroU32::MIN.checked_add(index).map(Self)
    }

    #[inline]
    pub(crate) fn get(self) -> u32 {
        self.0.get() - 1
    }

    #[inline]
    pub(crate) fn as_usize(self) -> usize {
        usize::try_from(self.get()).expect("slot index fits in usize")
    }
}

const _: () = {
    use core::mem::size_of;

    assert!(size_of::<Index>() == 4);
    assert!(size_of::<Option<Index>>() == 4);
};
