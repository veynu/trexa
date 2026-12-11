use crate::index::Index;
use core::num::NonZeroU32;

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
