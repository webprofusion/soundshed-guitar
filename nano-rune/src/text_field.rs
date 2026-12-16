//! Rune's text field model, kept on the heap.
//!
//! `AppState` is moved by value while Rune starts, several copies deep, on a main thread whose
//! stack is 1 MB on iOS. A `rune::TextEdit` is 448 bytes and the state has over eighty, so held
//! inline they overflow that stack before the first frame.

use std::ops::{Deref, DerefMut};

/// A `rune::TextEdit` that takes one pointer's room in the struct holding it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextEdit(Box<rune::TextEdit>);

impl TextEdit {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Box::new(rune::TextEdit::new(text)))
    }
}

impl Deref for TextEdit {
    type Target = rune::TextEdit;

    fn deref(&self) -> &rune::TextEdit {
        &self.0
    }
}

impl DerefMut for TextEdit {
    fn deref_mut(&mut self) -> &mut rune::TextEdit {
        &mut self.0
    }
}
