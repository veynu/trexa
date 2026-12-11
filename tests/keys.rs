use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use trexa::{FastList, Key};

fn assert_rejected<T>(list: &mut FastList<T>, key: Key) {
    assert!(list.get(key).is_none());
    assert!(list.get_mut(key).is_none());
    assert!(!list.contains_key(key));
    assert!(list.next_key(key).is_none());
    assert!(list.prev_key(key).is_none());
    assert!(list.remove(key).is_none());
}

#[test]
fn key_layout_is_compact() {
    assert_eq!(size_of::<Key>(), 8);
    assert_eq!(size_of::<Option<Key>>(), 8);
}

#[test]
fn deleted_key_is_rejected_everywhere_and_reuse_is_fresh() {
    let mut list = FastList::new();
    let a = list.push_back("a");
    let b = list.push_back("b");
    let c = list.push_back("c");

    assert_eq!(list.remove(b), Some("b"));
    assert_rejected(&mut list, b);
    assert_eq!(list.insert_before(b, "x"), None);
    assert_eq!(list.insert_after(b, "y"), None);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(list.next_key(a), Some(c));
    assert_eq!(list.prev_key(c), Some(a));

    let d = list.push_back("d");
    assert_ne!(d, b);
    assert_rejected(&mut list, b);
    assert_eq!(list.get(d), Some(&"d"));
}

#[test]
fn invalid_key_indexing_panics_without_changing_live_data() {
    let mut list = FastList::new();
    let a = list.push_back(1);
    let dead = list.push_back(2);
    let c = list.push_back(3);
    assert_eq!(list.remove(dead), Some(2));

    let read = catch_unwind(AssertUnwindSafe(|| {
        let _ = list[dead];
    }));
    assert!(read.is_err());
    let write = catch_unwind(AssertUnwindSafe(|| {
        list[dead] = 20;
    }));
    assert!(write.is_err());

    assert_eq!(list[a], 1);
    assert_eq!(list[c], 3);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), [1, 3]);
}

#[test]
fn out_of_range_key_from_longer_list_is_rejected() {
    let mut long = FastList::new();
    for value in 0..6 {
        long.push_back(value);
    }
    let far = long.back_key().unwrap();

    let mut short = FastList::new();
    let only = short.push_back(10);
    assert_ne!(far, only);
    assert_rejected(&mut short, far);
    assert_eq!(short.insert_before(far, 0), None);
    assert_eq!(short.insert_after(far, 0), None);
    assert_eq!(short.values().copied().collect::<Vec<_>>(), [10]);
}

#[test]
fn witness_key_misses_vacant_slot_then_resolves_after_reuse() {
    let mut subject = FastList::new();
    let old = subject.push_back("old");
    assert_eq!(subject.remove(old), Some("old"));

    let mut witness = FastList::new();
    let first = witness.push_back("first");
    assert_eq!(first, old);
    assert_eq!(witness.remove(first), Some("first"));
    let recycled = witness.push_back("second");

    assert_rejected(&mut subject, recycled);
    assert_eq!(subject.insert_before(recycled, "rejected"), None);
    assert!(subject.is_empty());

    let reused = subject.push_back("reused");
    assert_eq!(reused, recycled);
    let tail = subject.push_back("tail");
    assert_eq!(subject.get(recycled), Some(&"reused"));
    assert_eq!(subject.next_key(recycled), Some(tail));
    assert_eq!(subject.prev_key(tail), Some(recycled));
    assert_rejected(&mut subject, old);
    assert_ne!(old, reused);
}

#[test]
fn two_deletions_reuse_slots_in_lifo_order_with_witness_keys() {
    let mut subject = FastList::new();
    let a = subject.push_back("a");
    let b = subject.push_back("b");
    let c = subject.push_back("c");

    let mut first_witness = FastList::new();
    let first_slot = first_witness.push_back(0);
    assert_eq!(first_witness.remove(first_slot), Some(0));
    let predicted_a = first_witness.push_back(0);

    let mut second_witness = FastList::new();
    second_witness.push_back(0);
    let second_slot = second_witness.push_back(0);
    assert_eq!(second_witness.remove(second_slot), Some(0));
    let predicted_b = second_witness.push_back(0);
    assert_ne!(predicted_a, predicted_b);

    assert_eq!(subject.remove(b), Some("b"));
    assert_eq!(subject.remove(a), Some("a"));

    let d = subject.insert_after(c, "d").unwrap();
    let e = subject.push_back("e");
    assert_eq!(d, predicted_a);
    assert_eq!(e, predicted_b);
    assert_eq!(subject.keys().collect::<Vec<_>>(), [c, d, e]);
    assert_eq!(
        subject.values().copied().collect::<Vec<_>>(),
        ["c", "d", "e"]
    );
    assert_rejected(&mut subject, a);
    assert_rejected(&mut subject, b);
}

#[test]
fn keys_survive_growth_of_backing_vector() {
    let mut list = FastList::with_capacity(1);
    let a = list.push_back(0);
    let b = list.push_back(1);
    let c = list.push_back(2);

    let mut last = c;
    for value in 3..128 {
        last = list.push_back(value);
    }

    assert_eq!(list.len(), 128);
    assert!(list.capacity() >= 128);
    assert_eq!(list.front_key(), Some(a));
    assert_eq!(list.back_key(), Some(last));
    assert_eq!(list.back(), Some(&127));
    assert_eq!(list.next_key(a), Some(b));
    assert_eq!(list.next_key(b), Some(c));
    for (expected, key) in [a, b, c].into_iter().enumerate() {
        assert_eq!(list.get(key), Some(&expected));
        assert_eq!(list[key], expected);
    }
    assert_eq!(
        list.values().copied().collect::<Vec<_>>(),
        (0..128).collect::<Vec<_>>()
    );
}
