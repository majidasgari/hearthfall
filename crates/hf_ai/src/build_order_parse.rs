//! TOML parser for the embedded AI build-order tables.

use serde::Deserialize;

use crate::build_order::{BuildStep, ParsedPlan, StepAction};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlans {
    #[serde(default)]
    plan: Vec<RawPlan>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlan {
    id: String,
    difficulty: String,
    #[serde(default = "default_settler_target")]
    settler_target: u16,
    #[serde(default)]
    steps: Vec<RawStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    #[serde(default)]
    build: Option<String>,
    #[serde(default)]
    research: Option<String>,
    at: u16,
}

fn default_settler_target() -> u16 {
    20
}

pub(crate) fn parse_toml(text: &str) -> Result<Vec<ParsedPlan>, String> {
    let raw: RawPlans = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut out: Vec<ParsedPlan> = Vec::new();
    for plan in raw.plan {
        if plan.id.trim().is_empty() || plan.difficulty.trim().is_empty() {
            return Err("plan id and difficulty must be non-empty".to_string());
        }
        let mut steps = Vec::new();
        for raw_step in plan.steps {
            let (action, key) = match (raw_step.build, raw_step.research) {
                (Some(key), None) => (StepAction::Build, key),
                (None, Some(key)) => (StepAction::Research, key),
                _ => {
                    return Err(format!(
                        "plan \"{}\" step needs exactly one of build/research",
                        plan.id
                    ));
                }
            };
            steps.push(BuildStep {
                action,
                key,
                at: raw_step.at,
            });
        }
        if steps.iter().any(|step| step.key.trim().is_empty()) {
            return Err(format!("plan \"{}\" has an empty step key", plan.id));
        }
        if out.iter().any(|(id, _, _, _)| id == &plan.id) {
            return Err(format!("duplicate plan id \"{}\"", plan.id));
        }
        out.push((plan.id, plan.difficulty, plan.settler_target, steps));
    }
    Ok(out)
}
