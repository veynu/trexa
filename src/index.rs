use core::num::NonZeroU32;

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Index(NonZeroU32);

impl Index {
    #[inline]
    pub fn new(index: u32) -> Option<Self> {
        NonZeroU32::MIN.checked_add(index).map(Self)
    }

    #[inline]
    pub fn get(self) -> u32 {
        self.0.get() - 1
    }

    #[inline]
    pub fn as_usize(self) -> usize {
        usize::try_from(self.get()).expect("slot index fits in usize")
    }
}

const _: () = {
    use core::mem::size_of;

    assert!(size_of::<Index>() == 4);
    assert!(size_of::<Option<Index>>() == 4);
};
