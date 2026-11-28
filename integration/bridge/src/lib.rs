//! Stable C ABI entry points used by the pinned Retrocycles source integration.
//!
//! The ABI deliberately transfers plain values rather than exposing Rust or C++
//! object layouts. New entry points must preserve that boundary and document
//! pointer ownership explicitly.

use arena_engine::coord::Coord;
use arena_engine::legacy_edges::{
    checked_half_edge_intersection, unchecked_half_edge_intersection,
};

/// A coordinate transferred by value across the C ABI.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArenaCoord {
    pub x: f32,
    pub y: f32,
}

impl From<ArenaCoord> for Coord {
    fn from(value: ArenaCoord) -> Self {
        Self::new(value.x, value.y)
    }
}

impl From<Coord> for ArenaCoord {
    fn from(value: Coord) -> Self {
        Self {
            x: value.x,
            y: value.y,
        }
    }
}

/// Calculates a checked half-edge intersection.
///
/// Returns `1` and writes the intersection on a hit. Returns `0` if the
/// segments do not intersect or `output` is null; in either case the output is
/// left untouched.
///
/// # Safety
///
/// A non-null `output` must be aligned and writable for one [`ArenaCoord`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_checked_half_edge_intersection(
    start: ArenaCoord,
    end: ArenaCoord,
    other_start: ArenaCoord,
    other_end: ArenaCoord,
    output: *mut ArenaCoord,
) -> u32 {
    if output.is_null() {
        return 0;
    }

    let Some(hit) = checked_half_edge_intersection(
        start.into(),
        end.into(),
        other_start.into(),
        other_end.into(),
    ) else {
        return 0;
    };

    // SAFETY: The caller guarantees writable storage and null was rejected.
    unsafe { output.write(hit.into()) };
    1
}

/// Calculates the original unchecked infinite-line intersection or its
/// near-parallel fallback.
///
/// A null output pointer is accepted and ignored.
///
/// # Safety
///
/// A non-null `output` must be aligned and writable for one [`ArenaCoord`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn arena_unchecked_half_edge_intersection(
    start: ArenaCoord,
    end: ArenaCoord,
    other_start: ArenaCoord,
    other_end: ArenaCoord,
    output: *mut ArenaCoord,
) {
    if output.is_null() {
        return;
    }

    let hit = unchecked_half_edge_intersection(
        start.into(),
        end.into(),
        other_start.into(),
        other_end.into(),
    );

    // SAFETY: The caller guarantees writable storage and null was rejected.
    unsafe { output.write(hit.into()) };
}

#[cfg(test)]
mod tests {
    use std::mem::{align_of, size_of};
    use std::ptr;

    use super::*;

    const SENTINEL: ArenaCoord = ArenaCoord { x: 91.0, y: -17.0 };

    fn point(x: f32, y: f32) -> ArenaCoord {
        ArenaCoord { x, y }
    }

    #[test]
    fn coordinate_has_the_expected_c_layout_size() {
        assert_eq!(size_of::<ArenaCoord>(), 2 * size_of::<f32>());
        assert_eq!(align_of::<ArenaCoord>(), align_of::<f32>());
    }

    #[test]
    fn checked_intersection_writes_a_crossing() {
        let mut output = SENTINEL;
        // SAFETY: `output` is aligned, initialized, and writable.
        let result = unsafe {
            arena_checked_half_edge_intersection(
                point(0.0, 0.0),
                point(2.0, 2.0),
                point(0.0, 2.0),
                point(2.0, 0.0),
                &mut output,
            )
        };

        assert_eq!(result, 1);
        assert_eq!(output, point(1.0, 1.0));
    }

    #[test]
    fn checked_miss_leaves_output_untouched() {
        let mut output = SENTINEL;
        // SAFETY: `output` is aligned, initialized, and writable.
        let result = unsafe {
            arena_checked_half_edge_intersection(
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(2.0, 1.0),
                point(2.0, -1.0),
                &mut output,
            )
        };

        assert_eq!(result, 0);
        assert_eq!(output, SENTINEL);
    }

    #[test]
    fn null_outputs_are_rejected_without_dereferencing() {
        // SAFETY: Null is an explicitly supported input for both functions.
        unsafe {
            assert_eq!(
                arena_checked_half_edge_intersection(
                    point(0.0, 0.0),
                    point(2.0, 2.0),
                    point(0.0, 2.0),
                    point(2.0, 0.0),
                    ptr::null_mut(),
                ),
                0
            );
            arena_unchecked_half_edge_intersection(
                point(0.0, 0.0),
                point(2.0, 2.0),
                point(0.0, 2.0),
                point(2.0, 0.0),
                ptr::null_mut(),
            );
        }
    }
}
