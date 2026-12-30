// SPDX-License-Identifier: GPL-3.0-only
//! The active member of each tool slot: the member whose icon the slot's grid button shows and
//! whose command or tool a click on the button runs or starts.

use std::collections::BTreeMap;

use seamwright_cmd::Action;

use crate::{Icon, UiRegistry};

#[cfg(test)]
mod tests;

/// The active member of every slot that has had a member run or started. The choice lives for one run of
/// the program.
#[derive(Debug, Default)]
pub(crate) struct SlotState {
    /// The active member of each slot, keyed by the slot's first member.
    active: BTreeMap<Action, Action>,
}

impl SlotState {
    /// The active entry of `members`, the slot that starts with `first`: the member that ran
    /// or started last, or the first member while none of the others has.
    pub(crate) fn active<'a>(
        &self,
        first: &Action,
        members: &'a [(Action, Icon)],
    ) -> &'a (Action, Icon) {
        self.active
            .get(first)
            .and_then(|active| members.iter().find(|(member, _)| member == active))
            .unwrap_or(&members[0])
    }

    /// Notes that the command `action` ran or the tool `action` started: when it is a member of
    /// a slot, it becomes that slot's active member. An action outside every slot changes nothing.
    pub(crate) fn ran(&mut self, action: &Action, registry: &UiRegistry) {
        if let Some(first) = registry.slot_of(action) {
            self.active.insert(first.clone(), action.clone());
        }
    }
}
