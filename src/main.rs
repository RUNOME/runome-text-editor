//! The text editor of the RUNOME desktop.

mod app;
mod choices;
mod document;
mod highlight;
mod page;
mod recent_list;
mod search;

use std::{
    convert::Infallible,
    env,
    path::{self, PathBuf},
    process::ExitCode,
};

use rtk::{
    Size,
    window::{WindowOptions, run},
};
use tracing::error;
use tracing_subscriber::EnvFilter;

use crate::app::Editor;

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_env("RUNOME_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    // Whole paths let the editor notice that a file is open already.
    let files: Vec<PathBuf> = env::args_os()
        .skip(1)
        .map(|file| path::absolute(&file).unwrap_or_else(|_| PathBuf::from(file)))
        .collect();
    let options = WindowOptions {
        app_id: "org.runome.TextEditor",
        size: Size::new(700.0, 520.0),
        min_size: Size::new(360.0, 240.0),
    };
    match run(options, |waker| Ok::<_, Infallible>(Editor::new(waker, files))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "The text editor could not open");
            ExitCode::FAILURE
        }
    }
}
