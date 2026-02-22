pub trait ConcurrentMap<K, V> {
    fn new() -> Self;
    fn get(&self, key: &K) -> Option<&'static V>;
    fn insert(&self, key: K, value: V) -> bool;
    fn remove(&self, key: &K) -> Option<&'static V>;
}

#[cfg(test)]
pub mod tests {
    extern crate rand;
    use super::ConcurrentMap;
    use rand::prelude::*;
    use std::fmt::Debug;
    use std::thread::scope;

    const THREADS: i32 = 30;
    const ELEMENTS_PER_THREADS: i32 = 1000;

    pub fn smoke<V: 'static, M, F>(to_value: &F)
    where
        V: Eq + Debug,
        M: ConcurrentMap<i32, V> + Default + Send + Sync,
        F: Sync + Fn(&i32) -> V,
    {
        let map = &M::default();

        scope(|s| {
            for t in 0..THREADS {
                s.spawn(move || {
                    let mut rng = rand::thread_rng();
                    let mut keys: Vec<i32> =
                        (0..ELEMENTS_PER_THREADS).map(|k| k * THREADS + t).collect();
                    keys.shuffle(&mut rng);
                    for i in keys {
                        assert!(map.insert(i, to_value(&i)));
                    }
                });
            }
        });

        scope(|s| {
            for t in 0..(THREADS / 2) {
                s.spawn(move || {
                    let mut rng = rand::thread_rng();
                    let mut keys: Vec<i32> =
                        (0..ELEMENTS_PER_THREADS).map(|k| k * THREADS + t).collect();
                    keys.shuffle(&mut rng);
                    for i in keys {
                        assert_eq!(to_value(&i), *map.remove(&i).unwrap());
                    }
                });
            }
        });

        scope(|s| {
            for t in (THREADS / 2)..THREADS {
                s.spawn(move || {
                    let mut rng = rand::thread_rng();
                    let mut keys: Vec<i32> =
                        (0..ELEMENTS_PER_THREADS).map(|k| k * THREADS + t).collect();
                    keys.shuffle(&mut rng);
                    for i in keys {
                        assert_eq!(to_value(&i), *map.get(&i).unwrap());
                    }
                });
            }
        });
    }
}
