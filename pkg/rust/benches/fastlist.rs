use std::collections::VecDeque;
use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use slotmap::{DefaultKey, SlotMap};
use trexa::{FastList, Key};

const SIZES: [usize; 2] = [100, 10_000];

fn payloads(size: usize) -> Vec<u64> {
    (0..size as u64).collect()
}

fn fast_list(values: &[u64]) -> (FastList<u64>, Vec<Key>) {
    let mut list = FastList::with_capacity(values.len());
    let keys = values.iter().map(|&value| list.push_back(value)).collect();
    (list, keys)
}

fn slot_map(values: &[u64]) -> (SlotMap<DefaultKey, u64>, Vec<DefaultKey>) {
    let mut map = SlotMap::with_capacity(values.len());
    let keys = values.iter().map(|&value| map.insert(value)).collect();
    (map, keys)
}

fn removal_order(size: usize) -> Vec<usize> {
    (0..size).map(|step| (step * 7 + size / 3) % size).collect()
}

fn insert(c: &mut Criterion) {
    let mut group = c.benchmark_group("insert");
    for size in SIZES {
        let values = payloads(size);
        group.throughput(Throughput::Elements(size as u64));

        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter_batched_ref(
                || FastList::with_capacity(size),
                |list| {
                    for &value in &values {
                        black_box(list.push_back(value));
                    }
                },
                BatchSize::SmallInput,
            );
        });

        group.bench_function(BenchmarkId::new("slotmap", size), |b| {
            b.iter_batched_ref(
                || -> SlotMap<DefaultKey, u64> { SlotMap::with_capacity(size) },
                |map| {
                    for &value in &values {
                        black_box(map.insert(value));
                    }
                },
                BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

fn remove(c: &mut Criterion) {
    let mut group = c.benchmark_group("remove");
    for size in SIZES {
        let values = payloads(size);
        let order = removal_order(size);
        group.throughput(Throughput::Elements(size as u64));

        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter_batched_ref(
                || {
                    let (list, keys) = fast_list(&values);
                    let scheduled: Vec<_> = order.iter().map(|&index| keys[index]).collect();
                    (list, scheduled)
                },
                |(list, keys)| {
                    for &key in keys.iter() {
                        black_box(list.remove(key));
                    }
                },
                BatchSize::SmallInput,
            );
        });

        group.bench_function(BenchmarkId::new("slotmap", size), |b| {
            b.iter_batched_ref(
                || {
                    let (map, keys) = slot_map(&values);
                    let scheduled: Vec<_> = order.iter().map(|&index| keys[index]).collect();
                    (map, scheduled)
                },
                |(map, keys)| {
                    for &key in keys.iter() {
                        black_box(map.remove(key));
                    }
                },
                BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

fn lookup(c: &mut Criterion) {
    let mut group = c.benchmark_group("lookup");
    for size in SIZES {
        let values = payloads(size);
        let (list, keys) = fast_list(&values);
        let (map, map_keys) = slot_map(&values);
        group.throughput(Throughput::Elements(size as u64));

        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter(|| {
                for &key in &keys {
                    black_box(list.get(key));
                }
            });
        });

        group.bench_function(BenchmarkId::new("slotmap", size), |b| {
            b.iter(|| {
                for &key in &map_keys {
                    black_box(map.get(key));
                }
            });
        });
    }
    group.finish();
}

fn iteration(c: &mut Criterion) {
    let mut group = c.benchmark_group("iteration");
    for size in SIZES {
        let values = payloads(size);
        let (list, _) = fast_list(&values);
        let deque: VecDeque<u64> = values.iter().copied().collect();
        group.throughput(Throughput::Elements(size as u64));

        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter(|| {
                let mut total = 0u64;
                for &value in list.values() {
                    total ^= value;
                }
                black_box(total);
            });
        });

        group.bench_function(BenchmarkId::new("vecdeque", size), |b| {
            b.iter(|| {
                let mut total = 0u64;
                for &value in &deque {
                    total ^= value;
                }
                black_box(total);
            });
        });
    }
    group.finish();
}

fn moves(c: &mut Criterion) {
    let mut group = c.benchmark_group("move_to_back");
    for size in [8, 64, 4096] {
        let (mut list, keys) = fast_list(&payloads(size));
        group.throughput(Throughput::Elements(size as u64));
        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter(|| {
                // Moving each head to the back restores the original order.
                for &key in &keys {
                    black_box(list.move_to_back(key));
                }
                black_box(&list);
            });
        });
    }
    group.finish();
}

fn mixed(c: &mut Criterion) {
    let mut group = c.benchmark_group("mixed");
    for size in SIZES {
        let values = payloads(size);
        group.throughput(Throughput::Elements(size as u64));

        group.bench_function(BenchmarkId::new("fastlist", size), |b| {
            b.iter_batched_ref(
                || fast_list(&values),
                |(list, keys)| {
                    for (round, &value) in values.iter().enumerate() {
                        let position = (round * 7 + 1) % keys.len();
                        let old = keys[position];
                        black_box(list.remove(old));
                        let new = list.push_back(value);
                        black_box(list.get(keys[(position + 1) % keys.len()]));
                        keys[position] = new;
                    }
                },
                BatchSize::SmallInput,
            );
        });

        group.bench_function(BenchmarkId::new("slotmap", size), |b| {
            b.iter_batched_ref(
                || slot_map(&values),
                |(map, keys)| {
                    for (round, &value) in values.iter().enumerate() {
                        let position = (round * 7 + 1) % keys.len();
                        let old = keys[position];
                        black_box(map.remove(old));
                        let new = map.insert(value);
                        black_box(map.get(keys[(position + 1) % keys.len()]));
                        keys[position] = new;
                    }
                },
                BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

criterion_group!(benches, insert, remove, lookup, iteration, moves, mixed);
criterion_main!(benches);
