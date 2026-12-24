use trexa::FastList;

#[test]
fn ends_cover_empty_singleton_and_multiple_elements() {
    let mut list = FastList::new();
    assert!(list.is_empty());
    assert_eq!(list.len(), 0);
    assert_eq!(list.front(), None);
    assert_eq!(list.back(), None);
    assert_eq!(list.front_mut(), None);
    assert_eq!(list.back_mut(), None);
    assert_eq!(list.front_key(), None);
    assert_eq!(list.back_key(), None);
    assert_eq!(list.pop_front(), None);
    assert_eq!(list.pop_back(), None);

    let only = list.push_back(1);
    assert_eq!(list.len(), 1);
    assert_eq!(list.front(), Some(&1));
    assert_eq!(list.back(), Some(&1));
    assert_eq!(list.front_key(), Some(only));
    assert_eq!(list.back_key(), Some(only));
    assert_eq!(list.next_key(only), None);
    assert_eq!(list.prev_key(only), None);

    *list.front_mut().unwrap() = 10;
    assert_eq!(list[only], 10);
    *list.back_mut().unwrap() = 11;
    assert_eq!(list[only], 11);
    assert_eq!(list.pop_back(), Some(11));
    assert!(list.is_empty());
    assert_eq!(list.front_key(), None);

    let first = list.push_front(2);
    let last = list.push_back(3);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), [2, 3]);
    assert_eq!(list.front_key(), Some(first));
    assert_eq!(list.back_key(), Some(last));
    assert_eq!(list.next_key(first), Some(last));
    assert_eq!(list.prev_key(last), Some(first));
    assert_eq!(list.pop_front(), Some(2));
    assert_eq!(list.pop_back(), Some(3));
    assert!(list.is_empty());
}

#[test]
fn relative_insertion_works_at_endpoints_and_middle() {
    let mut list = FastList::new();
    let b = list.push_back("b");
    let d = list.push_back("d");

    let a = list.insert_before(b, "a").unwrap();
    let e = list.insert_after(d, "e").unwrap();
    let c = list.insert_before(d, "c").unwrap();
    let f = list.insert_after(b, "f").unwrap();

    assert_eq!(
        list.values().copied().collect::<Vec<_>>(),
        ["a", "b", "f", "c", "d", "e"]
    );
    assert_eq!(list.front_key(), Some(a));
    assert_eq!(list.back_key(), Some(e));
    assert_eq!(list.next_key(a), Some(b));
    assert_eq!(list.prev_key(c), Some(f));
    assert_eq!(list.prev_key(a), None);
    assert_eq!(list.next_key(e), None);

    list[f] = "F";
    assert_eq!(list[c], "c");
    assert_eq!(
        list.values().copied().collect::<Vec<_>>(),
        ["a", "b", "F", "c", "d", "e"]
    );
}

#[test]
fn removal_relinks_neighbors_and_preserves_other_keys() {
    let mut list = FastList::new();
    let a = list.push_back("a");
    let b = list.push_back("b");
    let c = list.push_back("c");
    let d = list.push_back("d");

    assert_eq!(list.remove(b), Some("b"));
    assert_eq!(list.next_key(a), Some(c));
    assert_eq!(list.prev_key(c), Some(a));
    assert_eq!(list.len(), 3);
    assert_eq!(list[a], "a");
    assert_eq!(list[c], "c");
    assert_eq!(list[d], "d");

    assert_eq!(list.remove(a), Some("a"));
    assert_eq!(list.front_key(), Some(c));
    assert_eq!(list.prev_key(c), None);

    assert_eq!(list.remove(d), Some("d"));
    assert_eq!(list.back_key(), Some(c));
    assert_eq!(list.next_key(c), None);

    assert_eq!(list.pop_front(), Some("c"));
    assert!(list.is_empty());
    assert!(!list.delete(a));

    let first = list.push_back("first");
    let middle = list.push_back("middle");
    let last = list.push_back("last");
    assert!(list.delete(middle));
    assert_eq!(list.next_key(first), Some(last));
    assert_eq!(list.prev_key(last), Some(first));
    let reused = list.push_back("reused");
    assert!(!list.delete(middle));
    assert_eq!(list[reused], "reused");
}

#[test]
fn front_and_back_mutation_and_key_mutation_are_independent() {
    let mut list = FastList::new();
    let a = list.push_back(1);
    let b = list.push_back(2);
    let c = list.push_back(3);

    *list.front_mut().unwrap() += 10;
    *list.back_mut().unwrap() += 20;
    *list.get_mut(b).unwrap() *= 3;
    list[a] *= 2;

    assert_eq!(list.values().copied().collect::<Vec<_>>(), [22, 6, 23]);
    assert_eq!(list.get(a), Some(&22));
    assert_eq!(list.get(b), Some(&6));
    assert_eq!(list.get(c), Some(&23));
}

#[test]
fn default_const_and_extend_collection_construct_in_order() {
    const EMPTY: FastList<u8> = FastList::new();
    assert!(EMPTY.is_empty());

    let default: FastList<u8> = FastList::default();
    assert!(default.is_empty());

    let mut list = FastList::new();
    list.extend([4, 5]);
    list.extend(std::iter::once(6));
    assert_eq!(list.values().copied().collect::<Vec<_>>(), [4, 5, 6]);
    assert_eq!(list.len(), 3);

    let collected: FastList<_> = (0..4).map(|n| n * 2).collect();
    assert_eq!(
        collected.values().copied().collect::<Vec<_>>(),
        [0, 2, 4, 6]
    );
}

#[test]
fn retain_updates_kept_values_in_visit_order_and_invalidates_removed_keys() {
    let mut list = FastList::new();
    let a = list.push_back(1);
    let b = list.push_back(2);
    let c = list.push_back(3);
    let d = list.push_back(4);
    let e = list.push_back(5);

    let mut visited = Vec::new();
    list.retain(|key, value| {
        visited.push(key);
        *value *= 10;
        key != b && key != d
    });

    assert_eq!(visited, [a, b, c, d, e]);
    assert_eq!(list.keys().collect::<Vec<_>>(), [a, c, e]);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), [10, 30, 50]);
    assert_eq!(list.get(b), None);
    assert_eq!(list.get(d), None);
    assert_eq!(list.next_key(a), Some(c));
    assert_eq!(list.prev_key(e), Some(c));
    assert_eq!(list.len(), 3);
}

#[test]
fn moves_validate_keys_before_accepting_no_ops() {
    let mut list = FastList::new();
    let stale = list.push_back(0);
    list.clear();
    assert!(!list.move_to_front(stale));
    assert!(!list.move_to_back(stale));
    assert!(!list.move_before(stale, stale));
    assert!(!list.move_after(stale, stale));

    let a = list.push_back(1);
    assert!(list.move_to_front(a));
    assert!(list.move_to_back(a));
    assert!(list.move_before(a, a));
    assert!(list.move_after(a, a));
    assert!(!list.move_to_front(stale));
    assert!(!list.move_to_back(stale));
    let b = list.push_back(2);
    for (key, mark) in [(stale, a), (a, stale), (stale, b), (b, stale)] {
        assert!(!list.move_before(key, mark));
        assert!(!list.move_after(key, mark));
    }
    assert!(list.move_before(a, b));
    assert!(list.move_after(b, a));
    assert!(list.keys().eq([a, b]));
    assert!(list.move_before(b, a));
    assert!(list.keys().eq([b, a]));
    assert!(list.move_after(b, a));
    assert!(list.keys().rev().eq([b, a]));
    assert_eq!(list.pop_front(), Some(1));
    assert_eq!(list.pop_back(), Some(2));
}
