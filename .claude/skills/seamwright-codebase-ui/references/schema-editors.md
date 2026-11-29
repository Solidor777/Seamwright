# Schema editors and the property panel

Detail for `editors` and `properties` in `seamwright-ui`.

- **Seam.** `param_field` draws one editor per `ParamType` and returns a `ParamChange` only on a real change; the panel turns it into `seamwright.set_param` through `PanelContext::run_command`, so every edit is undoable and the steps of one drag share a `GestureId`. `generic_panel` draws a `PanelItem::Properties` item with the same `object_fields`. `show_field` is the crate-private form that also returns the response.
- **Number bounds.** A drag field converts its value back from the display unit and clamps it to the schema bounds, because the round trip through inches or degrees can land one step above a bound, which `set_param` rejects.
- **Gestures.** `track_gesture` returns the stored `GestureId` only while the field is being dragged (and on the frame the drag stops), so a typed commit carries none.
- **Accessible names.** `Response::labelled_by` clears the explicit accessible name, so `object_fields` sets the name again after it. A read-only row drawn by `param_field` is named by `read_only`; its label node keeps the shown text as its value.
- **Reset menu.** `Response::context_menu` opens its popup under the id a combo box uses for its own popup, so the reset menu is `Popup::context_menu(..).id(..)` with an id of its own.
- **Temporary memory.** `Ui::data_mut(..).remove_temp` needs `Default`; a `GestureId` is removed with `remove`.
- **Focus request.** `object_fields` consumes the pane's focus request, so a command button after a properties item in a generic panel does not take it.
- **Mixed numbers.** `FieldValue::Mixed(Value)` holds the first selected object's value, and `FieldValue::MixedPoint` holds that object's point in `first`. A mixed number, int or point coordinate shows the dash but starts a drag or typed edit from that value, clamped to the bounds, so a drag never jumps to zero.
- **Drag fixture.** `Shell::drag_by` moves by `dx` and `dy`; a drag field changes by `dx - dy`, so equal values start a real drag that leaves the value alone.
- **Fractions.** A number field reads decimal text only (`parse_display`). A length that has to accept a fraction is a `Text` parameter whose command parses the text and takes the display unit from the view, as `canvas.set_snap_step` does (`references/canvas.md` of the pattern skill, Snapping); the shared number editor is unchanged.
