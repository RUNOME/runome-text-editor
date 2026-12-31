//! How the editor starts, which depends on the windows that are open already and on those of the last time.

use std::{
    env,
    ffi::OsString,
    path::{self, PathBuf},
    process::Command,
};

use rlibadwaita::single_window::{SingleWindow, Wish, hand_over};
use rtk::{apps, uri::file_uri};
use tracing::warn;

use crate::{
    choices::Choices,
    session::{Session, Shelf, shelves_folder},
};

/// What the editor is called on the bus.
pub const BUS_NAME: &str = "org.runome.TextEditor";
pub const NEW_WINDOW_OPTION: &str = "--new-window";
/// Opens what the window with a name had open.
const SHELF_OPTION: &str = "--shelf";

/// What a new window begins with.
#[derive(Default)]
pub struct Start {
    pub files: Vec<PathBuf>,
    /// Where the window keeps its documents, or nothing if there is no place for them.
    pub shelf: Option<Shelf>,
    pub session: Session,
    /// Takes files that later starts bring.
    pub receiver: Option<SingleWindow>,
}

/// What the command line asks for.
#[derive(Debug, Default, PartialEq, Eq)]
struct Request {
    is_new_window: bool,
    shelf: Option<String>,
    files: Vec<PathBuf>,
}

impl Request {
    fn read(arguments: impl Iterator<Item = OsString>) -> Self {
        let mut arguments = arguments.peekable();
        let is_new_window = arguments.next_if(|first| first == NEW_WINDOW_OPTION).is_some();
        let has_shelf = arguments.next_if(|first| first == SHELF_OPTION).is_some();
        let shelf = has_shelf.then(|| arguments.next()).flatten();
        // Whole paths let the editor notice that a file is open already.
        let whole = |file: OsString| path::absolute(&file).unwrap_or_else(|_| PathBuf::from(file));
        Self {
            is_new_window,
            shelf: shelf.map(|name| name.to_string_lossy().into_owned()),
            files: arguments.map(whole).collect(),
        }
    }

    fn wish(&self) -> Wish {
        if self.files.is_empty() {
            return Wish::Show;
        }
        Wish::Open(self.files.iter().map(|file| file_uri(file)).collect())
    }
}

/// Opens the other windows of the last time, each of which is a program of its own.
fn open_others(shelves: Vec<Shelf>) {
    let names: Vec<String> = shelves.iter().map(Shelf::name).collect();
    // The new windows can only take the shelves once this one let go of them.
    drop(shelves);
    for name in names {
        let started = env::current_exe()
            .and_then(|program| apps::start(Command::new(program).args([SHELF_OPTION, name.as_str()])));
        if let Err(error) = started {
            warn!(%error, "A window of the last time cannot be opened");
        }
    }
}

impl Start {
    /// Returns what the window begins with, or nothing if an open window took the files.
    pub fn from_arguments() -> Option<Self> {
        let request = Request::read(env::args_os().skip(1));
        let may_hand_over = !request.is_new_window && request.shelf.is_none();
        if may_hand_over && hand_over(BUS_NAME, &request.wish()) {
            return None;
        }
        let mut start = Self {
            files: request.files,
            ..Self::default()
        };
        let Some(root) = shelves_folder() else {
            return Some(start);
        };
        let shelf = match request.shelf {
            Some(name) => Shelf::named(&root, &name),
            None if request.is_new_window => Ok(None),
            None => Shelf::left_behind(&root).map(|mut shelves| {
                let first = (!shelves.is_empty()).then(|| shelves.remove(0));
                open_others(shelves);
                first
            }),
        };
        let shelf = shelf.and_then(|shelf| shelf.map_or_else(|| Shelf::new(&root), Ok));
        match shelf {
            Ok(shelf) => {
                start.session = shelf.session();
                if !Choices::load().restores_session {
                    // Texts that are not saved are never given up.
                    start.session.documents.retain(|kept| kept.has_draft);
                }
                start.shelf = Some(shelf);
            }
            Err(error) => warn!(%error, "The open documents are not kept for the next start"),
        }
        Some(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Request {
        Request::read(arguments.iter().map(OsString::from))
    }

    #[test]
    fn options_come_before_the_files() {
        let new = read(&[NEW_WINDOW_OPTION, "/a"]);
        assert!(new.is_new_window && new.files == [PathBuf::from("/a")]);
        assert_eq!(read(&[SHELF_OPTION, "window2"]).shelf.as_deref(), Some("window2"));
        assert_eq!(read(&["/a b", NEW_WINDOW_OPTION]).files.len(), 2);
    }

    #[test]
    fn an_open_window_gets_the_addresses_of_the_files() {
        assert_eq!(read(&[]).wish(), Wish::Show);
        assert_eq!(read(&["/a b"]).wish(), Wish::Open(vec!["file:///a%20b".to_owned()]));
    }
}
