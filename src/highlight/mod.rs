//! Finds the parts of a line that get a color, such as comments and texts in quotes.

mod languages;

use std::ops::Range;

pub use self::languages::Language;
use self::languages::{Form, Quote};

/// What a colored part of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Comment,
    Text,
    Number,
    Keyword,
    /// Something that is called, a key or the name of a tag.
    Name,
    /// The name of a type, which starts with a capital letter.
    Type,
    Added,
    Removed,
}

/// What the end of a line leaves open for the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Open {
    #[default]
    Nothing,
    Comment,
    Quote(&'static str),
    Tag,
}

/// Reads lines one after the other.
pub struct Highlighter {
    language: &'static Language,
    open: Open,
}

pub type Parts = Vec<(Range<usize>, Part)>;

fn is_word_letter(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Returns the end of a text in quotes, or nothing if it goes on in the next line.
fn quote_end(line: &str, from: usize, mark: &str) -> Option<usize> {
    let mut at = from;
    while let Some(letter) = line[at..].chars().next() {
        if line[at..].starts_with(mark) {
            return Some(at + mark.len());
        }
        at += letter.len_utf8();
        if letter == '\\' {
            at += line[at..].chars().next().map_or(0, char::len_utf8);
        }
    }
    None
}

fn ranges_where(parts: &Parts, is_wanted: impl Fn(Part) -> bool) -> Vec<Range<usize>> {
    let wanted = parts.iter().filter(|(_, part)| is_wanted(*part));
    wanted.map(|(range, _)| range.clone()).collect()
}

impl Highlighter {
    pub fn new(language: &'static Language) -> Self {
        Self {
            language,
            open: Open::Nothing,
        }
    }

    /// Returns the parts of the next line that get a color.
    pub fn next_line(&mut self, line: &str) -> Parts {
        let mut parts = Parts::new();
        let start = self.finish_open(line, &mut parts);
        if start == 0 && self.whole_line(line, &mut parts) {
            return parts;
        }
        let mut at = start;
        while let Some(letter) = line[at..].chars().next() {
            at = self.next_part(line, at, letter, &mut parts);
        }
        parts
    }

    /// Returns the parts of a line that are written for people, which excludes names and signs of the language.
    pub fn prose(&self, line: &str, parts: &Parts) -> Vec<Range<usize>> {
        let is_foreign: fn(Part) -> bool = match self.language.form {
            Form::Code => {
                let is_text = |part: Part| matches!(part, Part::Comment | Part::Text);
                return ranges_where(parts, is_text);
            }
            Form::Keys => return ranges_where(parts, |part| part == Part::Comment),
            Form::Changes => return Vec::new(),
            Form::Markup => |part| part != Part::Comment,
            Form::Markdown => |part| part == Part::Text,
        };
        let mut prose = Vec::new();
        let mut at = 0;
        for foreign in ranges_where(parts, is_foreign) {
            prose.push(at..foreign.start);
            at = foreign.end;
        }
        prose.push(at..line.len());
        prose.retain(|part| !part.is_empty());
        prose
    }

    /// Ends a comment or text of the line before and returns where the rest starts.
    fn finish_open(&mut self, line: &str, parts: &mut Parts) -> usize {
        let (end, part) = match (self.open, self.language.block_comment) {
            (Open::Comment, Some((_, mark))) => (line.find(mark).map(|at| at + mark.len()), Part::Comment),
            (Open::Quote(mark), _) => (quote_end(line, 0, mark), Part::Text),
            (Open::Nothing | Open::Comment | Open::Tag, _) => return 0,
        };
        if end.is_some() {
            self.open = Open::Nothing;
        }
        let end = end.unwrap_or(line.len());
        parts.push((0..end, part));
        end
    }

    /// Colors lines whose first sign decides about all of them.
    fn whole_line(&self, line: &str, parts: &mut Parts) -> bool {
        let part = match (self.language.form, line.chars().next()) {
            (Form::Changes, Some('+')) => Part::Added,
            (Form::Changes, Some('-')) => Part::Removed,
            (Form::Changes, Some('@')) | (Form::Markdown, Some('#')) => Part::Keyword,
            (Form::Changes, _) => return true,
            (Form::Markdown, Some('>')) => Part::Comment,
            (Form::Keys, Some('[')) if line.trim_end().ends_with(']') => Part::Type,
            _ => return false,
        };
        parts.push((0..line.len(), part));
        true
    }

    /// Reads one part and returns where the next one starts.
    fn next_part(&mut self, line: &str, at: usize, letter: char, parts: &mut Parts) -> usize {
        let language = self.language;
        let rest = &line[at..];
        let follows_space = line[..at].chars().next_back().is_none_or(char::is_whitespace);
        // In shells and settings, a comment sign inside a word means nothing.
        let is_line_comment = |mark: &&&str| rest.starts_with(**mark) && (mark.starts_with('/') || follows_space);
        if let Some((start, end)) = language.block_comment.filter(|(start, _)| rest.starts_with(start)) {
            let found = rest[start.len()..].find(end);
            if found.is_none() {
                self.open = Open::Comment;
            }
            let length = found.map_or(rest.len(), |found| start.len() + found + end.len());
            parts.push((at..at + length, Part::Comment));
            return at + length;
        }
        let is_directive = language.is_keyword(
            rest.split(|letter: char| !is_word_letter(letter) && letter != '#')
                .next()
                .unwrap_or(""),
        );
        if language.line_comments.iter().any(|mark| is_line_comment(&mark)) && !is_directive {
            parts.push((at..line.len(), Part::Comment));
            return line.len();
        }
        let may_quote = language.form != Form::Markup || self.open == Open::Tag;
        if let Some(quote) = language
            .quotes
            .iter()
            .find(|quote| may_quote && rest.starts_with(quote.mark))
        {
            return self.quoted(line, at, *quote, parts);
        }
        match (language.form, letter) {
            (Form::Markup, '<') => {
                self.open = Open::Tag;
                let name = rest.find(|letter: char| letter.is_whitespace() || letter == '>');
                let end = at + name.unwrap_or(rest.len());
                parts.push((at..end, Part::Keyword));
                return end;
            }
            (Form::Markup, '>') if self.open == Open::Tag => {
                self.open = Open::Nothing;
                parts.push((at..at + 1, Part::Keyword));
                return at + 1;
            }
            (Form::Markup, _) if self.open != Open::Tag => return at + letter.len_utf8(),
            (Form::Markdown, _) => return at + letter.len_utf8(),
            _ => {}
        }
        if is_word_letter(letter) || "#@!".contains(letter) {
            self.word(line, at, letter, parts)
        } else {
            at + letter.len_utf8()
        }
    }

    fn quoted(&mut self, line: &str, at: usize, quote: Quote, parts: &mut Parts) -> usize {
        let start = at + quote.mark.len();
        let end = match quote_end(line, start, quote.mark) {
            Some(end) => end,
            None if quote.spans_lines => {
                self.open = Open::Quote(quote.mark);
                line.len()
            }
            // A single sign, such as the one in "don't", is no text.
            None => return start,
        };
        let is_key = self.language.form == Form::Keys && line[end..].trim_start().starts_with(':');
        parts.push((at..end, if is_key { Part::Name } else { Part::Text }));
        end
    }

    fn word(&self, line: &str, at: usize, first: char, parts: &mut Parts) -> usize {
        let joins = |letter: char| {
            is_word_letter(letter)
                || (letter == '-' && matches!(self.language.form, Form::Keys | Form::Markup))
                || (letter == '.' && first.is_ascii_digit())
        };
        let inside = &line[at + first.len_utf8()..];
        let end = at + first.len_utf8() + inside.find(|letter| !joins(letter)).unwrap_or(inside.len());
        // The range 1..5 is two numbers and not one.
        let end = line[at..end].find("..").map_or(end, |dots| at + dots);
        let word = &line[at..end];
        let after = line[end..].trim_start();
        let is_first = line[..at]
            .trim_matches(|letter: char| letter.is_whitespace() || letter == '-')
            .is_empty();
        let is_key = match self.language.form {
            Form::Keys => is_first && after.starts_with([':', '=', '.']),
            Form::Markup => true,
            _ => false,
        };
        let is_called = self.language.form == Form::Code && after.starts_with(['(', '!']) && !after.starts_with("!=");
        let part = if first.is_ascii_digit() {
            Some(Part::Number)
        } else if is_key {
            Some(Part::Name)
        } else if self.language.is_keyword(word) {
            Some(Part::Keyword)
        } else if is_called {
            Some(Part::Name)
        } else {
            let is_type = self.language.form == Form::Code && first.is_uppercase();
            is_type.then_some(Part::Type)
        };
        parts.extend(part.map(|part| (at..end, part)));
        end
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Reads lines and returns the colored words of the last one.
    fn parts<'a>(file: &str, lines: &[&'a str]) -> Vec<(&'a str, Part)> {
        let language = Language::of_file(Some(Path::new(file)), "").expect("the language is known");
        let mut highlighter = Highlighter::new(language);
        let mut last = Vec::new();
        for line in lines {
            let found = highlighter.next_line(line);
            last = found.into_iter().map(|(range, part)| (&line[range], part)).collect();
        }
        last
    }

    #[test]
    fn code_has_keywords_names_texts_and_comments() {
        let line = r#"let place = Point::new(1.5, "a \" b"); // done"#;
        let expected = [
            ("let", Part::Keyword),
            ("Point", Part::Type),
            ("new", Part::Name),
            ("1.5", Part::Number),
            (r#""a \" b""#, Part::Text),
            ("// done", Part::Comment),
        ];
        assert_eq!(parts("a.rs", &[line]), expected);
        assert_eq!(parts("a.rs", &["0..10"]), [("0", Part::Number), ("10", Part::Number)]);
        assert_eq!(parts("a.c", &["#include <x>"])[0], ("#include", Part::Keyword));
    }

    #[test]
    fn comments_and_texts_go_on_in_the_next_line() {
        assert_eq!(
            parts("a.c", &["/* one", "two */ if"]),
            [("two */", Part::Comment), ("if", Part::Keyword)]
        );
        assert_eq!(
            parts("a.py", &["x = '''a", "b''' + 1"]),
            [("b'''", Part::Text), ("1", Part::Number)]
        );
        assert_eq!(parts("a.py", &["it = 'open", "None"]), [("None", Part::Keyword)]);
        assert_eq!(
            parts("a.md", &["```", "code", "```", "# Title"]),
            [("# Title", Part::Keyword)]
        );
    }

    #[test]
    fn keys_tags_and_changes_have_their_own_rules() {
        assert_eq!(parts("a.toml", &["opt-level = 3 # fast"])[0], ("opt-level", Part::Name));
        assert_eq!(
            parts("a.json", &[r#"  "key": "value","#]),
            [("\"key\"", Part::Name), ("\"value\"", Part::Text)]
        );
        let tag = [
            ("<a", Part::Keyword),
            ("href", Part::Name),
            ("\"x\"", Part::Text),
            (">", Part::Keyword),
        ];
        assert_eq!(parts("a.html", &[r#"<a href="x">it's 5"#]), tag);
        assert_eq!(parts("a.diff", &["-old"]), [("-old", Part::Removed)]);
        assert_eq!(parts("a.sh", &["echo a#b"]), [("echo", Part::Keyword)]);
    }

    #[test]
    fn every_line_is_read_to_its_end() {
        for file in ["a.rs", "a.html", "a.md", "a.yaml", "a.css", "a.lua"] {
            for line in ["", "ü\\", "\"ü", "<ü é=", "'", "--[[", "#", "`", "1.", "日本語 = 5"] {
                parts(file, &[line, line]);
            }
        }
    }
}
