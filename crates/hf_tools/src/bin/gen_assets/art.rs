//! Procedural placeholder art for units and buildings.
//!
//! Silhouettes are deterministic masks on small integer canvases: no floats,
//! clocks or random numbers. Units are 32x48 with a class silhouette, a white
//! initial with a dark halo, and a facing notch. Buildings are isometric boxes
//! whose fill rises with the construction stage.

use std::collections::BTreeMap;

use hf_data::{BuildingDef, GameData};

use crate::atlas::Frame;
use crate::font5x7;

const UW: i32 = 32;
const UH: i32 = 48;
const GROUND: i32 = 42;
const LETTER: (i32, i32) = (13, 34);

// Player fill RGB (0.23, 0.44, 0.85) and outline (0.10, 0.18, 0.40) as exact
// byte constants; walls use two darker fill shades.
const PLAYER: [u8; 4] = [59, 112, 217, 255];
const OUTLINE: [u8; 4] = [26, 46, 102, 255];
const WALLS: [[u8; 4]; 2] = [[42, 80, 156, 255], [50, 96, 186, 255]];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[rustfmt::skip]
#[derive(Clone, Copy)]
enum Class { Ship, Siege, Cavalry, Archer, Infantry, Cleric, Civilian }

#[rustfmt::skip]
#[derive(Clone, Copy)]
pub(crate) enum Anim { Idle, Move, Attack, Gather, Die }

/// Name and frame count of every animation: 15 frames per direction.
#[rustfmt::skip]
pub(crate) const ANIMS: [(Anim, &str, usize); 5] = [
    (Anim::Idle, "idle", 2), (Anim::Move, "move", 4), (Anim::Attack, "attack", 3),
    (Anim::Gather, "gather", 2), (Anim::Die, "die", 4),
];

/// Facing vectors for directions 0..=7: E, SE, S, SW, W, NW, N, NE.
#[rustfmt::skip]
const DIRS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

/// Start of the attack weapon line for each facing direction.
#[rustfmt::skip]
const HANDS: [(i32, i32); 8] = [(21, 26), (21, 32), (24, 32), (10, 31), (10, 26), (10, 20), (21, 18), (21, 20)];

/// Silhouette tag precedence: ship > siege > cavalry > archer > infantry > cleric > civilian.
#[rustfmt::skip]
const CLASS_TAGS: [(Class, &str); 7] = [
    (Class::Ship, "ship"), (Class::Siege, "siege"), (Class::Cavalry, "cavalry"),
    (Class::Archer, "archer"), (Class::Infantry, "infantry"), (Class::Cleric, "cleric"),
    (Class::Civilian, "civilian"),
];

fn class_of(tags: &[String]) -> Class {
    CLASS_TAGS
        .into_iter()
        .find_map(|(class, tag)| tags.iter().any(|t| t == tag).then_some(class))
        .unwrap_or(Class::Infantry)
}

struct Canvas {
    w: i32,
    h: i32,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            let i = ((y * self.w + x) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&c);
        }
    }

    /// Paints a 2x2 block: the brush for notches, weapons and tools.
    fn stamp(&mut self, x: i32, y: i32, c: [u8; 4]) {
        for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            self.put(x + ox, y + oy, c);
        }
    }

    /// Paints `steps + 1` stamps from `from`, advancing by `step` each time.
    fn stroke(&mut self, from: (i32, i32), step: (i32, i32), steps: i32, c: [u8; 4]) {
        for k in 0..=steps {
            self.stamp(from.0 + k * step.0, from.1 + k * step.1, c);
        }
    }
}

fn rect(x: i32, y: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

fn ell(x: i32, y: i32, cx: i32, cy: i32, rx: i32, ry: i32) -> bool {
    let (dx, dy) = (x - cx, y - cy);
    dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry
}

/// Base silhouette of a unit class on the 32x48 canvas.
fn shape(kind: Class, x: i32, y: i32) -> bool {
    match kind {
        Class::Infantry => rect(x, y, 10, 14, 22, GROUND + 1) || ell(x, y, 16, 10, 4, 4),
        Class::Archer => (8..=GROUND).contains(&y) && (x - 16).abs() <= (y - 8) * 6 / 34,
        Class::Cavalry => {
            ell(x, y, 16, 27, 11, 8)
                || [7, 12, 19, 24]
                    .into_iter()
                    .any(|lx| rect(x, y, lx, 32, lx + 3, GROUND + 1))
        }
        Class::Siege => {
            rect(x, y, 7, 14, 25, 36) || ell(x, y, 11, 39, 3, 3) || ell(x, y, 21, 39, 3, 3)
        }
        Class::Ship => {
            let sail = (6..32).contains(&y) && (x - 16).abs() <= (y - 6) * 7 / 25;
            let inset = (y - 32) / 2;
            let hull = (32..=GROUND).contains(&y) && (4 + inset..29 - inset).contains(&x);
            sail || hull
        }
        Class::Cleric => rect(x, y, 12, 10, 20, GROUND + 1) || ell(x, y, 16, 9, 3, 3),
        Class::Civilian => rect(x, y, 13, 24, 19, GROUND + 1) || ell(x, y, 16, 20, 3, 3),
    }
}

fn base_mask(kind: Class) -> Vec<bool> {
    (0..UH)
        .flat_map(|y| (0..UW).map(move |x| shape(kind, x, y)))
        .collect()
}

/// Copies `base` with every source row `y` placed at `map_y(y)`.
fn moved(base: &[bool], map_y: impl Fn(i32) -> i32) -> Vec<bool> {
    let mut out = vec![false; (UW * UH) as usize];
    for y in 0..UH {
        let ny = map_y(y);
        if !(0..UH).contains(&ny) {
            continue;
        }
        for x in 0..UW {
            if base[(y * UW + x) as usize] {
                out[(ny * UW + x) as usize] = true;
            }
        }
    }
    out
}

fn near8(mask: &[bool], x: i32, y: i32) -> bool {
    (-1..=1).any(|dy| {
        (-1..=1).any(|dx| {
            let (nx, ny) = (x + dx, y + dy);
            (0..UW).contains(&nx) && (0..UH).contains(&ny) && mask[(ny * UW + nx) as usize]
        })
    })
}

/// White glyph over a one-pixel dark halo; `(x, y)` is its top-left corner.
fn draw_letter(cv: &mut Canvas, ch: char, x: i32, y: i32) {
    let Some(g) = font5x7::glyph(ch) else {
        return;
    };
    for (c, rad) in [(OUTLINE, 1), (WHITE, 0)] {
        for gy in 0..7 {
            for gx in 0..5 {
                if (g[gy as usize] >> (4 - gx)) & 1 == 0 {
                    continue;
                }
                for oy in -rad..=rad {
                    for ox in -rad..=rad {
                        cv.put(x + gx + ox, y + gy + oy, c);
                    }
                }
            }
        }
    }
}

fn first_letter(name: &str) -> char {
    name.chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or('?')
}

fn fade(px: &mut [u8], alpha: u32) {
    for p in px.as_chunks_mut::<4>().0 {
        p[3] = (p[3] as u32 * alpha / 255) as u8;
    }
}

/// Renders one 32x48 unit frame.
///
/// Frames of a direction are all distinct: idle breathes up 1/2 px, move bobs
/// down by idx px, attack extends a weapon line in the facing direction,
/// gather dips a tool by idx, and die flattens and fades.
fn unit_frame(kind: Class, letter: char, dir: usize, anim: Anim, idx: usize) -> Vec<u8> {
    let base = base_mask(kind);
    let mut cv = Canvas::new(UW, UH);
    let mut fade_alpha = 255;
    let mask = match anim {
        Anim::Idle => moved(&base, |y| y - idx as i32 - 1),
        Anim::Move => moved(&base, |y| y + idx as i32),
        Anim::Die => {
            fade_alpha = [230, 180, 135, 90][idx];
            moved(&base, |y| {
                GROUND - (GROUND - y) * [80, 60, 42, 26][idx] / 100
            })
        }
        Anim::Attack | Anim::Gather => base,
    };
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (UW, 0, UH, 0);
    for y in 0..UH {
        for x in 0..UW {
            if mask[(y * UW + x) as usize] {
                (min_x, max_x, min_y, max_y) =
                    (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y));
                cv.put(x, y, PLAYER);
            } else if near8(&mask, x, y) {
                cv.put(x, y, OUTLINE);
            }
        }
    }
    let (dx, dy) = DIRS[dir];
    let nx = if dx > 0 {
        max_x + 1
    } else if dx < 0 {
        min_x - 2
    } else {
        (min_x + max_x) / 2 - 1
    };
    let ny = if dy > 0 {
        max_y + 1
    } else if dy < 0 {
        min_y - 2
    } else {
        (min_y + max_y) / 2 - 1
    };
    cv.stamp(nx, ny, OUTLINE);
    draw_letter(&mut cv, letter, LETTER.0, LETTER.1);
    match anim {
        Anim::Attack => cv.stroke(HANDS[dir], DIRS[dir], 5 + 2 * idx as i32, OUTLINE),
        Anim::Gather => {
            let s = if dx < 0 { -1 } else { 1 };
            cv.stroke((16 + 5 * s, 28), (s, 1), 5 + 4 * idx as i32, OUTLINE);
        }
        _ => {}
    }
    if fade_alpha < 255 {
        fade(&mut cv.px, fade_alpha);
    }
    cv.px
}

/// Renders one building frame: roof diamond and two walls of an iso box.
/// Stage 0 fills the bottom 20% of the height, stage 1 the bottom 60%,
/// stage 2 everything; outlines and the letter are always drawn.
fn building_frame(def: &BuildingDef, letter: char, stage: usize) -> Frame {
    let span = def.w as i32 + def.h as i32;
    let (cw, ch) = (span * 32, span * 16 + 32);
    let (cx, half) = (cw / 2, span * 16);
    let (roof, base) = (span * 8, span * 8 + 32);
    let fill_top = ch - ch * [20, 60, 100][stage] / 100;
    // Class of a pixel: 0 outside, 1 roof, 2 left wall, 3 right wall.
    let class = |x: i32, y: i32| -> u8 {
        let dx = (x - cx).abs();
        let inside = if y <= roof {
            dx + 2 * (roof - y) <= half
        } else if y <= base {
            dx <= half
        } else {
            dx + 2 * (y - base) <= half
        };
        if !inside {
            0
        } else if dx + 2 * (y - roof).abs() <= half {
            1
        } else if x < cx {
            2
        } else {
            3
        }
    };
    let classes: Vec<u8> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| class(x, y)))
        .collect();
    let at = |x: i32, y: i32| -> u8 {
        if (0..cw).contains(&x) && (0..ch).contains(&y) {
            classes[(y * cw + x) as usize]
        } else {
            0
        }
    };
    let mut cv = Canvas::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let c = classes[(y * cw + x) as usize];
            if c == 0 {
                let near = (-1..=1).any(|oy| (-1..=1).any(|ox| at(x + ox, y + oy) != 0));
                if near {
                    cv.put(x, y, OUTLINE);
                }
            } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(ox, oy)| {
                let n = at(x + ox, y + oy);
                n != 0 && n != c
            }) {
                cv.put(x, y, OUTLINE);
            } else if y >= fill_top {
                cv.put(
                    x,
                    y,
                    if c == 1 {
                        PLAYER
                    } else {
                        WALLS[c as usize - 2]
                    },
                );
            }
        }
    }
    draw_letter(&mut cv, letter, (cw - 5) / 2, (ch - 7) / 2);
    Frame {
        w: cw as usize,
        h: ch as usize,
        px: cv.px,
    }
}

/// Every unit frame and building frame, keyed by kind (units first), then key.
pub fn build_frames(data: &GameData) -> BTreeMap<(u8, String), Frame> {
    let mut frames = BTreeMap::new();
    for unit in data.units() {
        let (kind, letter) = (class_of(&unit.tags), first_letter(&unit.name));
        for (anim, name, count) in ANIMS {
            for dir in 0..8 {
                for idx in 0..count {
                    let px = unit_frame(kind, letter, dir, anim, idx);
                    let key = (0, format!("unit/{}/{name}/{dir}/{idx}", unit.key));
                    frames.insert(
                        key,
                        Frame {
                            w: UW as usize,
                            h: UH as usize,
                            px,
                        },
                    );
                }
            }
        }
    }
    for def in data.buildings() {
        let letter = first_letter(&def.name);
        for stage in 0..3 {
            let key = (1, format!("building/{}/{stage}/0", def.key));
            frames.insert(key, building_frame(def, letter, stage));
        }
    }
    frames
}
