//! What the user chose for all documents, which stays for the next start.

use std::{fs, io, ops::RangeInclusive, path::PathBuf};

use rtk::file_apps::config_home;
use serde::{Deserialize, Serialize};
use tracing::warn;

const FILE_NAME: &str = "text-editor.toml";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Choices {
    pub wraps: bool,
    pub has_line_numbers: bool,
    pub has_syntax_colors: bool,
    /// Whether the line with the caret has another background.
    pub marks_line: bool,
    /// The name of the font, or nothing for the usual one.
    pub font: String,
    pub font_size: u8,
}

/// The sizes the user can choose from.
pub const FONT_SIZES: RangeInclusive<u8> = 6..=48;

impl Default for Choices {
    fn default() -> Self {
        Self {
            wraps: true,
            has_line_numbers: false,
            has_syntax_colors: true,
            marks_line: false,
            font: String::new(),
            font_size: 14,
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
        choices.font_size = choices.font_size.clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        choices
    }

    fn write(&self) -> io::Result<()> {
        let file = file()?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let new_file = file.with_extension("toml.new");
        fs::write(&new_file, toml::to_string(self).map_err(io::Error::other)?)?;
        fs::rename(new_file, file)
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
            wraps: false,
            has_line_numbers: true,
            has_syntax_colors: false,
            marks_line: true,
            font: "Hack".to_owned(),
            font_size: 20,
        };
        let text = toml::to_string(&chosen).expect("the choices have a form");
        assert_eq!(toml::from_str::<Choices>(&text), Ok(chosen));
        assert_eq!(toml::from_str::<Choices>(""), Ok(Choices::default()));
    }
}
