# Phase 09 review fixes (round 4)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and the phase
spec `docs/specs/phase09_m8_eras_tech.md`.** No git commit/push. `./check.sh` must be green at the end;
paste its tail and the tests you touched in your report.

The independent opencode review of this phase returned CHANGES REQUIRED for exactly one blocking finding.
Fix it without loosening any test or changing pinned contract numbers:

## Blocking finding

- `assets/data/techs.toml:383-392` — `arrow_slits` is shipped with `effects = []` and listed as flag-only in
  `docs/DECISIONS.md:249-251`, but the phase contract (`docs/specs/phase09_m8_eras_tech.md:64-68`) says the
  Academy techs (`arrow_slits`, `field_surgery`, `cartography`, `tower_bombards`) must "have real effects
  where a stat exists; flags go in DECISIONS". `Stat::ArrowRangeTiles` exists and is implemented, and
  `arrow_slits` is its only plausible producer. Fix:
  1. give `arrow_slits` a real effect, e.g.
     `effects = [{ stat = "arrow_range_tiles", op = "add", value = 1, tags = ["building"] }]`
     (`building` is already in the tag vocabulary);
  2. remove `arrow_slits` from the flag-only list in `docs/DECISIONS.md:249-251`;
  3. remove it from `flag_text` in `crates/hf_client/src/ui/command_panel_actions.rs:335-349` so the
     tooltip comes from the effect summary instead;
  4. add an assertion in `crates/hf_data/tests/techs.rs` (and/or a `unit_stat` / `building_stat` assertion
     in `crates/hf_sim/src/mods.rs`) proving the effect loads and resolves.
