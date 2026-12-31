//! The window with its documents, menus and dialogs.

mod actions;
mod files;
mod preferences;
mod questions;

use std::path::PathBuf;

use rlibadwaita::widgets::{
    About, AboutSheet, Dialog, HeaderBar, Menu, MenuItem, SheetBar, SheetEvent, SheetRoom, ShortcutSheet, Style,
    StyleWatch, TAB_BAR_HEIGHT, TabAction, symbol_button, tab_bar,
};
use rtk::{
    Color, Rect, TextCounts,
    file_types::{FileTypes, kind_name},
    window::{App, Copied, DropKind, Id, Ui, Waker},
};

use self::{
    actions::{Action, SHORTCUT_GROUPS},
    files::Picking,
    preferences::Preferences,
    questions::{Asking, Closing},
};
use crate::{
    choices::Choices,
    document::Document,
    page::{self, PageLook},
    recent_list::{OPEN_WIDTH, RecentEvent, RecentList, open_button},
    search::{SearchBar, SearchEvent},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKind {
    Main,
    Text,
    /// How a search understands the typed text.
    Rules,
}

/// What the document says about itself.
struct Properties {
    dialog: Dialog,
    name: String,
    place: String,
    kind: String,
    counts: TextCounts,
}

/// A dialog that only has to be closed.
enum Sheet {
    Preferences(Preferences),
    Properties(Properties),
    Shortcuts(ShortcutSheet),
    About(AboutSheet),
}

pub struct Editor {
    waker: Waker,
    style: StyleWatch,
    documents: Vec<Document>,
    selected: usize,
    /// How many documents the window had so far.
    count: u64,
    /// The files of closed tabs, the last one at the end.
    closed: Vec<PathBuf>,
    /// Files from the command line that are not open yet.
    to_open: Vec<PathBuf>,
    choices: Choices,
    zoom: f32,
    menu: Menu<MenuKind>,
    /// Where the button of the main menu is.
    main_button: Rect,
    /// The open list of recent files, with the button it belongs to.
    recent: Option<RecentList>,
    open_button: Rect,
    search: SearchBar,
    sheet: Option<Sheet>,
    picking: Option<Picking>,
    asking: Option<Asking>,
    /// Documents that wait to be closed.
    closing: Option<Closing>,
    /// Whether the window closes because nothing is left in it.
    is_closing: bool,
}

impl Sheet {
    fn properties(document: &Document) -> Self {
        let kind = document.path().map(|path| FileTypes::load().of_file(path));
        let kind = kind.and_then(|kind| kind_name(&kind));
        Self::Properties(Properties {
            dialog: Dialog::default(),
            name: document.name(),
            place: document.place(),
            kind: kind.unwrap_or_else(|| "Plain text document".to_owned()),
            counts: document.area.counts(),
        })
    }

    /// Draws the dialog and returns whether it was closed.
    fn show(&mut self, ui: &mut Ui, style: &Style, choices: &mut Choices) -> bool {
        match self {
            Self::Preferences(preferences) => preferences.show(ui, style, choices),
            Self::Properties(properties) => properties.show(ui, style),
            Self::Shortcuts(sheet) => sheet.show(ui, style, SHORTCUT_GROUPS),
            Self::About(sheet) => {
                let about = About {
                    name: "Text Editor",
                    icon: "org.runome.TextEditor",
                    version: env!("CARGO_PKG_VERSION"),
                    summary: "Edits text files.",
                };
                sheet.show(ui, style, about)
            }
        }
    }
}

impl Properties {
    fn show(&mut self, ui: &mut Ui, style: &Style) -> bool {
        let bar = SheetBar {
            title: "Document Properties",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let counts = self.counts;
        let numbers = [
            ("Lines", counts.lines),
            ("Words", counts.words),
            ("Characters", counts.letters),
            ("Characters with Spaces", counts.all_letters),
        ];
        let ((), event) = self.dialog.show_sheet(ui, style, bar, |page| {
            let texts = [("Name", &self.name), ("Location", &self.place), ("Type", &self.kind)];
            page.group("", texts.len());
            for (name, value) in texts {
                page.property(name, value);
            }
            page.group("Statistics", numbers.len());
            for (name, number) in numbers {
                page.property(name, &number.to_string());
            }
        });
        event == Some(SheetEvent::Closed)
    }
}

impl Editor {
    pub fn new(waker: Waker, files: Vec<PathBuf>) -> Self {
        Self {
            style: StyleWatch::start(waker.clone()),
            waker,
            documents: Vec::new(),
            selected: 0,
            count: 0,
            closed: Vec::new(),
            to_open: files,
            choices: Choices::load(),
            zoom: 1.0,
            menu: Menu::default(),
            main_button: Rect::default(),
            recent: None,
            open_button: Rect::default(),
            search: SearchBar::default(),
            sheet: None,
            picking: None,
            asking: None,
            closing: None,
            is_closing: false,
        }
    }

    fn font_size(&self) -> f32 {
        f32::from(self.choices.font_size) * self.zoom
    }

    /// Adds a document at the end and selects it.
    fn keep(&mut self, mut document: Document) {
        self.count += 1;
        document.number = self.count;
        self.documents.push(document);
        self.selected = self.documents.len() - 1;
    }

    fn add_new(&mut self, ui: &mut Ui) {
        let style = page::text_style(&self.style.style(), self.font_size());
        self.keep(Document::new(ui.text, style));
        page::focus(ui);
        ui.refresh();
    }

    fn header(&mut self, ui: &mut Ui, style: &Style) -> Rect {
        let area = ui.area;
        let (bar, _) = area.split_top(HeaderBar::HEIGHT);
        ui.canvas.fill(bar, style.palette.window);
        let (mut header, rest) = HeaderBar::new(ui, style, area, true);
        self.open_button = header.place_start(OPEN_WIDTH);
        if open_button(ui, style, self.open_button) {
            self.act(Action::ShowRecent, ui);
        }
        if header.start_button(ui, style, "new", "tab-new-symbolic").is_clicked {
            self.act(Action::New, ui);
        }
        self.main_button = header.place_end(HeaderBar::BUTTON_SIZE);
        let symbol = "open-menu-symbolic";
        if symbol_button(ui, style, Id::new("menu"), self.main_button, symbol, false).is_clicked {
            self.act(Action::ShowMenu, ui);
        }
        if header
            .end_button(ui, style, "properties", "help-about-symbolic")
            .is_clicked
        {
            self.act(Action::Properties, ui);
        }
        let document = &self.documents[self.selected];
        header.finish(ui, style, &title_of(document), Some(&document.place()));
        rest
    }

    /// Draws the tabs if there are several documents and returns the rest of the area.
    fn tabs(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Rect {
        if self.documents.len() < 2 {
            return area;
        }
        let titles: Vec<String> = self.documents.iter().map(title_of).collect();
        let (bar, _) = area.split_top(TAB_BAR_HEIGHT);
        ui.canvas.fill(bar, style.palette.window);
        let (rest, action) = tab_bar(ui, style, area, &titles, self.selected);
        match action {
            Some(TabAction::Select(index)) => self.selected = index,
            Some(TabAction::Close(index)) => self.close(vec![self.documents[index].number]),
            None => {}
        }
        rest
    }

    fn content(&mut self, ui: &mut Ui, style: &Style) {
        self.follow_shortcuts(ui);
        if self.documents.is_empty() {
            return;
        }
        if let Some(Copied::Files(dropped)) = ui.drop_area(ui.area, &[DropKind::Files]).dropped {
            for path in &dropped.files {
                self.open(ui, path);
            }
        }
        let below_header = self.header(ui, style);
        if self.documents.is_empty() {
            return;
        }
        let below_tabs = self.tabs(ui, style, below_header);
        if self.documents.is_empty() {
            return;
        }
        let font_size = self.font_size();
        let document = &mut self.documents[self.selected];
        let (rest, event) = self.search.show(ui, style, below_tabs, document);
        if let Some(SearchEvent::ShowRules(button)) = event {
            self.menu.open_below(MenuKind::Rules, button);
            ui.refresh();
        }
        let look = PageLook {
            font_size,
            choices: &self.choices,
            places: self.search.places(document),
        };
        if let Some(at) = page::show(ui, style, rest, document, look) {
            self.menu.open(MenuKind::Text, at);
            ui.refresh();
        }
    }

    fn menu_items(&self, kind: MenuKind) -> Vec<MenuItem<Action>> {
        let document = &self.documents[self.selected];
        let is_changed = document.area.is_changed();
        match kind {
            MenuKind::Main => vec![
                MenuItem::Steps {
                    label: "Zoom",
                    less: Some(Action::ZoomOut),
                    more: Some(Action::ZoomIn),
                },
                MenuItem::Line,
                MenuItem::new("New Window", "Ctrl+N", Action::NewWindow),
                MenuItem::Line,
                MenuItem::new("Save", "Ctrl+S", Action::Save),
                MenuItem::new("Save As…", "Ctrl+Shift+S", Action::SaveAs),
                MenuItem::new("Discard Changes…", "", Action::Revert)
                    .enabled_if(is_changed && document.path().is_some()),
                MenuItem::Line,
                MenuItem::new("Find/Replace…", "Ctrl+F", Action::Find),
                MenuItem::new("Go to Line…", "Ctrl+I", Action::GoToLine),
                MenuItem::new("Full Screen", "F11", Action::Fullscreen),
                MenuItem::Line,
                MenuItem::new("Preferences", "Ctrl+,", Action::Preferences),
                MenuItem::new("Keyboard Shortcuts", "Ctrl+?", Action::Shortcuts),
                MenuItem::new("About Text Editor", "", Action::About),
            ],
            MenuKind::Text => {
                let has_selection = document.area.selected_text().is_some();
                vec![
                    MenuItem::new("Undo", "Ctrl+Z", Action::Undo).enabled_if(document.area.can_undo()),
                    MenuItem::new("Redo", "Ctrl+Shift+Z", Action::Redo).enabled_if(document.area.can_redo()),
                    MenuItem::Line,
                    MenuItem::new("Cut", "Ctrl+X", Action::Cut).enabled_if(has_selection),
                    MenuItem::new("Copy", "Ctrl+C", Action::Copy).enabled_if(has_selection),
                    MenuItem::new("Paste", "Ctrl+V", Action::Paste),
                    MenuItem::Line,
                    MenuItem::new("Select All", "Ctrl+A", Action::SelectAll),
                ]
            }
            MenuKind::Rules => {
                let rules = self.search.rules;
                vec![
                    MenuItem::new("Regular Expressions", "", Action::FlipRegex).check(rules.is_regex),
                    MenuItem::new("Case Sensitive", "", Action::FlipCaseSensitive).check(rules.is_case_sensitive),
                    MenuItem::new("Match Whole Word Only", "", Action::FlipWholeWord).check(rules.is_whole_word),
                ]
            }
        }
    }

    fn show_menu(&mut self, ui: &mut Ui, style: &Style) {
        if let Some(kind) = self.menu.kind() {
            let items = self.menu_items(kind);
            if let Some(action) = self.menu.show(ui, style, &items) {
                self.act(action, ui);
            }
        }
    }

    fn show_recent(&mut self, ui: &mut Ui, style: &Style) {
        let event = self
            .recent
            .as_mut()
            .and_then(|recent| recent.show(ui, style, self.open_button));
        let Some(event) = event else {
            return;
        };
        self.recent = None;
        page::focus(ui);
        match event {
            RecentEvent::Open(path) => self.open(ui, &path),
            RecentEvent::Browse => self.ask_for_files(),
            RecentEvent::Closed => {}
        }
        ui.refresh();
    }

    fn show_sheet(&mut self, ui: &mut Ui, style: &Style) {
        let Some(sheet) = &mut self.sheet else {
            return;
        };
        let before = self.choices.clone();
        let is_closed = sheet.show(ui, style, &mut self.choices);
        if self.choices != before {
            self.choices.save();
            ui.refresh();
        }
        if is_closed {
            self.sheet = None;
            page::focus(ui);
            ui.refresh();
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
        ui.text.set_monospace(&self.choices.font);
        for path in std::mem::take(&mut self.to_open) {
            self.open(ui, &path);
        }
        if self.is_closing {
            return;
        }
        if self.documents.is_empty() {
            self.add_new(ui);
        }
        self.follow_picking(ui);
        if self.documents.is_empty() {
            return;
        }
        let has_popup = self.menu.is_open() || self.recent.is_some() || self.sheet.is_some();
        let is_covered = has_popup || self.picking.is_some() || self.asking.is_some();
        ui.covered(is_covered, |ui| self.content(ui, &style));
        if self.documents.is_empty() {
            return;
        }
        let is_asking = self.asking.is_some();
        ui.covered(is_asking, |ui| {
            self.show_menu(ui, &style);
            self.show_recent(ui, &style);
            self.show_sheet(ui, &style);
        });
        self.ask(ui, &style);
    }

    fn is_running(&mut self) -> bool {
        !self.is_closing
    }

    fn may_close(&mut self) -> bool {
        if self.asking.is_none() && self.picking.is_none() {
            // What is open would take the first click on the question.
            self.menu.close();
            self.recent = None;
            self.sheet = None;
            self.close_window();
        }
        self.is_closing
    }
}
