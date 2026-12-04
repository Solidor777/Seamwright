// SPDX-License-Identifier: GPL-3.0-only
//! Delete rules: how a kind of object removes itself, with what depends on it.
//!
//! The shared delete command groups the selection by rule and runs every rule inside one edit,
//! so a selection that mixes kinds of different mods is removed as one undo step.

use std::fmt;
use std::sync::Arc;

use seamwright_doc::{KindId, ObjectId, ParamValues, Transaction};

use crate::{CommandError, PromptLayout, Session};

/// Removes the given objects, and what depends on them, inside the edit `transaction` is part of.
/// The parameters are those of the delete command run.
pub type DeleteFn = Arc<
    dyn Fn(&mut Transaction<'_>, &[ObjectId], &ParamValues) -> Result<(), CommandError>
        + Send
        + Sync,
>;

/// Decides from the session which prompt fields a delete of the given objects needs, or `None`
/// when it needs none.
pub type DeletePromptFn = fn(&Session, &[ObjectId]) -> Option<PromptLayout>;

/// How the objects of some kinds are deleted.
///
/// One rule may serve several kinds. A rule serves all the kinds whose objects its removal has to
/// handle together: the pattern rule serves all five pattern kinds, because the pattern delete
/// removes them in a fixed cross-kind order (pieces, guides, contours, segments, points) with
/// clean-up shared between the groups.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::DeleteRule;
/// use seamwright_doc::KindId;
///
/// let kind = KindId::parse("notes.note").unwrap();
/// let rule = DeleteRule::new(vec![kind.clone()], |tx, objects, _params| {
///     for &object in objects {
///         tx.remove(object)?;
///     }
///     Ok(())
/// });
/// assert_eq!(rule.kinds, [kind]);
/// assert!(rule.prompt.is_none());
/// ```
#[derive(Clone)]
pub struct DeleteRule {
    /// The kinds whose objects this rule removes.
    pub kinds: Vec<KindId>,
    /// Removes the given objects of those kinds, with their dependents.
    pub delete: DeleteFn,
    /// The prompt fields this rule needs for the given objects.
    pub prompt: Option<DeletePromptFn>,
}

impl DeleteRule {
    /// A rule that removes the objects of `kinds` with `delete` and asks for no prompt field.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::DeleteRule;
    /// use seamwright_doc::KindId;
    ///
    /// let kind = KindId::parse("notes.note").unwrap();
    /// let rule = DeleteRule::new(vec![kind], |_tx, _objects, _params| Ok(()));
    /// assert_eq!(rule.kinds.len(), 1);
    /// ```
    pub fn new(
        kinds: Vec<KindId>,
        delete: impl Fn(&mut Transaction<'_>, &[ObjectId], &ParamValues) -> Result<(), CommandError>
        + Send
        + Sync
        + 'static,
    ) -> DeleteRule {
        DeleteRule {
            kinds,
            delete: Arc::new(delete),
            prompt: None,
        }
    }

    /// Sets the function that decides which prompt fields this rule needs.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{DeleteRule, PromptField, PromptLayout};
    /// use seamwright_doc::KindId;
    ///
    /// let kind = KindId::parse("notes.note").unwrap();
    /// let rule = DeleteRule::new(vec![kind], |_tx, _objects, _params| Ok(()))
    ///     .with_prompt(|_session, _objects| Some(PromptLayout::new(vec![PromptField::new("mode")])));
    /// assert!(rule.prompt.is_some());
    /// ```
    pub fn with_prompt(mut self, prompt: DeletePromptFn) -> DeleteRule {
        self.prompt = Some(prompt);
        self
    }
}

impl fmt::Debug for DeleteRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeleteRule")
            .field("kinds", &self.kinds)
            .field("prompt", &self.prompt.is_some())
            .finish_non_exhaustive()
    }
}
