//! Opens files and asks for them in the file window of the desktop.

use std::path::{Path, PathBuf};

use rtk::{recent, uri::path_from_uri, window::Ui};
use runome_settings_daemon::{
    client::files::{Answer, FileQuestion, FileRequest, Filter, Wanted},
    settings::may_remember_files,
};

use super::{Editor, questions::Asking};
use crate::{document::Document, page};

const FILTERS: &[Filter] = &[
    (
        "Text Files",
        &[
            "*.txt",
            "*.md",
            "*.markdown",
            "*.rst",
            "*.tex",
            "*.log",
            "*.csv",
            "*.tsv",
            "*.diff",
            "*.patch",
            "*.rs",
            "*.c",
            "*.h",
            "*.cc",
            "*.cpp",
            "*.hpp",
            "*.java",
            "*.kt",
            "*.kts",
            "*.cs",
            "*.js",
            "*.mjs",
            "*.jsx",
            "*.ts",
            "*.tsx",
            "*.go",
            "*.swift",
            "*.py",
            "*.rb",
            "*.pl",
            "*.php",
            "*.lua",
            "*.sql",
            "*.hs",
            "*.nix",
            "*.sh",
            "*.bash",
            "*.zsh",
            "*.fish",
            "*.css",
            "*.scss",
            "*.html",
            "*.htm",
            "*.xml",
            "*.svg",
            "*.json",
            "*.toml",
            "*.yaml",
            "*.yml",
            "*.ini",
            "*.conf",
            "*.cfg",
            "*.desktop",
            "*.service",
            "Makefile",
            "README*",
            "LICENSE*",
        ],
    ),
    ("All Files", &["*"]),
];

/// What the files are for that the user picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Open,
    Save,
}

/// The open file window of the desktop.
pub struct Picking {
    purpose: Purpose,
    question: FileQuestion,
    answer: Option<Answer>,
}

impl Editor {
    fn pick(&mut self, purpose: Purpose, title: &'static str, wanted: Wanted) {
        if self.picking.is_some() {
            return;
        }
        let folder = self.documents[self.selected].path().and_then(Path::parent);
        let request = FileRequest {
            title,
            wanted,
            folder: folder.map(Path::to_owned),
            parent: self.waker.window_name(),
            filters: if purpose == Purpose::Open { FILTERS } else { &[] },
        };
        let waker = self.waker.clone();
        self.picking = Some(Picking {
            purpose,
            question: FileQuestion::ask(request, move || waker.wake()),
            answer: None,
        });
    }

    pub(super) fn ask_for_files(&mut self) {
        self.pick(Purpose::Open, "Pick Files", Wanted::OpenFiles);
    }

    pub(super) fn ask_for_place(&mut self) {
        let name = self.documents[self.selected].file_name();
        self.pick(Purpose::Save, "Save As", Wanted::SaveAs(name));
    }

    /// Uses the files once the user picked them.
    pub(super) fn follow_picking(&mut self, ui: &mut Ui) {
        let answered = self
            .picking
            .take_if(|picking| {
                picking.answer = picking.question.take_answer();
                picking.answer.is_some()
            })
            .and_then(|picking| Some((picking.purpose, picking.answer?)));
        let Some((purpose, answer)) = answered else {
            return;
        };
        page::focus(ui);
        let files: Vec<PathBuf> = match answer {
            Ok(files) => files.iter().filter_map(|address| path_from_uri(address)).collect(),
            Err(problem) => {
                self.closing = None;
                self.asking = Some(Asking::Problem(format!("The file window cannot be opened: {problem}")));
                return;
            }
        };
        match (purpose, files.first()) {
            (Purpose::Open, _) => {
                for path in &files {
                    self.open(ui, path);
                }
            }
            (Purpose::Save, Some(path)) => self.save_to(path.clone()),
            (Purpose::Save, None) => self.closing = None,
        }
    }

    pub(super) fn open(&mut self, ui: &mut Ui, path: &Path) {
        if let Some(index) = self.documents.iter().position(|document| document.path() == Some(path)) {
            self.selected = index;
            return;
        }
        let style = page::text_style(&self.look().0, self.font_size());
        match Document::open(ui.text, style, path) {
            Ok(document) => {
                // An empty document gives its place to the opened one.
                if self.documents.last().is_some_and(Document::is_untouched) {
                    self.documents.pop();
                }
                if path.exists() {
                    self.remember(path.to_owned());
                }
                self.keep(document);
                page::focus(ui);
                ui.refresh();
            }
            Err(problem) => self.asking = Some(Asking::Problem(problem)),
        }
    }

    /// Reads the file of the selected document again.
    pub(super) fn revert(&mut self, ui: &mut Ui) {
        let document = &self.documents[self.selected];
        let Some(path) = document.path().map(Path::to_owned) else {
            return;
        };
        let style = page::text_style(&self.look().0, self.font_size());
        let (line, index) = document.area.caret();
        match Document::open(ui.text, style, &path) {
            Ok(again) => {
                let number = document.number;
                let document = &mut self.documents[self.selected];
                *document = again;
                document.number = number;
                document.area.place_caret(line, index);
            }
            Err(problem) => self.asking = Some(Asking::Problem(problem)),
        }
    }

    /// Adds a file to the recent ones, which all programs show.
    pub(super) fn remember(&self, path: PathBuf) {
        // The tests leave the list of the user alone.
        let is_test = cfg!(test);
        if !is_test
            && may_remember_files()
            && let Err(error) = recent::add_recent(&[path], "runome-text-editor")
        {
            tracing::warn!(%error, "The recent files do not have the document");
        }
    }
}
