//! Small bounded FIFO cache with explicit eviction (stage 56 cache discipline).
use std::collections::{HashMap, VecDeque};

pub struct BoundedCache<K, V> {
    cap: usize,
    map: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K: std::hash::Hash + Eq + Clone, V> BoundedCache<K, V> {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
    pub fn contains_key(&self, k: &K) -> bool {
        self.map.contains_key(k)
    }
    pub fn get(&self, k: &K) -> Option<&V> {
        self.map.get(k)
    }
    pub fn insert(&mut self, k: K, v: V) {
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.map.entry(k.clone()) {
            entry.insert(v);
            return;
        }
        while self.map.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            } else {
                break;
            }
        }
        self.order.push_back(k.clone());
        self.map.insert(k, v);
    }
    pub fn evictions_needed(&self) -> usize {
        self.map.len().saturating_sub(self.cap)
    }
}
