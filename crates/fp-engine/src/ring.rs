//! Fixed-capacity ring buffer: the newest value pushes out the oldest (spec §6.1).

use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct Ring<T> {
    buf: VecDeque<T>,
    cap: usize,
}

impl<T> Ring<T> {
    /// A capacity of 0 is treated as 1.
    pub fn with_capacity(cap: usize) -> Self {
        let cap = cap.max(1);
        Self { buf: VecDeque::with_capacity(cap), cap }
    }

    pub fn push(&mut self, value: T) {
        if self.buf.len() == self.cap {
            self.buf.pop_front();
        }
        self.buf.push_back(value);
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn latest(&self) -> Option<&T> {
        self.buf.back()
    }

    /// Oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.buf.iter()
    }

    /// The newest `n` values, oldest first.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = &T> {
        self.buf.iter().skip(self.buf.len().saturating_sub(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_oldest_when_full() {
        let mut r = Ring::with_capacity(3);
        for i in 1..=5 {
            r.push(i);
        }
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), vec![3, 4, 5]);
        assert_eq!(r.latest(), Some(&5));
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn recent_returns_newest_in_order() {
        let mut r = Ring::with_capacity(10);
        for i in 0..6 {
            r.push(i);
        }
        assert_eq!(r.recent(2).copied().collect::<Vec<_>>(), vec![4, 5]);
        assert_eq!(r.recent(99).count(), 6);
    }

    #[test]
    fn zero_capacity_still_holds_one() {
        let mut r = Ring::with_capacity(0);
        r.push('a');
        r.push('b');
        assert_eq!(r.capacity(), 1);
        assert_eq!(r.iter().copied().collect::<String>(), "b");
    }
}
