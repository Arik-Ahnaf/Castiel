//! Undo and redo, by keeping earlier versions of the document.

use super::{Document, LayerId};

/// How many changes can be undone. Versions share their images, so they are small, but images
/// that were deleted stay in memory as long as a version still has them.
const MAX_STEPS: usize = 100;

#[derive(Default)]
pub struct History {
    /// The document after the last recorded change.
    current: Version,
    /// The latest one is last.
    undo: Vec<Version>,
    /// The next one is last.
    redo: Vec<Version>,
}

#[derive(Clone, Default)]
pub struct Version {
    /// `None` when there are no layers.
    pub document: Option<Document>,
    pub selected: Option<LayerId>,
}

impl History {
    /// Starts with a document that can't be undone.
    pub fn new(document: Option<Document>, selected: Option<LayerId>) -> Self {
        Self {
            current: Version { document, selected },
            ..Default::default()
        }
    }

    /// Whether the document is the same as after the last recorded change.
    pub fn is_current(&self, document: Option<&Document>) -> bool {
        self.current.document.as_ref() == document
    }

    /// Records everything that changed since the last time as one step.
    pub fn record(&mut self, document: Option<&Document>, selected: Option<LayerId>) {
        if !self.is_current(document) {
            let changed = Version {
                document: document.cloned(),
                selected,
            };
            self.undo
                .push(std::mem::replace(&mut self.current, changed));
            self.redo.clear();
            if self.undo.len() > MAX_STEPS {
                self.undo.remove(0);
            }
        }
        self.current.selected = selected;
    }

    /// Takes over a change that the user didn't make, without a step for it.
    pub fn absorb(&mut self, document: Option<&Document>) {
        if !self.is_current(document) {
            self.current.document = document.cloned();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The version to go back to, if there is one.
    pub fn undo(&mut self) -> Option<Version> {
        let version = self.undo.pop()?;
        self.redo
            .push(std::mem::replace(&mut self.current, version));
        Some(self.current.clone())
    }

    /// The version that was undone last, if nothing changed since.
    pub fn redo(&mut self) -> Option<Version> {
        let version = self.redo.pop()?;
        self.undo
            .push(std::mem::replace(&mut self.current, version));
        Some(self.current.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::LayerAction;

    #[test]
    fn only_the_latest_changes_are_kept() {
        let mut document = Document::demo();
        let mut history = History::new(Some(document.clone()), None);
        for _ in 0..MAX_STEPS + 5 {
            document.apply(1, LayerAction::ToggleLock);
            history.record(Some(&document), None);
            // Nothing changed, so this adds no step.
            history.record(Some(&document), None);
        }
        let steps = std::iter::from_fn(|| history.undo()).count();
        assert_eq!(steps, MAX_STEPS);
    }

    #[test]
    fn a_new_change_replaces_what_was_undone() {
        let mut document = Document::demo();
        let mut history = History::new(Some(document.clone()), Some(1));
        document.apply(1, LayerAction::ToggleLock);
        history.record(Some(&document), Some(1));

        let undone = history.undo().unwrap();
        assert_eq!(undone.document, Some(Document::demo()));
        assert!(history.undo().is_none());
        assert_eq!(history.redo().unwrap().document, Some(document));

        history.undo();
        history.record(None, None);
        assert!(history.redo().is_none());
        assert!(history.undo().unwrap().document.is_some());
    }
}
