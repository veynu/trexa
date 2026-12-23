use crate::key::Link;
use core::num::NonZeroU32;

pub(crate) enum State<T> {
    Occupied { value: T, prev: Link, next: Link },
    Vacant { next: Link },
    Retired,
}

pub(crate) struct Slot<T> {
    pub(crate) generation: NonZeroU32,
    pub(crate) state: State<T>,
}

impl<T> Slot<T> {
    pub(crate) fn value(&self) -> &T {
        let State::Occupied { value, .. } = &self.state else {
            unreachable!("list links must point at occupied slots");
        };
        value
    }

    pub(crate) fn value_mut(&mut self) -> &mut T {
        let State::Occupied { value, .. } = &mut self.state else {
            unreachable!("list links must point at occupied slots");
        };
        value
    }
}
