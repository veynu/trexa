use super::*;

#[test]
fn final_generation_retires_slot() {
    let mut list = FastList::with_capacity(1);
    let mut key = list.push_back(1);
    key.generation = NonZeroU32::new(u32::MAX - 1).unwrap();
    list.slots[key.index.as_usize()].generation = key.generation;
    assert_eq!(list.remove(key), Some(1));

    let last = list.push_back(2);
    assert_eq!(last.index, key.index);
    assert_eq!(last.generation, NonZeroU32::MAX);
    assert_eq!(list.get(key), None);
    assert_eq!(list.remove(last), Some(2));
    assert_eq!(list.retired, 1);

    let capacity = list.capacity();
    list.reserve(capacity);
    assert!(list.capacity() > capacity);
    let next = list.push_back(3);
    assert_ne!(next.index, last.index);
    assert_eq!(list.get(key), None);
    assert_eq!(list.get(last), None);
    assert_eq!(list.get(next), Some(&3));
}
