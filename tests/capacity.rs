use std::panic::{AssertUnwindSafe, catch_unwind};
use trexa::{FastList, Key};

#[test]
fn reserve_covers_zero_appendable_vacant_and_combined_room_without_growth() {
    for &(capacity, pushes, removed, additional) in
        &[(2, 2, 0, 0), (8, 0, 0, 5), (4, 4, 3, 3), (6, 4, 2, 4)]
    {
        let case = (capacity, pushes, removed, additional);
        let mut list = FastList::with_capacity(capacity);
        let allocated = list.capacity();
        let keys: Vec<Key> = (0..pushes).map(|value| list.push_back(value)).collect();
        let expected_keys: Vec<Key> = keys.iter().skip(removed).copied().collect();
        for key in &keys[..removed] {
            assert!(list.remove(*key).is_some());
        }

        list.reserve(additional);
        assert_eq!(list.capacity(), allocated, "{case:?}");
        assert_eq!(list.keys().collect::<Vec<_>>(), expected_keys, "{case:?}");

        for value in 0..additional {
            list.push_back(pushes + value);
        }
        assert_eq!(list.capacity(), allocated, "{case:?}");
        assert_eq!(list.len(), pushes - removed + additional, "{case:?}");
        assert_eq!(
            list.values().copied().collect::<Vec<_>>(),
            (removed..pushes + additional).collect::<Vec<_>>(),
            "{case:?}"
        );
    }
}

#[test]
fn insufficient_reserve_expands_once_and_later_inserts_do_not_grow() {
    let mut list = FastList::with_capacity(2);
    let a = list.push_back(0);
    let b = list.push_back(1);
    assert_eq!(list.remove(a), Some(0));
    assert_eq!(list.remove(b), Some(1));

    list.reserve(4);
    let capacity = list.capacity();
    assert!(capacity >= 4);

    for value in 0..4 {
        list.push_back(value);
    }

    assert_eq!(list.capacity(), capacity);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), [0, 1, 2, 3]);
}

#[test]
fn removal_and_clear_retain_capacity() {
    let mut list = FastList::with_capacity(16);
    let capacity = list.capacity();
    let keys: Vec<Key> = (0..8).map(|value| list.push_back(value)).collect();
    assert_eq!(list.capacity(), capacity);

    for key in keys.iter().take(4) {
        assert!(list.remove(*key).is_some());
    }
    assert_eq!(list.capacity(), capacity);

    list.clear();
    assert!(list.is_empty());
    assert_eq!(list.capacity(), capacity);
    list.extend(8..16);
    assert!(list.values().copied().eq(8..16));
    assert!(keys.into_iter().all(|key| !list.contains_key(key)));
}

#[test]
fn small_exact_collections_have_exact_capacity() {
    for n in 0..=5 {
        let small: FastList<_> = std::iter::repeat_n(0u64, n).collect();
        let large: FastList<_> = std::iter::repeat_n([0u8; 64], n).collect();
        assert_eq!(small.capacity(), n);
        assert_eq!(large.capacity(), n);
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn capacity_overflow_is_rejected_before_allocating() {
    let overflow = u32::MAX as usize + 1;

    let with_capacity = catch_unwind(|| FastList::<u8>::with_capacity(overflow));
    assert!(with_capacity.is_err());

    let mut list = FastList::<u8>::new();
    let reserve = catch_unwind(AssertUnwindSafe(|| list.reserve(overflow)));
    assert!(reserve.is_err());

    let reserve_nonempty = catch_unwind(AssertUnwindSafe(|| {
        let mut list = FastList::<u8>::new();
        list.push_back(1);
        list.reserve(overflow)
    }));
    assert!(reserve_nonempty.is_err());
}
