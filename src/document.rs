//! A text file and the changes made to it.

use std::{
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
    pub area: TextArea,
    /// Selected text that the user holds with the pointer.
    pub grip: Grip,
    origin: Option<Origin>,
    /// Nothing until the text got its colors.
    coloring: Option<Coloring>,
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

/// The state in which a document got its colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coloring {
    revision: u64,
    scheme: ColorScheme,
    has_colors: bool,
    language: Option<&'static Language>,
}

impl Document {
    /// Colors the text again if it or anything else that matters for the colors changed.
    pub fn update_colors(&mut self, engine: &TextEngine, scheme: ColorScheme, has_colors: bool) {
        /// Larger files would make typing slow.
        const MOST_LINES: usize = 50_000;
        let known = self.coloring.map(|coloring| coloring.revision);
        if known == Some(self.area.revision())
            && self
                .coloring
                .is_some_and(|coloring| (coloring.scheme, coloring.has_colors) == (scheme, has_colors))
        {
            return;
        }
        let may_color = has_colors && self.area.line_count() <= MOST_LINES;
        let language = Language::of_file(self.path(), &self.area.first_text()).filter(|_| may_color);
        let mut highlighter = language.map(Highlighter::new);
        let had_language = self.coloring.is_some_and(|coloring| coloring.language.is_some());
        if highlighter.is_some() || had_language {
            self.area.color_lines(engine, |line| {
                let parts = highlighter.as_mut().map(|highlighter| highlighter.next_line(line));
                let parts = parts.into_iter().flatten();
                parts.map(|(range, part)| (range, part.color(scheme))).collect()
            });
        }
        self.coloring = Some(Coloring {
            revision: self.area.revision(),
            scheme,
            has_colors,
            language,
        });
    }

    pub fn new(engine: &mut TextEngine, style: TextStyle) -> Self {
        Self {
            area: TextArea::new(engine, "", style),
            grip: Grip::None,
            origin: None,
            coloring: None,
        }
    }

    pub fn open(engine: &mut TextEngine, style: TextStyle, path: &Path) -> Result<Self, String> {
        let changed_at = change_time(path);
        let text = read_text(path)?;
        Ok(Self {
            area: TextArea::new(engine, &text, style),
            grip: Grip::None,
            origin: Some(Origin {
                path: path.to_owned(),
                changed_at,
            }),
            coloring: None,
        })
    }

    pub fn path(&self) -> Option<&Path> {
        self.origin.as_ref().map(|origin| origin.path.as_path())
    }

    pub fn name(&self) -> String {
        let name = self.path().and_then(Path::file_name);
        name.map_or_else(|| NEW_NAME.to_owned(), |name| name.to_string_lossy().into_owned())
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
    use std::{env, os::unix::fs::PermissionsExt};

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
