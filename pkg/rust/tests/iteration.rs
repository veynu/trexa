use trexa::FastList;

fn check_exact_size_and_fused<I>(view: &str, mut iter: I)
where
    I: ExactSizeIterator + DoubleEndedIterator,
{
    let mut remaining = iter.len();
    assert_eq!(iter.size_hint(), (remaining, Some(remaining)), "{view}");
    while remaining > 0 {
        if remaining.is_multiple_of(2) {
            iter.next();
        } else {
            iter.next_back();
        }
        remaining -= 1;
        assert_eq!(iter.len(), remaining, "{view}");
        assert_eq!(iter.size_hint(), (remaining, Some(remaining)), "{view}");
    }
    assert!(iter.next().is_none(), "{view}");
    assert!(iter.next().is_none(), "{view}");
    assert!(iter.next_back().is_none(), "{view}");
}

#[test]
fn borrowed_and_owning_iteration_follow_logical_order_across_holes() {
    let mut list = FastList::new();
    let a = list.push_back("a");
    let b = list.push_back("b");
    let c = list.push_back("c");
    let d = list.push_back("d");
    let e = list.push_back("e");

    assert_eq!(list.remove(b), Some("b"));
    assert_eq!(list.remove(d), Some("d"));
    let inserted = list.insert_after(a, "x").unwrap();
    let front = list.push_front("front");
    let back = list.push_back("z");

    let expected_keys = [front, a, inserted, c, e, back];
    let expected_values = ["front", "a", "x", "c", "e", "z"];

    let pairs: Vec<_> = list.iter().map(|(key, value)| (key, *value)).collect();
    assert_eq!(
        pairs,
        expected_keys
            .into_iter()
            .zip(expected_values)
            .collect::<Vec<_>>()
    );
    assert_eq!(list.keys().collect::<Vec<_>>(), expected_keys);
    assert_eq!(list.values().copied().collect::<Vec<_>>(), expected_values);

    let borrowed: Vec<_> = (&list).into_iter().map(|(_, value)| *value).collect();
    assert_eq!(borrowed, expected_values);
    let owned: Vec<_> = list.into_iter().collect();
    assert_eq!(owned, expected_values);
}

#[test]
fn double_ended_iteration_covers_ends_and_interleaves() {
    let mut list = FastList::new();
    for value in 0..5 {
        list.push_back(value);
    }
    let keys = list.keys().collect::<Vec<_>>();

    let mut iter = list.iter();
    assert_eq!(iter.next().map(|(_, value)| *value), Some(0));
    assert_eq!(iter.next_back().map(|(_, value)| *value), Some(4));
    assert_eq!(iter.next().map(|(key, _)| key), Some(keys[1]));
    assert_eq!(iter.next_back().map(|(key, _)| key), Some(keys[3]));
    assert_eq!(iter.next().map(|(key, _)| key), Some(keys[2]));
    assert!(iter.next().is_none());
    assert!(iter.next_back().is_none());

    let reversed: Vec<_> = list.values().rev().copied().collect();
    assert_eq!(reversed, [4, 3, 2, 1, 0]);
}

#[test]
fn count_and_last_follow_the_remaining_range() {
    fn check<I: DoubleEndedIterator>(make: impl Fn() -> I, last: I::Item)
    where
        I::Item: std::fmt::Debug + PartialEq,
    {
        let remaining = |pairs| {
            let mut iter = make();
            for _ in 0..pairs {
                iter.next();
                iter.next_back();
            }
            iter
        };
        assert_eq!(remaining(1).count(), 2);
        assert_eq!(remaining(1).last(), Some(last));
        assert_eq!(remaining(2).count(), 0);
        assert_eq!(remaining(2).last(), None);
    }

    let list: FastList<_> = (0..4).collect();
    let key = list.keys().nth(2).unwrap();
    check(|| list.iter(), (key, &2));
    check(|| list.keys(), key);
    check(|| list.values(), &2);
}

#[test]
fn exact_size_and_fused_exhaustion_for_all_views() {
    let mut list = FastList::new();
    for value in 0..3 {
        list.push_back(value);
    }

    check_exact_size_and_fused("iter", list.iter());
    check_exact_size_and_fused("keys", list.keys());
    check_exact_size_and_fused("values", list.values());
    check_exact_size_and_fused("into_iter", list.into_iter());
}
