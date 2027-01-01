//! Finds misspelled words with the dictionaries that are installed for all programs.

use std::{
    collections::{HashMap, HashSet},
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    ops::Range,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, channel},
    thread,
};

use encoding_rs::{Encoding, UTF_8};
use rtk::{Place, folders::data_folders, languages, window::Waker};
use spellbook::Dictionary;
use tracing::warn;
use unicode_segmentation::UnicodeSegmentation;

use crate::document::Document;

/// Where dictionaries are among the shared data, of which distributions use either one.
const FOLDERS: [&str; 2] = ["hunspell", "myspell/dicts"];
/// The dictionary to use when none fits the language of the user.
const FALLBACK: &str = "en_US";
pub const MOST_SUGGESTIONS: usize = 5;

/// A dictionary that is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The language and country, such as `en_US`.
    pub code: String,
    /// The list of words, beside which are the rules for their endings.
    words: PathBuf,
}

impl Installed {
    pub fn name(&self) -> String {
        languages::name_of(&self.code).unwrap_or_else(|| self.code.clone())
    }
}

/// Lists the dictionaries in some folders, where the first one of a language counts.
fn dictionaries_in(folders: &[PathBuf]) -> Vec<Installed> {
    let mut found: Vec<Installed> = Vec::new();
    for entry in folders.iter().filter_map(|folder| fs::read_dir(folder).ok()).flatten() {
        let Ok(entry) = entry else {
            continue;
        };
        let words = entry.path();
        let is_complete = words.extension().is_some_and(|end| end == "dic") && words.with_extension("aff").is_file();
        let code = words.file_stem().map(|name| name.to_string_lossy().into_owned());
        if let Some(code) = code.filter(|_| is_complete)
            && !found.iter().any(|other| other.code == code)
        {
            found.push(Installed { code, words });
        }
    }
    found.sort_by(|a, b| a.code.cmp(&b.code));
    found
}

pub fn installed() -> Vec<Installed> {
    let folders: Vec<PathBuf> = data_folders()
        .iter()
        .flat_map(|data| FOLDERS.map(|folder| data.join(folder)))
        .collect();
    dictionaries_in(&folders)
}

/// Picks the wanted dictionary, or the one that fits best to the language of the user.
fn best<'a>(installed: &'a [Installed], wanted: &str, language: &str) -> Option<&'a Installed> {
    let place = language.split(['.', '@']).next().unwrap_or_default();
    let speech = place.split('_').next().unwrap_or_default();
    let exact = |code: &str| installed.iter().find(|dictionary| dictionary.code == code);
    let similar = || {
        let is_similar = |dictionary: &&Installed| dictionary.code.split(['_', '-']).next() == Some(speech);
        installed.iter().find(is_similar)
    };
    exact(wanted)
        .or_else(|| exact(place))
        .or_else(similar)
        .or_else(|| exact(FALLBACK))
        .or_else(|| installed.first())
}

fn language_of_user() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| env::var(name).ok())
        .find(|language| !language.is_empty())
        .unwrap_or_default()
}

/// Returns the encoding that the rules of a dictionary name.
fn encoding_of(rules: &[u8]) -> &'static Encoding {
    let line = rules
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(b"SET "));
    let name = line.unwrap_or_default().trim_ascii();
    let name = name.strip_prefix(b"microsoft-").unwrap_or(name);
    Encoding::for_label(name).unwrap_or(UTF_8)
}

fn read_dictionary(words: &Path) -> Result<Dictionary, String> {
    let read = |path: &Path| fs::read(path).map_err(|error| format!("{}: {error}", path.display()));
    let rules = read(&words.with_extension("aff"))?;
    let encoding = encoding_of(&rules);
    let (rules, _, _) = encoding.decode(&rules);
    let words = read(words)?;
    let (words, _, _) = encoding.decode(&words);
    Dictionary::new(&rules, &words).map_err(|error| error.to_string())
}

/// Returns where the words of a text are that a dictionary could know.
fn words(text: &str) -> Vec<Range<usize>> {
    /// Signs of addresses, paths and code.
    const FOREIGN: [&str; 14] = [
        "://", "::", "()", "@", "/", "\\", "_", "`", "$", "=", "{", "}", "<", "www.",
    ];
    let mut found = Vec::new();
    for token in text.split_whitespace() {
        if FOREIGN.iter().any(|sign| token.contains(sign)) {
            continue;
        }
        let start = token.as_ptr().addr() - text.as_ptr().addr();
        for (at, word) in token.unicode_word_indices() {
            let is_word = word
                .chars()
                .all(|letter| letter.is_alphabetic() || "'’".contains(letter));
            // Capital letters after the first one belong to short forms and names of programs.
            let is_name = word.chars().skip(1).any(char::is_uppercase);
            if is_word && !is_name && word.chars().nth(1).is_some() {
                found.push(start + at..start + at + word.len());
            }
        }
    }
    found
}

/// The file with the words that the user added, which other programs know too.
fn own_words_file(code: &str) -> Option<PathBuf> {
    let settings = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))?;
    Some(settings.join("enchant").join(format!("{code}.dic")))
}

fn add_own_word(file: &Path, word: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let old = fs::read(file).unwrap_or_default();
    let mut file = OpenOptions::new().create(true).append(true).open(file)?;
    // Another program may have left out the end of the last line.
    let gap = if old.last().is_some_and(|byte| *byte != b'\n') {
        "\n"
    } else {
        ""
    };
    file.write_all(format!("{gap}{word}\n").as_bytes())
}

/// A misspelled word that the user asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub place: Place,
    pub word: String,
    pub suggestions: Vec<String>,
}

type Loaded = Result<Dictionary, String>;

/// The dictionary in use.
#[derive(Default)]
pub struct Speller {
    /// The wanted dictionary, and the one that is used for that.
    wanted: Option<String>,
    code: String,
    loading: Option<Receiver<Loaded>>,
    dictionary: Option<Dictionary>,
    /// The words that the user added or wants to ignore.
    allowed: HashSet<String>,
    /// Whether the words seen so far are right.
    known: HashMap<String, bool>,
}

impl Speller {
    /// Loads the wanted dictionary in the background, or drops it if no words are checked.
    pub fn follow(&mut self, wanted: Option<&str>, waker: &Waker) {
        if self.wanted.as_deref() != wanted {
            *self = Self {
                wanted: wanted.map(str::to_owned),
                ..Self::default()
            };
            if let Some(wanted) = wanted {
                self.load(wanted, waker.clone());
            }
        }
        let Some(loaded) = self.loading.as_ref().and_then(|loading| loading.try_recv().ok()) else {
            return;
        };
        self.loading = None;
        match loaded {
            Ok(dictionary) => self.dictionary = Some(dictionary),
            Err(problem) => warn!(%problem, "The dictionary cannot be used"),
        }
    }

    fn load(&mut self, wanted: &str, waker: Waker) {
        let installed = installed();
        let Some(best) = best(&installed, wanted, &language_of_user()) else {
            return;
        };
        self.code.clone_from(&best.code);
        let own = own_words_file(&best.code).and_then(|file| fs::read_to_string(file).ok());
        self.allowed = own.unwrap_or_default().lines().map(str::to_owned).collect();
        let words = best.words.clone();
        let (sender, loading) = channel();
        let started = thread::Builder::new().name("dictionary".to_owned()).spawn(move || {
            // Nobody waits any more once the window is closed.
            if sender.send(read_dictionary(&words)).is_ok() {
                waker.wake();
            }
        });
        match started {
            Ok(_) => self.loading = Some(loading),
            Err(error) => warn!(%error, "The dictionary cannot be read"),
        }
    }

    fn is_right(&mut self, word: &str) -> bool {
        /// Forgetting all words is cheaper than to remember which were used last.
        const MOST_KNOWN: usize = 50_000;
        let Some(dictionary) = &self.dictionary else {
            return true;
        };
        if let Some(is_right) = self.known.get(word) {
            return *is_right;
        }
        let plain = word.replace('’', "'");
        let small = plain.to_lowercase();
        let is_allowed = self.allowed.contains(&plain) || self.allowed.contains(&small);
        let is_right = is_allowed || dictionary.check(&plain);
        if self.known.len() >= MOST_KNOWN {
            self.known.clear();
        }
        self.known.insert(word.to_owned(), is_right);
        is_right
    }

    /// Returns the misspelled words in some lines, without the one that is being typed.
    pub fn mistakes(&mut self, document: &Document, lines: Range<usize>) -> Vec<Place> {
        let mut mistakes = Vec::new();
        if self.dictionary.is_none() {
            return mistakes;
        }
        let (caret_line, caret) = document.area.caret();
        document.area.read_lines(lines, |line, text, _| {
            for prose in document.prose(line, text) {
                for word in words(&text[prose.clone()]) {
                    let part = prose.start + word.start..prose.start + word.end;
                    let is_typed = line == caret_line && part.end == caret;
                    if !is_typed && !self.is_right(&text[part.clone()]) {
                        mistakes.push(Place { line, part });
                    }
                }
            }
        });
        mistakes
    }

    /// Returns the misspelled word at the caret with words that the user may have meant.
    pub fn mistake_at_caret(&mut self, document: &Document) -> Option<Mistake> {
        let (line, caret) = document.area.caret();
        let mut wrong = None;
        document.area.read_lines(line..line + 1, |line, text, _| {
            let parts = document.prose(line, text).into_iter();
            let mut words = parts.flat_map(|prose| {
                let found = words(&text[prose.clone()]).into_iter();
                found.map(move |word| prose.start + word.start..prose.start + word.end)
            });
            wrong = words
                .find(|part| (part.start..=part.end).contains(&caret))
                .map(|part| (text[part.clone()].to_owned(), Place { line, part }));
        });
        let (word, place) = wrong?;
        if self.is_right(&word) {
            return None;
        }
        let mut suggestions = Vec::new();
        self.dictionary.as_ref()?.suggest(&word, &mut suggestions);
        suggestions.truncate(MOST_SUGGESTIONS);
        Some(Mistake {
            place,
            word,
            suggestions,
        })
    }

    /// Accepts a word until the window closes.
    pub fn ignore(&mut self, word: &str) {
        self.allowed.insert(word.replace('’', "'"));
        self.known.clear();
    }

    /// Accepts a word from now on in all programs that share the words of the user.
    pub fn add(&mut self, word: &str) -> io::Result<()> {
        self.ignore(word);
        let file = own_words_file(&self.code).ok_or(io::ErrorKind::NotFound)?;
        add_own_word(&file, &word.replace('’', "'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nSFX S Y 1\nSFX S 0 s .\n";
    const WORDS: &str = "4\nhello\nwindow/S\ndon't\nBerlin\n";

    fn speller() -> Speller {
        Speller {
            dictionary: Some(Dictionary::new(RULES, WORDS).expect("the dictionary is right")),
            ..Speller::default()
        }
    }

    fn found(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|part| &text[part]).collect()
    }

    #[test]
    fn addresses_paths_and_code_are_no_words() {
        assert_eq!(found("Hello, “world” don't"), ["Hello", "world", "don't"]);
        assert_eq!(found("see https://a.example/x or me@b.example"), ["see", "or"]);
        assert_eq!(
            found("the file_name in src/main and `code` GNOME LibreOffice x 3rd"),
            ["the", "in", "and"]
        );
    }

    #[test]
    fn words_are_right_in_other_forms_and_after_they_were_added() {
        let mut speller = speller();
        let right = ["hello", "Hello", "windows", "don’t", "Berlin"];
        assert!(right.iter().all(|word| speller.is_right(word)));
        assert!(!speller.is_right("helo") && !speller.is_right("berlin"));
        speller.ignore("helo");
        assert!(speller.is_right("helo") && speller.is_right("Helo"));
    }

    #[test]
    fn a_dictionary_of_the_same_language_is_used_when_the_country_is_missing() {
        let dictionary = |code: &str| Installed {
            code: code.to_owned(),
            words: PathBuf::new(),
        };
        let installed = ["de_DE", "en_GB", "en_US"].map(dictionary);
        let code = |wanted, language| best(&installed, wanted, language).map(|best| best.code.as_str());
        assert_eq!(code("", "en_US.UTF-8"), Some("en_US"));
        assert_eq!(code("", "de_AT.UTF-8"), Some("de_DE"));
        assert_eq!(code("en_GB", "de_DE.UTF-8"), Some("en_GB"));
        assert_eq!(code("", "C"), Some("en_US"));
        assert_eq!(best(&[], "", "en_US"), None);
    }

    #[test]
    fn old_dictionaries_have_their_own_encoding() {
        assert_eq!(encoding_of(b"SET ISO8859-1\nTRY a").name(), "windows-1252");
        assert_eq!(encoding_of(b"SET microsoft-cp1251\r\n").name(), "windows-1251");
        assert_eq!(encoding_of(b"TRY a").name(), "UTF-8");
    }

    #[test]
    fn dictionaries_need_both_files_and_added_words_get_lines() {
        let folder = env::temp_dir().join(format!("runome-spelling-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("the folder is made");
        for name in ["xx_XX.dic", "xx_XX.aff", "yy_YY.dic"] {
            fs::write(folder.join(name), "1\nword").expect("the file is written");
        }
        let codes: Vec<String> = dictionaries_in(std::slice::from_ref(&folder))
            .into_iter()
            .map(|dictionary| dictionary.code)
            .collect();
        let own = folder.join("own.dic");
        fs::write(&own, "first").expect("the file is written");
        add_own_word(&own, "second").expect("the word is added");
        let text = fs::read_to_string(&own).expect("the file is there");
        fs::remove_dir_all(&folder).expect("the folder is removed");
        assert_eq!(codes, ["xx_XX"]);
        assert_eq!(text, "first\nsecond\n");
    }
}
