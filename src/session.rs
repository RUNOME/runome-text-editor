//! What the windows had open, which comes back at the next start.

use std::{
    collections::HashMap,
    fs::{self, DirBuilder, File},
    io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use rtk::recent::data_folder;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::storage::replace_file;

const LIST: &str = "session.toml";
const LOCK: &str = "lock";
/// Only the user may read texts that are not saved yet.
const PRIVATE_FOLDER: u32 = 0o700;
const MOST_WINDOWS: usize = 1000;

/// A document of the last time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Kept {
    /// Tells the documents of a window apart, and names the file with the text that is not saved.
    pub number: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    pub has_draft: bool,
    /// Where the caret was, counted from 0 and in bytes.
    pub line: usize,
    pub index: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Session {
    pub selected: usize,
    pub documents: Vec<Kept>,
}

/// The text of a document that is not saved, with a number that is different after every change.
pub struct Draft {
    pub number: u64,
    pub revision: u64,
    pub text: String,
}

/// The folder in which one window keeps its documents, which no other window uses meanwhile.
pub struct Shelf {
    folder: PathBuf,
    /// Held as long as the window is open.
    _lock: File,
    /// Which state of the drafts is on the disk.
    written: HashMap<u64, u64>,
}

/// Returns the folder with the shelves of all windows.
pub fn shelves_folder() -> Option<PathBuf> {
    data_folder().map(|folder| folder.join("runome/text-editor"))
}

impl Shelf {
    /// Takes a shelf unless another window has it.
    fn take(folder: PathBuf) -> io::Result<Option<Self>> {
        DirBuilder::new().recursive(true).mode(PRIVATE_FOLDER).create(&folder)?;
        let lock = File::create(folder.join(LOCK))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                folder,
                _lock: lock,
                written: HashMap::new(),
            })),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    }

    /// Takes the shelf with a name that another window told.
    pub fn named(root: &Path, name: &str) -> io::Result<Option<Self>> {
        let is_plain = !name.is_empty() && name.bytes().all(|letter| letter.is_ascii_alphanumeric());
        if !is_plain {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "this is not the name of a shelf",
            ));
        }
        Self::take(root.join(name))
    }

    /// Takes an empty shelf for a new window.
    pub fn new(root: &Path) -> io::Result<Self> {
        for number in 1..=MOST_WINDOWS {
            let folder = root.join(format!("window{number}"));
            if folder.join(LIST).exists() {
                continue;
            }
            if let Some(shelf) = Self::take(folder)? {
                return Ok(shelf);
            }
        }
        Err(io::Error::other("there are too many windows"))
    }

    /// Takes every shelf with documents that no window has open.
    pub fn left_behind(root: &Path) -> io::Result<Vec<Self>> {
        let folders = match fs::read_dir(root) {
            Ok(folders) => folders,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut shelves = Vec::new();
        for folder in folders {
            let folder = folder?.path();
            if folder.join(LIST).exists() {
                shelves.extend(Self::take(folder)?);
            }
        }
        shelves.sort_by(|one, other| one.folder.cmp(&other.folder));
        Ok(shelves)
    }

    pub fn name(&self) -> String {
        let name = self.folder.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// Returns what the last window with this shelf had open.
    pub fn session(&self) -> Session {
        let list = match fs::read_to_string(self.folder.join(LIST)) {
            Ok(list) => list,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Session::default(),
            Err(error) => {
                warn!(%error, "The documents of the last time cannot be read");
                return Session::default();
            }
        };
        toml::from_str(&list).unwrap_or_else(|error| {
            warn!(%error, "The documents of the last time are not understood");
            Session::default()
        })
    }

    fn draft_path(&self, number: u64) -> PathBuf {
        self.folder.join(format!("{number}.txt"))
    }

    pub fn draft(&self, number: u64) -> io::Result<String> {
        fs::read_to_string(self.draft_path(number))
    }

    /// Returns whether the text of a document has to be written again.
    pub fn is_outdated(&self, number: u64, revision: u64) -> bool {
        self.written.get(&number) != Some(&revision)
    }

    /// Writes the changed texts first, so that the list never names a text that is missing.
    pub fn keep(&mut self, session: &Session, drafts: Vec<Draft>) -> io::Result<()> {
        for draft in drafts {
            replace_file(&self.draft_path(draft.number), &draft.text)?;
            self.written.insert(draft.number, draft.revision);
        }
        let list = toml::to_string(session).map_err(io::Error::other)?;
        replace_file(&self.folder.join(LIST), &list)?;
        self.remove_old_drafts(session)
    }

    fn remove_old_drafts(&mut self, session: &Session) -> io::Result<()> {
        let is_used = |number: &u64| {
            let mut documents = session.documents.iter();
            documents.any(|kept| kept.has_draft && kept.number == *number)
        };
        self.written.retain(|number, _| is_used(number));
        for file in fs::read_dir(&self.folder)? {
            let file = file?.path();
            let name = file.file_name().and_then(|name| name.to_str());
            let number = name.and_then(|name| name.strip_suffix(".txt")?.parse().ok());
            if number.is_some_and(|number| !is_used(&number)) {
                fs::remove_file(file)?;
            }
        }
        Ok(())
    }

    /// Returns whether another window is open.
    pub fn has_others(&self) -> bool {
        let Some(folders) = self.folder.parent().and_then(|root| fs::read_dir(root).ok()) else {
            return false;
        };
        let others = folders.flatten().map(|folder| folder.path());
        others.filter(|folder| *folder != self.folder).any(|folder| {
            let lock = File::open(folder.join(LOCK));
            lock.is_ok_and(|lock| matches!(lock.try_lock_shared(), Err(fs::TryLockError::WouldBlock)))
        })
    }

    /// Forgets everything once the window closes for good.
    pub fn clear(&self) -> io::Result<()> {
        fs::remove_dir_all(&self.folder)
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    /// A folder for shelves that is gone after the test.
    struct Root(PathBuf);

    impl Root {
        fn new(name: &str) -> Self {
            Self(env::temp_dir().join(format!("runome-editor-{name}-{}", std::process::id())))
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).expect("the folder is ours");
        }
    }

    fn session(numbers: &[u64]) -> Session {
        let kept = |number: &u64| Kept {
            number: *number,
            has_draft: true,
            ..Kept::default()
        };
        Session {
            selected: 0,
            documents: numbers.iter().map(kept).collect(),
        }
    }

    fn draft(number: u64, text: &str) -> Draft {
        Draft {
            number,
            revision: 1,
            text: text.to_owned(),
        }
    }

    #[test]
    fn documents_and_their_unsaved_texts_come_back() {
        let root = Root::new("shelf");
        let mut shelf = Shelf::new(&root.0).expect("the folder is writable");
        let both = session(&[1, 2]);
        let drafts = vec![draft(1, "one"), draft(2, "two")];
        shelf.keep(&both, drafts).expect("the folder is writable");
        assert!(shelf.is_outdated(1, 2) && !shelf.is_outdated(2, 1));
        drop(shelf);
        let mut shelves = Shelf::left_behind(&root.0).expect("the folder is readable");
        let mut shelf = shelves.pop().expect("there is one shelf");
        assert_eq!(shelf.session(), both);
        assert_eq!(shelf.draft(2).expect("the text is there"), "two");
        shelf.keep(&session(&[2]), Vec::new()).expect("the folder is writable");
        assert!(shelf.draft(1).is_err() && shelf.draft(2).is_ok());
    }

    #[test]
    fn a_shelf_belongs_to_one_window() {
        let root = Root::new("locks");
        let mut first = Shelf::new(&root.0).expect("the folder is writable");
        assert!(!first.has_others());
        first.keep(&session(&[]), Vec::new()).expect("the folder is writable");
        let second = Shelf::new(&root.0).expect("the folder is writable");
        assert_ne!(first.name(), second.name());
        assert!(first.has_others() && second.has_others());
        assert!(Shelf::left_behind(&root.0).expect("the folder is readable").is_empty());
        let same = Shelf::named(&root.0, &first.name()).expect("the folder is readable");
        assert!(same.is_none());
        drop(second);
        assert!(!first.has_others());
        assert!(Shelf::named(&root.0, "../other").is_err());
    }
}
