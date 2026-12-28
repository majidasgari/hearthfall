//! Deterministic synthesized sound effects: 22050 Hz, mono, 16-bit PCM WAV.
//!
//! Waveforms are square, sawtooth, triangle and LCG noise, with pitch sweeps
//! and linear or squared decay envelopes. All math is integer, so every
//! machine writes identical samples.

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy)]
pub enum Wave {
    Square,
    Saw,
    Triangle,
    Noise,
}
use Wave::{Noise, Saw, Square, Triangle};

/// `(name, duration ms, waveform, start Hz, end Hz, amplitude permille,
/// attack ms, decay: 1 = linear, 2 = squared)`.
///
/// Pitches, envelopes and lengths chosen to make each sound recognisable:
/// clicks and UI blips are short squares, arrows and wheels sweep, gathering
/// tools are brief ticks, building and combat impacts are noise bursts, and
/// bells/fanfares are long slow decays. Durations stay within 80..=900 ms.
pub type Snd = (&'static str, u32, Wave, u32, u32, i32, u32, u8);

#[rustfmt::skip]
pub const SOUNDS: [Snd; 24] = [
    ("click", 80, Square, 1600, 1200, 700, 1, 1),
    ("select", 110, Saw, 740, 880, 600, 2, 2),
    ("command_ack", 160, Square, 520, 780, 700, 4, 2),
    ("build_place", 140, Noise, 0, 0, 650, 1, 2),
    ("build_done", 320, Saw, 330, 660, 750, 8, 2),
    ("train_done", 280, Square, 440, 880, 700, 8, 2),
    ("attack_sword", 160, Noise, 0, 0, 800, 1, 2),
    ("attack_arrow", 190, Saw, 1400, 320, 650, 2, 2),
    ("attack_siege", 420, Noise, 0, 0, 850, 3, 2),
    ("hit_melee", 130, Noise, 0, 0, 800, 1, 2),
    ("hit_building", 260, Square, 180, 85, 800, 2, 2),
    ("unit_die", 380, Saw, 400, 90, 700, 5, 2),
    ("building_collapse", 800, Noise, 0, 0, 900, 20, 1),
    ("gather_food", 150, Triangle, 620, 820, 650, 2, 1),
    ("gather_wood", 180, Noise, 0, 0, 700, 1, 2),
    ("gather_gold", 170, Square, 1500, 1300, 600, 2, 2),
    ("gather_stone", 200, Saw, 300, 180, 700, 2, 2),
    ("drop_off", 220, Triangle, 520, 780, 700, 6, 2),
    ("research_done", 520, Square, 523, 784, 650, 10, 1),
    ("era_up", 860, Saw, 262, 1046, 700, 30, 1),
    ("bell", 900, Triangle, 880, 880, 800, 2, 2),
    ("alert_attack", 460, Square, 880, 660, 750, 3, 1),
    ("convert", 620, Triangle, 440, 220, 700, 10, 1),
    ("fanfare", 900, Square, 523, 1046, 750, 20, 1),
];

/// Synthesizes one mono 16-bit PCM WAV with a hand-written RIFF header.
/// Noise uses a plain LCG seeded with the FNV-1a hash of the sound name, so
/// every noise effect has its own deterministic burst.
pub fn wav_bytes(spec: &Snd) -> Vec<u8> {
    let &(name, ms, wave, f0, f1, amp, attack_ms, decay) = spec;
    let n = (RATE as usize * ms as usize / 1000).max(1);
    let attack = (RATE as usize * attack_ms as usize / 1000).min(n);
    let mut state = 0x811c_9dc5u32;
    for b in name.bytes() {
        state = (state ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    let (mut phase, mut samples) = (0u32, Vec::with_capacity(n * 2));
    let last = (n - 1).max(1) as i64;
    for i in 0..n {
        let freq = i64::from(f0) + (i64::from(f1) - i64::from(f0)) * i as i64 / last;
        phase = phase.wrapping_add((((freq.max(1) as u64) << 32) / u64::from(RATE)) as u32);
        let raw: i64 = match wave {
            Square => {
                if phase < 0x8000_0000 {
                    32_767
                } else {
                    -32_767
                }
            }
            Saw => i64::from(phase >> 16) - 32_768,
            Triangle => {
                let t = i64::from(phase >> 16);
                if t < 32_768 {
                    2 * t - 32_768
                } else {
                    2 * (65_535 - t) - 32_768
                }
            }
            Noise => {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                i64::from(state >> 16) - 32_768
            }
        };
        let env = if i < attack {
            i as i64 * 1000 / attack.max(1) as i64
        } else {
            let e = ((n - 1 - i) as i64 * 1000 / (n - attack).max(1) as i64).min(1000);
            if decay >= 2 { e * e / 1000 } else { e }
        };
        let sample = (raw * env * i64::from(amp) / 1_000_000).clamp(-32_768, 32_767) as i16;
        samples.extend_from_slice(&sample.to_le_bytes());
    }
    let mut out = Vec::with_capacity(44 + samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    out.extend_from_slice(&samples);
    out
}
