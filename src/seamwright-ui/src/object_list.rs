// SPDX-License-Identifier: GPL-3.0-only
//! The object list panel view: the active document's pieces, primitives and seams, each under a
//! heading, sharing the one selection with the pattern canvas and the 3D view.

use egui::Ui;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::PatternKinds;
use seamwright_doc::scene::SceneKinds;
use seamwright_doc::sewing::SewingKinds;
use seamwright_doc::{Catalog, Document, KindId, ObjectId, ParamName, Value};

use crate::panel_context::{follow_focus, scrolled_rows};
use crate::{PanelContext, PanelView, Strings, Text};

#[cfg(test)]
mod tests;

/// One row of the list: the object and the text that names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListRow {
    /// The object the row stands for.
    pub(crate) id: ObjectId,
    /// The row's text: the piece's name, or the kind's label and the 1-based number.
    pub(crate) text: String,
}

/// The rows of the object list, by heading.
pub(crate) struct ListRows {
    /// The rows of the pieces.
    pub(crate) pieces: Vec<ListRow>,
    /// The rows of the primitives.
    pub(crate) primitives: Vec<ListRow>,
    /// The rows of the seams.
    pub(crate) seams: Vec<ListRow>,
}

/// The rows of the pieces, primitives and seams of `document`, each list in object id order. A
/// piece row shows its name when it is not empty; any other row shows the kind's label and the
/// object's 1-based position among the objects of that kind.
pub(crate) fn list_rows(document: &Document, strings: &Strings, catalog: &Catalog) -> ListRows {
    let piece_kind = PatternKinds::new().piece;
    let primitive_kinds = SceneKinds::new();
    let seam_kind = SewingKinds::new().seam;
    let name = ParamName::new("name").expect("the piece name parameter is a valid name");
    let mut seen: Vec<(KindId, usize)> = Vec::new();
    let mut rows = ListRows {
        pieces: Vec::new(),
        primitives: Vec::new(),
        seams: Vec::new(),
    };
    for object in document.objects() {
        let kind = object.kind();
        let is_piece = *kind == piece_kind;
        let is_seam = *kind == seam_kind;
        if !is_piece && !is_seam && !primitive_kinds.contains(kind) {
            continue;
        }
        let number = match seen.iter_mut().find(|(seen_kind, _)| seen_kind == kind) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                seen.push((kind.clone(), 1));
                1
            }
        };
        let given = match object.value(&name) {
            Some(Value::Text(text)) if is_piece && !text.is_empty() => Some(text.clone()),
            _ => None,
        };
        let text = given.unwrap_or_else(|| {
            let label = catalog
                .kind(kind)
                .map(|schema| strings.kind_label(schema))
                .unwrap_or_else(|| kind.to_string());
            strings.format(
                Text::ObjectsNumbered,
                &[("kind", label.as_str()), ("number", &number.to_string())],
            )
        });
        let row = ListRow {
            id: object.id(),
            text,
        };
        if is_piece {
            rows.pieces.push(row);
        } else if is_seam {
            rows.seams.push(row);
        } else {
            rows.primitives.push(row);
        }
    }
    rows
}

/// The name `row_names` gives the piece `id`, as the object list shows it.
pub(crate) fn name_in(row_names: &[ListRow], id: ObjectId) -> Option<&str> {
    row_names
        .iter()
        .find(|row| row.id == id)
        .map(|row| row.text.as_str())
}

/// The selection and the anchor after a click on `clicked`, given the displayed order `rows`.
///
/// A plain click selects the row alone and makes it the anchor. With `ctrl` the row is added or
/// removed and becomes the anchor. With `shift` and an anchor among the rows, every row from the
/// anchor to the clicked row, both included, replaces the selection and the anchor stays; with
/// no anchor it acts as a plain click.
pub(crate) fn after_list_click(
    rows: &[ObjectId],
    selection: &[ObjectId],
    anchor: Option<ObjectId>,
    clicked: ObjectId,
    ctrl: bool,
    shift: bool,
) -> (Vec<ObjectId>, Option<ObjectId>) {
    if ctrl {
        let mut next = selection.to_vec();
        match next.iter().position(|id| *id == clicked) {
            Some(at) => {
                next.remove(at);
            }
            None => next.push(clicked),
        }
        return (next, Some(clicked));
    }
    if shift {
        let position = |id: ObjectId| rows.iter().position(|row| *row == id);
        if let (Some(from), Some(to)) = (anchor.and_then(position), position(clicked)) {
            let (low, high) = (from.min(to), from.max(to));
            return (rows[low..=high].to_vec(), anchor);
        }
    }
    (vec![clicked], Some(clicked))
}

/// The view of the panel `scene.objects`.
pub(crate) struct ObjectListView {
    /// The row a Shift-click extends from.
    anchor: Option<ObjectId>,
}

impl ObjectListView {
    /// A view with no anchor.
    pub(crate) fn new() -> ObjectListView {
        ObjectListView { anchor: None }
    }
}

impl PanelView for ObjectListView {
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let Some(open) = cx.session().active_document() else {
            return;
        };
        let ListRows {
            pieces,
            primitives,
            seams,
        } = list_rows(
            open.editor().document(),
            cx.strings(),
            open.editor().catalog(),
        );
        let selection = open.selection().ids().to_vec();
        let headings = [
            cx.strings().text(Text::ObjectsPieces).to_owned(),
            cx.strings().text(Text::ObjectsPrimitives).to_owned(),
            cx.strings().text(Text::ObjectsSeams).to_owned(),
        ];
        let order: Vec<ObjectId> = pieces
            .iter()
            .chain(&primitives)
            .chain(&seams)
            .map(|row| row.id)
            .collect();
        let mut clicked = None;
        scrolled_rows(ui, |ui| {
            for (heading, rows) in headings.iter().zip([&pieces, &primitives, &seams]) {
                // The heading of the seams shows only while there is a seam.
                if rows.is_empty() && std::ptr::eq(rows, &seams) {
                    continue;
                }
                ui.strong(heading);
                for row in rows {
                    let selected = selection.contains(&row.id);
                    let response = ui.selectable_label(selected, &row.text);
                    follow_focus(&response);
                    if response.clicked() {
                        clicked = Some(row.id);
                    }
                }
            }
        });
        if let Some(id) = clicked {
            let (ctrl, shift) = ui.input(|input| (input.modifiers.command, input.modifiers.shift));
            let (next, anchor) = after_list_click(&order, &selection, self.anchor, id, ctrl, shift);
            self.anchor = anchor;
            cx.set_selection(Selection::from_ids(next));
        }
    }
}
