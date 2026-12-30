//! Client glue for recording the score timeline and switching to post-game.

use hf_sim::{GameState, PlayerStats, World};

use crate::app::App;
use crate::screens::postgame::PostGameData;

/// Timeline sample interval in ticks (10 seconds at 20 ticks per second).
const TIMELINE_INTERVAL_TICKS: u32 = 200;

/// Scores of all eight slots from the world statistics.
pub(crate) fn scores(world: &World) -> [u32; 8] {
    std::array::from_fn(|index| world.stats[index].score())
}

/// Builds post-game data from `world`, its recorded timeline and player names.
pub(crate) fn build_data(
    world: &World,
    names: &[String],
    timeline: &[(u32, [u32; 8])],
) -> PostGameData {
    let mut all_names = Vec::with_capacity(8);
    for index in 0..8 {
        let fallback = format!("Player {}", index + 1);
        let name = names
            .get(index)
            .filter(|name| !name.trim().is_empty())
            .cloned()
            .unwrap_or(fallback);
        all_names.push(name);
    }
    let stats: [PlayerStats; 8] = std::array::from_fn(|index| world.stats[index].clone());
    let score: [u32; 8] = std::array::from_fn(|index| world.stats[index].score());
    let mut timeline = timeline.to_vec();
    if timeline.last().map(|(tick, _)| *tick) != Some(world.tick) {
        timeline.push((world.tick, score));
    }
    PostGameData {
        stats,
        names: all_names,
        score,
        timeline,
    }
}

/// Deterministic synthetic end screen for `--demo postgame`.
pub(crate) fn demo_data() -> PostGameData {
    let names = [
        "Aldermere",
        "Korvash",
        "Durnholt",
        "Saltreach",
        "Vaelmark",
        "Sunmarch",
        "Thornwood",
        "Ashfeld",
    ]
    .iter()
    .map(|name| (*name).to_owned())
    .collect::<Vec<_>>();
    let stats: [PlayerStats; 8] = std::array::from_fn(|index| {
        let i = index as u32;
        PlayerStats {
            units_trained: 28 + i * 7,
            kills: 14 + i * 4,
            losses: 9 + i * 3,
            damage_dealt: 2_400 + i * 1_150,
            resources_gathered: [
                980_000 + i64::from(i) * 121_000,
                760_000 + i64::from(i) * 90_000,
                410_000 + i64::from(i) * 55_000,
                220_000 + i64::from(i) * 31_000,
            ],
            buildings_built: 7 + i * 2,
            buildings_lost: 2 + i / 2,
            techs: 5 + i,
            pop_peak: 62 + index as u16 * 11,
            relics: (index % 4) as u8,
        }
    });
    let mut score: [u32; 8] = std::array::from_fn(|index| stats[index].score());
    // Make player 4 the clear winner on the scripted end screen.
    score[4] = score[4].saturating_add(180);
    let timeline: Vec<(u32, [u32; 8])> = (0..=12u32)
        .map(|step| {
            let tick = step * TIMELINE_INTERVAL_TICKS;
            let fraction = (step as u64 * 1000) / 12;
            let scores: [u32; 8] = std::array::from_fn(|index| {
                let target = u64::from(score[index]);
                let wobble = if index == 4 { 40 } else { 0 };
                ((target * fraction) / 1000 + wobble * u64::from(step % 3)) as u32
            });
            (tick, scores)
        })
        .collect();
    PostGameData {
        stats,
        names,
        score,
        timeline,
    }
}

impl App {
    /// Samples the timeline while running and switches to post-game once ended.
    pub(crate) fn record_postgame_tick(&mut self) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let world = session.world();
        if matches!(world.state, GameState::Running) {
            if world.tick.is_multiple_of(TIMELINE_INTERVAL_TICKS)
                && self.timeline.last().map(|(tick, _)| *tick) != Some(world.tick)
            {
                self.timeline.push((world.tick, scores(world)));
            }
        } else if self.postgame.is_none() {
            let data = build_data(world, &self.net_names, &self.timeline);
            self.postgame = Some(data);
        }
    }

    /// Placeholder winner name for the post-game summary line.
    pub(crate) fn postgame_summary(&self) -> Option<String> {
        let data = self.postgame.as_ref()?;
        let best = data.score.iter().copied().max().unwrap_or(0);
        let winners: Vec<&str> = data
            .score
            .iter()
            .enumerate()
            .filter(|(_, score)| **score == best)
            .map(|(index, _)| data.names.get(index).map_or("Player", String::as_str))
            .collect();
        Some(format!(
            "demo postgame: winner {} score {} players {}",
            winners.join("/"),
            best,
            data.score.len()
        ))
    }
}
