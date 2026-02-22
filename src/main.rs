mod concurrent_map;
mod config;
mod hash_map;
mod list;
mod nm_tree;
mod pointers;

use crate::concurrent_map::ConcurrentMap;
use crate::config::{Config, DS, Op, Perf, setup};
use crate::hash_map::HashMap;
use crate::list::{HHSList, HList, HMList};
use crate::nm_tree::NMTreeMap;
use mimalloc::MiMalloc;
use rand::prelude::*;
use std::io::{Write, stdout};
use std::path::Path;
use std::sync::{Arc, Barrier, mpsc};
use std::thread::available_parallelism;
use std::thread::scope;
use std::time::Instant;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let config = setup(
        Path::new(file!())
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap(),
    );
    bench(&config);
    #[cfg(feature = "cas-stats")]
    list::print_cas_stats();
}

fn bench(config: &Config) {
    println!("{}", config);
    let perf = match config.ds {
        DS::HList => bench_map::<HList<usize, usize>>(config, PrefillStrategy::Decreasing),
        DS::HMList => bench_map::<HMList<usize, usize>>(config, PrefillStrategy::Decreasing),
        DS::HHSList => bench_map::<HHSList<usize, usize>>(config, PrefillStrategy::Decreasing),
        DS::HashMap => bench_map::<HashMap<usize, usize>>(config, PrefillStrategy::Decreasing),
        DS::NMTree => bench_map::<NMTreeMap<usize, usize>>(config, PrefillStrategy::Random),
    };
    println!("{}", perf);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefillStrategy {
    /// Inserts keys in a random order, with multiple threads.
    Random,
    /// Inserts keys in an increasing order, with a single thread.
    Decreasing,
}

impl PrefillStrategy {
    fn prefill<M: ConcurrentMap<usize, usize> + Send + Sync>(self, config: &Config, map: &M) {
        match self {
            PrefillStrategy::Random => {
                let threads = available_parallelism().map(|v| v.get()).unwrap_or(1);
                print!("prefilling with {threads} threads... ");
                stdout().flush().unwrap();
                scope(|s| {
                    for t in 0..threads {
                        s.spawn(move || {
                            let rng = &mut rand::thread_rng();
                            let count = config.prefill / threads
                                + if t < config.prefill % threads { 1 } else { 0 };
                            for _ in 0..count {
                                let key = config.key_dist.sample(rng);
                                let value = key;
                                map.insert(key, value);
                            }
                        });
                    }
                });
            }
            PrefillStrategy::Decreasing => {
                let rng = &mut rand::thread_rng();
                let mut keys = Vec::with_capacity(config.prefill);
                for _ in 0..config.prefill {
                    keys.push(config.key_dist.sample(rng));
                }
                keys.sort_by(|a, b| b.cmp(a));
                for key in keys.drain(..) {
                    let value = key;
                    map.insert(key, value);
                }
            }
        }
        print!("prefilled... ");
        stdout().flush().unwrap();
    }
}
fn bench_map<M: ConcurrentMap<usize, usize> + Send + Sync>(
    config: &Config,
    strategy: PrefillStrategy,
) -> Perf {
    let map = &M::new();
    strategy.prefill(config, map);
    let barrier = &Arc::new(Barrier::new(config.threads));
    let (ops_sender, ops_receiver) = mpsc::channel();
    scope(|s| {
        for _ in 0..config.threads {
            let ops_sender = ops_sender.clone();
            s.spawn(move || {
                let mut ops: u64 = 0;

                let mut rng = &mut rand::thread_rng();
                barrier.clone().wait();
                let start = Instant::now();
                while start.elapsed() < config.duration {
                    let key = config.key_dist.sample(rng);
                    match Op::OPS[config.op_dist.sample(&mut rng)] {
                        Op::Get => {
                            map.get(&key);
                        }
                        Op::Insert => {
                            let value = key;
                            map.insert(key, value);
                        }
                        Op::Remove => {
                            map.remove(&key);
                        }
                    }
                    ops += 1;
                }
                ops_sender.send(ops).unwrap();
            });
        }
    });
    println!("end");
    let mut ops = 0;
    for _ in 0..config.threads {
        let local_ops = ops_receiver.recv().unwrap();
        ops += local_ops;
    }
    let ops_per_sec = ops / config.interval;
    Perf { ops_per_sec }
}
