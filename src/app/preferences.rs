//! The dialog with what the user chooses for all documents.

use rlibadwaita::widgets::{
    ButtonKind, Chooser, ChooserEvent, Dialog, Page, RowButton, RowContent, SheetBar, SheetEvent, SheetRoom, Style,
};
use rtk::window::Ui;

use crate::choices::{Choices, FONT_SIZES};

const USUAL_FONT: &str = "Usual Font";

#[derive(Debug, Default)]
pub struct Preferences {
    dialog: Dialog,
    /// The open list of fonts.
    fonts: Option<Chooser>,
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

/// Shows the rows, changes the choices and returns whether the list of fonts is wanted.
fn show_rows(page: &mut Page, choices: &mut Choices) -> bool {
    const STEP_WIDTH: f32 = 40.0;
    page.group("Appearance", 4);
    let font = if choices.font.is_empty() {
        USUAL_FONT
    } else {
        &choices.font
    };
    let wants_font = page.drop_down(row("Font", ""), font);
    let step = |label| RowButton {
        label,
        kind: ButtonKind::Normal,
        width: STEP_WIDTH,
    };
    let size = format!("{} points", choices.font_size);
    match page.buttons("font size", row("Font Size", &size), &[step("−"), step("+")]) {
        Some(0) => choices.font_size = (choices.font_size - 1).max(*FONT_SIZES.start()),
        Some(_) => choices.font_size = (choices.font_size + 1).min(*FONT_SIZES.end()),
        None => {}
    }
    flip(
        page,
        "Syntax Colors",
        "Color the words of programs and settings",
        &mut choices.has_syntax_colors,
    );
    flip(
        page,
        "Highlight Current Line",
        "Make the line with the caret stand out",
        &mut choices.marks_line,
    );
    page.group("Text", 2);
    flip(
        page,
        "Line Numbers",
        "Show the number beside each line",
        &mut choices.has_line_numbers,
    );
    flip(
        page,
        "Wrap Lines",
        "Continue long lines in the next row",
        &mut choices.wraps,
    );
    wants_font
}

impl Preferences {
    /// Draws the dialog last, over everything else, and returns whether it was closed.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, choices: &mut Choices) -> bool {
        let bar = SheetBar {
            title: "Preferences",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let is_covered = self.fonts.is_some();
        let (wants_font, event) = ui.covered(is_covered, |ui| {
            self.dialog.show_sheet(ui, style, bar, |page| show_rows(page, choices))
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
        event == Some(SheetEvent::Closed)
    }
}
