//! Map pings with a 1.5 s lifetime (task 10.2).
//!
//! A ping added at tick `t` stays visible while `now - t <= PING_TICKS`,
//! the same inclusive window the attack alerts use for their 1 s flash.

use hf_core::Pos;

/// Number of simulation ticks a ping stays visible (1.5 s at 20 ticks/s).
pub const PING_TICKS: u32 = 30;

/// Recent map pings: world position and the simulation tick they were added.
#[derive(Default)]
pub struct Pings {
    entries: Vec<(Pos, u32)>,
}

impl Pings {
    /// An empty ping list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a ping at `pos`, stamped with `tick`, and prunes entries that are
    /// already older than [`PING_TICKS`] relative to `tick`.
    pub fn add(&mut self, pos: Pos, tick: u32) {
        self.entries
            .retain(|&(_, added)| tick.saturating_sub(added) <= PING_TICKS);
        self.entries.push((pos, tick));
    }

    /// World positions of every ping still visible at `tick`, in insertion
    /// order. Does not mutate the stored list.
    pub fn active(&self, tick: u32) -> Vec<Pos> {
        self.entries
            .iter()
            .filter(|&&(_, added)| tick.saturating_sub(added) <= PING_TICKS)
            .map(|&(pos, _)| pos)
            .collect()
    }

    /// Number of stored pings (expired entries stay until the next [`add`]).
    ///
    /// [`add`]: Pings::add
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no ping is stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{PING_TICKS, Pings};
    use hf_core::Pos;

    fn pos(x: i32, y: i32) -> Pos {
        Pos::new(x, y)
    }

    #[test]
    fn empty_default_has_no_pings() {
        let pings = Pings::new();
        assert!(pings.is_empty());
        assert_eq!(pings.len(), 0);
        assert!(pings.active(0).is_empty());
        assert!(pings.active(1_000_000).is_empty());

        let default: Pings = Pings::default();
        assert!(default.is_empty());
        assert_eq!(default.len(), 0);
    }

    #[test]
    fn added_ping_is_active_at_the_same_tick() {
        let mut pings = Pings::new();
        pings.add(pos(100, 200), 42);
        assert_eq!(pings.len(), 1);
        assert!(!pings.is_empty());
        assert_eq!(pings.active(42), vec![pos(100, 200)]);
    }

    #[test]
    fn ping_visible_at_age_30_and_expired_at_age_31() {
        let mut pings = Pings::new();
        pings.add(pos(5, 7), 100);

        assert_eq!(pings.active(100 + PING_TICKS), vec![pos(5, 7)]);
        assert!(pings.active(100 + PING_TICKS + 1).is_empty());
    }

    #[test]
    fn multiple_pings_keep_insertion_order() {
        let mut pings = Pings::new();
        pings.add(pos(10, 0), 5);
        pings.add(pos(20, 0), 7);
        pings.add(pos(30, 0), 9);

        assert_eq!(pings.active(9), vec![pos(10, 0), pos(20, 0), pos(30, 0)]);
        assert_eq!(pings.active(12), vec![pos(10, 0), pos(20, 0), pos(30, 0)]);
        // At tick 37 the ping from tick 5 has expired (age 32); the ping from
        // tick 7 is at the inclusive age-30 edge and the ping from tick 9 is
        // still live, in insertion order.
        assert_eq!(pings.active(37), vec![pos(20, 0), pos(30, 0)]);
        // One tick later the tick-7 ping has expired as well.
        assert_eq!(pings.active(38), vec![pos(30, 0)]);
    }

    #[test]
    fn add_prunes_expired_entries_and_keeps_live_ones() {
        let mut pings = Pings::new();
        pings.add(pos(1, 1), 10);
        pings.add(pos(2, 2), 20);
        // Tick 41: ping at 10 is 31 old (expired), ping at 20 is 21 old (live).
        pings.add(pos(3, 3), 41);

        assert_eq!(pings.len(), 2);
        assert_eq!(pings.active(41), vec![pos(2, 2), pos(3, 3)]);
    }

    #[test]
    fn active_does_not_mutate_stored_entries() {
        let mut pings = Pings::new();
        pings.add(pos(4, 4), 0);

        assert!(pings.active(1_000).is_empty());
        assert_eq!(pings.len(), 1);
        assert!(!pings.is_empty());
    }

    #[test]
    fn same_position_can_be_pinged_twice() {
        let mut pings = Pings::new();
        pings.add(pos(9, 9), 0);
        pings.add(pos(9, 9), 5);

        assert_eq!(pings.len(), 2);
        assert_eq!(pings.active(5), vec![pos(9, 9), pos(9, 9)]);
    }

    #[test]
    fn backwards_tick_stays_active_and_does_not_prune() {
        let mut pings = Pings::new();
        pings.add(pos(1, 2), 100);
        pings.add(pos(3, 4), 50);

        // Saturating subtraction makes an older `now` look like age 0.
        assert_eq!(pings.active(50), vec![pos(1, 2), pos(3, 4)]);
        assert_eq!(pings.active(0), vec![pos(1, 2), pos(3, 4)]);
        assert_eq!(pings.len(), 2);
    }

    #[test]
    fn extreme_ticks_do_not_overflow() {
        let mut pings = Pings::new();
        pings.add(pos(0, 0), 0);
        assert_eq!(pings.active(PING_TICKS), vec![pos(0, 0)]);
        assert!(pings.active(u32::MAX).is_empty());

        pings.add(pos(1, 1), u32::MAX);
        assert_eq!(pings.len(), 1);
        assert_eq!(pings.active(u32::MAX), vec![pos(1, 1)]);
        // An `now` before the stamp saturates to age 0 instead of underflowing.
        assert_eq!(pings.active(0), vec![pos(1, 1)]);
    }
}
