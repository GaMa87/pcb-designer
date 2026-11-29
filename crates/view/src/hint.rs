//! The usage hint of the editor in focus, shown in the status bar: what clicks and keys
//! do with the current tool, or why the copper at the pointer can't go there.

use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub text: Cow<'static, str>,
    /// A warning (a rule the pointer's copper breaks), not just usage.
    pub warn: bool,
}

impl Hint {
    pub fn new(text: impl Into<Cow<'static, str>>) -> Self {
        Hint { text: text.into(), warn: false }
    }

    pub fn warn(text: impl Into<Cow<'static, str>>) -> Self {
        Hint { text: text.into(), warn: true }
    }
}

/// Over `n` (more than one) objects lying on each other, with the Select tool.
pub fn stacked(n: usize) -> Hint {
    Hint::new(format!("{n} objects here · click again for the next · hold for a list"))
}
