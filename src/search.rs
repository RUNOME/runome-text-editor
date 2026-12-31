//! The bar at the bottom of the window that finds and replaces text.

use regex::{Regex, RegexBuilder};
use rlibadwaita::widgets::{
    ButtonKind, FieldEnds, FieldEvent, Style, TextField, button, disabled_button, symbol_button,
};
use rtk::{
    Place, Rect, Seek,
    window::{Id, Ui},
};

use crate::{document::Document, page};

const ROW_HEIGHT: f32 = 34.0;
const GAP: f32 = 6.0;
const EDGE: f32 = 6.0;
const FIELD_WIDTH: f32 = 280.0;
const MIN_FIELD_WIDTH: f32 = 100.0;
const REPLACE_WIDTH: f32 = 82.0;
const REPLACE_ALL_WIDTH: f32 = 108.0;
const WANTED: &str = "wanted";
const LINE: &str = "line";

/// How the typed text is understood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub is_regex: bool,
    pub is_case_sensitive: bool,
    pub is_whole_word: bool,
}

impl Rules {
    fn pattern(self, wanted: &str) -> Result<Regex, regex::Error> {
        let text = if self.is_regex {
            wanted.to_owned()
        } else {
            regex::escape(wanted)
        };
        let text = if self.is_whole_word {
            format!(r"\b(?:{text})\b")
        } else {
            text
        };
        RegexBuilder::new(&text)
            .case_insensitive(!self.is_case_sensitive)
            .build()
    }
}

/// What the bar is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Find,
    Replace,
    Line,
}

/// What a search was made for, so that it is repeated only after a change.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    document: u64,
    revision: u64,
    wanted: String,
    rules: Rules,
}

#[derive(Debug, Default)]
struct Found {
    asked: Option<Asked>,
    /// Nothing if the typed pattern is not finished or wrong.
    pattern: Option<Regex>,
    places: Vec<Place>,
}

#[derive(Debug, Default)]
pub struct SearchBar {
    mode: Option<Mode>,
    pub rules: Rules,
    wanted: TextField,
    replacement: TextField,
    line: TextField,
    found: Found,
}

/// What the user wants from the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SearchEvent {
    /// The menu with the rules, at its button.
    ShowRules(Rect),
}

/// Takes the space for the next control from the left side of a row.
fn take(left: &mut Rect, width: f32) -> Rect {
    let (place, rest) = left.split_left(width);
    (_, *left) = rest.split_left(GAP);
    place
}

impl SearchBar {
    /// Opens the bar with the selected text in it.
    pub fn open(&mut self, ui: &mut Ui, document: &Document, can_replace: bool) {
        self.mode = Some(if can_replace { Mode::Replace } else { Mode::Find });
        let selected = document.area.selected_text().filter(|text| !text.contains('\n'));
        if let Some(text) = selected {
            self.wanted.set_text(text);
        }
        self.wanted.select(0, self.wanted.text().len());
        ui.focus(Id::new(WANTED));
    }

    /// Opens the bar to type the number of a line.
    pub fn open_line(&mut self, ui: &mut Ui) {
        self.mode = Some(Mode::Line);
        self.line = TextField::default();
        ui.focus(Id::new(LINE));
    }

    fn close(&mut self, ui: &mut Ui) {
        self.mode = None;
        page::focus(ui);
        ui.refresh();
    }

    /// Returns the found places while the bar is open, which the page marks.
    pub fn places(&mut self, document: &Document) -> &[Place] {
        if !matches!(self.mode, Some(Mode::Find | Mode::Replace)) {
            return &[];
        }
        self.search(document);
        &self.found.places
    }

    fn search(&mut self, document: &Document) {
        let asked = Asked {
            document: document.number,
            revision: document.area.revision(),
            wanted: self.wanted.text().to_owned(),
            rules: self.rules,
        };
        if self.found.asked.as_ref() == Some(&asked) {
            return;
        }
        let pattern = asked.rules.pattern(&asked.wanted).ok();
        let pattern = pattern.filter(|_| !asked.wanted.is_empty());
        let places = pattern.as_ref().map(|pattern| {
            document
                .area
                .places(|line| pattern.find_iter(line).map(|found| found.range()).collect())
        });
        self.found = Found {
            asked: Some(asked),
            pattern,
            places: places.unwrap_or_default(),
        };
    }

    pub fn go(&mut self, document: &mut Document, seek: Seek) {
        self.search(document);
        document.area.go_to_place(&self.found.places, seek);
    }

    /// Replaces some of the found places, where a pattern can use the parts it found.
    fn replace(&mut self, document: &mut Document, places: &[Place]) {
        let Some(pattern) = &self.found.pattern else {
            return;
        };
        let new = self.replacement.text();
        let is_regex = self.rules.is_regex;
        document.area.replace(places, |line, part| {
            let mut text = String::new();
            match pattern.captures_at(line, part.start) {
                Some(parts) if is_regex => parts.expand(new, &mut text),
                _ => text.push_str(new),
            }
            text
        });
    }

    /// Replaces the selected place and goes to the next one.
    fn replace_one(&mut self, document: &mut Document) {
        self.search(document);
        match document.area.selected_place(&self.found.places) {
            Some(selected) => {
                let place = self.found.places[selected].clone();
                self.replace(document, &[place]);
                self.go(document, Seek::Here);
            }
            None => self.go(document, Seek::Next),
        }
    }

    pub fn replace_all(&mut self, document: &mut Document) {
        self.search(document);
        let places = std::mem::take(&mut self.found.places);
        self.replace(document, &places);
        self.found.asked = None;
    }

    /// Returns which of how many places is selected.
    fn note(&self, document: &Document) -> String {
        if self.wanted.text().is_empty() {
            return String::new();
        }
        if self.found.pattern.is_none() {
            return "Not a pattern".to_owned();
        }
        let selected = document.area.selected_place(&self.found.places);
        let number = selected.map_or(0, |index| index + 1);
        format!("{number} of {}", self.found.places.len())
    }

    /// Draws the open bar at the bottom of an area and returns the rest with what the user wants.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        area: Rect,
        document: &mut Document,
    ) -> (Rect, Option<SearchEvent>) {
        let Some(mode) = self.mode else {
            return (area, None);
        };
        let row_count = if mode == Mode::Replace { 2.0 } else { 1.0 };
        let height = row_count * (ROW_HEIGHT + GAP) - GAP + EDGE * 2.0;
        let (rest, bar) = area.split_top((area.height - height).max(0.0));
        ui.canvas.fill(bar, style.palette.window);
        ui.canvas
            .fill(Rect::new(bar.x, bar.y, bar.width, 1.0), style.palette.card_line);
        let buttons_width = (ROW_HEIGHT + GAP) * 5.0;
        let field_width = (bar.width - EDGE * 2.0 - buttons_width).clamp(MIN_FIELD_WIDTH, FIELD_WIDTH);
        let width = field_width + buttons_width;
        let left = (bar.center().x - width / 2.0).round().max(bar.x + EDGE);
        let row = Rect::new(left, bar.y + EDGE, width, ROW_HEIGHT);
        if mode == Mode::Line {
            self.show_line(ui, style, row, field_width, document);
            return (rest, None);
        }
        let event = self.show_find(ui, style, row, field_width, document);
        if mode == Mode::Replace {
            let row = row.translated(0.0, ROW_HEIGHT + GAP);
            self.show_replace(ui, style, row, field_width, document);
        }
        (rest, event)
    }

    fn show_find(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        mut row: Rect,
        field_width: f32,
        document: &mut Document,
    ) -> Option<SearchEvent> {
        self.search(document);
        let note = self.note(document);
        let ends = FieldEnds {
            symbol: "edit-find-symbolic",
            note: &note,
            hint: "Search",
        };
        let field = take(&mut row, field_width);
        let is_backward = ui.input.modifiers.is_shift;
        match self.wanted.show_with_ends(ui, style, Id::new(WANTED), field, ends) {
            Some(FieldEvent::Changed) => {
                self.go(document, Seek::Here);
                ui.refresh();
            }
            Some(FieldEvent::Submitted) => {
                self.go(document, if is_backward { Seek::Previous } else { Seek::Next });
                ui.refresh();
            }
            Some(FieldEvent::Dismissed) => self.close(ui),
            None => {}
        }
        for (symbol, seek) in [("go-up-symbolic", Seek::Previous), ("go-down-symbolic", Seek::Next)] {
            let place = take(&mut row, ROW_HEIGHT);
            if symbol_button(ui, style, Id::new(symbol), place, symbol, false).is_clicked {
                self.go(document, seek);
                ui.refresh();
            }
        }
        let can_replace = self.mode == Some(Mode::Replace);
        let place = take(&mut row, ROW_HEIGHT);
        let symbol = "edit-find-replace-symbolic";
        if symbol_button(ui, style, Id::new(symbol), place, symbol, can_replace).is_clicked {
            self.mode = Some(if can_replace { Mode::Find } else { Mode::Replace });
            ui.refresh();
        }
        let rules = take(&mut row, ROW_HEIGHT);
        let symbol = "emblem-system-symbolic";
        let wants_rules = symbol_button(ui, style, Id::new(symbol), rules, symbol, false).is_clicked;
        let place = take(&mut row, ROW_HEIGHT);
        let close = "window-close-symbolic";
        if symbol_button(ui, style, Id::new("search-close"), place, close, false).is_clicked {
            self.close(ui);
        }
        wants_rules.then_some(SearchEvent::ShowRules(rules))
    }

    fn show_replace(&mut self, ui: &mut Ui, style: &Style, mut row: Rect, field_width: f32, document: &mut Document) {
        let ends = FieldEnds {
            symbol: "edit-find-replace-symbolic",
            note: "",
            hint: "Replace",
        };
        let field = take(&mut row, field_width);
        let id = Id::new("replacement");
        match self.replacement.show_with_ends(ui, style, id, field, ends) {
            Some(FieldEvent::Submitted) => {
                self.replace_one(document);
                ui.refresh();
            }
            Some(FieldEvent::Dismissed) => self.close(ui),
            Some(FieldEvent::Changed) | None => {}
        }
        let (one, all) = (take(&mut row, REPLACE_WIDTH), take(&mut row, REPLACE_ALL_WIDTH));
        let (one_id, all_id) = (Id::new("replace"), Id::new("replace-all"));
        let kind = ButtonKind::Normal;
        if self.found.places.is_empty() {
            disabled_button(ui, style, one_id, one, "Replace", kind);
            disabled_button(ui, style, all_id, all, "Replace All", kind);
            return;
        }
        if button(ui, style, one_id, one, "Replace", kind).is_clicked {
            self.replace_one(document);
            ui.refresh();
        }
        if button(ui, style, all_id, all, "Replace All", kind).is_clicked {
            self.replace_all(document);
            ui.refresh();
        }
    }

    fn show_line(&mut self, ui: &mut Ui, style: &Style, mut row: Rect, field_width: f32, document: &mut Document) {
        let count = document.area.line_count();
        let ends = FieldEnds {
            symbol: "go-jump-symbolic",
            note: &format!("1 to {count}"),
            hint: "Go to Line",
        };
        let field = take(&mut row, field_width);
        match self.line.show_with_ends(ui, style, Id::new(LINE), field, ends) {
            Some(FieldEvent::Submitted) => {
                if let Ok(number) = self.line.text().trim().parse::<usize>() {
                    document.area.go_to_line(number.saturating_sub(1));
                }
                self.close(ui);
            }
            Some(FieldEvent::Dismissed) => self.close(ui),
            Some(FieldEvent::Changed) | None => {}
        }
        let place = take(&mut row, ROW_HEIGHT);
        let close = "window-close-symbolic";
        if symbol_button(ui, style, Id::new("search-close"), place, close, false).is_clicked {
            self.close(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use rtk::{Color, Edit, TextEngine, TextStyle};

    use super::*;

    fn document(text: &str) -> Document {
        let mut engine = TextEngine::new();
        let mut document = Document::new(&mut engine, TextStyle::new(14.0, Color::WHITE));
        document.area.edit(&mut engine, Edit::Insert(text.to_owned()));
        document.area.go_to_line(0);
        document
    }

    fn bar(wanted: &str, replacement: &str, rules: Rules) -> SearchBar {
        SearchBar {
            mode: Some(Mode::Replace),
            rules,
            wanted: TextField::new(wanted),
            replacement: TextField::new(replacement),
            ..SearchBar::default()
        }
    }

    #[test]
    fn rules_decide_what_is_found() {
        let document = document("Cat cat concat c.t\ncat");
        let usual = Rules::default();
        let cases = [
            ("cat", usual, 4),
            (
                "cat",
                Rules {
                    is_case_sensitive: true,
                    ..usual
                },
                3,
            ),
            (
                "cat",
                Rules {
                    is_whole_word: true,
                    ..usual
                },
                3,
            ),
            ("c.t", usual, 1),
            (
                "c.t",
                Rules {
                    is_regex: true,
                    ..usual
                },
                5,
            ),
            (
                "(",
                Rules {
                    is_regex: true,
                    ..usual
                },
                0,
            ),
            ("", usual, 0),
        ];
        for (wanted, rules, expected) in cases {
            let count = bar(wanted, "", rules).places(&document).len();
            assert_eq!(count, expected, "{wanted} {rules:?}");
        }
    }

    #[test]
    fn patterns_can_reuse_what_they_found() {
        let mut document = document("a=1\nb=22");
        let rules = Rules {
            is_regex: true,
            ..Rules::default()
        };
        bar(r"(\w)=(\d+)", "$2=$1", rules).replace_all(&mut document);
        assert_eq!(document.area.text(), "1=a\n22=b");
        document.area.undo();
        bar("=", "$1", Rules::default()).replace_all(&mut document);
        assert_eq!(document.area.text(), "a$11\nb$122");
    }

    #[test]
    fn one_place_after_the_other_is_replaced() {
        let mut document = document("one one one");
        let mut bar = bar("one", "one more", Rules::default());
        bar.go(&mut document, Seek::Here);
        assert_eq!(bar.note(&document), "1 of 3");
        bar.replace_one(&mut document);
        assert_eq!(document.area.text(), "one more one one");
        assert_eq!(document.area.selected_text().as_deref(), Some("one"));
        bar.replace_one(&mut document);
        assert_eq!(document.area.text(), "one more one more one");
    }
}
