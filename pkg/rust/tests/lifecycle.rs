use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use trexa::{FastList, Key};

#[derive(Clone)]
struct Log(Rc<RefCell<Vec<usize>>>);

impl Log {
    fn new() -> Self {
        Self(Rc::new(RefCell::new(Vec::new())))
    }

    fn drops(&self) -> Vec<usize> {
        self.0.borrow().clone()
    }

    fn count(&self, id: usize) -> usize {
        self.0.borrow().iter().filter(|&&seen| seen == id).count()
    }
}

struct Tracked {
    id: usize,
    log: Log,
    panic_on_drop: Option<Rc<Cell<bool>>>,
}

impl Tracked {
    fn new(id: usize, log: &Log) -> Self {
        Self {
            id,
            log: log.clone(),
            panic_on_drop: None,
        }
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.log.0.borrow_mut().push(self.id);
        if self
            .panic_on_drop
            .as_ref()
            .is_some_and(|armed| armed.replace(false))
        {
            panic!("drop panic for {}", self.id);
        }
    }
}

fn armed_list(log: &Log, armed: &Rc<Cell<bool>>) -> (FastList<Tracked>, Vec<Key>) {
    let mut list = FastList::new();
    let keys = (1..=5)
        .map(|id| {
            let mut value = Tracked::new(id, log);
            if id == 3 {
                value.panic_on_drop = Some(armed.clone());
            }
            list.push_back(value)
        })
        .collect();
    (list, keys)
}

fn assert_dropped_once(log: &Log, ids: &[usize]) {
    let mut drops = log.drops();
    drops.sort_unstable();
    assert_eq!(drops, ids);
    assert!(ids.iter().all(|&id| log.count(id) == 1));
}

#[test]
fn clear_drops_values_in_list_order() {
    let log = Log::new();
    let mut list = FastList::new();
    let mut keys = Vec::new();
    for id in 1..=4 {
        keys.push(list.push_back(Tracked::new(id, &log)));
    }
    let _ = list.insert_before(keys[2], Tracked::new(9, &log));
    assert!(log.drops().is_empty());

    list.clear();

    assert_eq!(log.drops(), [1, 2, 9, 3, 4]);
    assert!(list.is_empty());
    assert!(keys.iter().all(|&key| list.get(key).is_none()));
    drop(list);
    assert_eq!(log.drops(), [1, 2, 9, 3, 4]);
}

#[test]
fn remove_and_partial_owning_iteration_hand_out_values_then_drop_remainder_once() {
    let log = Log::new();
    let mut list = FastList::new();
    let a = list.push_back(Tracked::new(1, &log));
    for id in 2..=5 {
        list.push_back(Tracked::new(id, &log));
    }

    let removed = list.remove(a).unwrap();
    assert!(log.drops().is_empty());
    assert_eq!(removed.id, 1);
    drop(removed);
    assert_eq!(log.drops(), [1]);

    let mut iter = list.into_iter();
    let first = iter.next().unwrap();
    let last = iter.next_back().unwrap();
    assert_eq!(log.drops(), [1]);
    assert_eq!((first.id, last.id), (2, 5));
    drop(iter);
    assert_eq!(log.count(3), 1);
    assert_eq!(log.count(4), 1);
    assert_eq!(log.count(2), 0);
    assert_eq!(log.count(5), 0);
    drop(first);
    drop(last);
    assert_dropped_once(&log, &[1, 2, 3, 4, 5]);
}

#[test]
fn stale_relative_insertion_drops_rejected_argument_once() {
    let log = Log::new();
    let mut list = FastList::new();
    let stale = list.push_back(Tracked::new(1, &log));
    list.remove(stale);
    assert_eq!(log.drops(), [1]);

    assert!(list.insert_before(stale, Tracked::new(2, &log)).is_none());
    assert_eq!(log.drops(), [1, 2]);
    assert!(list.insert_after(stale, Tracked::new(3, &log)).is_none());
    assert_eq!(log.drops(), [1, 2, 3]);

    assert!(list.is_empty());
    assert_eq!(log.count(2), 1);
    assert_eq!(log.count(3), 1);
}

fn check_recovery(list: &mut FastList<Tracked>, log: &Log, stale: &[Key], live: &[usize]) {
    let pushed = list.push_front(Tracked::new(6, log));
    assert_eq!(list.remove(pushed).unwrap().id, 6);
    let reused = list.push_back(Tracked::new(7, log));
    assert_eq!(list.back_key(), Some(reused));
    assert!(!list.contains_key(pushed));
    assert!(stale.iter().all(|&key| !list.contains_key(key)));
    assert!(
        list.values()
            .map(|value| value.id)
            .eq(live.iter().copied().chain([7]))
    );
    list.clear();
    assert!(list.is_empty());
}

#[test]
fn panicking_delete_and_clear_destructors_leave_remaining_elements_usable() {
    let log = Log::new();
    let armed = Rc::new(Cell::new(true));
    let (mut list, keys) = armed_list(&log, &armed);

    let outcome = catch_unwind(AssertUnwindSafe(|| list.delete(keys[2])));
    assert!(outcome.is_err());
    assert_eq!(log.drops(), [3]);
    assert!(!list.delete(keys[2]));
    assert_eq!(list.next_key(keys[1]), Some(keys[3]));
    assert_eq!(list.prev_key(keys[3]), Some(keys[1]));
    check_recovery(&mut list, &log, &keys[2..3], &[1, 2, 4, 5]);
    assert_dropped_once(&log, &[1, 2, 3, 4, 5, 6, 7]);

    let log = Log::new();
    let armed = Rc::new(Cell::new(true));
    let (mut list, keys) = armed_list(&log, &armed);

    let outcome = catch_unwind(AssertUnwindSafe(|| list.clear()));
    assert!(outcome.is_err());

    assert_eq!(log.drops(), [1, 2, 3]);
    assert_eq!(list.keys().collect::<Vec<_>>(), [keys[3], keys[4]]);
    assert_eq!(list.front().map(|value| value.id), Some(4));
    assert_eq!(list.back().map(|value| value.id), Some(5));
    assert!(list.get(keys[2]).is_none());
    assert_eq!(list.get(keys[3]).map(|value| value.id), Some(4));

    check_recovery(&mut list, &log, &keys[..3], &[4, 5]);
    assert_dropped_once(&log, &[1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn panicking_retain_destructor_keeps_unvisited_suffix_usable() {
    let log = Log::new();
    let armed = Rc::new(Cell::new(true));
    let (mut list, keys) = armed_list(&log, &armed);

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        list.retain(|_, value| value.id & 1 == 0);
    }));
    assert!(outcome.is_err());

    assert_eq!(log.drops(), [1, 3]);
    assert_eq!(list.keys().collect::<Vec<_>>(), [keys[1], keys[3], keys[4]]);
    assert_eq!(
        list.values().map(|value| value.id).collect::<Vec<_>>(),
        [2, 4, 5]
    );
    assert_eq!(list.next_key(keys[1]), Some(keys[3]));
    assert_eq!(list.prev_key(keys[4]), Some(keys[3]));

    check_recovery(&mut list, &log, &[keys[0], keys[2]], &[2, 4, 5]);
    assert_dropped_once(&log, &[1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn panicking_extend_keeps_the_prefix_across_reused_and_new_slots() {
    let log = Log::new();
    let mut list: FastList<_> = (0..3).map(|id| Tracked::new(id, &log)).collect();
    let first = list.front_key().unwrap();
    let removed = list.next_key(first).unwrap();
    let second = list.back_key().unwrap();
    assert_eq!(list.remove(removed).unwrap().id, 1);

    let result = catch_unwind(AssertUnwindSafe(|| {
        list.extend(
            (3..6)
                .map(|id| Tracked::new(id, &log))
                .inspect(|value| assert_ne!(value.id, 5)),
        );
    }));
    assert!(result.is_err());
    assert_eq!(list.len(), 4);
    assert!(list.values().map(|value| value.id).eq([0, 2, 3, 4]));
    assert!(list.values().rev().map(|value| value.id).eq([4, 3, 2, 0]));
    assert_eq!(list.front_key(), Some(first));
    assert_eq!(list.next_key(first), Some(second));
    assert_eq!(list.get(second).unwrap().id, 2);
    assert!(!list.contains_key(removed));
    assert_eq!(log.drops(), [1, 5]);
    check_recovery(&mut list, &log, &[removed], &[0, 2, 3, 4]);
    assert_dropped_once(&log, &[0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn extend_reaches_the_mapper_before_reserving_an_impossible_hint() {
    let mut list = FastList::<usize>::new();
    let result = catch_unwind(AssertUnwindSafe(|| {
        list.extend((0..usize::MAX).map(|_| panic!("first item")));
    }));
    assert_eq!(
        result.unwrap_err().downcast_ref::<&str>(),
        Some(&"first item")
    );
    assert!(list.is_empty());
}

#[test]
fn panicking_retain_callback_leaves_unvisited_elements_live() {
    let log = Log::new();
    let mut list = FastList::new();
    let keys: Vec<_> = (1..=5)
        .map(|id| list.push_back(Tracked::new(id, &log)))
        .collect();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        list.retain(|key, value| {
            if key == keys[3] {
                panic!("callback panic");
            }
            value.id != 2
        });
    }));
    assert!(outcome.is_err());

    assert_eq!(log.drops(), [2]);
    assert_eq!(
        list.keys().collect::<Vec<_>>(),
        [keys[0], keys[2], keys[3], keys[4]]
    );
    assert_eq!(
        list.values().map(|value| value.id).collect::<Vec<_>>(),
        [1, 3, 4, 5]
    );

    check_recovery(&mut list, &log, &[keys[1]], &[1, 3, 4, 5]);
    assert_eq!(log.drops(), [2, 6, 1, 3, 4, 5, 7]);
}
