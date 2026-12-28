Read `docs/RULES.md` and `PROGRESS.md` before editing.
`docs/RULES.md` overrides SPEC section 1 step 6: no git commit — Hermes commits.
Implement one task per session from `docs/specs/`.

## 1. HOW YOU MUST WORK (read at the start of every session)

1. Read `AGENTS.md`, then `PROGRESS.md`, then the SPEC sections your task needs.
2. Do **exactly one task** (for example `4.2`) from section 12, in order. Never skip ahead.
3. Before coding, write a short plan (max 10 lines): files to touch, types to add, tests to write.
4. After coding, run `./check.sh` (Windows: `check.ps1`). It runs:
   ```
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. A task is done only when its **Done when** line is true AND the check passes.
6. Then update `PROGRESS.md`, run `git commit -m "task X.Y: ..."`, and **stop**. Tell the user how to try the result by hand.
7. **Never invent library APIs.** If unsure, read the crate source in `~/.cargo/registry/src/` or run `cargo doc`.
8. Never change dependency versions or add a crate without asking the user.
9. Never delete or weaken a test to make it pass.
10. Keep every source file under 400 lines. Split into modules when needed.
11. No `todo!()`, `unimplemented!()` or silent stubs in finished tasks. No `unwrap()` on file, network or user input.
12. If the same error survives 3 attempts: write the error, what you tried, and your best guess under `## Blocked` in `PROGRESS.md`, then stop and ask.
13. If this spec is unclear or contradictory, choose the simplest option and record it in `docs/DECISIONS.md`.

`PROGRESS.md` format:
```
## Current task
## Done        (task id, one line, commit hash)
## Blocked
## Known bugs
## How to run
```

### 4.1 Determinism (multiplayer depends on it)
`hf_core`, `hf_sim`, `hf_mapgen`, `hf_ai` must produce bit-identical results on every computer.

- **No `f32` or `f64`.** Add `#![deny(clippy::float_arithmetic)]` to each of these crates.
- **No `HashMap`, `HashSet`, `Instant`, `SystemTime`.** Use `Vec`, `BTreeMap`, `BTreeSet`. Put this in each crate's `clippy.toml`:
  `disallowed-types = ["std::collections::HashMap","std::collections::HashSet","std::time::Instant","std::time::SystemTime"]`
- No threads inside the simulation. No `usize` in serialized state.
- All randomness comes from one seeded PCG32 stored in `World`.
- Ties are always broken by `EntityId`.
- Fixed tick: **20 ticks per second**. Game speed changes how often ticks run, never what a tick does.
