//! Planar arena geometry and heading constraints.

use crate::coord::{Coord, EPS};

/// A set of allowed headings for motion on a planar arena.
#[derive(Clone, Debug)]
pub struct WindingAxes {
    pub number: usize,
    pub normalize: bool,
    pub directions: Vec<Coord>,
}

impl WindingAxes {
    pub fn default_grid() -> Self {
        Self {
            number: 4,
            normalize: true,
            directions: Vec::new(),
        }
    }

    /// The engine falls back to its four-way default when asked to install
    /// fewer than one winding direction.
    pub fn winding_count(&self) -> usize {
        if self.number < 1 { 4 } else { self.number }
    }

    /// Port of `eAxis::GetDirection`, including generated default axes,
    /// normalization, and snapping near-zero components to zero.
    pub fn get_direction(&self, winding: i32) -> Coord {
        let count = self.winding_count();
        let index = winding.rem_euclid(count as i32) as usize;
        let mut direction = if let Some(direction) = self.directions.get(index).copied() {
            direction
        } else {
            let angle = (std::f64::consts::TAU * (count - index - 1) as f64 / count as f64) as f32;
            Coord::new(angle.cos(), angle.sin())
        };
        if !self.directions.is_empty() && self.normalize {
            direction.normalize();
        }
        if direction.x.abs() < EPS {
            direction.x = 0.0;
        }
        if direction.y.abs() < EPS {
            direction.y = 0.0;
        }
        direction
    }

    /// Port of `eAxis::Turn`: positive turns advance one winding index.
    pub fn turn(&self, winding: i32, direction: i32) -> i32 {
        let count = self.winding_count() as i32;
        (winding + direction.clamp(-1, 1) + count).rem_euclid(count)
    }

    /// Return the winding whose direction is nearest to `direction`.
    pub fn direction_winding(&self, direction: Coord) -> i32 {
        let target_angle = direction.y.atan2(direction.x);
        let mut nearest = 0;
        let mut best_difference = f32::INFINITY;
        for winding in 0..self.winding_count() {
            let axis = self.get_direction(winding as i32);
            let axis_angle = axis.y.atan2(axis.x);
            let difference = (axis_angle - target_angle + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            if difference.abs() < best_difference {
                nearest = winding as i32;
                best_difference = difference.abs();
            }
        }
        nearest
    }
}

/// Initial position and heading for an arena participant.
#[derive(Clone, Copy, Debug)]
pub struct SpawnPoint {
    pub position: Coord,
    pub direction: Coord,
}

/// A planar wall segment with optional height for presentation.
#[derive(Clone, Copy, Debug)]
pub struct WallSegment {
    pub start: Coord,
    pub end: Coord,
    pub height: f32,
    pub obstacle: bool,
}

/// A stationary circle whose radius changes at a constant rate.
#[derive(Clone, Copy, Debug)]
pub struct ExpandingCircle {
    pub center: Coord,
    pub radius_at_reference: f32,
    pub expansion_speed: f32,
    pub reference_time: f32,
}

impl ExpandingCircle {
    /// Find the earliest time when a linear sweep touches the changing circle.
    /// Starting inside the circle counts as contact at the start of the sweep.
    pub fn entry_time(
        &self,
        start: Coord,
        end: Coord,
        start_time: f32,
        end_time: f32,
    ) -> Option<f32> {
        if self.radius_at_reference < 0.0
            || end_time < start_time
            || ![
                start_time,
                end_time,
                start.x,
                start.y,
                end.x,
                end.y,
                self.center.x,
                self.center.y,
                self.reference_time,
                self.radius_at_reference,
                self.expansion_speed,
            ]
            .into_iter()
            .all(f32::is_finite)
        {
            return None;
        }
        let start_time = f64::from(start_time);
        let end_time = f64::from(end_time);
        let expansion = f64::from(self.expansion_speed);
        let reference = f64::from(self.reference_time);
        let radius = f64::from(self.radius_at_reference);
        let mut first = start_time;
        let mut last = end_time;
        if expansion > 0.0 {
            first = first.max(reference - radius / expansion);
        } else if expansion < 0.0 {
            last = last.min(reference - radius / expansion);
        } else if radius == 0.0 {
            return None;
        }
        if last < first || (expansion < 0.0 && first >= reference - radius / expansion) {
            return None;
        }
        let duration = end_time - start_time;
        let first_ratio = if duration > 0.0 {
            (first - start_time) / duration
        } else {
            0.0
        };
        let span_ratio = if duration > 0.0 {
            (last - first) / duration
        } else {
            0.0
        };
        let dx = f64::from(end.x) - f64::from(start.x);
        let dy = f64::from(end.y) - f64::from(start.y);
        let offset_x = f64::from(start.x) - f64::from(self.center.x) + dx * first_ratio;
        let offset_y = f64::from(start.y) - f64::from(self.center.y) + dy * first_ratio;
        let span_x = dx * span_ratio;
        let span_y = dy * span_ratio;
        let radius_start = (radius + expansion * (first - reference)).max(0.0);
        let radius_span = expansion * (last - first);
        // Solve for the contact fraction along the clipped sweep. Work in f64
        // so small contact time differences remain distinguishable at speed.
        let a = span_x * span_x + span_y * span_y - radius_span * radius_span;
        let b = 2.0 * (offset_x * span_x + offset_y * span_y - radius_start * radius_span);
        let c = offset_x * offset_x + offset_y * offset_y - radius_start * radius_start;
        let ratio = if c <= 0.0 {
            Some(0.0)
        } else if a == 0.0 {
            let root = -c / b;
            (0.0..=1.0).contains(&root).then_some(root)
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant < 0.0 {
                None
            } else {
                let q = -0.5 * (b + discriminant.sqrt().copysign(b));
                [q / a, c / q]
                    .into_iter()
                    .filter(|value| (0.0..=1.0).contains(value))
                    .min_by(f64::total_cmp)
            }
        };
        Some((first + (last - first) * ratio?) as f32)
    }
}
