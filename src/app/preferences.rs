//! The dialog with what the user chooses for all documents.

use std::ops::RangeInclusive;

use rlibadwaita::widgets::{
    ButtonKind, Chooser, ChooserEvent, Dialog, Page, RowButton, RowContent, SheetBar, SheetEvent, SheetRoom, Style,
};
use rtk::{
    Color, Point, Rect, Size, TextStyle,
    reader::PartKind,
    recent,
    window::{Id, Ui},
};

use crate::{
    choices::{Choices, FONT_SIZES, INDENT_WIDTHS, LINE_HEIGHTS_TENTHS, MARGINS},
    highlight::{Highlighter, Language, Part},
    schemes::{TEXT_SCHEMES, TextColors, TextScheme},
    spelling::{self, Installed},
};

const USUAL_FONT: &str = "Usual Font";
const USUAL_LANGUAGE: &str = "Your Language";
const RADIUS: f32 = 9.0;

#[derive(Debug)]
pub struct Preferences {
    dialog: Dialog,
    /// The open list of fonts.
    fonts: Option<Chooser>,
    dictionaries: Vec<Installed>,
    /// The open list of dictionaries.
    languages: Option<Chooser>,
}

fn row<'a>(title: &'a str, subtitle: &'a str) -> RowContent<'a> {
    RowContent {
        title,
        subtitle,
        ..RowContent::default()
    }
}

/// Shows a switch and flips the value if it was used.
fn flip(page: &mut Page, title: &str, subtitle: &str, value: &mut bool) {
    *value ^= page.switch(row(title, subtitle), *value);
}

/// Shows a number with buttons for one less and one more.
fn count(page: &mut Page, title: &str, unit: &str, value: &mut u16, limits: &RangeInclusive<u16>) {
    let text = format!("{value} {unit}");
    step(page, title, &text, value, limits);
}

/// Shows a value as text with buttons for one step down and up.
fn step(page: &mut Page, title: &str, text: &str, value: &mut u16, limits: &RangeInclusive<u16>) {
    const STEP_WIDTH: f32 = 40.0;
    let button = |label| RowButton {
        label,
        kind: ButtonKind::Normal,
        width: STEP_WIDTH,
    };
    match page.buttons(title, row(title, text), &[button("−"), button("+")]) {
        Some(0) => *value = (*value - 1).max(*limits.start()),
        Some(_) => *value = (*value + 1).min(*limits.end()),
        None => {}
    }
}

/// Shows a few lines in the chosen colors and font.
fn show_example(page: &mut Page, colors: TextColors, choices: &Choices) {
    const EXAMPLE: [&str; 5] = [
        "// Greets everybody in the list",
        "fn greet(names: &[String]) {",
        "    for (at, name) in names.iter().enumerate() {",
        "        println!(\"{}. Hello {name}!\", at + 1);",
        "    }",
    ];
    const FONT_SIZE: f32 = 13.0;
    const MARGIN: f32 = 12.0;
    let row_height = (FONT_SIZE * choices.line_height()).round();
    let place = page.space(row_height * EXAMPLE.len() as f32 + MARGIN * 2.0);
    let ui = &mut *page.ui;
    ui.canvas.fill_rounded(place, RADIUS, colors.background());
    ui.canvas
        .stroke_rounded(place, RADIUS, 1.0, page.style.palette.popover_border);
    let plain = TextStyle::new(FONT_SIZE, colors.text()).monospace();
    let mut highlighter = Language::of_file(Some("example.rs".as_ref()), "")
        .filter(|_| choices.has_syntax_colors)
        .map(Highlighter::new);
    let inside = place.inset(MARGIN);
    ui.clipped(inside, |ui| {
        for (index, line) in EXAMPLE.iter().enumerate() {
            let parts = highlighter.as_mut().map(|highlighter| highlighter.next_line(line));
            let mut x = inside.x;
            for (text, color) in segments(line, &parts.unwrap_or_default(), colors) {
                let style = TextStyle { color, ..plain };
                let width = ui.text.measure(text, style).width;
                let area = Rect::new(x, inside.y + index as f32 * row_height, width + 1.0, row_height);
                ui.text.draw(ui.canvas, text, area, style);
                x += width;
            }
        }
    });
}

/// Cuts a line into pieces that have one color each.
fn segments<'a>(line: &'a str, parts: &[(std::ops::Range<usize>, Part)], colors: TextColors) -> Vec<(&'a str, Color)> {
    let mut segments = Vec::new();
    let mut at = 0;
    for (range, part) in parts {
        segments.push((&line[at..range.start], colors.text()));
        segments.push((&line[range.clone()], colors.of(*part)));
        at = range.end;
    }
    segments.push((&line[at..], colors.text()));
    segments.retain(|(text, _)| !text.is_empty());
    segments
}

/// Draws lines of text as bars in the colors of a scheme.
fn draw_tile(ui: &mut Ui, place: Rect, colors: TextColors) {
    const MARGIN: f32 = 8.0;
    const BAR_HEIGHT: f32 = 3.0;
    const BAR_GAP: f32 = 4.0;
    const TEXT: Option<Part> = None;
    /// Where each line starts and what follows, as shares of the width.
    type Line = (f32, &'static [(f32, Option<Part>)]);
    const LINES: [Line; 5] = [
        (0.0, &[(0.55, Some(Part::Comment))]),
        (
            0.0,
            &[(0.14, Some(Part::Keyword)), (0.24, Some(Part::Name)), (0.2, TEXT)],
        ),
        (
            0.12,
            &[(0.12, Some(Part::Keyword)), (0.18, TEXT), (0.3, Some(Part::Type))],
        ),
        (0.24, &[(0.2, Some(Part::Name)), (0.34, Some(Part::Text))]),
        (0.12, &[(0.26, TEXT), (0.12, Some(Part::Number))]),
    ];
    ui.canvas.fill_rounded(place, RADIUS, colors.background());
    let inside = place.inset(MARGIN);
    let step = (inside.height - BAR_HEIGHT) / (LINES.len() - 1) as f32;
    for (index, (start, bars)) in LINES.iter().enumerate() {
        let mut x = inside.x + start * inside.width;
        for (share, part) in *bars {
            let bar = Rect::new(x, inside.y + step * index as f32, share * inside.width, BAR_HEIGHT);
            let color = part.map_or_else(|| colors.text(), |part| colors.of(part));
            ui.canvas.fill_rounded(bar, BAR_HEIGHT / 2.0, color);
            x = bar.right() + BAR_GAP;
        }
    }
}

/// Shows all schemes and changes the choice if another one was taken.
fn show_schemes(page: &mut Page, choices: &mut Choices) {
    const COLUMNS: usize = 4;
    const TILE_HEIGHT: f32 = 48.0;
    const NAME_HEIGHT: f32 = 22.0;
    const RING_WIDTH: f32 = 2.0;
    const BADGE_SIZE: f32 = 18.0;
    const CHECK_SIZE: f32 = 12.0;
    /// From the corner of a tile to the middle of its mark.
    const BADGE_INSET: f32 = 11.0;
    let chosen = TextScheme::named(&choices.scheme).name;
    let style = page.style;
    for line in TEXT_SCHEMES.chunks(COLUMNS) {
        let places = page.columns(COLUMNS, TILE_HEIGHT + NAME_HEIGHT);
        for (scheme, place) in line.iter().zip(places) {
            let ui = &mut *page.ui;
            let id = Id::new(("scheme", scheme.name));
            let response = ui.control(id, place);
            let is_chosen = scheme.name == chosen;
            ui.describe(id, place, PartKind::Choice(is_chosen), scheme.name);
            let (tile, name) = place.split_top(TILE_HEIGHT);
            draw_tile(ui, tile, scheme.colors(style.scheme));
            let (ring, width) = if is_chosen {
                (style.palette.accent, RING_WIDTH)
            } else {
                (style.palette.popover_border, 1.0)
            };
            ui.canvas.stroke_rounded(tile, RADIUS, width, ring);
            if is_chosen {
                let corner = Point::new(tile.right() - BADGE_INSET, tile.bottom() - BADGE_INSET);
                ui.canvas.fill_circle(corner, BADGE_SIZE / 2.0, style.palette.accent);
                let check = Rect::centered_at(corner, Size::new(CHECK_SIZE, CHECK_SIZE));
                style.symbol(ui, "object-select-symbolic", check, style.palette.accent_text);
            }
            ui.text
                .draw(ui.canvas, scheme.name, name, style.small().align(rtk::Align::Center));
            style.outer_focus_ring(ui, response, tile, RADIUS);
            if response.is_clicked {
                scheme.name.clone_into(&mut choices.scheme);
                ui.refresh();
            }
        }
    }
}

/// Shows how the text looks and returns whether the list of fonts is wanted.
fn show_appearance(page: &mut Page, choices: &mut Choices) -> bool {
    page.title("Appearance");
    let colors = TextScheme::named(&choices.scheme).colors(page.style.scheme);
    show_example(page, colors, choices);
    show_schemes(page, choices);
    page.group("", 3);
    let font = if choices.font.is_empty() {
        USUAL_FONT
    } else {
        &choices.font
    };
    let wants_font = page.drop_down(row("Font", ""), font);
    let mut size = u16::from(choices.font_size);
    let sizes = u16::from(*FONT_SIZES.start())..=u16::from(*FONT_SIZES.end());
    count(page, "Font Size", "points", &mut size, &sizes);
    choices.font_size = u8::try_from(size).unwrap_or(choices.font_size);
    let height = format!("{:.1} times the font size", choices.line_height());
    step(
        page,
        "Line Height",
        &height,
        &mut choices.line_height_tenths,
        &LINE_HEIGHTS_TENTHS,
    );
    page.group("", 4);
    flip(page, "Line Numbers", "", &mut choices.has_line_numbers);
    flip(page, "Highlight Current Line", "", &mut choices.marks_line);
    flip(
        page,
        "Overview Map",
        "Show a small picture of the whole text beside it",
        &mut choices.has_map,
    );
    flip(
        page,
        "Syntax Colors",
        "Color the words of programs and settings",
        &mut choices.has_syntax_colors,
    );
    wants_font
}

/// Shows how lines wrap and start.
fn show_lines(page: &mut Page, choices: &mut Choices) {
    page.group("Line Wrap", 3);
    flip(page, "Right Margin", "", &mut choices.has_margin);
    count(
        page,
        "Margin Position",
        "letters",
        &mut choices.margin_letters,
        &MARGINS,
    );
    flip(page, "Wrap Lines (Alt+W)", "", &mut choices.wraps);
    page.explained_group(
        "Indentation",
        "Files that already have a style of their own keep it.",
        4,
    );
    flip(
        page,
        "Automatic Indentation",
        "Start new lines below the text of the line before",
        &mut choices.indents_new_lines,
    );
    let kind = usize::from(!choices.uses_tabs);
    if let Some(index) = page.toggles(row("Character", ""), &["Tab", "Space"], kind) {
        choices.uses_tabs = index == 0;
    }
    count(page, "Spaces per Tab", "spaces", &mut choices.tab_width, &INDENT_WIDTHS);
    count(
        page,
        "Spaces per Step",
        "spaces",
        &mut choices.indent_width,
        &INDENT_WIDTHS,
    );
}

/// Shows what is checked and returns whether the list of dictionaries is wanted.
fn show_spelling(page: &mut Page, choices: &mut Choices, dictionaries: &[Installed]) -> bool {
    if dictionaries.is_empty() {
        page.title("Spelling");
        page.note(
            "Words cannot be checked, because no dictionary is installed. They are in packages such as hunspell-en_us.",
        );
        return false;
    }
    page.group("Spelling", 2);
    flip(page, "Check Spelling", "", &mut choices.checks_spelling);
    let used = dictionaries
        .iter()
        .find(|dictionary| dictionary.code == choices.dictionary);
    let name = used.map_or_else(|| USUAL_LANGUAGE.to_owned(), Installed::name);
    page.drop_down(row("Dictionary", ""), &name)
}

fn show_session(page: &mut Page, choices: &mut Choices) {
    page.group("Session", 2);
    flip(
        page,
        "Restore Session",
        "Open the documents of the last time at the start",
        &mut choices.restores_session,
    );
    let clear = RowButton {
        label: "Clear",
        kind: ButtonKind::Destructive,
        width: 80.0,
    };
    let content = row("Recent Documents", "Forget the files this editor opened");
    if page.buttons("recent", content, &[clear]).is_some()
        && let Err(error) = recent::forget_program(env!("CARGO_PKG_NAME"))
    {
        tracing::warn!(%error, "The recent files are still known");
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            dialog: Dialog::default(),
            fonts: None,
            dictionaries: spelling::installed(),
            languages: None,
        }
    }
}

impl Preferences {
    /// Shows the open list of dictionaries and takes the choice.
    fn show_languages(&mut self, ui: &mut Ui, style: &Style, choices: &mut Choices) {
        let Some(event) = self.languages.as_mut().and_then(|languages| languages.show(ui, style)) else {
            return;
        };
        self.languages = None;
        if let ChooserEvent::Chosen(index) = event {
            let chosen = index.checked_sub(1).and_then(|index| self.dictionaries.get(index));
            choices.dictionary = chosen.map(|dictionary| dictionary.code.clone()).unwrap_or_default();
        }
        ui.refresh();
    }

    /// Draws the dialog last, over everything else, and returns whether it was closed.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, choices: &mut Choices) -> bool {
        let bar = SheetBar {
            title: "Preferences",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let is_covered = self.fonts.is_some() || self.languages.is_some();
        let dictionaries = &self.dictionaries;
        let ((wants_font, wants_language), event) = ui.covered(is_covered, |ui| {
            self.dialog.show_sheet(ui, style, bar, |page| {
                let wants_font = show_appearance(page, choices);
                show_lines(page, choices);
                let wants_language = show_spelling(page, choices, dictionaries);
                show_session(page, choices);
                (wants_font, wants_language)
            })
        });
        if wants_font {
            let fonts: Vec<String> = std::iter::once(USUAL_FONT.to_owned())
                .chain(ui.text.monospace_fonts())
                .collect();
            let chosen = fonts.iter().position(|font| *font == choices.font).unwrap_or_default();
            self.fonts = Some(Chooser::new("Font", fonts, Some(chosen)));
            ui.refresh();
        }
        if let Some(event) = self.fonts.as_mut().and_then(|fonts| fonts.show(ui, style)) {
            self.fonts = None;
            if let ChooserEvent::Chosen(index) = event {
                let fonts = ui.text.monospace_fonts();
                choices.font = index
                    .checked_sub(1)
                    .and_then(|index| fonts.get(index).cloned())
                    .unwrap_or_default();
            }
            ui.refresh();
        }
        if wants_language {
            let names: Vec<String> = std::iter::once(USUAL_LANGUAGE.to_owned())
                .chain(self.dictionaries.iter().map(Installed::name))
                .collect();
            let used = |dictionary: &Installed| dictionary.code == choices.dictionary;
            let chosen = self.dictionaries.iter().position(used).map_or(0, |index| index + 1);
            self.languages = Some(Chooser::new("Dictionary", names, Some(chosen)));
            ui.refresh();
        }
        self.show_languages(ui, style, choices);
        event == Some(SheetEvent::Closed)
    }
}
