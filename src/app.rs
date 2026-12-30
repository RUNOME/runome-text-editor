//! The window with its documents, menus and questions.

use std::path::{Path, PathBuf};

use rlibadwaita::widgets::{
    Answer, ButtonKind, FilePicker, HeaderBar, Menu, MenuItem, PickerEvent, PickerKind, Question, Style, StyleWatch,
    TabAction, button, tab_bar,
};
use rtk::{
    Color, Point, Rect,
    window::{App, Copied, DropKind, Id, Keysym, Modifiers, Request, Ui, Waker},
};

use crate::{
    choices::Choices,
    document::Document,
    page::{self, PageLook},
    search::SearchBar,
};

const FONT_SIZE: f32 = 14.5;
const ZOOM_STEP: f32 = 1.1;
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 4.0;
const OPEN_WIDTH: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKind {
    Main,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab,
    NextTab,
    PreviousTab,
    MoveTabRight,
    MoveTabLeft,
    ReopenTab,
    CloseWindow,
    Fullscreen,
    ShowMenu,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    FindNext,
    FindPrevious,
    Replace,
    GoToLine,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    LineNumbers,
    SyntaxColors,
    WrapLines,
}

const CTRL: Modifiers = Modifiers::CTRL;
const SHORTCUTS: [(Modifiers, Keysym, Action); 30] = [
    (CTRL, Keysym::n, Action::New),
    (CTRL, Keysym::t, Action::New),
    (CTRL, Keysym::o, Action::Open),
    (CTRL, Keysym::s, Action::Save),
    (Modifiers::CTRL_SHIFT, Keysym::s, Action::SaveAs),
    (CTRL, Keysym::w, Action::CloseTab),
    (CTRL, Keysym::Page_Down, Action::NextTab),
    (CTRL, Keysym::Page_Up, Action::PreviousTab),
    (Modifiers::CTRL_SHIFT, Keysym::Page_Down, Action::MoveTabRight),
    (Modifiers::CTRL_SHIFT, Keysym::Page_Up, Action::MoveTabLeft),
    (Modifiers::CTRL_SHIFT, Keysym::t, Action::ReopenTab),
    (Modifiers::CTRL_SHIFT, Keysym::w, Action::CloseWindow),
    (Modifiers::NONE, Keysym::F11, Action::Fullscreen),
    (Modifiers::NONE, Keysym::F10, Action::ShowMenu),
    (Modifiers::CTRL_SHIFT, Keysym::g, Action::FindPrevious),
    (Modifiers::SHIFT, Keysym::F3, Action::FindPrevious),
    (CTRL, Keysym::i, Action::GoToLine),
    (CTRL, Keysym::k, Action::Replace),
    (CTRL, Keysym::z, Action::Undo),
    (Modifiers::CTRL_SHIFT, Keysym::z, Action::Redo),
    (CTRL, Keysym::y, Action::Redo),
    (CTRL, Keysym::f, Action::Find),
    (CTRL, Keysym::g, Action::FindNext),
    (CTRL, Keysym::h, Action::Replace),
    (CTRL, Keysym::equal, Action::ZoomIn),
    (Modifiers::CTRL_SHIFT, Keysym::plus, Action::ZoomIn),
    (CTRL, Keysym::minus, Action::ZoomOut),
    (CTRL, Keysym::_0, Action::ZoomReset),
    (CTRL, Keysym::q, Action::CloseTab),
    (Modifiers::NONE, Keysym::F3, Action::FindNext),
];
/// Shortcuts that belong to the search fields while one of them is used.
const TEXT_SHORTCUTS: [(Modifiers, Keysym, Action); 4] = [
    (CTRL, Keysym::x, Action::Cut),
    (CTRL, Keysym::c, Action::Copy),
    (CTRL, Keysym::v, Action::Paste),
    (CTRL, Keysym::a, Action::SelectAll),
];

/// What the window waits for an answer to.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asking {
    /// The selected document has changes that closing would lose.
    SaveBeforeClosing,
    /// Another program changed the file since the document was opened.
    Overwrite,
    /// The chosen file belongs to something else.
    Replace(PathBuf),
    /// Something went wrong, which the user only has to read.
    Problem(String),
}

/// The answers to all questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Cancel,
    Discard,
    Save,
}

pub struct Editor {
    waker: Waker,
    style: StyleWatch,
    documents: Vec<Document>,
    selected: usize,
    /// The files of closed tabs, the last one at the end.
    closed: Vec<PathBuf>,
    /// Files from the command line that are not open yet.
    to_open: Vec<PathBuf>,
    look: PageLook,
    zoom: f32,
    menu: Menu<MenuKind>,
    search: SearchBar,
    picker: Option<FilePicker>,
    asking: Option<Asking>,
    /// Whether the document closes once it is saved.
    closes_after_saving: bool,
    /// Whether all documents close, one after the other.
    is_closing: bool,
}

impl Editor {
    pub fn new(waker: Waker, files: Vec<PathBuf>) -> Self {
        Self {
            style: StyleWatch::start(waker.clone()),
            waker,
            documents: Vec::new(),
            selected: 0,
            closed: Vec::new(),
            to_open: files,
            look: PageLook {
                font_size: FONT_SIZE,
                choices: Choices::load(),
            },
            zoom: 1.0,
            menu: Menu::default(),
            search: SearchBar::default(),
            picker: None,
            asking: None,
            closes_after_saving: false,
            is_closing: false,
        }
    }

    fn add(&mut self, ui: &mut Ui, document: Document) {
        self.documents.push(document);
        self.selected = self.documents.len() - 1;
        page::focus(ui);
        ui.refresh();
    }

    fn add_new(&mut self, ui: &mut Ui, style: &Style) {
        let document = Document::new(ui.text, page::text_style(style, FONT_SIZE));
        self.add(ui, document);
    }

    fn open(&mut self, ui: &mut Ui, style: &Style, path: &Path) {
        if let Some(index) = self.documents.iter().position(|document| document.path() == Some(path)) {
            self.selected = index;
            return;
        }
        match Document::open(ui.text, page::text_style(style, FONT_SIZE), path) {
            Ok(document) => {
                // An empty document gives its place to the opened one.
                if self.documents.last().is_some_and(Document::is_untouched) {
                    self.documents.pop();
                }
                self.add(ui, document);
            }
            Err(problem) => self.asking = Some(Asking::Problem(problem)),
        }
    }

    fn save(&mut self) {
        let document = &self.documents[self.selected];
        match document.path() {
            Some(_) if document.is_outdated() => self.asking = Some(Asking::Overwrite),
            Some(path) => self.save_to(path.to_owned()),
            None => self.pick_place(),
        }
    }

    fn pick_place(&mut self) {
        let document = &self.documents[self.selected];
        let folder = document.path().and_then(Path::parent).map(Path::to_owned);
        let name = match document.path() {
            Some(_) => document.name(),
            None => "New Document.txt".to_owned(),
        };
        self.picker = Some(FilePicker::new(PickerKind::Save, folder, &name));
    }

    fn save_to(&mut self, path: PathBuf) {
        match self.documents[self.selected].save_as(path) {
            Ok(()) if std::mem::take(&mut self.closes_after_saving) => self.close_selected(),
            Ok(()) => {}
            Err(problem) => {
                self.stop_closing();
                self.asking = Some(Asking::Problem(problem));
            }
        }
    }

    fn stop_closing(&mut self) {
        self.closes_after_saving = false;
        self.is_closing = false;
    }

    fn close_selected(&mut self) {
        let closed = self.documents.remove(self.selected);
        self.closed.extend(closed.path().map(Path::to_owned));
        self.selected = self.selected.min(self.documents.len().saturating_sub(1));
        if self.is_closing {
            self.close_rest();
        }
    }

    /// Closes documents until one has changes to ask about.
    fn close_rest(&mut self) {
        self.is_closing = true;
        self.documents.retain(|document| document.area.is_changed());
        self.selected = 0;
        if !self.documents.is_empty() {
            self.asking = Some(Asking::SaveBeforeClosing);
        }
        self.waker.wake();
    }

    fn try_close_tab(&mut self) {
        if self.documents[self.selected].area.is_changed() {
            self.asking = Some(Asking::SaveBeforeClosing);
        } else {
            self.close_selected();
            self.waker.wake();
        }
    }

    fn choose(&mut self, change: impl FnOnce(&mut Choices)) {
        change(&mut self.look.choices);
        self.look.choices.save();
    }

    fn act(&mut self, action: Action, ui: &mut Ui, style: &Style) {
        let count = self.documents.len();
        let document = &mut self.documents[self.selected];
        match action {
            Action::New => self.add_new(ui, style),
            Action::Open => {
                let folder = document.path().and_then(Path::parent).map(Path::to_owned);
                self.picker = Some(FilePicker::new(PickerKind::Open, folder, ""));
            }
            Action::Save => self.save(),
            Action::SaveAs => self.pick_place(),
            Action::CloseTab => self.try_close_tab(),
            Action::NextTab => self.selected = (self.selected + 1) % count,
            Action::PreviousTab => self.selected = (self.selected + count - 1) % count,
            Action::MoveTabRight => self.move_tab((self.selected + 1).min(count - 1)),
            Action::MoveTabLeft => self.move_tab(self.selected.saturating_sub(1)),
            Action::ReopenTab => {
                if let Some(path) = self.closed.pop() {
                    self.open(ui, style, &path);
                }
            }
            Action::CloseWindow => self.close_rest(),
            Action::Fullscreen => ui.request(Request::ToggleFullscreen),
            Action::ShowMenu => self
                .menu
                .open(MenuKind::Main, Point::new(ui.area.right(), HeaderBar::HEIGHT)),
            Action::Undo => document.area.undo(),
            Action::Redo => document.area.redo(),
            Action::Cut => page::cut(ui, document),
            Action::Copy => page::copy(ui, document),
            Action::Paste => ui.request(Request::Paste),
            Action::SelectAll => document.area.select_all(),
            Action::Find => self.search.open(ui, document, false),
            Action::Replace => self.search.open(ui, document, true),
            Action::FindNext => self.search.find(document, false),
            Action::FindPrevious => self.search.find(document, true),
            Action::GoToLine => self.search.open_line(ui),
            Action::ZoomIn => self.zoom = (self.zoom * ZOOM_STEP).min(MAX_ZOOM),
            Action::ZoomOut => self.zoom = (self.zoom / ZOOM_STEP).max(MIN_ZOOM),
            Action::ZoomReset => self.zoom = 1.0,
            Action::SyntaxColors => self.choose(|choices| choices.has_syntax_colors = !choices.has_syntax_colors),
            Action::LineNumbers => self.choose(|choices| choices.has_line_numbers = !choices.has_line_numbers),
            Action::WrapLines => self.choose(|choices| choices.wraps = !choices.wraps),
        }
        ui.refresh();
    }

    fn header(&mut self, ui: &mut Ui, style: &Style) -> Rect {
        let area = ui.area;
        let (mut header, rest) = HeaderBar::new(ui, style, area, true);
        let open = header.place_start(OPEN_WIDTH);
        if button(ui, style, Id::new("open"), open, "Open", ButtonKind::Normal).is_clicked {
            self.act(Action::Open, ui, style);
        }
        if header.start_button(ui, style, "new", "tab-new-symbolic").is_clicked {
            self.act(Action::New, ui, style);
        }
        if header.end_button(ui, style, "menu", "open-menu-symbolic").is_clicked {
            let below = Point::new(header.free_area().right(), rest.y);
            self.menu.open(MenuKind::Main, below);
        }
        let document = &self.documents[self.selected];
        let folder = document
            .path()
            .and_then(Path::parent)
            .map(|folder| folder.display().to_string());
        header.finish(ui, style, &title_of(document), folder.as_deref());
        rest
    }

    fn move_tab(&mut self, place: usize) {
        self.documents.swap(self.selected, place);
        self.selected = place;
    }

    fn follow_shortcuts(&mut self, ui: &mut Ui, style: &Style) {
        if let Some(place) = ui.tab_shortcut().filter(|place| *place < self.documents.len()) {
            self.selected = place;
        }
        let has_text_focus = page::has_focus(ui);
        let shortcuts = TEXT_SHORTCUTS.iter().filter(|_| has_text_focus).chain(&SHORTCUTS);
        for (modifiers, key, action) in shortcuts {
            while !self.documents.is_empty() && ui.shortcut(*modifiers, *key) {
                self.act(*action, ui, style);
            }
        }
    }

    fn content(&mut self, ui: &mut Ui, style: &Style) {
        self.follow_shortcuts(ui, style);
        if self.documents.is_empty() {
            return;
        }
        if let Some(Copied::Files(dropped)) = ui.drop_area(ui.area, &[DropKind::Files]).dropped {
            for path in &dropped.files {
                self.open(ui, style, path);
            }
        }
        let mut rest = self.header(ui, style);
        if self.documents.len() > 1 {
            let titles: Vec<String> = self.documents.iter().map(title_of).collect();
            let (below, action) = tab_bar(ui, style, rest, &titles, self.selected);
            rest = below;
            match action {
                Some(TabAction::Select(index)) => self.selected = index,
                Some(TabAction::Close(index)) => {
                    self.selected = index;
                    self.try_close_tab();
                    return;
                }
                None => {}
            }
        }
        let document = &mut self.documents[self.selected];
        rest = self.search.show(ui, style, rest, document);
        let look = PageLook {
            font_size: FONT_SIZE * self.zoom,
            ..self.look
        };
        if let Some(at) = page::show(ui, style, rest, document, look) {
            self.menu.open(MenuKind::Text, at);
            ui.refresh();
        }
    }

    fn show_menu(&mut self, ui: &mut Ui, style: &Style) {
        let Some(kind) = self.menu.kind() else {
            return;
        };
        let has_selection = self.documents[self.selected].area.selected_text().is_some();
        let numbers = if self.look.choices.has_line_numbers {
            "Hide Line Numbers"
        } else {
            "Show Line Numbers"
        };
        let colors = if self.look.choices.has_syntax_colors {
            "Hide Syntax Colors"
        } else {
            "Show Syntax Colors"
        };
        let wrapping = if self.look.choices.wraps {
            "Do Not Wrap Lines"
        } else {
            "Wrap Lines"
        };
        let items = match kind {
            MenuKind::Main => vec![
                MenuItem::new("Save", "Ctrl+S", Action::Save),
                MenuItem::new("Save As…", "Ctrl+Shift+S", Action::SaveAs),
                MenuItem::Line,
                MenuItem::new("Find…", "Ctrl+F", Action::Find),
                MenuItem::new("Find and Replace…", "Ctrl+H", Action::Replace),
                MenuItem::new("Go to Line…", "Ctrl+I", Action::GoToLine),
                MenuItem::Line,
                MenuItem::new(numbers, "", Action::LineNumbers),
                MenuItem::new(colors, "", Action::SyntaxColors),
                MenuItem::new(wrapping, "", Action::WrapLines),
                MenuItem::new("Zoom In", "Ctrl+=", Action::ZoomIn),
                MenuItem::new("Zoom Out", "Ctrl+-", Action::ZoomOut),
                MenuItem::new("Normal Size", "Ctrl+0", Action::ZoomReset),
            ],
            MenuKind::Text => vec![
                MenuItem::new("Undo", "Ctrl+Z", Action::Undo),
                MenuItem::new("Redo", "Ctrl+Shift+Z", Action::Redo),
                MenuItem::Line,
                MenuItem::new("Cut", "Ctrl+X", Action::Cut).enabled_if(has_selection),
                MenuItem::new("Copy", "Ctrl+C", Action::Copy).enabled_if(has_selection),
                MenuItem::new("Paste", "Ctrl+V", Action::Paste),
                MenuItem::new("Select All", "Ctrl+A", Action::SelectAll),
            ],
        };
        if let Some(action) = self.menu.show(ui, style, &items) {
            self.act(action, ui, style);
        }
    }

    fn show_picker(&mut self, ui: &mut Ui, style: &Style) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        let kind = picker.kind();
        let Some(event) = picker.show(ui, style) else {
            return;
        };
        self.picker = None;
        page::focus(ui);
        let current = self.documents[self.selected].path();
        match event {
            PickerEvent::Cancelled => self.stop_closing(),
            PickerEvent::Chosen(path) if kind == PickerKind::Open => self.open(ui, style, &path),
            PickerEvent::Chosen(path) if path.exists() && current != Some(&path) => {
                self.asking = Some(Asking::Replace(path));
            }
            PickerEvent::Chosen(path) => self.save_to(path),
        }
    }

    fn ask(&mut self, ui: &mut Ui, style: &Style) {
        let Some(asking) = self.asking.clone() else {
            return;
        };
        let name = self
            .documents
            .get(self.selected)
            .map(Document::name)
            .unwrap_or_default();
        let cancel = ("Cancel", ButtonKind::Normal, Reply::Cancel);
        let (title, body, answers) = match &asking {
            Asking::SaveBeforeClosing => (
                "Save Changes?",
                format!("“{name}” has changes that are lost if you do not save them."),
                vec![
                    cancel,
                    ("Discard", ButtonKind::Destructive, Reply::Discard),
                    ("Save", ButtonKind::Suggested, Reply::Save),
                ],
            ),
            Asking::Overwrite => (
                "File Has Changed",
                format!("Another program changed “{name}”. Saving replaces those changes."),
                vec![cancel, ("Save Anyway", ButtonKind::Destructive, Reply::Save)],
            ),
            Asking::Replace(path) => (
                "Replace File?",
                format!("{} exists already. Saving replaces what is in it.", path.display()),
                vec![cancel, ("Replace", ButtonKind::Destructive, Reply::Save)],
            ),
            Asking::Problem(problem) => (
                "Something Went Wrong",
                problem.clone(),
                vec![("Close", ButtonKind::Normal, Reply::Cancel)],
            ),
        };
        let answers: Vec<Answer<Reply>> = answers
            .into_iter()
            .map(|(label, kind, action)| Answer { label, kind, action })
            .collect();
        let question = Question {
            title,
            body: &body,
            answers: &answers,
        };
        let Some(reply) = question.show(ui, style) else {
            return;
        };
        self.asking = None;
        page::focus(ui);
        match (reply, asking) {
            (Reply::Cancel, _) => self.stop_closing(),
            (Reply::Discard, _) => {
                self.close_selected();
                self.waker.wake();
            }
            (Reply::Save, Asking::SaveBeforeClosing) => {
                self.closes_after_saving = true;
                self.save();
                self.waker.wake();
            }
            (Reply::Save, Asking::Replace(path)) => self.save_to(path),
            (Reply::Save, _) => {
                if let Some(path) = self.documents[self.selected].path().map(Path::to_owned) {
                    self.save_to(path);
                }
            }
        }
    }
}

/// Returns the name of a document, with a dot in front of it while it has changes.
fn title_of(document: &Document) -> String {
    let name = document.name();
    if document.area.is_changed() {
        format!("• {name}")
    } else {
        name
    }
}

impl App for Editor {
    fn title(&self) -> String {
        self.documents.get(self.selected).map(title_of).unwrap_or_default()
    }

    fn background(&self) -> Color {
        self.style.style().palette.view
    }

    fn show(&mut self, ui: &mut Ui) {
        let style = self.style.style();
        for path in std::mem::take(&mut self.to_open) {
            self.open(ui, &style, &path);
        }
        if self.documents.is_empty() {
            if self.is_closing {
                return;
            }
            self.add_new(ui, &style);
        }
        let is_covered = self.menu.is_open() || self.picker.is_some() || self.asking.is_some();
        ui.covered(is_covered, |ui| self.content(ui, &style));
        if !self.documents.is_empty() {
            self.show_menu(ui, &style);
            let is_asking = self.asking.is_some();
            ui.covered(is_asking, |ui| self.show_picker(ui, &style));
            self.ask(ui, &style);
        }
        // Closing the last document closes the window.
        self.is_closing |= self.documents.is_empty();
    }

    fn is_running(&mut self) -> bool {
        !(self.is_closing && self.documents.is_empty())
    }

    fn may_close(&mut self) -> bool {
        if self.asking.is_none() && self.picker.is_none() {
            // An open menu would take the first click on the question.
            self.menu.close();
            self.close_rest();
        }
        self.documents.is_empty()
    }
}
