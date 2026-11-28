//! Fixed simulation clock. Rendering can advance zero or more ticks per frame.

pub const TICKS_PER_SECOND: u32 = 120;
pub const TICK_SECONDS: f32 = 1.0 / TICKS_PER_SECOND as f32;

#[derive(Default)]
pub struct TickClock {
    pending_ticks: f64,
}

impl TickClock {
    /// Convert elapsed wall time to full ticks, carrying forward fractional time.
    /// Cap catch-up after a long pause to keep the window responsive.
    pub fn consume(&mut self, seconds: f64) -> u32 {
        if seconds.is_finite() && seconds > 0.0 {
            self.pending_ticks += seconds.min(0.25) * f64::from(TICKS_PER_SECOND);
        }
        let ticks = self.pending_ticks.floor() as u32;
        self.pending_ticks -= f64::from(ticks);
        ticks
    }
}
