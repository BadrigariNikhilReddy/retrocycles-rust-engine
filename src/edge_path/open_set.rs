//! Indexed minimum heap matching the path search's original `tHeap`.
//! Source: Armagetron Advanced, `src/tools/tHeap.cpp` and `tList.h`.
//! Copyright (C) 2000 Manuel Moos. GPL-2.0-or-later.

use super::Edge;

#[derive(Clone, Copy)]
struct Entry {
    edge: Edge,
    length: f32,
}

pub(super) struct OpenSet {
    entries: Vec<Entry>,
    positions: Vec<usize>,
}

impl OpenSet {
    const ABSENT: usize = usize::MAX;

    pub(super) fn new(edge_count: usize) -> Self {
        Self {
            entries: Vec::new(),
            positions: vec![Self::ABSENT; edge_count],
        }
    }

    /// Insert an edge or decrease its existing estimated path length.
    pub(super) fn offer(&mut self, edge: Edge, length: f32) {
        let slot = edge.slot();
        let mut position = self.positions[slot];
        if position == Self::ABSENT {
            position = self.entries.len();
            self.positions[slot] = position;
            self.entries.push(Entry { edge, length });
        } else {
            debug_assert!(length < self.entries[position].length);
            self.entries[position].length = length;
        }
        while position > 0 {
            let parent = (position - 1) / 2;
            if self.entries[parent].length <= length {
                break;
            }
            self.swap(position, parent);
            position = parent;
        }
    }

    pub(super) fn pop(&mut self) -> Option<(Edge, f32)> {
        if self.entries.is_empty() {
            return None;
        }
        let first = self.entries.swap_remove(0);
        self.positions[first.edge.slot()] = Self::ABSENT;
        if let Some(root) = self.entries.first() {
            self.positions[root.edge.slot()] = 0;
        }

        let mut position = 0;
        while position < self.entries.len() / 2 {
            let left = position * 2 + 1;
            let right = left + 1;
            // Original SwapUp chooses the right child on equal costs. Equal
            // parent and child lengths stay in place.
            let child = if right < self.entries.len()
                && self.entries[right].length <= self.entries[left].length
            {
                right
            } else {
                left
            };
            if self.entries[position].length <= self.entries[child].length {
                break;
            }
            self.swap(position, child);
            position = child;
        }
        Some((first.edge, first.length))
    }

    fn swap(&mut self, a: usize, b: usize) {
        self.entries.swap(a, b);
        self.positions[self.entries[a].edge.slot()] = a;
        self.positions[self.entries[b].edge.slot()] = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(slot: usize) -> Edge {
        Edge {
            face: slot / 3,
            index: slot % 3,
        }
    }

    #[test]
    fn equal_children_prefer_the_right_and_equal_parent_stays_in_place() {
        let mut heap = OpenSet::new(5);
        for (slot, length) in [1.0, 5.0, 8.0, 5.0, 9.0].into_iter().enumerate() {
            heap.offer(edge(slot), length);
        }
        heap.offer(edge(2), 5.0);
        for (slot, length) in [(0, 1.0), (2, 5.0), (3, 5.0), (1, 5.0), (4, 9.0)] {
            assert_eq!(heap.pop(), Some((edge(slot), length)));
        }
        assert_eq!(heap.pop(), None);
    }

    #[test]
    fn repeated_decreases_update_the_same_entry_after_heap_swaps() {
        let mut heap = OpenSet::new(5);
        for (slot, length) in [1.0, 2.0, 3.0, 4.0, 5.0].into_iter().enumerate() {
            heap.offer(edge(slot), length);
        }
        heap.offer(edge(4), 0.75);
        assert_eq!(heap.pop(), Some((edge(4), 0.75)));
        heap.offer(edge(3), 0.5);
        heap.offer(edge(3), 0.25);
        assert_eq!(heap.pop(), Some((edge(3), 0.25)));
        for (slot, length) in [(0, 1.0), (1, 2.0), (2, 3.0)] {
            assert_eq!(heap.pop(), Some((edge(slot), length)));
        }
        assert_eq!(heap.pop(), None);
    }
}
