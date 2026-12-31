//! The list of files used last, which opens below the button that opens files.

use std::path::{Path, PathBuf};

use rlibadwaita::widgets::{FieldEnds, FieldEvent, ScrollArea, Style, TextField, flat_button, popover, symbol_button};
use rtk::{
    Align, Rect, Size,
    file_types::FileTypes,
    reader::PartKind,
    recent,
    window::{Id, Keysym, Modifiers, Ui},
};

use crate::document::folder_text;

pub const OPEN_WIDTH: f32 = 76.0;
const WIDTH: f32 = 400.0;
const MAX_HEIGHT: f32 = 460.0;
const ROW_HEIGHT: f32 = 52.0;
const FIELD_HEIGHT: f32 = 34.0;
const GAP: f32 = 6.0;
const RADIUS: f32 = 9.0;
/// Older files are found with the window that opens files.
const MOST_FILES: usize = 40;
const FIELD: &str = "recent-search";

struct RecentFile {
    path: PathBuf,
    name: String,
    folder: String,
}

/// The open list.
pub struct RecentList {
    files: Vec<RecentFile>,
    search: TextField,
    scroll: ScrollArea,
    /// The row the keyboard is at.
    cursor: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentEvent {
    Open(PathBuf),
    /// The file is not in the list.
    Browse,
    Closed,
}

fn is_text(types: &FileTypes, path: &Path) -> bool {
    let kind = types.of_file(path);
    types.with_parents(&kind).iter().any(|kind| kind == "text/plain")
}

/// Draws the button that opens the list and returns whether it was used.
pub fn open_button(ui: &mut Ui, style: &Style, place: Rect) -> bool {
    const ARROW_WIDTH: f32 = 28.0;
    let response = flat_button(ui, style, Id::new("open"), place, "Open", false);
    let (label, arrow) = place.split_left(place.width - ARROW_WIDTH);
    ui.text.draw(ui.canvas, "Open", label, style.bold().align(Align::End));
    style.symbol(ui, "pan-down-symbolic", arrow, style.palette.text);
    response.is_clicked
}

impl RecentList {
    pub fn open(ui: &mut Ui) -> Self {
        let known = recent::recent().unwrap_or_else(|error| {
            tracing::warn!(%error, "The recent files are not known");
            Vec::new()
        });
        let types = FileTypes::load();
        let files = known
            .into_iter()
            .filter(|path| path.is_file() && is_text(&types, path))
            .take(MOST_FILES);
        ui.focus(Id::new(FIELD));
        Self {
            files: files
                .map(|path| RecentFile {
                    name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    folder: path.parent().map(folder_text).unwrap_or_default(),
                    path,
                })
                .collect(),
            search: TextField::default(),
            scroll: ScrollArea::default(),
            cursor: 0,
        }
    }

    /// Returns the files whose names or folders have the typed text in them.
    fn shown(&self) -> Vec<usize> {
        let wanted = self.search.text().trim().to_lowercase();
        let has_text = |file: &RecentFile| {
            file.name.to_lowercase().contains(&wanted) || file.folder.to_lowercase().contains(&wanted)
        };
        (0..self.files.len())
            .filter(|index| has_text(&self.files[*index]))
            .collect()
    }

    /// Draws the list last, over everything else.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, button_place: Rect) -> Option<RecentEvent> {
        let shown = self.shown();
        self.cursor = self.cursor.min(shown.len().saturating_sub(1));
        let list_height = shown.len().max(1) as f32 * ROW_HEIGHT;
        let height = (list_height + FIELD_HEIGHT + GAP * 4.0).min(MAX_HEIGHT);
        let width = WIDTH.min(ui.area.width - GAP * 4.0);
        let inside = popover(ui, style, "Open Recent", button_place, Size::new(width, height));
        let (top, list) = inside.split_top(FIELD_HEIGHT);
        let (_, list) = list.split_top(GAP);
        let mut event = self.show_top(ui, style, top, &shown);
        if shown.is_empty() {
            let hint = style.small().align(Align::Center);
            let text = if self.files.is_empty() {
                "No Recent Files"
            } else {
                "No Results"
            };
            ui.text.draw(ui.canvas, text, list, hint);
            ui.describe_text(list, PartKind::Text, text);
        }
        let mut scroll = std::mem::take(&mut self.scroll);
        let used = scroll.show(ui, style, list, list_height, |ui, content| {
            let mut used = None;
            for (row, index) in shown.iter().enumerate() {
                let top = content.y + row as f32 * ROW_HEIGHT;
                let place = Rect::new(content.x, top, content.width, ROW_HEIGHT);
                if self.show_file(ui, style, place, row, *index) {
                    used = Some(*index);
                }
            }
            used
        });
        self.scroll = scroll;
        if let Some(index) = used {
            event = Some(RecentEvent::Open(self.files[index].path.clone()));
        }
        // The space between the rows keeps the list open.
        ui.sense(Id::new("popover"), inside);
        if ui.shortcut(Modifiers::NONE, Keysym::Escape) || (event.is_none() && ui.take_press()) {
            event = Some(RecentEvent::Closed);
        }
        event
    }

    fn show_top(&mut self, ui: &mut Ui, style: &Style, top: Rect, shown: &[usize]) -> Option<RecentEvent> {
        let last = shown.len().saturating_sub(1);
        for (key, cursor) in [
            (Keysym::Down, (self.cursor + 1).min(last)),
            (Keysym::Up, self.cursor.saturating_sub(1)),
        ] {
            if ui.shortcut(Modifiers::NONE, key) {
                self.cursor = cursor;
                let height = MAX_HEIGHT - FIELD_HEIGHT - GAP * 4.0;
                self.scroll.reveal(cursor as f32 * ROW_HEIGHT, ROW_HEIGHT, height);
            }
        }
        let (field, browse) = top.split_left(top.width - FIELD_HEIGHT - GAP);
        let browse = Rect::new(browse.x + GAP, browse.y, FIELD_HEIGHT, FIELD_HEIGHT);
        let ends = FieldEnds {
            symbol: "edit-find-symbolic",
            note: "",
            hint: "Search Documents",
        };
        let mut event = None;
        match self.search.show_with_ends(ui, style, Id::new(FIELD), field, ends) {
            Some(FieldEvent::Changed) => {
                self.cursor = 0;
                self.scroll.scroll_to(0.0);
                ui.refresh();
            }
            Some(FieldEvent::Submitted) => {
                let chosen = shown.get(self.cursor);
                event = chosen.map(|index| RecentEvent::Open(self.files[*index].path.clone()));
            }
            Some(FieldEvent::Dismissed) => event = Some(RecentEvent::Closed),
            None => {}
        }
        let symbol = "document-open-symbolic";
        if symbol_button(ui, style, Id::new("browse"), browse, symbol, false).is_clicked {
            event = Some(RecentEvent::Browse);
        }
        event
    }

    /// Draws a file and returns whether it was chosen.
    fn show_file(&self, ui: &mut Ui, style: &Style, place: Rect, row: usize, index: usize) -> bool {
        const LINE_HEIGHT: f32 = 20.0;
        const MARGIN: f32 = 12.0;
        let file = &self.files[index];
        let id = Id::new(("recent", index));
        let response = ui.sense(id, place);
        ui.describe_more(
            id,
            place,
            PartKind::ListItem(row == self.cursor),
            &file.name,
            &file.folder,
        );
        let at_rest = if row == self.cursor {
            style.palette.control
        } else {
            rtk::Color::TRANSPARENT
        };
        let color = style.control_color(response, at_rest);
        ui.canvas.fill_rounded(place.inset(1.0), RADIUS, color);
        let text = Rect::new(
            place.x + MARGIN,
            place.center().y - LINE_HEIGHT,
            place.width - MARGIN * 2.0,
            LINE_HEIGHT,
        );
        ui.text.draw(ui.canvas, &file.name, text, style.text());
        ui.text.draw(
            ui.canvas,
            &file.folder,
            text.translated(0.0, LINE_HEIGHT),
            style.small(),
        );
        response.is_clicked
    }
}
