//! Reusable input state for controls with pressed and released states.

use std::collections::{HashSet, VecDeque};
use std::hash::Hash;

/// Track held controls and the ordered press events that have yet to be consumed.
#[derive(Clone, Debug)]
pub struct DigitalInput<K: Copy + Eq + Hash> {
    held: HashSet<K>,
    presses: VecDeque<K>,
}

impl<K: Copy + Eq + Hash> Default for DigitalInput<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Eq + Hash> DigitalInput<K> {
    pub fn new() -> Self {
        Self {
            held: HashSet::new(),
            presses: VecDeque::new(),
        }
    }

    /// Enqueue a press when a control transitions from released to held.
    /// A platform repeat never generates a new press.
    pub fn press(&mut self, key: K, repeat: bool) {
        if !repeat && self.held.insert(key) {
            self.presses.push_back(key);
        }
    }

    /// Release the control. A pending press survives even a very short tap.
    pub fn release(&mut self, key: K) {
        self.held.remove(&key);
    }

    /// Reset input state, for example when a window loses focus.
    pub fn clear(&mut self) {
        self.held.clear();
        self.clear_presses();
    }

    pub fn is_held(&self, key: K) -> bool {
        self.held.contains(&key)
    }

    pub fn is_pressed(&self, key: K) -> bool {
        self.presses.contains(&key)
    }

    /// Iterate currently held controls in unspecified order.
    pub fn held(&self) -> impl Iterator<Item = K> + '_ {
        self.held.iter().copied()
    }

    pub fn peek_press(&self) -> Option<K> {
        self.presses.front().copied()
    }

    pub fn pop_press(&mut self) -> Option<K> {
        self.presses.pop_front()
    }

    /// Discard pending presses while retaining the held controls.
    pub fn clear_presses(&mut self) {
        self.presses.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::DigitalInput;

    #[test]
    fn preserves_taps_in_order_without_repeat_events() {
        let mut input = DigitalInput::default();
        input.press('a', false);
        input.press('a', false);
        input.press('a', true);
        input.release('a');
        input.press('b', false);
        input.press('a', false);
        input.release('a');

        assert!(!input.is_held('a'));
        assert!(input.is_pressed('a'));
        assert_eq!(input.peek_press(), Some('a'));
        assert_eq!(input.pop_press(), Some('a'));
        assert_eq!(input.pop_press(), Some('b'));
        assert_eq!(input.pop_press(), Some('a'));
        assert_eq!(input.pop_press(), None);
        assert_eq!(input.held().collect::<Vec<_>>(), ['b']);

        input.press('c', false);
        input.clear_presses();
        assert!(input.is_held('c'));
        assert!(!input.is_pressed('c'));

        input.clear();
        input.press('b', true);
        assert!(input.held().next().is_none());
        assert_eq!(input.peek_press(), None);
    }
}
