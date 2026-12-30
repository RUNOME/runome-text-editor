//! The bar that finds and replaces text.

use rlibadwaita::widgets::{ButtonKind, FieldEvent, FindEvent, FindField, Style, TextField, button};
use rtk::{
    Edit, Rect,
    window::{Id, Ui},
};

use crate::{document::Document, page};

const FIELD_WIDTH: f32 = 220.0;
const LINE_FIELD: &str = "line";
const WIDE_BUTTON: f32 = 84.0;

#[derive(Debug, Default)]
pub struct SearchBar {
    is_open: bool,
    can_replace: bool,
    wanted: FindField,
    replacement: TextField,
    /// The number of the line to go to, while it is typed.
    line: Option<TextField>,
}

impl SearchBar {
    /// Opens the bar with the selected text in it.
    pub fn open(&mut self, ui: &mut Ui, document: &Document, can_replace: bool) {
        self.is_open = true;
        self.line = None;
        self.can_replace = can_replace;
        self.wanted.open(ui, document.area.selected_text());
    }

    /// Opens the bar to type the number of a line.
    pub fn open_line(&mut self, ui: &mut Ui) {
        self.is_open = false;
        self.line = Some(TextField::default());
        ui.focus(Id::new(LINE_FIELD));
    }

    fn show_line(&mut self, ui: &mut Ui, style: &Style, area: Rect, document: &mut Document) -> Rect {
        let Some(line) = &mut self.line else {
            return area;
        };
        let (mut left, rest) = FindField::bar(area);
        let place = FindField::place(&mut left, FIELD_WIDTH);
        let event = line.show(ui, style, Id::new(LINE_FIELD), place, "Go to line");
        if event == Some(FieldEvent::Submitted)
            && let Ok(number) = line.text().trim().parse::<usize>()
        {
            document.area.go_to_line(number.saturating_sub(1));
        }
        if matches!(event, Some(FieldEvent::Submitted | FieldEvent::Dismissed)) {
            self.line = None;
            self.close(ui);
        }
        rest
    }

    pub fn find(&mut self, document: &mut Document, is_backward: bool) {
        let wanted = self.wanted.text();
        self.wanted.is_missing = !wanted.is_empty() && !document.area.find(wanted, is_backward);
    }

    fn close(&mut self, ui: &mut Ui) {
        self.is_open = false;
        page::focus(ui);
        ui.refresh();
    }

    /// Replaces the found text and goes to the next place.
    fn replace(&mut self, ui: &mut Ui, document: &mut Document) {
        let selected = document.area.selected_text().unwrap_or_default();
        if !selected.is_empty() && selected.to_lowercase() == self.wanted.text().to_lowercase() {
            let new = self.replacement.text();
            let edit = if new.is_empty() {
                Edit::DeleteBefore
            } else {
                Edit::Insert(new.to_owned())
            };
            document.area.edit(ui.text, edit);
        }
        self.find(document, false);
    }

    /// Draws the open bar at the top of an area and returns the rest.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, area: Rect, document: &mut Document) -> Rect {
        if !self.is_open {
            return self.show_line(ui, style, area, document);
        }
        let (mut left, rest) = FindField::bar(area);
        match self.wanted.show(ui, style, &mut left) {
            Some(FindEvent::Find { is_backward }) => self.find(document, is_backward),
            Some(FindEvent::Dismissed) => self.close(ui),
            Some(FindEvent::Changed) | None => {}
        }
        if self.can_replace {
            let field = Id::new("replacement");
            let place = FindField::place(&mut left, FIELD_WIDTH);
            match self.replacement.show(ui, style, field, place, "Replace with") {
                Some(FieldEvent::Submitted) => self.replace(ui, document),
                Some(FieldEvent::Dismissed) => self.close(ui),
                Some(FieldEvent::Changed) | None => {}
            }
            let kind = ButtonKind::Normal;
            let place = FindField::place(&mut left, WIDE_BUTTON);
            if button(ui, style, Id::new("replace"), place, "Replace", kind).is_clicked {
                self.replace(ui, document);
            }
        }
        self.wanted.show_result(ui, style, left);
        rest
    }
}
