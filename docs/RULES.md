# Hearthfall — rules for every implementing session (read first, every message)

Repository: `/data/Codes/hearthfall` (Rust workspace, git branch `main`). This file is the coordination
contract on top of `docs/SPEC.md`; when the two disagree, this file wins for process, the SPEC wins for
game content.

## Read order before any edit

1. `docs/SPEC.md` — the whole specification (sections 1, 4, 5, 6, 11 are the ones most tasks need).
2. `docs/RULES.md` (this file).
3. `AGENTS.md`, `PROGRESS.md`, `docs/DECISIONS.md` — once they exist (task 0.1 creates the first two).
4. `docs/specs/<this phase>.md` — the phase spec you were given: it names the exact task(s), the files
   you may touch, the acceptance commands and the report format. Do exactly that, nothing more.

## Standing rules

- **One task per session.** Do the task named in the phase spec, in the order of SPEC section 12.
  Never do a later task "while you are there". If the task is too big for one session, split it into
  `X.Y.a` / `X.Y.b` in `PROGRESS.md` and do only the first part.
- **Do not run `git commit`, `git tag`, `git push`, `git checkout`, `git apply`, `git stash` or any
  history-changing git command.** Hermes commits and pushes after verifying your work. `git status` and
  `git diff` are fine. (This overrides SPEC section 1 step 6.)
- **Never edit `docs/SPEC.md`.** If the spec is unclear or contradicts itself, choose the simplest option
  and append a short entry to `docs/DECISIONS.md` (date, task, decision, why).
- **Never call `ask_user_question`.** Nobody answers it and the turn blocks forever. Decide, write one
  line into `docs/DECISIONS.md` if it was a real choice, and continue.
- At the end of the task update `PROGRESS.md` (format in SPEC section 1: Current task / Done / Blocked /
  Known bugs / How to run) — one line per finished task id with its commit placeholder (`hermes`).
- **A task is done only when `./check.sh` is green on your own run** (`cargo fmt --all`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`). Paste the final
  lines of that output in your report.
- Never delete, ignore, `#[ignore]`, or weaken a test to make it pass. Fix the code.
- Never change a dependency version and never add a crate. The stack is fixed in SPEC section 2:
  `macroquad =0.4.16` (feature `audio`), `serde 1`, `postcard 1` (`use-std`), `toml 0.9`. No Bevy, tokio,
  rayon, bincode, glam, rand, hashbrown, ahash — write small deterministic code yourself.
- Keep every `.rs` file under 400 lines. Split into modules before you cross that.
- No `todo!()`, `unimplemented!()`, or silent stub in finished work. No `unwrap()`/`expect()` on file,
  network or user input (tests may unwrap).
- The crate dependency direction in SPEC section 3 is permanent: `hf_core → hf_data → hf_sim →
  {hf_mapgen, hf_ai}`; `hf_net → hf_sim`; `hf_client → all`. `hf_tools` and `hf_server` depend on what
  they need. Never add a dependency that points backwards.
- Determinism (SPEC 4.1) applies to `hf_core`, `hf_sim`, `hf_mapgen`, `hf_ai`: `#![deny(clippy::float_arithmetic)]`
  at the crate root and a `clippy.toml` per crate with
  `disallowed-types = ["std::collections::HashMap","std::collections::HashSet","std::time::Instant","std::time::SystemTime"]`.
  No threads, no `usize` inside serialized state, all randomness from the single seeded PCG32 in `World`,
  ties broken by `EntityId`, 20 ticks per second, 1 tile = 1000 position units, resources in thousandths
  (`i64`). Floats are allowed only in `hf_client`.
- `hf_client` must not be linked into any headless test or tool crate; simulation tests run headless.
- Build packages (libx11-dev, libxi-dev, libgl1-mesa-dev, libasound2-dev) are installed; `cargo` reaches
  crates.io. Rust is 1.99.1, edition 2024.

## Using subagents (required on every multi-part task)

The `standard` preset exposes the `subagent` tool (in-process spawn) plus `wait_agent`, `list_agents`,
`send_message`, and `subagent_fork`. Use them:

- Split the task into **file-disjoint** parts (one child per independent module / data file / test file)
  and start those children in one batch, as many as the task has independent parts (up to 8 at once).
  Give each child: the exact file paths it owns, the exact public API it must expose (types, function
  signatures, error type), and the rule that it must not edit any other file and must not run our
  commit commands.
- Keep shared files (workspace `Cargo.toml`, `lib.rs` module lists, `PROGRESS.md`, `docs/DECISIONS.md`)
  for yourself in the parent turn — never two writers on one file.
- Wait for children (`wait_agent`), read their summaries, integrate, then run `./check.sh` yourself.
  A child's "tests pass" is a claim: run the check yourself before reporting.
- Subagents share this one working tree. A child that is still writing while you edit the same tree is
  fine only if the files are disjoint.
- In your final report list which subagent built which file.

## Report format (last message of the turn)

Short, in English, no prose padding:

```
task: <X.Y>
files: <new/changed paths>
check: <last 6 lines of ./check.sh output>
subagents: <name → files>
deviations: <anything you decided differently, with the DECISIONS.md line>
how to try it: <one or two commands / steps>
```
