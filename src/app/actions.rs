//! What the user can do with menus and keys.

use rlibadwaita::widgets::{AboutSheet, LookChoice, ShortcutGroup, ShortcutSheet};
use rtk::{
    Seek, apps,
    window::{Keysym, Modifiers, Request, Ui},
};

use super::{Editor, MenuKind, Sheet, questions::Asking};
use crate::{page, recent_list::RecentList, start::NEW_WINDOW_OPTION};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    New,
    NewWindow,
    Open,
    Save,
    SaveAs,
    Revert,
    /// Reads the file again without a question.
    Reload,
    Print,
    CloseTab,
    NextTab,
    PreviousTab,
    MoveTabRight,
    MoveTabLeft,
    ReopenTab,
    CloseWindow,
    Fullscreen,
    ShowMenu,
    ShowRecent,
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
    FlipRegex,
    FlipCaseSensitive,
    FlipWholeWord,
    GoToLine,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Look(LookChoice),
    FlipWrap,
    /// Replaces the misspelled word with the suggestion at this position.
    Correct(usize),
    AddWord,
    IgnoreWord,
    Properties,
    Preferences,
    Shortcuts,
    About,
}

const ZOOM_STEP: f32 = 1.1;
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 4.0;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::CTRL;
const CTRL_SHIFT: Modifiers = Modifiers::CTRL_SHIFT;
pub const SHORTCUTS: [(Modifiers, Keysym, Action); 40] = [
    (CTRL, Keysym::t, Action::New),
    (CTRL, Keysym::n, Action::NewWindow),
    (CTRL, Keysym::o, Action::Open),
    (CTRL, Keysym::k, Action::ShowRecent),
    (CTRL, Keysym::s, Action::Save),
    (CTRL_SHIFT, Keysym::s, Action::SaveAs),
    (CTRL, Keysym::p, Action::Print),
    (CTRL, Keysym::w, Action::CloseTab),
    (CTRL, Keysym::Page_Down, Action::NextTab),
    (CTRL, Keysym::Page_Up, Action::PreviousTab),
    (CTRL, Keysym::Tab, Action::NextTab),
    (CTRL_SHIFT, Keysym::ISO_Left_Tab, Action::PreviousTab),
    (CTRL_SHIFT, Keysym::Page_Down, Action::MoveTabRight),
    (CTRL_SHIFT, Keysym::Page_Up, Action::MoveTabLeft),
    (CTRL_SHIFT, Keysym::t, Action::ReopenTab),
    (CTRL_SHIFT, Keysym::w, Action::CloseWindow),
    (CTRL, Keysym::q, Action::CloseWindow),
    (NONE, Keysym::F11, Action::Fullscreen),
    (NONE, Keysym::F10, Action::ShowMenu),
    (CTRL, Keysym::f, Action::Find),
    (CTRL, Keysym::h, Action::Replace),
    (CTRL, Keysym::g, Action::FindNext),
    (NONE, Keysym::F3, Action::FindNext),
    (CTRL_SHIFT, Keysym::g, Action::FindPrevious),
    (Modifiers::SHIFT, Keysym::F3, Action::FindPrevious),
    (CTRL, Keysym::i, Action::GoToLine),
    (CTRL, Keysym::z, Action::Undo),
    (CTRL_SHIFT, Keysym::z, Action::Redo),
    (CTRL, Keysym::y, Action::Redo),
    (CTRL, Keysym::equal, Action::ZoomIn),
    (CTRL, Keysym::KP_Add, Action::ZoomIn),
    (CTRL_SHIFT, Keysym::plus, Action::ZoomIn),
    (CTRL, Keysym::minus, Action::ZoomOut),
    (CTRL, Keysym::KP_Subtract, Action::ZoomOut),
    (CTRL, Keysym::_0, Action::ZoomReset),
    (Modifiers::ALT, Keysym::Return, Action::Properties),
    (Modifiers::ALT, Keysym::w, Action::FlipWrap),
    (CTRL, Keysym::comma, Action::Preferences),
    (CTRL_SHIFT, Keysym::question, Action::Shortcuts),
    (CTRL, Keysym::question, Action::Shortcuts),
];
/// Shortcuts that belong to the search fields while one of them is used.
pub const TEXT_SHORTCUTS: [(Modifiers, Keysym, Action); 4] = [
    (CTRL, Keysym::x, Action::Cut),
    (CTRL, Keysym::c, Action::Copy),
    (CTRL, Keysym::v, Action::Paste),
    (CTRL, Keysym::a, Action::SelectAll),
];

/// The shortcuts as the user reads them.
pub const SHORTCUT_GROUPS: &[ShortcutGroup] = &[
    (
        "Documents",
        &[
            ("New Document", "Ctrl+T"),
            ("New Window", "Ctrl+N"),
            ("Open Document", "Ctrl+O"),
            ("Open Recent Document", "Ctrl+K"),
            ("Save", "Ctrl+S"),
            ("Save As", "Ctrl+Shift+S"),
            ("Print", "Ctrl+P"),
            ("Document Properties", "Alt+Enter"),
            ("Close Document", "Ctrl+W"),
            ("Reopen Closed Document", "Ctrl+Shift+T"),
            ("Next Tab", "Ctrl+Page Down"),
            ("Previous Tab", "Ctrl+Page Up"),
            ("Go to Tab 1–9", "Alt+1–9"),
            ("Move Tab", "Ctrl+Shift+Page Up/Down"),
        ],
    ),
    (
        "Editing",
        &[
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Shift+Z"),
            ("Cut", "Ctrl+X"),
            ("Copy", "Ctrl+C"),
            ("Paste", "Ctrl+V"),
            ("Select All", "Ctrl+A"),
            ("Indent Lines", "Tab"),
            ("Unindent Lines", "Shift+Tab"),
        ],
    ),
    (
        "Search",
        &[
            ("Find", "Ctrl+F"),
            ("Find and Replace", "Ctrl+H"),
            ("Next Match", "Ctrl+G"),
            ("Previous Match", "Ctrl+Shift+G"),
            ("Go to Line", "Ctrl+I"),
        ],
    ),
    (
        "Window",
        &[
            ("Zoom In", "Ctrl++"),
            ("Zoom Out", "Ctrl+-"),
            ("Reset Zoom", "Ctrl+0"),
            ("Wrap Lines", "Alt+W"),
            ("Full Screen", "F11"),
            ("Main Menu", "F10"),
            ("Menu of the Text", "Shift+F10"),
            ("Preferences", "Ctrl+,"),
            ("Keyboard Shortcuts", "Ctrl+?"),
            ("Close Window", "Ctrl+Shift+W"),
        ],
    ),
];

impl Editor {
    fn open_window(&mut self) {
        let started = std::env::current_exe()
            .and_then(|program| apps::start(std::process::Command::new(program).arg(NEW_WINDOW_OPTION)));
        if let Err(error) = started {
            self.asking = Some(Asking::Problem(format!("A new window cannot be opened: {error}")));
        }
    }

    fn correct_word(&mut self, index: usize) {
        let Some(mistake) = self.mistake.take() else {
            return;
        };
        if let Some(suggestion) = mistake.suggestions.get(index) {
            let document = &mut self.documents[self.selected];
            document.area.replace(&[mistake.place], |_, _| suggestion.clone());
        }
    }

    /// Accepts the word the user asked about, for all documents to come or only for now.
    fn accept_word(&mut self, is_forever: bool) {
        let Some(mistake) = self.mistake.take() else {
            return;
        };
        if !is_forever {
            self.speller.ignore(&mistake.word);
        } else if let Err(error) = self.speller.add(&mistake.word) {
            self.asking = Some(Asking::Problem(format!("The word cannot be added: {error}")));
        }
    }

    pub(super) fn act(&mut self, action: Action, ui: &mut Ui) {
        let count = self.documents.len();
        let document = &mut self.documents[self.selected];
        match action {
            Action::New => self.add_new(ui),
            Action::NewWindow => self.open_window(),
            Action::Open => self.ask_for_files(),
            Action::Save => self.save(),
            Action::SaveAs => self.ask_for_place(),
            Action::Revert => self.asking = Some(Asking::Revert),
            Action::Reload => self.revert(ui),
            Action::Print => self.ask_for_printer(),
            Action::CloseTab => {
                let number = document.number;
                self.close(vec![number]);
            }
            Action::NextTab => self.selected = (self.selected + 1) % count,
            Action::PreviousTab => self.selected = (self.selected + count - 1) % count,
            Action::MoveTabRight => self.move_tab((self.selected + 1).min(count - 1)),
            Action::MoveTabLeft => self.move_tab(self.selected.saturating_sub(1)),
            Action::ReopenTab => {
                if let Some(path) = self.closed.pop() {
                    self.open(ui, &path);
                }
            }
            Action::CloseWindow => self.close_window(),
            Action::Fullscreen => ui.request(Request::ToggleFullscreen),
            Action::ShowMenu => self.menu.toggle_below(MenuKind::Main, self.main_button),
            Action::ShowRecent => self.recent = Some(RecentList::open(ui)),
            Action::Undo => document.area.undo(),
            Action::Redo => document.area.redo(),
            Action::Cut => page::cut(ui, document),
            Action::Copy => page::copy(ui, document),
            Action::Paste => ui.request(Request::Paste),
            Action::SelectAll => document.area.select_all(),
            Action::Find => self.search.open(ui, document, false),
            Action::Replace => self.search.open(ui, document, true),
            Action::FindNext => self.search.go(document, Seek::Next),
            Action::FindPrevious => self.search.go(document, Seek::Previous),
            Action::FlipRegex => self.search.rules.is_regex ^= true,
            Action::FlipCaseSensitive => self.search.rules.is_case_sensitive ^= true,
            Action::FlipWholeWord => self.search.rules.is_whole_word ^= true,
            Action::GoToLine => self.search.open_line(ui),
            Action::ZoomIn => self.zoom = (self.zoom * ZOOM_STEP).min(MAX_ZOOM),
            Action::ZoomOut => self.zoom = (self.zoom / ZOOM_STEP).max(MIN_ZOOM),
            Action::ZoomReset => self.zoom = 1.0,
            Action::Look(look) => {
                self.choices.set_look(look);
                self.choices.save();
            }
            Action::FlipWrap => {
                self.choices.wraps ^= true;
                self.choices.save();
            }
            Action::Correct(index) => self.correct_word(index),
            Action::AddWord => self.accept_word(true),
            Action::IgnoreWord => self.accept_word(false),
            Action::Properties => self.sheet = Some(Sheet::properties(document)),
            Action::Preferences => self.sheet = Some(Sheet::Preferences(Box::default())),
            Action::Shortcuts => self.sheet = Some(Sheet::Shortcuts(ShortcutSheet::default())),
            Action::About => self.sheet = Some(Sheet::About(AboutSheet::default())),
        }
        ui.refresh();
    }

    fn move_tab(&mut self, place: usize) {
        self.documents.swap(self.selected, place);
        self.selected = place;
    }

    pub(super) fn follow_shortcuts(&mut self, ui: &mut Ui) {
        if let Some(place) = ui.tab_shortcut().filter(|place| *place < self.documents.len()) {
            self.selected = place;
        }
        let has_text_focus = page::has_focus(ui);
        let shortcuts = TEXT_SHORTCUTS.iter().filter(|_| has_text_focus).chain(&SHORTCUTS);
        for (modifiers, key, action) in shortcuts {
            while !self.documents.is_empty() && ui.shortcut(*modifiers, *key) {
                self.act(*action, ui);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_does_only_one_thing() {
        let all: Vec<_> = SHORTCUTS.iter().chain(&TEXT_SHORTCUTS).collect();
        for (index, (modifiers, key, _)) in all.iter().enumerate() {
            let is_same = |other: &&&(Modifiers, Keysym, Action)| (other.0, other.1) == (*modifiers, *key);
            assert_eq!(all.iter().position(|other| is_same(&other)), Some(index), "{key:?}");
        }
    }
}
