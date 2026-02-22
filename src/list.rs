use crate::concurrent_map::ConcurrentMap;
use crate::pointers::{Atomic, Shared};
use std::cmp::Ordering::*;
use std::sync::atomic::Ordering;

#[cfg(feature = "cas-stats")]
use std::sync::atomic::AtomicU64;

#[cfg(feature = "cas-stats")]
static CAS_INSERT_SUCCESS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "cas-stats")]
static CAS_INSERT_FAILURE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "cas-stats")]
static CAS_CLEANUP_SUCCESS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "cas-stats")]
static CAS_CLEANUP_FAILURE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "cas-stats")]
static CAS_REMOVE_SUCCESS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "cas-stats")]
static CAS_REMOVE_FAILURE: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "cas-stats")]
pub fn print_cas_stats() {
    let insert_success = CAS_INSERT_SUCCESS.load(Ordering::Relaxed);
    let insert_failure = CAS_INSERT_FAILURE.load(Ordering::Relaxed);
    let cleanup_success = CAS_CLEANUP_SUCCESS.load(Ordering::Relaxed);
    let cleanup_failure = CAS_CLEANUP_FAILURE.load(Ordering::Relaxed);
    let remove_success = CAS_REMOVE_SUCCESS.load(Ordering::Relaxed);
    let remove_failure = CAS_REMOVE_FAILURE.load(Ordering::Relaxed);

    let total_success = insert_success + cleanup_success + remove_success;
    let total_failure = insert_failure + cleanup_failure + remove_failure;
    let total = total_success + total_failure;

    println!("\n=== CAS Statistics ===");
    println!("Insert CAS:  {} success, {} failure ({:.2}% success rate)",
             insert_success, insert_failure,
             if insert_success + insert_failure > 0 {
                 100.0 * insert_success as f64 / (insert_success + insert_failure) as f64
             } else { 0.0 });
    println!("Cleanup CAS: {} success, {} failure ({:.2}% success rate)",
             cleanup_success, cleanup_failure,
             if cleanup_success + cleanup_failure > 0 {
                 100.0 * cleanup_success as f64 / (cleanup_success + cleanup_failure) as f64
             } else { 0.0 });
    println!("Remove CAS:  {} success, {} failure ({:.2}% success rate)",
             remove_success, remove_failure,
             if remove_success + remove_failure > 0 {
                 100.0 * remove_success as f64 / (remove_success + remove_failure) as f64
             } else { 0.0 });
    println!("Total:       {} success, {} failure ({:.2}% overall success rate)",
             total_success, total_failure,
             if total > 0 { 100.0 * total_success as f64 / total as f64 } else { 0.0 });
}

struct Node<K, V> {
    /// Mark: tag(), Tag: not needed
    next: Atomic<Node<K, V>>,
    key: K,
    value: V,
}

struct List<K, V> {
    head: Atomic<Node<K, V>>,
}

impl<K, V> Default for List<K, V>
where
    K: Ord + 'static,
    V: 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> Node<K, V> {
    /// Creates a new node.
    #[inline]
    fn new(key: K, value: V) -> Self {
        Self {
            next: Atomic::null(),
            key,
            value,
        }
    }
}

struct Cursor<K, V> {
    prev: *const Atomic<Node<K, V>>,
    // Tag of `curr` should always be zero so when `curr` is stored in a `prev`, we don't store a
    // marked pointer and cause cleanup to fail.
    curr: Shared<Node<K, V>>,
}

impl<K, V> Cursor<K, V>
where
    K: Ord,
{
    /// Creates the head cursor.
    #[inline]
    pub fn head(head: &Atomic<Node<K, V>>) -> Cursor<K, V> {
        Self {
            prev: head,
            curr: head.load(Ordering::Acquire),
        }
    }
}

impl<K, V> List<K, V>
where
    K: Ord + 'static,
    V: 'static,
{
    /// Creates a new list.
    #[inline]
    pub fn new() -> Self {
        List {
            head: Atomic::null(),
        }
    }

    /// Clean up a chain of logically removed nodes in each traversal.
    #[inline]
    fn find_harris(&self, key: &K) -> Result<(bool, Cursor<K, V>), ()> {
        // Finding phase
        // - cursor.curr: first unmarked node w/ key >= search key (4)
        // - cursor.prev: the ref of .next in previous unmarked node (1 -> 2)
        // 1 -> 2 -x-> 3 -x-> 4 -> 5 -> ∅  (search key: 4)
        let mut cursor = Cursor::head(&self.head);
        let mut prev_next = cursor.curr;
        let found = loop {
            let Some(curr_node) = (unsafe { cursor.curr.as_ref() }) else {
                break false;
            };
            let next = curr_node.next.load(Ordering::Acquire);

            // - finding stage is done if cursor.curr advancement stops
            // - advance cursor.curr if (.next is marked) || (cursor.curr < key)
            // - stop cursor.curr if (not marked) && (cursor.curr >= key)
            // - advance cursor.prev if not marked

            if next.tag() != 0 {
                // We add a 0 tag here so that `self.curr`s tag is always 0.
                cursor.curr = next.with_tag(0);
                continue;
            }

            match curr_node.key.cmp(key) {
                Less => {
                    cursor.curr = next;
                    cursor.prev = &curr_node.next;
                    prev_next = next;
                }
                Equal => break true,
                Greater => break false,
            }
        };

        // If prev and curr WERE adjacent, no need to clean up
        if prev_next == cursor.curr {
            return Ok((found, cursor));
        }

        // cleanup marked nodes between prev and curr
        #[cfg(feature = "cas-acquire")]
        let cleanup_result = unsafe { &*cursor.prev }
            .compare_exchange(prev_next, cursor.curr, Ordering::Release, Ordering::Acquire);
        #[cfg(not(feature = "cas-acquire"))]
        let cleanup_result = unsafe { &*cursor.prev }
            .compare_exchange(prev_next, cursor.curr, Ordering::Release, Ordering::Relaxed);

        match cleanup_result {
            Ok(_) => {
                #[cfg(feature = "cas-stats")]
                CAS_CLEANUP_SUCCESS.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                #[cfg(feature = "cas-stats")]
                CAS_CLEANUP_FAILURE.fetch_add(1, Ordering::Relaxed);
                return Err(());
            }
        }

        Ok((found, cursor))
    }

    /// Clean up a single logically removed node in each traversal.
    #[inline]
    fn find_harris_michael(&self, key: &K) -> Result<(bool, Cursor<K, V>), ()> {
        let mut cursor = Cursor::head(&self.head);
        loop {
            debug_assert_eq!(cursor.curr.tag(), 0);

            let Some(curr_node) = (unsafe { cursor.curr.as_ref() }) else {
                return Ok((false, cursor));
            };
            let mut next = curr_node.next.load(Ordering::Acquire);

            // NOTE: original version aborts here if self.prev is tagged

            if next.tag() != 0 {
                next = next.with_tag(0);
                #[cfg(feature = "cas-acquire")]
                let cleanup_result = unsafe { &*cursor.prev }
                    .compare_exchange(cursor.curr, next, Ordering::Release, Ordering::Acquire);
                #[cfg(not(feature = "cas-acquire"))]
                let cleanup_result = unsafe { &*cursor.prev }
                    .compare_exchange(cursor.curr, next, Ordering::Release, Ordering::Relaxed);

                match cleanup_result {
                    Ok(_) => {
                        #[cfg(feature = "cas-stats")]
                        CAS_CLEANUP_SUCCESS.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(_) => {
                        #[cfg(feature = "cas-stats")]
                        CAS_CLEANUP_FAILURE.fetch_add(1, Ordering::Relaxed);
                        return Err(());
                    }
                }
                cursor.curr = next;
                continue;
            }

            match curr_node.key.cmp(key) {
                Less => {
                    cursor.prev = &curr_node.next;
                    cursor.curr = next;
                }
                Equal => return Ok((true, cursor)),
                Greater => return Ok((false, cursor)),
            }
        }
    }

    /// Gotta go fast. Doesn't fail.
    #[inline]
    fn find_harris_herlihy_shavit(&self, key: &K) -> Result<(bool, Cursor<K, V>), ()> {
        let mut cursor = Cursor::head(&self.head);
        Ok(loop {
            let Some(curr_node) = (unsafe { cursor.curr.as_ref() }) else {
                break (false, cursor);
            };
            let next = curr_node.next.load(Ordering::Acquire);
            match curr_node.key.cmp(key) {
                Less => {
                    cursor.curr = next.with_tag(0);
                    continue;
                }
                Equal => break (next.tag() == 0, cursor),
                Greater => break (false, cursor),
            }
        })
    }

    #[inline]
    fn get<F>(&self, key: &K, find: F) -> Option<&'static V>
    where
        F: Fn(&Self, &K) -> Result<(bool, Cursor<K, V>), ()>,
    {
        loop {
            let Ok((found, cursor)) = find(self, key) else {
                continue;
            };
            if found {
                return unsafe { cursor.curr.as_ref().map(|n| &n.value) };
            }
            return None;
        }
    }

    #[inline]
    fn insert<F>(&self, key: K, value: V, find: F) -> bool
    where
        F: Fn(&Self, &K) -> Result<(bool, Cursor<K, V>), ()>,
    {
        let mut node = Box::new(Node::new(key, value));
        loop {
            let Ok((found, mut cursor)) = find(self, &node.key) else {
                continue;
            };
            if found {
                return false;
            }

            // Store: Relaxed → Release (controlled by release-stores feature)
            #[cfg(feature = "release-stores")]
            node.next.store(cursor.curr, Ordering::Release);
            #[cfg(not(feature = "release-stores"))]
            node.next.store(cursor.curr, Ordering::Relaxed);

            // CAS failure: Relaxed → Acquire (controlled by cas-acquire feature)
            #[cfg(feature = "cas-acquire")]
            let result = unsafe { &*cursor.prev }.compare_exchange(
                cursor.curr,
                node,
                Ordering::Release,
                Ordering::Acquire,
            );
            #[cfg(not(feature = "cas-acquire"))]
            let result = unsafe { &*cursor.prev }.compare_exchange(
                cursor.curr,
                node,
                Ordering::Release,
                Ordering::Relaxed,
            );

            match result {
                Ok(node) => {
                    #[cfg(feature = "cas-stats")]
                    CAS_INSERT_SUCCESS.fetch_add(1, Ordering::Relaxed);
                    cursor.curr = node;
                    return true;
                }
                Err(e) => {
                    #[cfg(feature = "cas-stats")]
                    CAS_INSERT_FAILURE.fetch_add(1, Ordering::Relaxed);
                    node = e.new;
                }
            }
        }
    }

    #[inline]
    fn remove<F>(&self, key: &K, find: F) -> Option<&'static V>
    where
        F: Fn(&Self, &K) -> Result<(bool, Cursor<K, V>), ()>,
    {
        loop {
            let Ok((found, cursor)) = find(self, key) else {
                continue;
            };
            if !found {
                return None;
            }

            let curr_node = unsafe { cursor.curr.deref() };

            let next = curr_node.next.fetch_or(1, Ordering::AcqRel);
            if next.tag() == 1 {
                continue;
            }

            #[cfg(feature = "cas-acquire")]
            let remove_result = unsafe { &*cursor.prev }.compare_exchange(
                cursor.curr,
                next,
                Ordering::Release,
                Ordering::Acquire,
            );
            #[cfg(not(feature = "cas-acquire"))]
            let remove_result = unsafe { &*cursor.prev }.compare_exchange(
                cursor.curr,
                next,
                Ordering::Release,
                Ordering::Relaxed,
            );

            #[cfg(feature = "cas-stats")]
            match remove_result {
                Ok(_) => CAS_REMOVE_SUCCESS.fetch_add(1, Ordering::Relaxed),
                Err(_) => CAS_REMOVE_FAILURE.fetch_add(1, Ordering::Relaxed),
            };

            return Some(&curr_node.value);
        }
    }

    #[inline]
    pub fn harris_get(&self, key: &K) -> Option<&'static V> {
        self.get(key, Self::find_harris)
    }

    #[inline]
    pub fn harris_insert(&self, key: K, value: V) -> bool {
        self.insert(key, value, Self::find_harris)
    }

    #[inline]
    pub fn harris_remove(&self, key: &K) -> Option<&'static V> {
        self.remove(key, Self::find_harris)
    }

    #[inline]
    pub fn harris_michael_get(&self, key: &K) -> Option<&'static V> {
        self.get(key, Self::find_harris_michael)
    }

    #[inline]
    pub fn harris_michael_insert(&self, key: K, value: V) -> bool {
        self.insert(key, value, Self::find_harris_michael)
    }

    #[inline]
    pub fn harris_michael_remove(&self, key: &K) -> Option<&'static V> {
        self.remove(key, Self::find_harris_michael)
    }

    #[inline]
    pub fn harris_herlihy_shavit_get(&self, key: &K) -> Option<&'static V> {
        self.get(key, Self::find_harris_herlihy_shavit)
    }
}

#[derive(Default)]
pub struct HList<K: Ord + 'static, V: 'static> {
    inner: List<K, V>,
}

impl<K, V> ConcurrentMap<K, V> for HList<K, V>
where
    K: Ord + 'static,
    V: 'static,
{
    fn new() -> Self {
        HList { inner: List::new() }
    }

    #[inline(always)]
    fn get(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_get(key)
    }
    #[inline(always)]
    fn insert(&self, key: K, value: V) -> bool {
        self.inner.harris_insert(key, value)
    }
    #[inline(always)]
    fn remove(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_remove(key)
    }
}

#[derive(Default)]
pub struct HMList<K: Ord + 'static, V: 'static> {
    inner: List<K, V>,
}

impl<K, V> ConcurrentMap<K, V> for HMList<K, V>
where
    K: Ord + 'static,
    V: 'static,
{
    fn new() -> Self {
        HMList { inner: List::new() }
    }

    #[inline(always)]
    fn get(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_michael_get(key)
    }
    #[inline(always)]
    fn insert(&self, key: K, value: V) -> bool {
        self.inner.harris_michael_insert(key, value)
    }
    #[inline(always)]
    fn remove(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_michael_remove(key)
    }
}

#[derive(Default)]
pub struct HHSList<K: Ord + 'static, V: 'static> {
    inner: List<K, V>,
}

impl<K, V> ConcurrentMap<K, V> for HHSList<K, V>
where
    K: Ord + 'static,
    V: 'static,
{
    fn new() -> Self {
        HHSList { inner: List::new() }
    }

    #[inline(always)]
    fn get(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_herlihy_shavit_get(key)
    }
    #[inline(always)]
    fn insert(&self, key: K, value: V) -> bool {
        self.inner.harris_insert(key, value)
    }
    #[inline(always)]
    fn remove(&self, key: &K) -> Option<&'static V> {
        self.inner.harris_remove(key)
    }
}

#[test]
fn smoke_h_list() {
    crate::concurrent_map::tests::smoke::<_, HList<i32, String>, _>(&i32::to_string);
}

#[test]
fn smoke_hm_list() {
    crate::concurrent_map::tests::smoke::<_, HMList<i32, String>, _>(&i32::to_string);
}

#[test]
fn smoke_hhs_list() {
    crate::concurrent_map::tests::smoke::<_, HHSList<i32, String>, _>(&i32::to_string);
}
