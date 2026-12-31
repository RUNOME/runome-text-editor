//! Keeps the open documents for the next start and brings back those of the last time.

use std::{path::PathBuf, time::Duration};

use rlibadwaita::widgets::{Banner, BannerEvent, ButtonKind, Style};
use rtk::{Rect, window::Ui};
use tracing::warn;

use super::{Editor, actions::Action, questions::Asking};
use crate::{
    document::{Document, News},
    page,
    session::{Draft, Kept, Session},
};

/// How often texts that are not saved are written at most.
const KEEPING_PAUSE: Duration = Duration::from_secs(2);

fn kept(document: &Document) -> Kept {
    let (line, index) = document.area.caret();
    Kept {
        number: document.number,
        // Other names cannot be written down, and their texts come back as drafts.
        path: document
            .path()
            .filter(|path| path.to_str().is_some())
            .map(PathBuf::from),
        has_draft: document.area.is_changed(),
        line,
        index,
    }
}

/// Returns what of a session counts as a change worth writing.
fn outline(session: &Session) -> impl Iterator<Item = (u64, &Option<PathBuf>, bool)> {
    let documents = session.documents.iter();
    documents.map(|kept| (kept.number, &kept.path, kept.has_draft))
}

impl Editor {
    /// Opens what the window had open the last time.
    pub(super) fn restore(&mut self, ui: &mut Ui) {
        if self.to_restore.documents.is_empty() {
            return;
        }
        let session = std::mem::take(&mut self.to_restore);
        let style = page::text_style(&self.look().0, self.font_size());
        for kept in &session.documents {
            let draft = kept.has_draft.then(|| match &self.shelf {
                Some(shelf) => shelf.draft(kept.number),
                None => Err(std::io::ErrorKind::NotFound.into()),
            });
            let draft = draft.and_then(|draft| {
                draft
                    .inspect_err(|error| warn!(%error, "A text of the last time is gone"))
                    .ok()
            });
            let is_gone = kept.path.as_ref().is_none_or(|path| !path.exists());
            if draft.is_none() && is_gone {
                continue;
            }
            match Document::restore(ui.text, style, kept, draft) {
                Ok(document) => self.documents.push(document),
                Err(problem) => warn!(problem, "A document of the last time does not come back"),
            }
            self.count = self.count.max(kept.number);
        }
        self.selected = session.selected.min(self.documents.len().saturating_sub(1));
    }

    fn session(&self) -> Session {
        let is_used = |document: &&Document| !document.is_untouched();
        Session {
            selected: self.selected,
            documents: self.documents.iter().filter(is_used).map(kept).collect(),
        }
    }

    /// Returns whether something changed that the next start has to know.
    fn has_new_state(&self, session: &Session) -> bool {
        let Some(shelf) = &self.shelf else {
            return false;
        };
        let is_other = self
            .kept
            .as_ref()
            .is_none_or(|kept| !outline(kept).eq(outline(session)));
        let mut documents = self.documents.iter();
        is_other
            || documents.any(|document| {
                document.area.is_changed()
                    && !document.is_untouched()
                    && shelf.is_outdated(document.number, document.area.revision())
            })
    }

    /// Writes the open documents down from time to time, so that nothing is lost when the computer stops.
    pub(super) fn keep_session(&mut self, ui: &mut Ui) {
        let session = self.session();
        if !self.has_new_state(&session) {
            return;
        }
        let now = ui.input.now;
        let is_too_soon = |last: &std::time::Instant| now.saturating_duration_since(*last) < KEEPING_PAUSE;
        if self.kept_at.as_ref().is_some_and(is_too_soon) {
            ui.redraw_after(KEEPING_PAUSE);
            return;
        }
        self.kept_at = Some(now);
        self.write_session(session);
    }

    fn write_session(&mut self, session: Session) {
        let Some(shelf) = &mut self.shelf else {
            return;
        };
        let is_wanted = |document: &&Document| {
            let mut documents = session.documents.iter();
            let is_new = shelf.is_outdated(document.number, document.area.revision());
            is_new && documents.any(|kept| kept.has_draft && kept.number == document.number)
        };
        let drafts = self.documents.iter().filter(is_wanted).map(|document| Draft {
            number: document.number,
            revision: document.area.revision(),
            text: document.area.text(),
        });
        let drafts = drafts.collect();
        if let Err(error) = shelf.keep(&session, drafts) {
            warn!(%error, "The open documents are not kept for the next start");
        }
        self.kept = Some(session);
    }

    /// Leaves the files for the next start, unless another window is still open or the user wants none back.
    pub(super) fn finish_session(&mut self, is_window: bool) {
        let mut session = self.session();
        let Some(shelf) = &self.shelf else {
            return;
        };
        if !is_window || !self.choices.restores_session || shelf.has_others() {
            if let Err(error) = shelf.clear() {
                warn!(%error, "The closed documents come back at the next start");
            }
            return;
        }
        session.documents.retain(|kept| kept.path.is_some());
        for kept in &mut session.documents {
            kept.has_draft = false;
        }
        self.write_session(session);
    }

    /// Tells what happened to the document while it was not used, and returns the rest of the area.
    pub(super) fn show_news(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Rect {
        const NORMAL: ButtonKind = ButtonKind::Normal;
        let document = &mut self.documents[self.selected];
        let has_file = document.path().is_some();
        let is_changed = document.area.is_changed();
        let Some(news) = document.news() else {
            return area;
        };
        let (title, text, buttons): (_, _, &[(&str, ButtonKind, Action)]) = match news {
            News::Restored if has_file => (
                "Document Restored",
                "Changes that were not saved are back.",
                &[("Discard…", NORMAL, Action::Revert), ("Save", NORMAL, Action::Save)],
            ),
            News::Restored => (
                "Document Restored",
                "A document that was not saved is back.",
                &[("Save As…", NORMAL, Action::SaveAs)],
            ),
            News::Changed if is_changed => (
                "File Has Changed on Disk",
                "Another program changed the file.",
                &[("Discard Changes and Reload", ButtonKind::Destructive, Action::Reload)],
            ),
            News::Changed => (
                "File Has Changed on Disk",
                "Another program changed the file.",
                &[("Reload", NORMAL, Action::Reload)],
            ),
            News::Gone => (
                "File Is Gone",
                "Another program moved or deleted the file.",
                &[("Save Again", NORMAL, Action::Save)],
            ),
        };
        let labels: Vec<(&str, ButtonKind)> = buttons.iter().map(|(label, kind, _)| (*label, *kind)).collect();
        let banner = Banner {
            title,
            text,
            buttons: &labels,
        };
        let (rest, event) = banner.show(ui, style, area);
        match event {
            Some(BannerEvent::Used(index)) => self.act(buttons[index].2, ui),
            Some(BannerEvent::Closed) => {
                document.dismiss_news();
                ui.refresh();
            }
            None => {}
        }
        rest
    }

    /// Opens files that later starts of the editor bring, once no question is open.
    pub(super) fn take_files(&mut self, ui: &mut Ui) {
        use rlibadwaita::single_window::Wish;
        use rtk::uri::path_from_uri;
        for wish in self
            .receiver
            .as_mut()
            .map(|receiver| receiver.follow(ui))
            .unwrap_or_default()
        {
            if let Wish::Open(addresses) = wish {
                self.to_open
                    .extend(addresses.iter().filter_map(|address| path_from_uri(address)));
            }
        }
        let is_busy = self.asking.is_some() || self.picking.is_some() || self.closing.is_some();
        if is_busy {
            return;
        }
        let mut problems = Vec::new();
        for path in std::mem::take(&mut self.to_open) {
            self.open(ui, &path);
            if let Some(Asking::Problem(problem)) = self.asking.take() {
                problems.push(problem);
            }
        }
        if !problems.is_empty() {
            self.asking = Some(Asking::Problem(problems.join("\n")));
        }
    }
}
