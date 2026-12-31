//! What the user chose for all documents, which stays for the next start.

use std::{fs, io, ops::RangeInclusive, path::PathBuf};

use rlibadwaita::widgets::LookChoice;
use rtk::{Indentation, file_apps::config_home};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::storage::replace_file;

const FILE_NAME: &str = "text-editor.toml";

/// The style of the window as it is written down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Look {
    #[default]
    Follow,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Choices {
    look: Look,
    /// The name of the colors for the text.
    pub scheme: String,
    pub wraps: bool,
    /// Whether a line shows how long lines should be at most.
    pub has_margin: bool,
    /// The letters before that line.
    pub margin_letters: u16,
    /// Whether a small picture of the text is beside it.
    pub has_map: bool,
    pub indents_new_lines: bool,
    pub uses_tabs: bool,
    pub tab_width: u16,
    pub indent_width: u16,
    pub checks_spelling: bool,
    /// The language of the dictionary, or nothing for the one of the user.
    pub dictionary: String,
    /// Whether the documents of the last time come back.
    pub restores_session: bool,
    pub has_line_numbers: bool,
    pub has_syntax_colors: bool,
    /// Whether the line with the caret has another background.
    pub marks_line: bool,
    /// The name of the font, or nothing for the usual one.
    pub font: String,
    pub font_size: u8,
    /// How high a row is, in tenths of the size of the letters.
    pub line_height_tenths: u16,
}

/// The sizes the user can choose from.
pub const FONT_SIZES: RangeInclusive<u8> = 6..=48;
pub const LINE_HEIGHTS_TENTHS: RangeInclusive<u16> = 10..=30;
pub const MARGINS: RangeInclusive<u16> = 1..=1000;
/// How many spaces a tab or a step may be as wide as.
pub const INDENT_WIDTHS: RangeInclusive<u16> = 1..=32;

impl Default for Choices {
    fn default() -> Self {
        let usual = Indentation::default();
        Self {
            look: Look::Follow,
            scheme: String::new(),
            has_margin: false,
            margin_letters: 80,
            has_map: false,
            indents_new_lines: usual.is_automatic,
            uses_tabs: usual.uses_tabs,
            tab_width: usual.tab_width,
            indent_width: usual.step,
            checks_spelling: true,
            dictionary: String::new(),
            restores_session: true,
            wraps: true,
            has_line_numbers: false,
            has_syntax_colors: true,
            marks_line: false,
            font: String::new(),
            font_size: 14,
            line_height_tenths: 13,
        }
    }
}

fn file() -> io::Result<PathBuf> {
    let folder = config_home().map(|home| home.join("runome"));
    folder
        .map(|folder| folder.join(FILE_NAME))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the user has no home folder"))
}

impl Choices {
    /// Reads the choices, which are the usual ones as long as the user made none.
    pub fn load() -> Self {
        let text = match file().and_then(fs::read_to_string) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                warn!(%error, "The choices of the text editor cannot be read");
                return Self::default();
            }
        };
        let mut choices: Self = toml::from_str(&text).unwrap_or_else(|error| {
            warn!(%error, "The choices of the text editor are not understood");
            Self::default()
        });
        let inside = |width: u16| width.clamp(*INDENT_WIDTHS.start(), *INDENT_WIDTHS.end());
        choices.font_size = choices.font_size.clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        let heights = LINE_HEIGHTS_TENTHS;
        choices.line_height_tenths = choices.line_height_tenths.clamp(*heights.start(), *heights.end());
        choices.margin_letters = choices.margin_letters.clamp(*MARGINS.start(), *MARGINS.end());
        choices.tab_width = inside(choices.tab_width);
        choices.indent_width = inside(choices.indent_width);
        choices
    }

    /// Returns how high a row is, as a multiple of the size of the letters.
    pub fn line_height(&self) -> f32 {
        const TENTHS: f32 = 10.0;
        f32::from(self.line_height_tenths) / TENTHS
    }

    pub fn look(&self) -> LookChoice {
        match self.look {
            Look::Follow => LookChoice::Follow,
            Look::Light => LookChoice::Light,
            Look::Dark => LookChoice::Dark,
        }
    }

    pub fn set_look(&mut self, look: LookChoice) {
        self.look = match look {
            LookChoice::Follow => Look::Follow,
            LookChoice::Light => Look::Light,
            LookChoice::Dark => Look::Dark,
        };
    }

    pub fn indentation(&self) -> Indentation {
        Indentation {
            uses_tabs: self.uses_tabs,
            tab_width: self.tab_width,
            step: self.indent_width,
            is_automatic: self.indents_new_lines,
        }
    }

    fn write(&self) -> io::Result<()> {
        replace_file(&file()?, &toml::to_string(self).map_err(io::Error::other)?)
    }

    pub fn save(&self) {
        if let Err(error) = self.write() {
            warn!(%error, "The choices of the text editor count only for this window");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_come_back_and_missing_ones_are_the_usual() {
        let chosen = Choices {
            look: Look::Light,
            scheme: "Harbor".to_owned(),
            uses_tabs: false,
            wraps: false,
            has_line_numbers: true,
            has_syntax_colors: false,
            marks_line: true,
            font: "Hack".to_owned(),
            font_size: 20,
            line_height_tenths: 17,
            ..Choices::default()
        };
        let text = toml::to_string(&chosen).expect("the choices have a form");
        assert_eq!(toml::from_str::<Choices>(&text), Ok(chosen));
        assert_eq!(toml::from_str::<Choices>(""), Ok(Choices::default()));
    }
}
