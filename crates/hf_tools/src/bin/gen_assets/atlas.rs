//! Deterministic shelf packing and PNG/TOML output for the sprite atlas.

use std::collections::BTreeMap;
use std::path::Path;

use macroquad::texture::Image;

/// Fixed atlas width, which is also the maximum allowed atlas height.
const WIDTH: usize = 4096;

/// One generated image, RGBA rows stored top-down.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Position of one frame inside the atlas, in top-down pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub key: String,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub struct Atlas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    pub toml: String,
    pub frames: Vec<Placement>,
}

/// Shelf-packs frames in iteration order (kind, then key). Each shelf is as
/// wide as the atlas will allow and as tall as its tallest frame.
pub fn pack(frames: &BTreeMap<(u8, String), Frame>) -> Result<Atlas, String> {
    let (mut x, mut y, mut row_h) = (0usize, 0usize, 0usize);
    let mut places = Vec::with_capacity(frames.len());
    for (key, f) in frames {
        if x + f.w > WIDTH {
            x = 0;
            y += row_h;
            row_h = 0;
        }
        places.push(Placement {
            key: key.1.clone(),
            x,
            y,
            w: f.w,
            h: f.h,
        });
        x += f.w;
        row_h = row_h.max(f.h);
    }
    let h = y + row_h;
    if h > WIDTH {
        return Err(format!("atlas height {h} exceeds {WIDTH}"));
    }
    let mut px = vec![0u8; WIDTH * h * 4];
    for (p, (_, f)) in places.iter().zip(frames) {
        for row in 0..f.h {
            let dst = ((p.y + row) * WIDTH + p.x) * 4;
            px[dst..dst + f.w * 4].copy_from_slice(&f.px[row * f.w * 4..(row + 1) * f.w * 4]);
        }
    }
    let mut toml = String::from("image = \"atlas.png\"\n");
    for p in &places {
        toml.push_str(&format!(
            "[[frame]]\nkey = \"{}\"\nx = {}\ny = {}\nw = {}\nh = {}\n",
            p.key, p.x, p.y, p.w, p.h
        ));
    }
    Ok(Atlas {
        w: WIDTH,
        h,
        px,
        toml,
        frames: places,
    })
}

/// Writes the atlas as PNG. `Image::export_png` (macroquad 0.4.16) flips
/// `Image.bytes` vertically before encoding, so the top-down canvas is handed
/// to it with reversed rows and the file on disk ends up upright.
pub fn export_png(path: &Path, atlas: &Atlas) -> Result<(), String> {
    let stride = atlas.w * 4;
    let mut bytes = vec![0u8; stride * atlas.h];
    for y in 0..atlas.h {
        let src = (atlas.h - 1 - y) * stride;
        bytes[y * stride..(y + 1) * stride].copy_from_slice(&atlas.px[src..src + stride]);
    }
    let path = path
        .to_str()
        .ok_or_else(|| "output path is not valid UTF-8".to_string())?;
    let width = u16::try_from(atlas.w).map_err(|_| "atlas too wide".to_string())?;
    let height = u16::try_from(atlas.h).map_err(|_| "atlas too tall".to_string())?;
    Image {
        width,
        height,
        bytes,
    }
    .export_png(path);
    Ok(())
}
