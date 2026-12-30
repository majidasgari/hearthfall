# Phase 08 review fixes (round 1)

**Before anything else read `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md` and the phase spec `docs/specs/phase08_m7_building.md`.**

The independent opencode review of this phase returned CHANGES REQUIRED. Fix exactly these blocking findings, in this order, without loosening any test or changing pinned contract numbers. No git commit/push. `./check.sh` must be green at the end; paste its tail and the tests you added in your report.

## Blocking findings from the review

- `docs/RULES.md:62-69` — این فایل به‌صورت uncommitted تغییر کرده و یک بخش جدید «Speed rule (mandatory)» به قرارداد قوانین پروژه اضافه شده است؛ این تغییر در scope فاز 08 نیست (`docs/specs/phase08_m7_building.md:6-18` فقط فایل‌های sim/client و `docs/DECISIONS.md`/`PROGRESS.md` را مشخص کرده) و با rule «Do exactly that, nothing more» در `docs/RULES.md:13` مغایر است. — fix: `docs/RULES.md` را به HEAD برگردانید و این تغییر را در این فاز نگه ندارید.
