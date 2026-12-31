//! A text file and the changes made to it.

use std::{
    env,
    fs::{self, File, Permissions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use rlibadwaita::ColorScheme;
use rtk::{TextArea, TextEngine, TextStyle};

use crate::highlight::{Highlighter, Language};

/// Larger files would take too long to lay out.
const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;
const NEW_NAME: &str = "New Document";
/// Longer names of drafts end after this many letters.
const MAX_DRAFT_NAME: usize = 30;

/// A file on the disk as it was when the document last read or wrote it.
struct Origin {
    path: PathBuf,
    changed_at: Option<SystemTime>,
}

/// What the user does with the selected text under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grip {
    #[default]
    None,
    /// The button is down and may be released without a move.
    Held,
    /// The text left with the pointer and moves if it is dropped in the same document.
    Dragged,
}

pub struct Document {
    /// Tells the documents of a window apart.
    pub number: u64,
    pub area: TextArea,
    /// Selected text that the user holds with the pointer.
    pub grip: Grip,
    origin: Option<Origin>,
    /// Nothing until the text got its colors.
    coloring: Option<Coloring>,
    /// Whether the text had colors for a language the last time.
    has_language: bool,
}

/// Returns when a file changed last, or nothing if there is no such file.
fn change_time(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|data| data.modified()).ok()
}

/// Reads a text file and explains why if that is not possible.
fn read_text(path: &Path) -> Result<String, String> {
    let explain = |error: io::Error| format!("{} cannot be opened: {error}", path.display());
    let data = match fs::metadata(path) {
        Ok(data) => data,
        // The file is made when the document is saved.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(explain(error)),
    };
    if !data.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    if data.len() > MAX_FILE_BYTES {
        return Err(format!("{} is too large for this editor.", path.display()));
    }
    let bytes = fs::read(path).map_err(explain)?;
    String::from_utf8(bytes).map_err(|_| {
        format!(
            "{} is not a text file, or it does not use the UTF-8 encoding.",
            path.display()
        )
    })
}

/// Writes a file next to the old one and then swaps them, so a crash leaves one of the two whole.
fn write_text(path: &Path, text: &str) -> io::Result<()> {
    // A link stays a link, and the file it leads to is changed.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let old_permissions = fs::metadata(&target).map(|data| data.permissions()).ok();
    if old_permissions.as_ref().is_some_and(Permissions::readonly) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    let mut new_name = target.file_name().unwrap_or_default().to_owned();
    new_name.push(format!(".{}.new", std::process::id()));
    let new_path = target.with_file_name(new_name);
    let written = File::create_new(&new_path).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        if let Some(permissions) = old_permissions {
            file.set_permissions(permissions)?;
        }
        file.sync_all()?;
        fs::rename(&new_path, &target)
    });
    match written {
        // Some files can be written although their folder cannot.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied && target.exists() => fs::write(&target, text),
        Err(error) => {
            if let Err(leftover) = fs::remove_file(&new_path) {
                tracing::debug!(%leftover, "There is no unfinished file to remove");
            }
            Err(error)
        }
        Ok(()) => Ok(()),
    }
}

/// Returns the first words of a text, which stand for its name until it has a file.
fn draft_name(first_line: &str) -> String {
    let line = first_line.trim();
    if line.is_empty() {
        return NEW_NAME.to_owned();
    }
    let mut name = String::new();
    for word in line.split_whitespace() {
        if !name.is_empty() {
            if name.chars().count() + word.chars().count() >= MAX_DRAFT_NAME {
                break;
            }
            name.push(' ');
        }
        name.push_str(word);
    }
    name.chars().take(MAX_DRAFT_NAME).collect()
}

/// Returns a folder as people write it, with a short sign for the home folder.
pub fn folder_text(folder: &Path) -> String {
    let in_home = env::home_dir().and_then(|home| Some(folder.strip_prefix(home).ok()?.to_owned()));
    match in_home {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

/// The state in which a document got its colors and its font.
#[derive(Clone, Debug, PartialEq)]
struct Coloring {
    revision: u64,
    look: ColorLook,
}

/// What decides over the colors besides the text.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorLook {
    pub scheme: ColorScheme,
    pub has_colors: bool,
    pub font: String,
}

impl Document {
    /// Colors the text again if it or anything else that matters for the colors changed.
    pub fn update_colors(&mut self, engine: &TextEngine, look: ColorLook) {
        /// Larger files would make typing slow.
        const MOST_LINES: usize = 50_000;
        let new = Coloring {
            revision: self.area.revision(),
            look,
        };
        if self.coloring.as_ref() == Some(&new) {
            return;
        }
        let may_color = new.look.has_colors && self.area.line_count() <= MOST_LINES;
        let language = Language::of_file(self.path(), &self.area.first_text()).filter(|_| may_color);
        let mut highlighter = language.map(Highlighter::new);
        // Plain text needs this only for another look, because new letters take over that of their line.
        let has_other_look = self.coloring.as_ref().is_none_or(|old| old.look != new.look);
        if highlighter.is_some() || has_other_look || self.has_language {
            self.area.color_lines(engine, |line| {
                let parts = highlighter.as_mut().map(|highlighter| highlighter.next_line(line));
                let parts = parts.into_iter().flatten();
                parts
                    .map(|(range, part)| (range, part.color(new.look.scheme)))
                    .collect()
            });
        }
        self.has_language = language.is_some();
        self.coloring = Some(new);
    }

    pub fn new(engine: &mut TextEngine, style: TextStyle) -> Self {
        Self {
            number: 0,
            area: TextArea::new(engine, "", style),
            grip: Grip::None,
            origin: None,
            coloring: None,
            has_language: false,
        }
    }

    pub fn open(engine: &mut TextEngine, style: TextStyle, path: &Path) -> Result<Self, String> {
        let changed_at = change_time(path);
        let text = read_text(path)?;
        Ok(Self {
            number: 0,
            area: TextArea::new(engine, &text, style),
            grip: Grip::None,
            origin: Some(Origin {
                path: path.to_owned(),
                changed_at,
            }),
            coloring: None,
            has_language: false,
        })
    }

    pub fn path(&self) -> Option<&Path> {
        self.origin.as_ref().map(|origin| origin.path.as_path())
    }

    /// Returns the name of the file, or the first words of a draft.
    pub fn name(&self) -> String {
        let name = self.path().and_then(Path::file_name);
        name.map_or_else(
            || draft_name(&self.area.first_text()),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// Returns a name for the file of a draft.
    pub fn file_name(&self) -> String {
        let name = self.name();
        match self.path() {
            Some(_) => name,
            None => name.replace('/', "-") + ".txt",
        }
    }

    /// Returns the folder of the file, or that there is none yet.
    pub fn place(&self) -> String {
        const DRAFT: &str = "Draft";
        let folder = self.path().and_then(Path::parent);
        folder.map_or_else(|| DRAFT.to_owned(), folder_text)
    }

    /// Returns whether this is an empty document nobody has used.
    pub fn is_untouched(&self) -> bool {
        self.origin.is_none() && !self.area.is_changed()
    }

    /// Returns whether another program changed the file after the document read or wrote it.
    pub fn is_outdated(&self) -> bool {
        let origin = self.origin.as_ref();
        origin.is_some_and(|origin| change_time(&origin.path) != origin.changed_at)
    }

    pub fn save_as(&mut self, path: PathBuf) -> Result<(), String> {
        write_text(&path, &self.area.text()).map_err(|error| format!("{} cannot be saved: {error}", path.display()))?;
        let changed_at = change_time(&path);
        self.origin = Some(Origin { path, changed_at });
        self.area.set_saved();
        // Another name can mean another language.
        self.coloring = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use rtk::{Color, Edit};

    use super::*;

    /// A folder that is gone after the test.
    struct TestFolder(PathBuf);

    impl TestFolder {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("runome-editor-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).expect("the folder is writable");
            Self(folder)
        }

        fn file(&self, name: &str, content: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, content).expect("the folder is writable");
            path
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("The test folder stays: {error}");
            }
        }
    }

    fn open(path: &Path) -> Result<Document, String> {
        Document::open(&mut TextEngine::new(), TextStyle::new(14.0, Color::WHITE), path)
    }

    #[test]
    fn saving_keeps_permissions_links_and_line_endings() {
        const PRIVATE: u32 = 0o600;
        let folder = TestFolder::new("save");
        let path = folder.file("real.txt", b"one\r\ntwo");
        fs::set_permissions(&path, Permissions::from_mode(PRIVATE)).expect("the file is ours");
        let link = folder.0.join("link.txt");
        std::os::unix::fs::symlink(&path, &link).expect("the folder is writable");
        let mut document = open(&link).expect("the file is text");
        document
            .area
            .edit(&mut TextEngine::new(), Edit::Insert("zero ".to_owned()));
        assert!(document.area.is_changed());
        document.save_as(link.clone()).expect("the file is writable");
        assert!(!document.area.is_changed() && !document.is_outdated());
        assert_eq!(fs::read(&path).expect("the file exists"), b"zero one\r\ntwo");
        assert!(link.is_symlink());
        let mode = fs::metadata(&path).expect("the file exists").permissions().mode();
        assert_eq!(mode & 0o777, PRIVATE);
        assert_eq!(fs::read_dir(&folder.0).expect("the folder exists").count(), 2);
    }

    #[test]
    fn a_draft_is_named_after_its_first_words() {
        let names = [
            ("", NEW_NAME),
            ("  hi ", "hi"),
            (
                "a letter to somebody who lives far away",
                "a letter to somebody who lives",
            ),
            (&"x".repeat(MAX_DRAFT_NAME * 2), &"x".repeat(MAX_DRAFT_NAME)),
        ];
        for (text, expected) in names {
            assert_eq!(draft_name(text), expected);
        }
        let mut document = Document::new(&mut TextEngine::new(), TextStyle::new(14.0, Color::WHITE));
        document
            .area
            .edit(&mut TextEngine::new(), Edit::Insert("1/2 cup".to_owned()));
        assert_eq!(
            (document.file_name().as_str(), document.place().as_str()),
            ("1-2 cup.txt", "Draft")
        );
    }

    #[test]
    fn the_home_folder_has_a_short_sign() {
        let home = env::home_dir().expect("the user has a home folder");
        assert_eq!(folder_text(&home), "~");
        assert_eq!(folder_text(&home.join("Demo")), "~/Demo");
        assert_eq!(folder_text(Path::new("/etc")), "/etc");
    }

    #[test]
    fn a_read_only_file_stays_as_it_is() {
        let folder = TestFolder::new("read-only");
        let path = folder.file("fixed.txt", b"fixed");
        fs::set_permissions(&path, Permissions::from_mode(0o444)).expect("the file is ours");
        let mut document = open(&path).expect("the file is text");
        assert!(
            document
                .save_as(path.clone())
                .is_err_and(|problem| problem.contains("read-only"))
        );
        assert_eq!(fs::read(&path).expect("the file exists"), b"fixed");
    }

    #[test]
    fn changes_by_another_program_are_noticed() {
        let folder = TestFolder::new("outdated");
        let path = folder.file("shared.txt", b"old");
        let document = open(&path).expect("the file is text");
        assert!(!document.is_outdated());
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let file = File::options().write(true).open(&path).expect("the file is ours");
        file.set_modified(later).expect("the file is ours");
        assert!(document.is_outdated());
        fs::remove_file(&path).expect("the file is ours");
        assert!(document.is_outdated());
    }

    #[test]
    fn files_that_are_not_text_are_refused() {
        let folder = TestFolder::new("binary");
        let picture = folder.file("picture", &[0x89, b'P', 0xff, 0xfe]);
        assert!(open(&picture).is_err_and(|problem| problem.contains("not a text file")));
        assert!(open(&folder.0).is_err_and(|problem| problem.contains("is not a file")));
        let missing = open(&folder.0.join("new.txt")).expect("a new file starts empty");
        assert_eq!((missing.name().as_str(), missing.area.text().as_str()), ("new.txt", ""));
    }
}
