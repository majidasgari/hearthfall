# Phase 01 — task 0.1 (M0 Setup)

**Before anything else, read the whole of `docs/RULES.md` and `docs/SPEC.md` sections 1, 2, 3 and 4.**
This rule applies to every message of this session, not only the first one. Do not run any git commit /
tag / push command — Hermes commits.

## Task

Do **task 0.1** from SPEC section 12:

> 0.1 Workspace, all crates as empty libs/bins, `.gitignore`, `check.sh`, `check.ps1`, `AGENTS.md`
> (copy section 1 and 4.1), `PROGRESS.md`, git init. **Done when** check passes.

The repository `/data/Codes/hearthfall` already exists as a git repo on branch `main` with `docs/SPEC.md`,
`docs/RULES.md`, `README.md` and `.gitignore`. Do not run `git init` and do not commit.

## Closed contract (do it exactly like this)

1. `Cargo.toml` at the repo root — copy the block from SPEC section 2 verbatim (resolver "3", members
   `crates/*`, workspace.package edition 2024 / version 0.1.0, the four workspace.dependencies, the two
   profiles). Nothing added.
2. `rust-toolchain.toml`:
   ```toml
   [toolchain]
   channel = "stable"
   components = ["rustfmt", "clippy"]
   ```
3. Nine crates under `crates/`, each with `Cargo.toml` (`version.workspace = true`,
   `edition.workspace = true`, no dependencies yet) and a `src`:
   - lib crates (empty `src/lib.rs` with a one-line `//!` doc): `hf_core`, `hf_data`, `hf_sim`,
     `hf_mapgen`, `hf_ai`, `hf_net`, `hf_tools`.
   - bin crates (`src/main.rs` with an empty `fn main() {}`): `hf_client`, `hf_server`.
   (`hf_tools` gets its `src/bin/*.rs` binaries in the tasks that need them — record that choice in
   `docs/DECISIONS.md`.)
4. `check.sh` (POSIX sh, executable bit set) and `check.ps1`, both running the three commands from SPEC
   section 1 step 4 in that order, failing on the first error:
   ```
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. `AGENTS.md` at the repo root: the text of SPEC section 1 ("HOW YOU MUST WORK") and section 4.1
   ("Determinism") copied verbatim, preceded by three lines that say: read `docs/RULES.md` and
   `PROGRESS.md` before editing; `docs/RULES.md` overrides SPEC section 1 step 6 (no git commit — Hermes
   commits); implement one task per session from `docs/specs/`.
6. `PROGRESS.md` in the format of SPEC section 1, with Current task `0.1` and one `Done` line
   `0.1 — workspace skeleton — hermes`.
7. `docs/DECISIONS.md` with one entry: `hf_tools is a lib crate; its src/bin targets appear with the
   tasks that need them.`

## Acceptance (run these, paste the output in the report)

```
./check.sh; echo "check rc=$?"
cargo metadata --no-deps --format-version 1 | grep -o '"name":"hf_[a-z]*"' | sort
ls -l check.sh
```

Expected: `check rc=0`; the nine crate names; check.sh executable (`-rwx`).

## Report

Use the report format from `docs/RULES.md`. There are no independent parts in this task — you may do it
in the parent turn without subagents.
