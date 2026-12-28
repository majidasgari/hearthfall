//! Fixed-timestep accumulator for the client (20 simulation ticks per second).

/// Milliseconds of accumulated sim time per tick at `speed_permille == 1000`.
const MS_PER_TICK: u64 = 50;
/// At most this many ticks are emitted by a single `advance` call.
const MAX_TICKS_PER_CALL: u64 = 4;
/// Accumulated time is clamped below this many milliseconds.
const MAX_ACC_MS: u64 = 199;

/// Accumulates wall-clock milliseconds and releases fixed 50 ms ticks.
#[derive(Debug, Clone)]
pub struct FixedClock {
    pub speed_permille: u32,
    pub tick: u32,
    acc_ms: u64,
}

impl FixedClock {
    /// Creates a clock at normal speed (1000 permille) with no elapsed time.
    pub fn new() -> Self {
        Self {
            speed_permille: 1000,
            tick: 0,
            acc_ms: 0,
        }
    }

    /// Adds `dt_ms` of real time and returns the number of 50 ms simulation
    /// ticks that became due (0..=4), advancing `tick` by the same amount.
    pub fn advance(&mut self, dt_ms: u32) -> u32 {
        let gained = u64::from(dt_ms) * u64::from(self.speed_permille) / 1000;
        self.acc_ms = self.acc_ms.saturating_add(gained);
        let ticks = (self.acc_ms / MS_PER_TICK).min(MAX_TICKS_PER_CALL) as u32;
        self.acc_ms -= u64::from(ticks) * MS_PER_TICK;
        self.acc_ms = self.acc_ms.min(MAX_ACC_MS);
        self.tick = self.tick.saturating_add(ticks);
        ticks
    }

    /// Interpolation alpha for the time elapsed since the last tick, in 0..=255.
    ///
    /// At the instant a tick has run the alpha is 0 (render the previous
    /// tick's positions) and it grows towards 255 as the next tick approaches.
    /// A stalled accumulator clamps to 255 so entities are never left behind.
    pub fn interp_alpha(&self) -> u8 {
        let scaled = self.acc_ms.saturating_mul(255) / MS_PER_TICK;
        scaled.min(255) as u8
    }
}

impl Default for FixedClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(clock: &mut FixedClock, frames: &[u32]) -> u32 {
        frames.iter().map(|&ms| clock.advance(ms)).sum()
    }

    #[test]
    fn sixty_sixteen_ms_frames_give_nineteen_ticks() {
        let mut clock = FixedClock::new();
        let frames = [16u32; 60];
        let total = run(&mut clock, &frames);
        assert_eq!(total, 19);
        assert_eq!(clock.tick, 19);
    }

    #[test]
    fn one_second_of_sixteen_and_seventeen_ms_frames_gives_twenty_ticks() {
        let mut clock = FixedClock::new();
        let mut frames = vec![16u32; 20];
        frames.extend([17u32; 40]);
        let total = run(&mut clock, &frames);
        assert_eq!(total, 20);
        assert_eq!(clock.tick, 20);
        assert_eq!(frames.iter().sum::<u32>(), 1000);
    }

    #[test]
    fn one_thousand_twenty_four_ms_gives_twenty_ticks() {
        let mut clock = FixedClock::new();
        let frames = [16u32; 64];
        let total = run(&mut clock, &frames);
        assert_eq!(total, 20);
        assert_eq!(frames.iter().sum::<u32>(), 1024);
    }

    #[test]
    fn two_second_stall_is_capped_at_four_ticks_per_call() {
        let mut clock = FixedClock::new();
        assert_eq!(clock.advance(2000), 4);
        assert_eq!(clock.tick, 4);
        assert!(clock.acc_ms <= MAX_ACC_MS);
    }

    #[test]
    fn double_speed_runs_twice_as_many_ticks() {
        let mut clock = FixedClock::new();
        clock.speed_permille = 2000;
        let mut frames = vec![16u32; 20];
        frames.extend([17u32; 40]);
        let total = run(&mut clock, &frames);
        assert_eq!(total, 40);
        assert_eq!(clock.tick, 40);
    }

    #[test]
    fn five_second_stall_returns_at_most_four_ticks() {
        let mut clock = FixedClock::new();
        let ticks = clock.advance(5000);
        assert!(ticks <= 4);
        assert_eq!(ticks, 4);
        assert_eq!(clock.tick, 4);
        assert!(clock.acc_ms <= MAX_ACC_MS);
    }

    #[test]
    fn huge_dt_and_speed_do_not_overflow() {
        let mut clock = FixedClock::new();
        clock.speed_permille = u32::MAX;
        assert_eq!(clock.advance(u32::MAX), 4);
        assert_eq!(clock.tick, 4);
        assert!(clock.acc_ms <= MAX_ACC_MS);
    }

    #[test]
    fn default_is_a_fresh_clock() {
        let clock = FixedClock::default();
        assert_eq!(clock.speed_permille, 1000);
        assert_eq!(clock.tick, 0);
        assert_eq!(clock.acc_ms, 0);
    }

    #[test]
    fn interp_alpha_tracks_the_accumulator_between_ticks() {
        let mut clock = FixedClock::new();
        assert_eq!(clock.interp_alpha(), 0);
        clock.advance(25);
        assert_eq!(clock.interp_alpha(), 127);
        clock.advance(24);
        assert_eq!(clock.interp_alpha(), 249);
        clock.advance(1);
        assert_eq!(clock.tick, 1);
        assert_eq!(clock.interp_alpha(), 0);
        clock.advance(2000);
        assert_eq!(clock.interp_alpha(), 255);
    }
}
