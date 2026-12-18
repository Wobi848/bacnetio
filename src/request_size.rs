//! How many objects one ReadPropertyMultiple asks a device for, learned from the requests that got
//! no answer. One lost packet must not cut the size for good, so after a while the next larger one
//! is tried again; a size that failed twice is the device's, and is left alone.

use std::collections::BTreeMap;

use crate::limits::MOST_POINTS;

/// Answered requests of the remembered size in a row before a larger one is tried.
const ANSWERS_BEFORE_GROWING: u32 = 4;
/// Failures after which a size, and every size above it, is not tried again.
const FAILURES_THAT_RULE_OUT: u32 = 2;

#[derive(Debug, Clone)]
pub struct RequestSize {
    most: usize,
    answered: u32,
    failures: BTreeMap<usize, u32>,
}

impl Default for RequestSize {
    fn default() -> Self {
        RequestSize {
            most: MOST_POINTS,
            answered: 0,
            failures: BTreeMap::new(),
        }
    }
}

impl RequestSize {
    /// The most objects to ask for in one request.
    pub fn most(&self) -> usize {
        self.most
    }

    /// A request of `size` objects was answered. Only one of the full size says anything about a
    /// larger one: the remainder at the end of a list does not count.
    pub fn answered(&mut self, size: usize) {
        if size != self.most {
            return;
        }
        self.answered += 1;
        if self.answered < ANSWERS_BEFORE_GROWING {
            return;
        }
        self.answered = 0;
        let larger = (self.most * 2).min(MOST_POINTS);
        let ruled_out = self
            .failures
            .iter()
            .any(|(&size, &times)| times >= FAILURES_THAT_RULE_OUT && larger >= size);
        if !ruled_out {
            self.most = larger;
        }
    }

    /// A request of `size` objects got no answer, and smaller ones then got all of its objects:
    /// half of it is the size from now on. A silent device or a single object without an answer
    /// says nothing about a size and is not told here.
    pub fn halved(&mut self, size: usize) {
        *self.failures.entry(size).or_default() += 1;
        self.most = (size / 2).max(1);
        self.answered = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(size: &mut RequestSize, times: u32) {
        for _ in 0..times {
            size.answered(size.most());
        }
    }

    #[test]
    fn a_size_that_failed_once_is_tried_again_after_four_answers() {
        let mut size = RequestSize::default();
        size.halved(10);
        assert_eq!(size.most(), 5);
        answered(&mut size, 3);
        assert_eq!(size.most(), 5);
        answered(&mut size, 1);
        assert_eq!(size.most(), 10);
    }

    #[test]
    fn a_size_that_failed_twice_is_not_tried_again() {
        let mut size = RequestSize::default();
        size.halved(10);
        answered(&mut size, 4);
        size.halved(10);
        answered(&mut size, 20);
        assert_eq!(size.most(), 5);
    }

    #[test]
    fn the_remainder_of_a_list_is_neither_remembered_nor_counted() {
        let mut size = RequestSize::default();
        size.halved(10);
        for _ in 0..20 {
            size.answered(2);
        }
        assert_eq!(size.most(), 5);
    }

    #[test]
    fn a_small_size_grows_back_step_by_step_up_to_the_most() {
        let mut size = RequestSize::default();
        size.halved(4);
        assert_eq!(size.most(), 2);
        for expected in [4, 8, 16, 16] {
            answered(&mut size, 4);
            assert_eq!(size.most(), expected.min(MOST_POINTS));
        }
    }
}
