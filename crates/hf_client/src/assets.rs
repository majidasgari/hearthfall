//! Sprite atlas loading and drawing (task 3.2).
//!
//! `atlas.toml` names one image and lists frames as `[[frame]]` tables:
//!
//! ```toml
//! image = "atlas.png"
//!
//! [[frame]]
//! key = "unit/settler/idle/0/0"
//! x = 0
//! y = 0
//! w = 32
//! h = 48
//! ```
//!
//! Unknown keys are ignored so a newer generator stays readable; duplicate frame keys are rejected
//! because two rectangles for one key would make the atlas ambiguous.

use std::collections::{BTreeMap, BTreeSet};

use macroquad::prelude::*;
use serde::Deserialize;

/// The loaded sprite sheet and its frame table.
pub struct Atlas {
    /// The whole sheet texture.
    pub tex: Texture2D,
    frames: BTreeMap<String, Rect>,
}

impl Atlas {
    /// The source rectangle for `key`, or `None` when the atlas has no such frame.
    pub fn frame(&self, key: &str) -> Option<Rect> {
        find_frame(&self.frames, key)
    }

    /// Number of frames in the atlas.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// True when the atlas contains no frames.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Draws the named frame centred at `(x, y)`, scaled by `scale`.
    pub fn draw(&self, key: &str, x: f32, y: f32, scale: f32, color: Color) {
        self.draw_sub(key, x, y, scale, color);
    }

    /// Draws the named frame centred at `(x, y)`. A missing key draws nothing.
    pub fn draw_sub(&self, key: &str, x: f32, y: f32, scale: f32, color: Color) {
        let Some(rect) = self.frame(key) else {
            return;
        };
        let dest_size = Vec2::new(rect.w * scale, rect.h * scale);
        draw_texture_ex(
            &self.tex,
            x - dest_size.x / 2.0,
            y - dest_size.y / 2.0,
            color,
            DrawTextureParams {
                source: Some(rect),
                dest_size: Some(dest_size),
                ..Default::default()
            },
        );
    }
}

/// The pure lookup behind [`Atlas::frame`], split out so tests need no GPU.
fn find_frame(frames: &BTreeMap<String, Rect>, key: &str) -> Option<Rect> {
    frames.get(key).copied()
}

#[derive(Deserialize)]
struct RawFrame {
    key: String,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}

#[derive(Deserialize)]
struct RawAtlas {
    image: String,
    #[serde(default)]
    frame: Vec<RawFrame>,
}

struct ParsedAtlas {
    image: String,
    frames: Vec<(String, [u16; 4])>,
}

/// Parses the whole atlas file. Errors carry no path so callers can name the file they read.
fn parse_atlas_file(text: &str) -> Result<ParsedAtlas, String> {
    let raw: RawAtlas = toml::from_str(text).map_err(|err| err.to_string())?;
    if raw.image.trim().is_empty() {
        return Err("missing image name (`image` is empty)".to_owned());
    }
    let mut seen = BTreeSet::new();
    let mut frames = Vec::with_capacity(raw.frame.len());
    for entry in raw.frame {
        if !seen.insert(entry.key.clone()) {
            return Err(format!("duplicate frame key `{}`", entry.key));
        }
        frames.push((entry.key, [entry.x, entry.y, entry.w, entry.h]));
    }
    Ok(ParsedAtlas {
        image: raw.image,
        frames,
    })
}

/// Parses an `atlas.toml` string into `(key, [x, y, w, h])` entries in file order.
///
/// Errors start with `atlas.toml:` so callers can report them without repeating the directory.
pub fn parse_atlas(text: &str) -> Result<Vec<(String, [u16; 4])>, String> {
    parse_atlas_file(text)
        .map(|parsed| parsed.frames)
        .map_err(|err| format!("atlas.toml: {err}"))
}

/// Loads `<assets_dir>/sprites/atlas.toml` and the image it names.
///
/// Every failure names the path it was reading, plus the underlying error text.
pub async fn load_atlas(assets_dir: &str) -> Result<Atlas, String> {
    let toml_path = format!("{assets_dir}/sprites/atlas.toml");
    let text = load_string(&toml_path)
        .await
        .map_err(|err| format!("failed to read {toml_path}: {err}"))?;
    let parsed = parse_atlas_file(&text).map_err(|err| format!("{toml_path}: {err}"))?;
    let image_path = format!("{assets_dir}/sprites/{}", parsed.image);
    let tex = load_texture(&image_path)
        .await
        .map_err(|err| format!("failed to load {image_path}: {err}"))?;
    let mut frames = BTreeMap::new();
    for (key, [x, y, w, h]) in parsed.frames {
        frames.insert(key, Rect::new(x as f32, y as f32, w as f32, h as f32));
    }
    Ok(Atlas { tex, frames })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
image = "atlas.png"

[[frame]]
key = "unit/settler/idle/0/0"
x = 0
y = 0
w = 32
h = 48

[[frame]]
key = "building/hall/2/0"
x = 32
y = 0
w = 96
h = 64
"#;

    fn sample_frames() -> BTreeMap<String, Rect> {
        parse_atlas(SAMPLE)
            .expect("sample atlas parses")
            .into_iter()
            .map(|(key, [x, y, w, h])| (key, Rect::new(x as f32, y as f32, w as f32, h as f32)))
            .collect()
    }

    #[test]
    fn parses_sample_atlas_exactly() {
        let frames = parse_atlas(SAMPLE).expect("sample atlas parses");
        assert_eq!(
            frames,
            vec![
                ("unit/settler/idle/0/0".to_owned(), [0, 0, 32, 48]),
                ("building/hall/2/0".to_owned(), [32, 0, 96, 64]),
            ]
        );
    }

    #[test]
    fn parses_image_without_frames() {
        let frames = parse_atlas("image = \"atlas.png\"\n").expect("image-only atlas parses");
        assert!(frames.is_empty());
    }

    #[test]
    fn rejects_malformed_toml() {
        let err = parse_atlas("image = \"atlas.png\"\n[[frame]\nkey = \"x\"\n").unwrap_err();
        assert!(err.starts_with("atlas.toml:"), "{err}");
        assert!(err.to_lowercase().contains("parse error"), "{err}");
    }

    #[test]
    fn rejects_missing_image() {
        let text = "[[frame]]\nkey = \"a\"\nx = 0\ny = 0\nw = 1\nh = 1\n";
        let err = parse_atlas(text).unwrap_err();
        assert!(err.contains("missing field `image`"), "{err}");
    }

    #[test]
    fn rejects_empty_image_name() {
        let err = parse_atlas("image = \"  \"\n").unwrap_err();
        assert!(err.contains("image"), "{err}");
    }

    #[test]
    fn rejects_frame_missing_a_field() {
        let text = "image = \"atlas.png\"\n[[frame]]\nkey = \"a\"\nx = 0\ny = 0\nw = 1\n";
        let err = parse_atlas(text).unwrap_err();
        assert!(err.contains("missing field `h`"), "{err}");
    }

    #[test]
    fn rejects_duplicate_frame_keys() {
        let text = "image = \"atlas.png\"\n\
[[frame]]\nkey = \"dup\"\nx = 0\ny = 0\nw = 1\nh = 1\n\
[[frame]]\nkey = \"dup\"\nx = 2\ny = 0\nw = 1\nh = 1\n";
        let err = parse_atlas(text).unwrap_err();
        assert!(err.contains("duplicate frame key `dup`"), "{err}");
    }

    #[test]
    fn frame_lookup_hits_and_misses() {
        let frames = sample_frames();
        assert_eq!(
            find_frame(&frames, "unit/settler/idle/0/0"),
            Some(Rect::new(0.0, 0.0, 32.0, 48.0))
        );
        assert_eq!(
            find_frame(&frames, "building/hall/2/0"),
            Some(Rect::new(32.0, 0.0, 96.0, 64.0))
        );
        assert_eq!(find_frame(&frames, "no/such/frame"), None);
    }
}
