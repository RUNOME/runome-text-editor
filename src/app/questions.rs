//! What the window asks, and how documents are saved and closed.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
};

use rlibadwaita::widgets::{Answer, ButtonKind, Item, Question, Style};
use rtk::window::Ui;

use super::Editor;
use crate::{document::Document, page};

/// What the window waits for an answer to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asking {
    /// These documents close although some have changes, which are listed with their numbers.
    SaveBeforeClosing(Vec<(u64, Item)>),
    /// Another program changed the file since the document was opened.
    Overwrite,
    /// All changes are taken back to what the file has.
    Revert,
    /// Something went wrong, which the user only has to read.
    Problem(String),
}

/// The answers to all questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Cancel,
    Discard,
    Save,
}

/// Documents that close together, as soon as those to keep are saved.
#[derive(Debug, Default)]
pub struct Closing {
    /// Whether the user closes the window, whose files come back at the next start.
    is_window: bool,
    numbers: Vec<u64>,
    to_save: VecDeque<u64>,
}

type Texts = (&'static str, String, Vec<(&'static str, ButtonKind, Reply)>);

impl Asking {
    /// Returns the title, the text and the answers for the document with a name.
    fn texts(&self, name: &str) -> Texts {
        const CANCEL: (&str, ButtonKind, Reply) = ("Cancel", ButtonKind::Normal, Reply::Cancel);
        match self {
            Self::SaveBeforeClosing(_) => (
                "Save Changes?",
                "Open documents contain unsaved changes. Changes that are not saved will be permanently lost."
                    .to_owned(),
                vec![
                    CANCEL,
                    ("Discard", ButtonKind::Destructive, Reply::Discard),
                    ("Save", ButtonKind::Suggested, Reply::Save),
                ],
            ),
            Self::Overwrite => (
                "File Has Changed",
                format!("Another program changed “{name}”. Saving replaces those changes."),
                vec![CANCEL, ("Save Anyway", ButtonKind::Destructive, Reply::Save)],
            ),
            Self::Revert => (
                "Discard Changes?",
                format!("“{name}” goes back to how it was saved last. The changes since then are lost."),
                vec![CANCEL, ("Discard", ButtonKind::Destructive, Reply::Discard)],
            ),
            Self::Problem(problem) => (
                "Something Went Wrong",
                problem.clone(),
                vec![("Close", ButtonKind::Normal, Reply::Cancel)],
            ),
        }
    }
}

/// Describes a document in the list of those with changes.
fn item_of(document: &Document) -> Item {
    let name = document.name();
    let title = if document.path().is_some() {
        name
    } else {
        format!("{name} (new)")
    };
    Item {
        title,
        detail: document.place(),
        is_marked: true,
    }
}

impl Editor {
    fn position(&self, number: u64) -> Option<usize> {
        self.documents.iter().position(|document| document.number == number)
    }

    pub(super) fn save(&mut self) {
        let document = &self.documents[self.selected];
        match document.path() {
            Some(path) if document.is_outdated() && path.exists() => self.asking = Some(Asking::Overwrite),
            Some(path) => self.save_to(path.to_owned()),
            None => self.ask_for_place(),
        }
    }

    pub(super) fn save_to(&mut self, path: PathBuf) {
        match self.documents[self.selected].save_as(path) {
            Ok(()) => {
                if let Some(path) = self.documents[self.selected].path() {
                    self.remember(path.to_owned());
                }
                self.go_on_closing();
            }
            Err(problem) => {
                self.closing = None;
                self.asking = Some(Asking::Problem(problem));
            }
        }
    }

    /// Closes documents, and asks first if some of them have changes.
    pub(super) fn close(&mut self, numbers: Vec<u64>) {
        self.close_all_of(numbers, false);
    }

    fn close_all_of(&mut self, numbers: Vec<u64>, is_window: bool) {
        let closes = |document: &&Document| numbers.contains(&document.number);
        let changed = self
            .documents
            .iter()
            .filter(closes)
            .filter(|document| document.area.is_changed());
        let items: Vec<(u64, Item)> = changed.map(|document| (document.number, item_of(document))).collect();
        self.closing = Some(Closing {
            is_window,
            numbers,
            to_save: VecDeque::new(),
        });
        if items.is_empty() {
            self.go_on_closing();
        } else {
            self.asking = Some(Asking::SaveBeforeClosing(items));
        }
        self.waker.wake();
    }

    pub(super) fn close_window(&mut self) {
        let all = self.documents.iter().map(|document| document.number).collect();
        self.close_all_of(all, true);
    }

    /// Saves the next document, or closes all of them once nothing is left to save.
    fn go_on_closing(&mut self) {
        let Some(closing) = &mut self.closing else {
            return;
        };
        if let Some(number) = closing.to_save.pop_front() {
            match self.position(number) {
                Some(position) => {
                    self.selected = position;
                    self.save();
                }
                None => self.go_on_closing(),
            }
            return;
        }
        let numbers = std::mem::take(&mut closing.numbers);
        let is_window = closing.is_window;
        self.closing = None;
        let is_last = self.documents.iter().all(|document| numbers.contains(&document.number));
        if is_last {
            self.finish_session(is_window);
        }
        let selected = self.documents.get(self.selected).map(|document| document.number);
        let before = self.documents[..self.selected.min(self.documents.len())].iter();
        let closed_before = before.filter(|document| numbers.contains(&document.number)).count();
        for document in self
            .documents
            .extract_if(.., |document| numbers.contains(&document.number))
        {
            self.closed.extend(document.path().map(Path::to_owned));
        }
        let place = selected.and_then(|number| self.position(number));
        let last = self.documents.len().saturating_sub(1);
        self.selected = place.unwrap_or_else(|| (self.selected - closed_before).min(last));
        self.is_closing |= is_last;
        self.waker.wake();
    }

    fn answer(&mut self, asking: Asking, reply: Reply, ui: &mut Ui) {
        match (reply, asking) {
            (Reply::Cancel, _) => self.closing = None,
            (Reply::Discard, Asking::Revert) => self.revert(ui),
            (Reply::Discard, _) => self.go_on_closing(),
            (Reply::Save, Asking::SaveBeforeClosing(items)) => self.save_marked(&items),
            (Reply::Save, _) => {
                if let Some(path) = self.documents[self.selected].path().map(Path::to_owned) {
                    self.save_to(path);
                }
            }
        }
    }

    fn save_marked(&mut self, items: &[(u64, Item)]) {
        let marked = items.iter().filter(|(_, item)| item.is_marked);
        if let Some(closing) = &mut self.closing {
            closing.to_save = marked.map(|(number, _)| *number).collect();
        }
        self.go_on_closing();
    }

    pub(super) fn ask(&mut self, ui: &mut Ui, style: &Style) {
        let Some(mut asking) = self.asking.take() else {
            return;
        };
        let name = self.documents.get(self.selected).map(Document::name);
        let (title, body, answers) = asking.texts(&name.unwrap_or_default());
        let answers: Vec<Answer<Reply>> = answers
            .into_iter()
            .map(|(label, kind, action)| Answer { label, kind, action })
            .collect();
        let question = Question {
            title,
            body: &body,
            answers: &answers,
        };
        let reply = match &mut asking {
            Asking::SaveBeforeClosing(listed) => {
                let mut items: Vec<Item> = listed.iter().map(|(_, item)| item.clone()).collect();
                let reply = question.show_with(ui, style, &mut items);
                for ((_, item), shown) in listed.iter_mut().zip(items) {
                    *item = shown;
                }
                reply
            }
            _ => question.show(ui, style),
        };
        match reply {
            Some(reply) => {
                page::focus(ui);
                self.answer(asking, reply, ui);
            }
            None => self.asking = Some(asking),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use rtk::{Color, Edit, TextEngine, TextStyle, window::Waker};

    use super::*;
    use crate::start::Start;

    fn editor() -> Editor {
        Editor::new(Waker::without_window().expect("there is a pipe"), Start::default())
    }

    /// Adds a document for a file of its own with a change that is not saved.
    fn add_changed(editor: &mut Editor, name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!("runome-editor-{name}-{}.txt", std::process::id()));
        fs::write(&path, "old").expect("the folder is writable");
        let mut engine = TextEngine::new();
        let style = TextStyle::new(14.0, Color::WHITE);
        let mut document = Document::open(&mut engine, style, &path).expect("the file is text");
        document.area.edit(&mut engine, Edit::Insert("new ".to_owned()));
        editor.keep(document);
        path
    }

    fn content(path: &Path) -> String {
        let text = fs::read_to_string(path).expect("the file exists");
        fs::remove_file(path).expect("the file is ours");
        text
    }

    #[test]
    fn only_marked_documents_are_saved_before_the_window_closes() {
        let mut editor = editor();
        let (first, second) = (add_changed(&mut editor, "first"), add_changed(&mut editor, "second"));
        editor.close_window();
        let Some(Asking::SaveBeforeClosing(mut items)) = editor.asking.take() else {
            panic!("the window has to ask");
        };
        assert_eq!(items.len(), 2);
        items[1].1.is_marked = false;
        editor.save_marked(&items);
        assert!(editor.documents.is_empty() && editor.is_closing);
        assert_eq!(
            (content(&first).as_str(), content(&second).as_str()),
            ("new old", "old")
        );
    }

    #[test]
    fn closing_other_tabs_keeps_the_selected_one() {
        let mut editor = editor();
        let paths = ["a", "b", "c"].map(|name| add_changed(&mut editor, name));
        let numbers: Vec<u64> = editor.documents.iter().map(|document| document.number).collect();
        editor.selected = 1;
        editor.close(vec![numbers[0]]);
        assert!(editor.asking.take().is_some());
        editor.go_on_closing();
        assert_eq!((editor.selected, editor.documents.len()), (0, 2));
        assert_eq!(editor.documents[editor.selected].number, numbers[1]);
        assert_eq!(editor.closed, paths[..1]);
        assert!(!editor.is_closing);
        for path in paths {
            assert_eq!(content(&path), "old");
        }
    }
}
