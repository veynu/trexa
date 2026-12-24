use trexa::{FastList, Key};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn index(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn check(list: &mut FastList<u32>, model: &[(Key, u32)], stale: &[Key]) {
    assert_eq!(list.len(), model.len());
    assert_eq!(list.is_empty(), model.is_empty());
    assert_eq!(
        list.keys().collect::<Vec<_>>(),
        model.iter().map(|&(k, _)| k).collect::<Vec<_>>()
    );
    assert_eq!(
        list.values().copied().collect::<Vec<_>>(),
        model.iter().map(|&(_, v)| v).collect::<Vec<_>>()
    );
    assert_eq!(list.front_key(), model.first().map(|&(k, _)| k));
    assert_eq!(list.back_key(), model.last().map(|&(k, _)| k));
    assert_eq!(list.front().copied(), model.first().map(|&(_, v)| v));
    assert_eq!(list.back().copied(), model.last().map(|&(_, v)| v));

    for (position, &(key, value)) in model.iter().enumerate() {
        assert_eq!(list.get(key), Some(&value));
        assert_eq!(list.get_mut(key).map(|value| *value), Some(value));
        assert_eq!(list[key], value);
        assert!(list.contains_key(key));
        let prev = position.checked_sub(1).map(|i| model[i].0);
        let next = model.get(position + 1).map(|&(k, _)| k);
        assert_eq!(list.prev_key(key), prev);
        assert_eq!(list.next_key(key), next);
    }

    for &key in stale {
        assert!(!list.contains_key(key));
        assert_eq!(list.get(key), None);
        assert_eq!(list.remove(key), None);
        assert_eq!(list.next_key(key), None);
        assert_eq!(list.prev_key(key), None);
    }
}

#[test]
fn mixed_edits_match_vec_model_after_every_step() {
    let mut rng = Rng(0x5eed_f00d_cafe_1234);
    let mut list = FastList::new();
    let mut model: Vec<(Key, u32)> = Vec::new();
    let mut stale: Vec<Key> = Vec::new();
    let mut next_value = 0u32;

    for step in 0..160 {
        let bucket = rng.next() % 100;
        if model.is_empty() || bucket < 20 {
            let value = next_value;
            next_value += 1;
            let key = list.push_back(value);
            model.push((key, value));
        } else if bucket < 35 {
            let value = next_value;
            next_value += 1;
            let key = list.push_front(value);
            model.insert(0, (key, value));
        } else if bucket < 60 {
            let anchor = rng.index(model.len());
            let before = rng.next() & 1 == 0;
            let value = next_value;
            next_value += 1;
            let key = if before {
                list.insert_before(model[anchor].0, value).unwrap()
            } else {
                list.insert_after(model[anchor].0, value).unwrap()
            };
            let position = if before { anchor } else { anchor + 1 };
            model.insert(position, (key, value));
        } else if bucket < 80 {
            let position = rng.index(model.len());
            let (key, value) = model.remove(position);
            assert_eq!(list.remove(key), Some(value));
            stale.push(key);
        } else if bucket < 88 {
            let (key, value) = model.pop().unwrap();
            assert_eq!(list.pop_back(), Some(value));
            stale.push(key);
        } else if bucket < 92 {
            let value = next_value;
            next_value += 1;
            let key = list.push_front(value);
            model.insert(0, (key, value));
            let removed = model.pop().unwrap();
            assert_eq!(list.remove(removed.0), Some(removed.1));
            stale.push(removed.0);
        } else {
            let position = rng.index(model.len());
            let key = model[position].0;
            let new_value = next_value;
            next_value += 1;
            *list.get_mut(key).unwrap() = new_value;
            list[key] = new_value + 1;
            model[position].1 = new_value + 1;
        }

        if step % 7 == 0 {
            let threshold = next_value / 2;
            stale.extend(
                model
                    .iter()
                    .filter(|(_, value)| *value >= threshold)
                    .map(|&(key, _)| key),
            );
            list.retain(|_, value| *value < threshold);
            model.retain_mut(|(_, value)| *value < threshold);
        }

        check(&mut list, &model, &stale);

        if step % 37 == 0 {
            let snapshot = model.clone();
            list.clear();
            stale.extend(model.iter().map(|&(k, _)| k));
            model.clear();
            check(&mut list, &model, &stale);
            for (key, value) in snapshot {
                let new_key = list.push_back(value);
                stale.push(key);
                assert_ne!(new_key, key);
                model.push((new_key, value));
            }
            check(&mut list, &model, &stale);
        }
    }

    let drained: Vec<_> = list.into_iter().collect();
    assert_eq!(drained, model.iter().map(|&(_, v)| v).collect::<Vec<_>>());
}

#[test]
fn moves_preserve_keys_and_match_vec_order() {
    let mut rng = Rng(0xfeed_face);
    let mut list = FastList::new();
    let mut model: Vec<_> = (0..64).map(|v| (list.push_back(v), v)).collect();
    let capacity = list.capacity();
    for step in 0..10_000 {
        let from = rng.index(model.len());
        let (key, value) = model[from];
        if step % 7 == 0 {
            assert_eq!(list.remove(key), Some(value));
            model.remove(from);
            model.push((list.push_back(step), step));
            assert!(!list.contains_key(key));
        } else {
            let mark = model[rng.index(model.len())].0;
            let op = rng.index(4);
            let entry = model.remove(from);
            let to = match op {
                0 => {
                    assert!(list.move_to_front(key));
                    0
                }
                1 => {
                    assert!(list.move_to_back(key));
                    model.len()
                }
                _ => {
                    let after = op == 3;
                    if after {
                        assert!(list.move_after(key, mark));
                    } else {
                        assert!(list.move_before(key, mark));
                    }
                    model
                        .iter()
                        .position(|&(k, _)| k == mark)
                        .map_or(from, |i| i + usize::from(after))
                }
            };
            model.insert(to, entry);
        }
        assert_eq!(list.capacity(), capacity);
        check(&mut list, &model, &[]);
    }
}
