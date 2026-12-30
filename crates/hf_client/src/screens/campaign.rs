//! Campaign mission screen (phase 22, M21 tasks 21.4-21.9).
//!
//! Campaign progress, mission loading and pure screen layout live here; drawing
//! and input widgets live in `campaign_support.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use hf_data::scenario::Scenario;
use serde::{Deserialize, Serialize};

use crate::screens::common::Rect;

#[path = "campaign_support.rs"]
mod support;

const DEFAULT_CAMPAIGN: &str = "assets/campaigns/aldermere_campaign.toml";
const DEFAULT_SCENARIOS: &str = "assets/scenarios";
const DEFAULT_ID: &str = "aldermere_campaign";
const DEFAULT_NAME: &str = "The Aldermere Chronicles";

/// One campaign file (`assets/campaigns/<id>.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mission: Vec<CampaignMission>,
}

/// One mission row in a campaign file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignMission {
    pub id: String,
    pub name: String,
    pub scenario: String,
    #[serde(default)]
    pub briefing: String,
    #[serde(default)]
    pub next: String,
}

/// Persistent progress file (`~/.config/hearthfall/campaign.toml`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignProgress {
    #[serde(default)]
    pub completed: Vec<String>,
}

/// What the campaign screen asks the parent loop to do.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
#[rustfmt::skip]
pub enum CampaignAction {
    None,
    Back,
    Start { mission: String, scenario: Scenario },
}

/// Campaign screen state.
#[derive(Clone, Debug)]
pub struct CampaignState {
    pub campaign: Campaign,
    pub completed: BTreeSet<String>,
    pub selected: usize,
    pub error: Option<String>,
    pub progress_path: PathBuf,
    pub scenarios_dir: PathBuf,
}

/// Pure layout of the campaign screen for viewport `vp`, mission `count` and
/// `selected` index. `rows` holds only the visible missions, chosen so the
/// selected mission is always visible.
#[derive(Clone, Debug, PartialEq)]
#[rustfmt::skip]
pub struct CampaignLayout {
    pub heading: (f32, f32), pub list: Rect, pub rows: Vec<Rect>,
    pub first_mission: usize, pub hidden_before: usize, pub hidden_after: usize,
    pub briefing: Rect, pub briefing_title_y: f32, pub briefing_text_y: f32,
    pub start: Rect, pub back: Rect, pub error_y: f32,
}

/// Pure layout of the campaign screen.
#[rustfmt::skip]
pub fn campaign_layout(vp: (f32, f32), count: usize, selected: usize) -> CampaignLayout {
    const ROW_H: f32 = 50.0;
    const PITCH: f32 = 56.0;
    let margin = if vp.0 >= 640.0 { 40.0 } else { 16.0 };
    let content_w = (vp.0 - 2.0 * margin).max(200.0);
    let top = 84.0;
    let buttons_y = (vp.1 - 62.0).max(120.0);
    let bottom = (buttons_y - 36.0).max(top + 40.0);
    let list_w = ((content_w - 24.0) * 0.42).clamp(180.0, 420.0).min(content_w * 0.6);
    let list = (margin, top, list_w, bottom - top);
    let right_x = margin + list_w + 24.0;
    let briefing = (right_x, top, (margin + content_w - right_x).max(120.0), bottom - top);
    let capacity = if list.3 >= ROW_H { (((list.3 + (PITCH - ROW_H)) / PITCH).floor() as usize).max(1) } else { 0 };
    let shown = capacity.min(count);
    let selected = selected.min(count.saturating_sub(1));
    let first_mission = if count <= shown { 0 } else { selected.saturating_sub(shown / 2).min(count - shown) };
    let rows = (0..shown).map(|i| (list.0, list.1 + i as f32 * PITCH, list.2, ROW_H)).collect();
    CampaignLayout {
        heading: (margin + 4.0, 54.0), list, rows, first_mission,
        hidden_before: first_mission, hidden_after: count - first_mission - shown,
        briefing, briefing_title_y: briefing.1 + 34.0, briefing_text_y: briefing.1 + 72.0,
        start: (margin + content_w - 180.0, buttons_y, 180.0, 44.0),
        back: (margin, buttons_y, 120.0, 44.0),
        error_y: buttons_y - 12.0,
    }
}

impl CampaignState {
    /// Loads the default campaign, progress and scenarios from disk.
    #[rustfmt::skip]
    pub fn new() -> Self {
        let progress_path = progress_path();
        let scenarios_dir = PathBuf::from(DEFAULT_SCENARIOS);
        match Self::load(Path::new(DEFAULT_CAMPAIGN), &scenarios_dir, &progress_path) {
            Ok(state) => state,
            Err(error) => Self {
                campaign: Campaign { id: DEFAULT_ID.to_owned(), name: DEFAULT_NAME.to_owned(), mission: Vec::new() },
                completed: BTreeSet::new(), selected: 0, error: Some(error), progress_path, scenarios_dir,
            },
        }
    }

    /// Loads a campaign file with explicit paths (used by tests). A corrupt progress
    /// file is reported in `error` while starting from empty progress.
    #[rustfmt::skip]
    pub fn load(campaign_path: &Path, scenarios_dir: &Path, progress_path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(campaign_path)
            .map_err(|error| format!("failed to read campaign {}: {error}", campaign_path.display()))?;
        let campaign: Campaign = toml::from_str(&text)
            .map_err(|error| format!("invalid campaign {}: {error}", campaign_path.display()))?;
        let mut state = Self {
            campaign, completed: BTreeSet::new(), selected: 0, error: None,
            progress_path: progress_path.to_path_buf(), scenarios_dir: scenarios_dir.to_path_buf(),
        };
        state.reload_progress();
        Ok(state)
    }

    /// Mission at `index`.
    pub fn mission(&self, index: usize) -> Option<&CampaignMission> {
        self.campaign.mission.get(index)
    }

    /// Reloads completion state from disk; a missing file means no progress.
    #[rustfmt::skip]
    pub fn reload_progress(&mut self) {
        match std::fs::read_to_string(&self.progress_path) {
            Ok(text) => match toml::from_str::<CampaignProgress>(&text) {
                Ok(progress) => { self.completed = progress.completed.into_iter().collect(); self.error = None; }
                Err(error) => { self.completed.clear(); self.error = Some(format!("progress file unreadable, starting fresh: {error}")); }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => { self.completed.clear(); }
            Err(error) => { self.completed.clear(); self.error = Some(format!("failed to read progress {}: {error}", self.progress_path.display())); }
        }
    }

    /// Records a mission as completed and persists sorted progress as TOML.
    #[rustfmt::skip]
    pub fn mark_completed(&mut self, mission_id: &str) {
        self.completed.insert(mission_id.to_owned());
        let progress = CampaignProgress { completed: self.completed.iter().cloned().collect() };
        let result = (|| -> Result<(), String> {
            if let Some(parent) = self.progress_path.parent() && !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| format!("failed to create progress dir: {error}"))?;
            }
            let text = toml::to_string(&progress).map_err(|error| format!("failed to encode progress: {error}"))?;
            std::fs::write(&self.progress_path, text).map_err(|error| format!("failed to write progress: {error}"))
        })();
        if let Err(error) = result { self.error = Some(error); }
    }

    /// Reads and validates the scenario of mission `index`.
    #[rustfmt::skip]
    pub fn load_mission_scenario(&self, index: usize) -> Result<Scenario, String> {
        let mission = self.mission(index).ok_or_else(|| format!("no mission at index {index}"))?;
        let data = hf_data::load_default().map_err(|error| error.to_string())?;
        let path = self.scenarios_dir.join(format!("{}.toml", mission.scenario));
        hf_data::scenario::load_scenario_file(&path, &data)
            .map_err(|error| format!("failed to load mission '{}': {error}", mission.id))
    }
}

impl Default for CampaignState {
    fn default() -> Self {
        Self::new()
    }
}

/// Default progress file path under the user's config directory.
pub fn progress_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_owned());
    Path::new(&home).join(".config/hearthfall/campaign.toml")
}

/// Draws the campaign screen and handles input.
pub fn draw_and_input(state: &mut CampaignState, vp: (f32, f32)) -> CampaignAction {
    support::draw_and_input(state, vp)
}
