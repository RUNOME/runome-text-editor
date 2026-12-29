//! The bar that finds and replaces text.

use rlibadwaita::widgets::{ButtonKind, FieldEvent, Style, TextField, button, symbol_button};
use rtk::{
    Edit, Rect,
    window::{Id, Ui},
};

use crate::{document::Document, page};

const HEIGHT: f32 = 46.0;
const PADDING: f32 = 6.0;
const FIELD_WIDTH: f32 = 220.0;
const WIDE_BUTTON: f32 = 84.0;

#[derive(Debug, Default)]
pub struct SearchBar {
    is_open: bool,
    can_replace: bool,
    wanted: TextField,
    replacement: TextField,
    is_missing: bool,
}

impl SearchBar {
    /// Opens the bar with the selected text in it.
    pub fn open(&mut self, ui: &mut Ui, document: &Document, can_replace: bool) {
        self.is_open = true;
        self.can_replace = can_replace;
        self.is_missing = false;
        let selected = document.area.selected_text().filter(|text| !text.contains('\n'));
        let text = selected.unwrap_or_else(|| self.wanted.text().to_owned());
        self.wanted.set_text(text);
        ui.focus(Id::new("find"));
    }

    pub fn find(&mut self, document: &mut Document, is_backward: bool) {
        let wanted = self.wanted.text();
        self.is_missing = !wanted.is_empty() && !document.area.find(wanted, is_backward);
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
            return area;
        }
        let (bar, rest) = area.split_top(HEIGHT);
        let mut left = bar.inset(PADDING);
        let mut place = |width: f32| {
            let (place, rest) = left.split_left(width);
            (_, left) = rest.split_left(PADDING);
            place
        };
        match self.wanted.show(ui, style, Id::new("find"), place(FIELD_WIDTH), "Find") {
            Some(FieldEvent::Submitted) => self.find(document, ui.input.modifiers.is_shift),
            Some(FieldEvent::Dismissed) => self.close(ui),
            Some(FieldEvent::Changed) => self.is_missing = false,
            None => {}
        }
        for (symbol, is_backward) in [("go-up-symbolic", true), ("go-down-symbolic", false)] {
            let id = Id::new(("find", is_backward));
            if symbol_button(ui, style, id, place(bar.height - PADDING * 2.0), symbol, false).is_clicked {
                self.find(document, is_backward);
            }
        }
        if self.can_replace {
            let field = Id::new("replacement");
            match self
                .replacement
                .show(ui, style, field, place(FIELD_WIDTH), "Replace with")
            {
                Some(FieldEvent::Submitted) => self.replace(ui, document),
                Some(FieldEvent::Dismissed) => self.close(ui),
                Some(FieldEvent::Changed) | None => {}
            }
            let kind = ButtonKind::Normal;
            if button(ui, style, Id::new("replace"), place(WIDE_BUTTON), "Replace", kind).is_clicked {
                self.replace(ui, document);
            }
        }
        if self.is_missing {
            ui.text.draw(ui.canvas, "Not found", left, style.small());
        }
        rest
    }
}
