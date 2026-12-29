//! Wrapped tooltip box used by the command grid.

use macroquad::prelude::{
    Color, WHITE, draw_rectangle, draw_rectangle_lines, draw_text, measure_text, screen_height,
    screen_width,
};

/// Characters per wrapped line.
pub const WRAP_CHARS: usize = 42;
/// White text size of the tooltip body.
pub const FONT_SIZE: u16 = 16;
/// Horizontal and vertical padding inside the box.
const PAD_X: f32 = 8.0;
const PAD_Y: f32 = 6.0;
/// Baseline-to-baseline distance of wrapped lines.
const LINE_HEIGHT: f32 = 20.0;
/// Margin kept between the box and the screen edges.
const SCREEN_MARGIN: f32 = 4.0;
/// Dark box fill and 1 px border.
const BACKGROUND: Color = Color::new(0.05, 0.05, 0.07, 0.95);
const BORDER: Color = Color::new(0.45, 0.48, 0.55, 0.95);

/// Splits `text` on newlines and word-wraps every line at `max_chars`.
pub fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if max_chars == 0 {
            lines.push(paragraph.to_owned());
            continue;
        }
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let mut word = word;
            if current.is_empty() {
                while word.chars().count() > max_chars {
                    let head: String = word.chars().take(max_chars).collect();
                    let head_len = head.len();
                    lines.push(head);
                    word = &word[head_len..];
                }
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = String::new();
                while word.chars().count() > max_chars {
                    let head: String = word.chars().take(max_chars).collect();
                    let head_len = head.len();
                    lines.push(head);
                    word = &word[head_len..];
                }
                current.push_str(word);
            }
        }
        lines.push(current);
    }
    lines
}

/// Draws a dark tooltip box with wrapped white text, top-left at `(x, y)`.
///
/// The box is clamped so it stays on screen.
pub fn draw_tooltip(text: &str, x: f32, y: f32) {
    let lines = wrap_text(text, WRAP_CHARS);
    let text_width = lines
        .iter()
        .map(|line| measure_text(line, None, FONT_SIZE, 1.0).width)
        .fold(0.0_f32, f32::max);
    let width = text_width + PAD_X * 2.0;
    let height = lines.len() as f32 * LINE_HEIGHT + PAD_Y * 2.0;
    let max_x = (screen_width() - SCREEN_MARGIN - width).max(SCREEN_MARGIN);
    let max_y = (screen_height() - SCREEN_MARGIN - height).max(SCREEN_MARGIN);
    let x = x.clamp(SCREEN_MARGIN, max_x);
    let y = y.clamp(SCREEN_MARGIN, max_y);

    draw_rectangle(x, y, width, height, BACKGROUND);
    draw_rectangle_lines(x, y, width, height, 1.0, BORDER);
    for (index, line) in lines.iter().enumerate() {
        let baseline = y + PAD_Y + f32::from(FONT_SIZE) + index as f32 * LINE_HEIGHT;
        draw_text(line, x + PAD_X, baseline, f32::from(FONT_SIZE), WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::wrap_text;

    #[test]
    fn short_lines_survive_and_empty_lines_are_kept() {
        assert_eq!(wrap_text("", 42), vec![String::new()]);
        assert_eq!(wrap_text("Hello world", 42), vec!["Hello world".to_owned()]);
        assert_eq!(
            wrap_text("one\n\ntwo", 42),
            vec!["one".to_owned(), String::new(), "two".to_owned()]
        );
    }

    #[test]
    fn long_lines_wrap_at_words_and_never_exceed_the_limit() {
        let text = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu";
        let lines = wrap_text(text, 20);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| line.chars().count() <= 20));
        assert_eq!(lines.join(" "), text);
    }

    #[test]
    fn overlong_words_are_hard_broken() {
        let lines = wrap_text(&"x".repeat(90), 42);
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines
                .iter()
                .map(|line| line.chars().count())
                .collect::<Vec<_>>(),
            vec![42, 42, 6]
        );
    }
}
