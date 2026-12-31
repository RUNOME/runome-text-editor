//! Prints a document with the print window of the desktop.

use rlibadwaita::ColorScheme;
use rtk::{
    Color, Rect, Size, TextStyle,
    print::{Paper, PrintJob},
    window::Ui,
};
use runome_settings_daemon::client::print::{self, PrintChoice, PrintQuestion, Printout, Sheet};

use super::{Editor, questions::Asking};
use crate::{page, schemes::TextScheme};

const POINTS_PER_INCH: f32 = 72.0;
const PIXELS_PER_INCH: f32 = 96.0;
const MILLIMETERS_PER_INCH: f32 = 25.4;
/// Text closer to the edge is hard to hold and to read, in points.
const MIN_MARGIN: f32 = 36.0;

/// How far a document is on its way to the printer.
pub enum Printing {
    /// The user chooses a printer for the document with this number.
    Choosing(u64, PrintQuestion),
    Sending(Printout),
}

fn paper(sheet: &Sheet) -> Paper {
    let points = |millimeters: f64| millimeters as f32 / MILLIMETERS_PER_INCH * POINTS_PER_INCH;
    let margin = |millimeters: f64| points(millimeters).max(MIN_MARGIN);
    let size = Size::new(points(sheet.width), points(sheet.height));
    let (left, top) = (margin(sheet.left), margin(sheet.top));
    let inside = Rect::new(
        left,
        top,
        size.width - left - margin(sheet.right),
        size.height - top - margin(sheet.bottom),
    );
    Paper { size, inside }
}

impl Editor {
    pub(super) fn is_choosing_printer(&self) -> bool {
        matches!(self.printing, Some(Printing::Choosing(..)))
    }

    /// Returns whether a document would get lost if the program ended now.
    pub(super) fn is_sending(&self) -> bool {
        matches!(self.printing, Some(Printing::Sending(_)))
    }

    pub(super) fn ask_for_printer(&mut self) {
        if self.printing.is_some() {
            return;
        }
        let document = &self.documents[self.selected];
        let waker = self.waker.clone();
        let title = format!("Print “{}”", document.name());
        let question = print::ask(title, self.waker.window_name(), move || waker.wake());
        self.printing = Some(Printing::Choosing(document.number, question));
    }

    /// Goes on once the user chose a printer or the document arrived there.
    pub(super) fn follow_printing(&mut self, ui: &mut Ui) {
        let result = match self.printing.take() {
            None => return,
            Some(Printing::Choosing(number, question)) => match question.take_answer() {
                None => {
                    self.printing = Some(Printing::Choosing(number, question));
                    return;
                }
                Some(answer) => {
                    page::focus(ui);
                    answer.and_then(|choice| match choice {
                        Some(choice) => self.send_to_printer(ui, number, &choice),
                        None => Ok(()),
                    })
                }
            },
            Some(Printing::Sending(printout)) => match printout.take_answer() {
                None => {
                    self.printing = Some(Printing::Sending(printout));
                    return;
                }
                Some(answer) => answer,
            },
        };
        if let Err(problem) = result {
            self.asking = Some(Asking::Problem(format!("The document cannot be printed: {problem}")));
        }
    }

    fn send_to_printer(&mut self, ui: &mut Ui, number: u64, choice: &PrintChoice) -> Result<(), String> {
        let Some(document) = self.documents.iter().find(|document| document.number == number) else {
            return Ok(());
        };
        let colors = TextScheme::named(&self.choices.scheme).colors(ColorScheme::Light);
        let lines = document.print_lines(self.choices.has_syntax_colors.then_some(colors));
        let points = f32::from(self.choices.font_size) / PIXELS_PER_INCH * POINTS_PER_INCH;
        let title = document.name();
        let pdf = ui.text.print(&PrintJob {
            title: &title,
            paper: paper(&choice.sheet),
            style: TextStyle::new(points, Color::from_rgb(0)).monospace(),
            tab_width: self.choices.tab_width,
            has_line_numbers: self.choices.has_line_numbers,
            lines: &lines,
            pages: choice.pages.as_deref(),
        })?;
        let waker = self.waker.clone();
        let parent = self.waker.window_name();
        let printout = print::send(title, parent, choice, pdf, move || waker.wake());
        self.printing = Some(Printing::Sending(printout));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_margins_grow_and_large_ones_stay() {
        let paper = paper(&Sheet {
            width: 215.9,
            height: 279.4,
            top: 25.4,
            right: 5.0,
            bottom: 25.4,
            left: 0.0,
        });
        let rounded = |value: f32| value.round() as i32;
        assert_eq!((rounded(paper.size.width), rounded(paper.size.height)), (612, 792));
        assert_eq!((rounded(paper.inside.x), rounded(paper.inside.y)), (36, 72));
        assert_eq!(
            (rounded(paper.inside.right()), rounded(paper.inside.bottom())),
            (576, 720)
        );
    }
}
