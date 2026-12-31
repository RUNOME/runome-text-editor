//! Shows a document and turns pointer and keys into changes.

use rlibadwaita::widgets::{Style, dragged_text, is_blink_on};
use rtk::{
    Align, Color, Edit, Motion, Place, Point, Rect, TextAreaLook, TextStyle,
    reader::PartKind,
    window::{Copied, CursorIcon, DropKind, Id, KeyPress, Keysym, Modifiers, Request, TextEvent, Ui},
};

use crate::{
    choices::Choices,
    document::{ColorLook, Document, Grip},
    overview_map::{self, MAP_WIDTH},
    schemes::TextColors,
    spelling::Speller,
};

const SELECTION_OPACITY: f32 = 0.4;
const PADDING: f32 = 12.0;
const NUMBER_GAP: f32 = 14.0;
const BAR_WIDTH: f32 = 8.0;
const BAR_MARGIN: f32 = 3.0;
const MIN_BAR_LENGTH: f32 = 36.0;
const BAR_OPACITY: f32 = 0.35;
const TEXT_AREA: &str = "text";
const LINE_OPACITY: f32 = 0.05;
const FOUND_COLOR: Color = Color::from_rgb(0xe5a50a);
const FOUND_OPACITY: f32 = 0.35;

/// How all documents are shown.
#[derive(Clone, Copy, Debug)]
pub struct PageLook<'a> {
    pub font_size: f32,
    pub colors: TextColors,
    pub choices: &'a Choices,
    /// What the search found.
    pub places: &'a [Place],
}

pub fn text_style(style: &Style, font_size: f32) -> TextStyle {
    TextStyle::new(font_size, style.palette.text).monospace()
}

/// Gives the text the keyboard.
pub fn focus(ui: &mut Ui) {
    ui.focus(Id::new(TEXT_AREA));
}

pub fn has_focus(ui: &Ui) -> bool {
    ui.has_focus(Id::new(TEXT_AREA))
}

/// Shades what lies behind the longest line the user wants.
fn draw_margin(ui: &mut Ui, style: &Style, area: Rect, text_left: f32, letters: u16, text_style: TextStyle) {
    const SHADE_OPACITY: f32 = 0.03;
    const EDGE_OPACITY: f32 = 0.1;
    const MEASURED_LETTERS: usize = 100;
    let measured = ui.text.measure(&"0".repeat(MEASURED_LETTERS), text_style).width;
    let left = (text_left + measured / MEASURED_LETTERS as f32 * f32::from(letters)).round();
    if left < area.right() {
        let shade = Rect::new(left, area.y, area.right() - left, area.height);
        let edge = Rect::new(left, area.y, 1.0, area.height);
        ui.canvas.fill(shade, style.palette.text.with_opacity(SHADE_OPACITY));
        ui.canvas.fill(edge, style.palette.text.with_opacity(EDGE_OPACITY));
    }
}

/// Draws a wave below a misspelled word.
fn draw_wave(ui: &mut Ui, word: Rect, color: Color) {
    const STEP: f32 = 2.0;
    const HEIGHT: f32 = 2.0;
    const WIDTH: f32 = 1.0;
    let bottom = word.bottom() - WIDTH;
    let steps = (word.width / STEP).ceil() as usize;
    let point = |step: usize| {
        let x = (word.x + step as f32 * STEP).min(word.right());
        let y = if step.is_multiple_of(2) {
            bottom
        } else {
            bottom - HEIGHT
        };
        Point::new(x, y)
    };
    let points: Vec<Point> = (0..=steps).map(point).collect();
    ui.canvas.stroke_lines(&points, WIDTH, color);
}

/// Draws a document and returns where the user asked for a menu.
pub fn show(
    ui: &mut Ui,
    style: &Style,
    area: Rect,
    document: &mut Document,
    page: PageLook,
    speller: &mut Speller,
) -> Option<Point> {
    let whole = area;
    let map_width = if page.choices.has_map { MAP_WIDTH } else { 0.0 };
    let (area, map) = whole.split_left(whole.width - map_width);
    let id = Id::new(TEXT_AREA);
    let has_focus = ui.has_focus(id);
    let before = document.area.revision();
    let wants_menu = has_focus && ui.shortcut(Modifiers::NONE, Keysym::Menu);
    let wants_menu = wants_menu || (has_focus && ui.shortcut(Modifiers::SHIFT, Keysym::F10));
    while has_focus && let Some(event) = ui.take_text_event() {
        match event {
            TextEvent::Key(press) => press_key(ui, document, &press),
            TextEvent::Pasted(text) => document.area.edit(ui.text, Edit::Insert(text)),
        }
    }
    if document.area.revision() != before {
        // The title was drawn before the text changed.
        ui.refresh();
    }
    let text_style = text_style(style, page.font_size);
    if !page.choices.has_map {
        show_scroll_bar(ui, style, area, document);
    }
    let number_style = TextStyle {
        color: style.palette.dim_text,
        ..text_style.align(Align::End)
    };
    let mut place = area.inset(PADDING);
    if page.choices.has_line_numbers {
        let widest = document.area.line_count().to_string();
        let width = ui.text.measure(&widest, number_style).width + NUMBER_GAP;
        (_, place) = place.split_left(width);
    }
    if ui.has_reader() {
        let text = document.area.readable();
        ui.describe(id, area, PartKind::Document(text), "Document");
    }
    let menu_at = follow_pointer(ui, style, (id, area), place, document);
    let has_caret = ui.has_focus(id) && ui.input.has_focus && is_blink_on(ui);
    let look = TextAreaLook {
        style: text_style,
        selection: style.palette.accent.with_opacity(SELECTION_OPACITY),
        caret: has_caret.then_some(style.palette.text),
        wraps: page.choices.wraps,
    };
    let colors = ColorLook {
        colors: page.colors,
        has_colors: page.choices.has_syntax_colors,
        font: page.choices.font.clone(),
    };
    document.update_colors(ui.text, colors);
    let scale = ui.canvas.scale();
    let lines = document.area.lay_out(ui.text, &look, place, scale);
    if page.choices.has_margin {
        draw_margin(ui, style, area, place.x, page.choices.margin_letters, text_style);
    }
    if page.choices.marks_line
        && let Some(line) = document.area.caret_line_area(place)
    {
        let whole = Rect::new(area.x, line.y, area.width, line.height);
        ui.clipped(area, |ui| {
            ui.canvas.fill(whole, style.palette.text.with_opacity(LINE_OPACITY))
        });
    }
    let found = document.area.place_areas(page.places, place);
    ui.clipped(place, |ui| {
        for found in found {
            ui.canvas.fill(found, FOUND_COLOR.with_opacity(FOUND_OPACITY));
        }
    });
    document.area.draw(ui.text, ui.canvas, &look, place);
    let first = document.area.first_line();
    let last = lines.last().map_or(first, |(number, _)| number - 1).max(first);
    let mistakes = speller.mistakes(document, first..last + 1);
    let mistakes = document.area.place_areas(&mistakes, place);
    ui.clipped(place, |ui| {
        for word in mistakes {
            draw_wave(ui, word, style.palette.error_text);
        }
    });
    let caret = document.area.caret_area(place);
    if let Some(caret) = caret {
        ui.type_at(id, caret, text_style, style.palette.view);
    }
    if page.choices.has_line_numbers {
        let height = ui.text.measure("0", number_style).height;
        ui.clipped(area.inset(PADDING), |ui| {
            for (number, top) in lines {
                let row = Rect::new(area.x, place.y + top, place.x - NUMBER_GAP - area.x, height);
                ui.text.draw(ui.canvas, &number.to_string(), row, number_style);
            }
        });
    }
    if page.choices.has_map {
        let row_height = ui.text.measure("0", text_style).height;
        overview_map::show(ui, style, map, document, place.height / row_height);
    }
    let menu_at_caret = caret.filter(|_| wants_menu);
    menu_at.or(menu_at_caret.map(|caret| Point::new(caret.x, caret.bottom())))
}

fn follow_pointer(
    ui: &mut Ui,
    style: &Style,
    (id, area): (Id, Rect),
    place: Rect,
    document: &mut Document,
) -> Option<Point> {
    let grip = &mut document.grip;
    let text = &mut document.area;
    if let Some(step) = ui.take_scroll(area) {
        text.scroll(ui.text, step.y);
    }
    let response = ui.sense(id, area);
    if response.is_hovered {
        ui.set_cursor(CursorIcon::Text);
    }
    let inside = |at: Point| Point::new(at.x - place.x, at.y - place.y);
    if let Some((at, clicks)) = response.pressed {
        ui.focus(id);
        *grip = Grip::None;
        if ui.input.modifiers.is_shift {
            text.drag(ui.text, inside(at));
        } else if clicks == 1 && text.is_on_selection(inside(at)) {
            *grip = Grip::Held;
        } else {
            text.click(ui.text, inside(at), clicks);
        }
    } else if *grip == Grip::Held {
        if let Some(selected) = text.selected_text().filter(|_| response.is_dragged) {
            *grip = Grip::Dragged;
            let dragged = dragged_text(ui, style, selected);
            ui.request(Request::Drag(dragged));
        } else if let (true, Some(pointer)) = (response.is_released, ui.input.pointer) {
            *grip = Grip::None;
            text.click(ui.text, inside(pointer), 1);
            ui.refresh();
        }
    } else if let (true, Some(pointer)) = (response.is_held, ui.input.pointer) {
        text.drag(ui.text, inside(pointer));
    }
    if let Some(at) = response.middle_at {
        ui.focus(id);
        text.click(ui.text, inside(at), 1);
        ui.request(Request::PasteMarked);
    }
    let drop = ui.drop_area(area, &[DropKind::Text]);
    if let (Some(at), Some(Copied::Text(dropped))) = (drop.at, drop.dropped) {
        ui.focus(id);
        let is_own = *grip == Grip::Dragged && text.selected_text().as_ref() == Some(&dropped);
        if is_own && !ui.input.modifiers.is_ctrl {
            text.move_selection(inside(at));
        } else {
            text.click(ui.text, inside(at), 1);
            text.edit(ui.text, Edit::Insert(dropped));
        }
        *grip = Grip::None;
        ui.refresh();
    }
    if response.is_released
        && let Some(marked) = text.selected_text()
    {
        ui.request(Request::OfferMarked(marked));
    }
    if let Some(at) = response.menu_at {
        ui.focus(id);
        // The menu is about the word under the pointer.
        if !text.is_on_selection(inside(at)) {
            text.click(ui.text, inside(at), 1);
        }
    }
    response.menu_at
}

fn press_key(ui: &mut Ui, document: &mut Document, press: &KeyPress) {
    let Modifiers { is_shift, is_ctrl, .. } = press.modifiers;
    let motion = match press.key {
        Keysym::Left if is_ctrl => Some(Motion::LeftWord),
        Keysym::Right if is_ctrl => Some(Motion::RightWord),
        Keysym::Home if is_ctrl => Some(Motion::BufferStart),
        Keysym::End if is_ctrl => Some(Motion::BufferEnd),
        Keysym::Left => Some(Motion::Left),
        Keysym::Right => Some(Motion::Right),
        Keysym::Up => Some(Motion::Up),
        Keysym::Down => Some(Motion::Down),
        Keysym::Home => Some(Motion::Home),
        Keysym::End => Some(Motion::End),
        Keysym::Page_Up => Some(Motion::PageUp),
        Keysym::Page_Down => Some(Motion::PageDown),
        _ => None,
    };
    if let Some(motion) = motion {
        document.area.move_caret(ui.text, motion, is_shift);
        return;
    }
    let edit = match press.key {
        Keysym::Return | Keysym::KP_Enter => Edit::NewLine,
        Keysym::BackSpace if is_ctrl => Edit::DeleteWordBefore,
        Keysym::Delete if is_ctrl => Edit::DeleteWordAfter,
        Keysym::BackSpace => Edit::DeleteBefore,
        Keysym::Delete => Edit::DeleteAfter,
        Keysym::ISO_Left_Tab => Edit::Unindent,
        Keysym::Tab => Edit::Indent,
        _ => match press.typed() {
            Some(text) => Edit::Insert(text.to_owned()),
            None => return,
        },
    };
    document.area.edit(ui.text, edit);
}

pub fn copy(ui: &mut Ui, document: &Document) {
    if let Some(text) = document.area.selected_text() {
        ui.request(Request::Copy(text));
    }
}

pub fn cut(ui: &mut Ui, document: &mut Document) {
    if document.area.selected_text().is_some() {
        copy(ui, document);
        document.area.edit(ui.text, Edit::DeleteBefore);
    }
}

/// Draws where in the document the visible part is, and lets the pointer move it.
fn show_scroll_bar(ui: &mut Ui, style: &Style, area: Rect, document: &mut Document) {
    let row_height = ui.text.measure("0", style.text()).height;
    let visible = area.height / row_height;
    let last = document.area.line_count() as f32 - 1.0;
    if last < visible {
        return;
    }
    let length = (area.height * visible / (last + visible)).max(MIN_BAR_LENGTH);
    let travel = area.height - length;
    let grip_width = BAR_WIDTH + BAR_MARGIN * 2.0;
    let grip = Rect::new(area.right() - grip_width, area.y, grip_width, area.height);
    let response = ui.sense(Id::new("text-bar"), grip);
    if let (true, Some(pointer)) = (response.is_held, ui.input.pointer) {
        let share = (pointer.y - area.y - length / 2.0) / travel;
        document.area.show_line((share.clamp(0.0, 1.0) * last) as usize);
    }
    let top = area.y + document.area.first_line() as f32 / last * travel;
    let bar = Rect::new(grip.x + BAR_MARGIN, top, BAR_WIDTH, length);
    let color = style.palette.text.with_opacity(BAR_OPACITY);
    ui.canvas.fill_rounded(bar, BAR_WIDTH / 2.0, color);
}
