//! The text editor of the RUNOME desktop.

mod app;
mod choices;
mod document;
mod highlight;
mod overview_map;
mod page;
mod recent_list;
mod schemes;
mod search;
mod session;
mod spelling;
mod start;
mod storage;

use std::{convert::Infallible, env, process::ExitCode};

use rlibadwaita::single_window::SingleWindow;
use rtk::{
    Size,
    window::{Waker, WindowOptions, run},
};
use tracing::error;
use tracing_subscriber::EnvFilter;

use crate::{
    app::Editor,
    start::{BUS_NAME, Start},
};

const HELP: &str = "runome-text-editor, the text editor of the RUNOME desktop

Usage: runome-text-editor [--new-window] [FILE]...

  --new-window  Open the files in a window of their own
  --help        Show this text";

fn main() -> ExitCode {
    if env::args().nth(1).is_some_and(|first| first == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let filter = EnvFilter::try_from_env("RUNOME_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let Some(mut start) = Start::from_arguments() else {
        return ExitCode::SUCCESS;
    };
    let options = WindowOptions {
        app_id: "org.runome.TextEditor",
        size: Size::new(700.0, 520.0),
        min_size: Size::new(360.0, 240.0),
    };
    let editor = |waker: Waker| {
        start.receiver = Some(SingleWindow::start(BUS_NAME, waker.clone()));
        Ok::<_, Infallible>(Editor::new(waker, start))
    };
    match run(options, editor) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "The text editor could not open");
            ExitCode::FAILURE
        }
    }
}
