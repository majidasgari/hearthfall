//! Group-move formation slots (pure, integer, deterministic).
//!
//! Travel direction is quantised to a cardinal axis so perpendicular spacing is
//! exact in integer position units (1 tile = 1000 units).

use hf_core::Pos;

use crate::command::Formation;

/// Spacing between neighbouring formation slots.
const SPACING: i64 = 900;
/// Half spacing used for staggered depths.
const HALF: i64 = 450;

/// The quantised travel/perp axes around the destination point.
struct Axes {
    to: Pos,
    /// Unit vector along travel.
    fx: i64,
    fy: i64,
    /// Unit vector perpendicular to travel.
    lx: i64,
    ly: i64,
}

impl Axes {
    fn new(from: Pos, to: Pos) -> Self {
        let dx = i64::from(to.x) - i64::from(from.x);
        let dy = i64::from(to.y) - i64::from(from.y);
        let (fx, fy) = if dx.abs() >= dy.abs() {
            (if dx < 0 { -1 } else { 1 }, 0)
        } else {
            (0, if dy < 0 { -1 } else { 1 })
        };
        let (lx, ly) = (-fy, fx);
        Self { to, fx, fy, lx, ly }
    }

    /// Position offset by `lateral` and `forward` position units from `to`.
    fn at(&self, lateral: i64, forward: i64) -> Pos {
        let x = i64::from(self.to.x) + lateral * self.lx + forward * self.fx;
        let y = i64::from(self.to.y) + lateral * self.ly + forward * self.fy;
        Pos::new(clamp_i32(x), clamp_i32(y))
    }
}

/// Returns `count` slot positions around `to` for `formation`.
pub fn slots(formation: Formation, count: usize, from: Pos, to: Pos) -> Vec<Pos> {
    if count == 0 {
        return Vec::new();
    }
    let axes = Axes::new(from, to);
    match formation {
        Formation::Line => (0..count)
            .map(|i| axes.at(lateral_cells(i) * SPACING, 0))
            .collect(),
        Formation::Box => box_slots(count, &axes),
        Formation::Staggered => (0..count)
            .map(|i| {
                let depth = if i.is_multiple_of(2) { HALF } else { -HALF };
                axes.at(lateral_cells(i) * SPACING, depth)
            })
            .collect(),
        Formation::Flank => flank_slots(count, &axes),
    }
}

/// Lateral cell index: 0, +1, -1, +2, -2, ...
fn lateral_cells(i: usize) -> i64 {
    let n = i as i64;
    if i.is_multiple_of(2) {
        -(n / 2)
    } else {
        (n + 1) / 2
    }
}

/// Square ring aligned to the travel axis, clockwise from the front-centre point.
fn box_slots(count: usize, axes: &Axes) -> Vec<Pos> {
    let radius = count.div_ceil(8).max(1) as i64;
    let mut cells: Vec<(i64, i64)> = Vec::with_capacity((8 * radius) as usize);
    // Top edge, right of (and including) the centre point.
    for lateral in 0..=radius {
        cells.push((lateral, -radius));
    }
    // Right edge.
    for forward in (-radius + 1)..=radius {
        cells.push((radius, forward));
    }
    // Bottom edge.
    for lateral in ((-radius)..=(radius - 1)).rev() {
        cells.push((lateral, radius));
    }
    // Left edge.
    for forward in ((-radius)..=(radius - 1)).rev() {
        cells.push((-radius, forward));
    }
    // Remaining top edge left of centre.
    for lateral in (-radius + 1)..0 {
        cells.push((lateral, -radius));
    }
    cells
        .into_iter()
        .take(count)
        .map(|(lateral, forward)| axes.at(lateral * SPACING, -forward * SPACING))
        .collect()
}

/// Two wings either side of the travel axis, each spaced along the travel axis.
fn flank_slots(count: usize, axes: &Axes) -> Vec<Pos> {
    let left = count / 2;
    let right = count - left;
    let mut out = Vec::with_capacity(count);
    for i in 0..left {
        out.push(wing_point(i, left, SPACING, axes));
    }
    for i in 0..right {
        out.push(wing_point(i, right, -SPACING, axes));
    }
    out
}

/// One point of a wing of `total` units, centred along the travel axis.
fn wing_point(index: usize, total: usize, lateral: i64, axes: &Axes) -> Pos {
    let forward = (2 * index as i64 - (total as i64 - 1)) * HALF;
    axes.at(lateral, forward)
}

fn clamp_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Pos = Pos::new(1000, 1000);
    const TO: Pos = Pos::new(10_000, 10_000);

    fn min_pair_distance(points: &[Pos]) -> i64 {
        let mut best = i64::MAX;
        for i in 0..points.len() {
            for j in (i + 1)..points.len() {
                best = best.min(points[i].dist(points[j]));
            }
        }
        best
    }

    fn assert_distinct(points: &[Pos]) {
        for i in 0..points.len() {
            for j in (i + 1)..points.len() {
                assert_ne!(points[i], points[j], "slots {i} and {j} coincide");
            }
        }
    }

    #[test]
    fn six_slots_are_distinct_and_spaced_for_every_formation() {
        for formation in [
            Formation::Line,
            Formation::Box,
            Formation::Staggered,
            Formation::Flank,
        ] {
            let points = slots(formation, 6, FROM, TO);
            assert_eq!(points.len(), 6, "{formation:?} slot count");
            assert_distinct(&points);
            if formation != Formation::Flank {
                assert!(
                    min_pair_distance(&points) >= 900,
                    "{formation:?} spacing too small: {:?}",
                    points
                );
            }
            for point in &points {
                assert!(point.dist(TO) <= 3000, "{formation:?} slot far from to");
            }
        }
    }

    #[test]
    fn line_is_perpendicular_to_travel_with_centre_first() {
        let points = slots(Formation::Line, 6, FROM, TO);
        assert_eq!(points[0], TO, "slot 0 is the centre");
        // Travel is +x, so the line runs along y.
        for point in &points {
            assert_eq!(point.x, TO.x);
        }
        assert_eq!(points[1].y - points[0].y, 900);
        assert_eq!(points[2].y - points[0].y, -900);
    }

    #[test]
    fn box_starts_at_front_centre() {
        let points = slots(Formation::Box, 6, FROM, TO);
        // Travel is +x, so the front-centre slot lies 900 ahead of `to`.
        assert_eq!(points[0], Pos::new(TO.x + 900, TO.y));
        for point in &points {
            let dx = i64::from(point.x - TO.x).abs();
            let dy = i64::from(point.y - TO.y).abs();
            assert_eq!(dx.max(dy), 900, "all box slots sit on the 3x3 ring");
        }
    }

    #[test]
    fn vertical_travel_and_empty_groups() {
        assert!(slots(Formation::Line, 0, FROM, TO).is_empty());
        let to = Pos::new(0, 5000);
        let points = slots(Formation::Line, 3, Pos::new(0, 0), to);
        assert_eq!(points[0], to);
        assert_eq!(points[1].y, to.y);
        assert_eq!(points[2].y, to.y);
        assert_eq!(points[1].x - points[0].x, -900);
        assert_eq!(points[2].x - points[0].x, 900);
    }
}
