//! Core contract tests for the hf_mapgen public API.

use std::collections::BTreeMap;

use hf_core::{Tile, isqrt};
use hf_mapgen::noise_int::{fbm, hash2, value_noise};
use hf_mapgen::placement::{order_starts_for_teams, start_positions};

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn assert_team_order(n: usize, teams: &[u8], order: &[usize]) {
    assert_eq!(ordered_unique(order), (0..n).collect::<Vec<_>>());
    let mut groups: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (slot, &p) in order.iter().enumerate() {
        let team = teams
            .get(p)
            .map(|&t| i32::from(t))
            .unwrap_or(1000 + p as i32);
        groups.entry(team).or_default().push(slot);
    }
    for slots in groups.values() {
        let min = *slots.iter().min().unwrap();
        let max = *slots.iter().max().unwrap();
        assert_eq!(
            max - min + 1,
            slots.len(),
            "team members not consecutive in order {order:?}"
        );
    }
}

fn ordered_unique(order: &[usize]) -> Vec<usize> {
    let mut v = order.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

// ---------------------------------------------------------------------------
// 1. noise_int
// ---------------------------------------------------------------------------

#[test]
fn hash2_is_deterministic_and_spread_across_buckets() {
    assert_eq!(hash2(7, 3, -9), hash2(7, 3, -9));
    assert_eq!(hash2(0, 0, 0), hash2(0, 0, 0));
    assert_ne!(hash2(7, 3, -9), hash2(8, 3, -9));
    assert_ne!(hash2(7, 3, -9), hash2(7, 4, -9));
    assert_ne!(hash2(7, 3, -9), hash2(7, 3, -8));

    let mut buckets = [0u32; 8];
    for y in 0..64 {
        for x in 0..64 {
            let h = hash2(5, x, y);
            assert_eq!(h, hash2(5, x, y));
            buckets[(h % 8) as usize] += 1;
        }
    }
    for (i, count) in buckets.into_iter().enumerate() {
        assert!(count > 350 && count < 650, "bucket {i} count {count}");
    }
}

#[test]
fn value_noise_is_bounded_spread_and_deterministic() {
    let mut sum = 0u64;
    let mut min = u32::MAX;
    let mut max = 0u32;
    let span = -160..160;
    let count = (span.end - span.start) as u64 * (span.end - span.start) as u64;
    for y in span.clone() {
        for x in span.clone() {
            let v = value_noise(11, x, y, 16);
            assert_eq!(v, value_noise(11, x, y, 16));
            assert!(v <= 1000);
            sum += u64::from(v);
            min = min.min(v);
            max = max.max(v);
        }
    }
    let avg = sum / count;
    assert!(avg > 400 && avg < 600, "avg {avg}");
    assert!(max - min > 400, "range {min}..{max}");

    // Different seeds usually produce different fields.
    assert_ne!(value_noise(11, 3, 4, 16), value_noise(12, 3, 4, 16));
}

#[test]
fn fbm_is_bounded_spread_and_deterministic() {
    let mut sum = 0u64;
    let mut min = u32::MAX;
    let mut max = 0u32;
    for y in 0..50 {
        for x in 0..50 {
            let v = fbm(3, x, y, 32, 4);
            assert_eq!(v, fbm(3, x, y, 32, 4));
            assert!(v <= 1000);
            sum += u64::from(v);
            min = min.min(v);
            max = max.max(v);
        }
    }
    let avg = sum / (50 * 50);
    assert!(avg > 350 && avg < 650, "fbm avg {avg}");
    assert!(max - min > 200, "fbm range {min}..{max}");
}

#[test]
fn negative_coordinates_are_safe_and_deterministic() {
    assert_eq!(value_noise(1, -1, -1, 8), value_noise(1, -1, -1, 8));
    assert_eq!(fbm(2, -100, 55, 17, 3), fbm(2, -100, 55, 17, 3));
    for y in -60..-1 {
        for x in -60..-1 {
            let v = value_noise(9, x, y, 8);
            assert_eq!(v, value_noise(9, x, y, 8));
            assert!(v <= 1000);
            let f = fbm(9, x, y, 16, 3);
            assert_eq!(f, fbm(9, x, y, 16, 3));
            assert!(f <= 1000);
        }
    }
}

// ---------------------------------------------------------------------------
// 2/3. placement: circle starts and team ordering
// ---------------------------------------------------------------------------

#[test]
fn circle_start_positions_are_in_bounds_evenly_spaced_and_adjacent_for_teams() {
    for size in [120u16, 240] {
        let side = i32::from(size);
        let center = (side / 2, side / 2);
        let radius = side * 35 / 100;
        for n in 1..=8usize {
            let starts = start_positions(size, n as u8, &[]);
            assert_eq!(starts.len(), n);
            for (i, &t) in starts.iter().enumerate() {
                assert!(t.x < size && t.y < size, "size {size} n {n} tile {i} {t:?}");
                let dx = i32::from(t.x) - center.0;
                let dy = i32::from(t.y) - center.1;
                let d = isqrt(i64::from(dx * dx + dy * dy));
                assert!(
                    (d - i64::from(radius)).abs() <= 3,
                    "size {size} n {n} tile {i} at {t:?} dist {d} radius {radius}"
                );
            }
            for i in 0..n {
                for j in (i + 1)..n {
                    assert_ne!(starts[i], starts[j], "size {size} n {n} duplicate start");
                }
            }
            if n >= 2 {
                let mut chords = Vec::new();
                for i in 0..n {
                    let a = starts[i];
                    let b = starts[(i + 1) % n];
                    let dx = i32::from(a.x) - i32::from(b.x);
                    let dy = i32::from(a.y) - i32::from(b.y);
                    chords.push(isqrt(i64::from(dx * dx + dy * dy)));
                }
                let min = *chords.iter().min().unwrap();
                let max = *chords.iter().max().unwrap();
                assert!(max - min <= 3, "size {size} n {n} uneven chords {chords:?}");
            }
        }
    }

    // Teammates are adjacent in the returned order and therefore on the circle.
    let teams = [0u8, 1, 0, 1, 0, 1];
    let order = order_starts_for_teams(6, &teams);
    assert_team_order(6, &teams, &order);
    let starts = start_positions(120, 6, &teams);
    assert_eq!(starts.len(), 6);
    assert_team_order(6, &teams, &order);
    // Same-team starts are adjacent around the circle (neighbour chord distance).
    let chord_radius = 120 * 35 / 100;
    for team in [0u8, 1] {
        let members: Vec<usize> = (0..6).filter(|&p| teams[p] == team).collect();
        for pair in members.windows(2) {
            let a = starts[pair[0]];
            let b = starts[pair[1]];
            let dx = i32::from(a.x) - i32::from(b.x);
            let dy = i32::from(a.y) - i32::from(b.y);
            let d = isqrt(i64::from(dx * dx + dy * dy));
            // Adjacent chord on a 6-circle is ~radius, allow integer rounding.
            assert!(
                (d - i64::from(chord_radius)).abs() <= 4,
                "team {team} pair {pair:?} distance {d}"
            );
        }
    }

    // Three teams of two.
    let three = [0u8, 1, 2, 0, 1, 2];
    let three_order = order_starts_for_teams(6, &three);
    assert_team_order(6, &three, &three_order);
    assert_team_order(6, &three, &order_starts_for_teams(6, &three));
    let three_starts = start_positions(240, 6, &three);
    assert_eq!(three_starts.len(), 6);
    for i in 0..6 {
        for j in (i + 1)..6 {
            assert_ne!(three_starts[i], three_starts[j]);
        }
    }

    // Empty teams means identity order.
    assert_eq!(order_starts_for_teams(6, &[]), (0..6).collect::<Vec<_>>());
    assert_eq!(order_starts_for_teams(6, &[]), (0..6).collect::<Vec<_>>());
    let identity = start_positions(120, 6, &[]);
    assert_eq!(identity.len(), 6);
}

#[test]
fn team_order_edge_cases() {
    // n = 1
    assert_eq!(order_starts_for_teams(1, &[]), vec![0]);
    assert_eq!(order_starts_for_teams(1, &[7]), vec![0]);
    let one = start_positions(120, 1, &[]);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0], tile(60 + 42, 60));

    // n = 8 with empty teams -> identity
    assert_eq!(order_starts_for_teams(8, &[]), (0..8).collect::<Vec<_>>());
    let eight = start_positions(240, 8, &[]);
    assert_eq!(eight.len(), 8);

    // n = 8 with four teams of two
    let teams = [0u8, 0, 1, 1, 2, 2, 3, 3];
    let order = order_starts_for_teams(8, &teams);
    assert_team_order(8, &teams, &order);
    let starts = start_positions(240, 8, &teams);
    assert_eq!(starts.len(), 8);
    for i in 0..8 {
        for j in (i + 1)..8 {
            assert_ne!(starts[i], starts[j]);
        }
    }

    // Missing team entries belong to their own singleton team.
    let partial = [1u8, 0, 1, 0];
    let partial_order = order_starts_for_teams(8, &partial);
    assert_team_order(8, &partial, &partial_order);
}
