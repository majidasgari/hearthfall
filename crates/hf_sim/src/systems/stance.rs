//! Stance rules shared by target acquisition and combat.

use crate::command::Stance;

/// True when a unit of this stance may acquire targets on its own.
pub fn may_acquire(stance: Stance) -> bool {
    !matches!(stance, Stance::NoAttack)
}

/// True when a unit of this stance may walk toward a target to fight it.
pub fn may_chase(stance: Stance) -> bool {
    matches!(stance, Stance::Aggressive | Stance::Defensive)
}
