//! Files that the editor keeps for itself.

use std::{fs, io, path::Path};

/// Swaps in a whole new file, so a crash leaves the old one or the new one.
pub fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut new_name = path.as_os_str().to_owned();
    new_name.push(".new");
    fs::write(&new_name, text)?;
    fs::rename(&new_name, path)
}
