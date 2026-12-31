//! A small picture of the whole text at the side of the page.

use std::ops::Range;

use rlibadwaita::widgets::Style;
use rtk::{
    Color, Rect,
    window::{Id, Ui},
};

use crate::document::Document;

pub const MAP_WIDTH: f32 = 110.0;
const MARGIN: f32 = 6.0;
const ROW_HEIGHT: f32 = 3.0;
const BAR_HEIGHT: f32 = 2.0;
const LETTER_WIDTH: f32 = 1.0;
const TAB_LETTERS: f32 = 4.0;
const TEXT_OPACITY: f32 = 0.55;
const VISIBLE_OPACITY: f32 = 0.08;
const HOVER_OPACITY: f32 = 0.13;

/// Returns the first line in the map, which moves along when the text has more lines than the map has room for.
fn first_shown(first_visible: f32, visible: f32, count: f32, room: f32) -> f32 {
    let hidden = (count - room).max(0.0);
    let last_first = (count - visible).max(1.0);
    (first_visible / last_first).min(1.0) * hidden
}

/// Returns the words of a line in letters from its start, with where each begins in bytes.
fn words(line: &str) -> Vec<(Range<f32>, usize)> {
    let mut words: Vec<(Range<f32>, usize)> = Vec::new();
    let mut at = 0.0;
    let mut is_inside = false;
    for (index, letter) in line.char_indices() {
        let width = if letter == '\t' { TAB_LETTERS } else { 1.0 };
        if letter.is_whitespace() {
            is_inside = false;
        } else if let (true, Some((word, _))) = (is_inside, words.last_mut()) {
            word.end = at + width;
        } else {
            words.push((at..at + width, index));
            is_inside = true;
        }
        at += width;
    }
    words
}

/// Draws the map and lets the pointer move the page in it, where a number of lines is visible on the page.
pub fn show(ui: &mut Ui, style: &Style, area: Rect, document: &mut Document, visible: f32) {
    let text = &mut document.area;
    if let Some(step) = ui.take_scroll(area) {
        text.scroll(ui.text, step.y);
    }
    let response = ui.sense(Id::new("overview-map"), area);
    let count = text.line_count() as f32;
    let room = area.height / ROW_HEIGHT;
    if let (true, Some(pointer)) = (response.is_held, ui.input.pointer) {
        let share = (pointer.y - area.y) / (count.min(room) * ROW_HEIGHT);
        text.show_line((share.clamp(0.0, 1.0) * count - visible / 2.0).max(0.0) as usize);
        ui.redraw_after(std::time::Duration::ZERO);
    }
    let first_visible = text.first_line() as f32;
    let first = first_shown(first_visible, visible, count, room);
    let is_used = response.is_hovered || response.is_held;
    let opacity = if is_used { HOVER_OPACITY } else { VISIBLE_OPACITY };
    let top = area.y + (first_visible - first) * ROW_HEIGHT;
    let shown = Rect::new(area.x, top, area.width, visible.min(count) * ROW_HEIGHT);
    let most_letters = (area.width - MARGIN * 2.0) / LETTER_WIDTH;
    let start = first as usize;
    let mut bars: Vec<(Rect, Color)> = Vec::new();
    text.read_lines(start..start + room as usize + 2, |line, text, parts| {
        let y = area.y + (line as f32 - first) * ROW_HEIGHT;
        for (word, index) in words(text) {
            if word.start >= most_letters {
                break;
            }
            let part = parts.iter().find(|(part, _)| part.contains(&index));
            let color = part.map_or(style.palette.text, |(_, color)| *color);
            let width = (word.end.min(most_letters) - word.start) * LETTER_WIDTH;
            let bar = Rect::new(area.x + MARGIN + word.start * LETTER_WIDTH, y, width, BAR_HEIGHT);
            bars.push((bar, color.with_opacity(TEXT_OPACITY)));
        }
    });
    ui.clipped(area, |ui| {
        ui.canvas.fill(shown, style.palette.text.with_opacity(opacity));
        for (bar, color) in bars {
            ui.canvas.fill(bar, color);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_moves_through_the_map() {
        assert_eq!(first_shown(0.0, 20.0, 50.0, 100.0), 0.0);
        assert_eq!(first_shown(0.0, 20.0, 520.0, 120.0), 0.0);
        assert_eq!(first_shown(250.0, 20.0, 520.0, 120.0), 200.0);
        assert_eq!(first_shown(500.0, 20.0, 520.0, 120.0), 400.0);
    }

    #[test]
    fn words_are_where_their_letters_are() {
        assert_eq!(words("\tab  ü"), [(4.0..6.0, 1), (8.0..9.0, 5)]);
        assert!(words("  ").is_empty());
    }
}
