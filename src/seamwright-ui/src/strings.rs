// SPDX-License-Identifier: GPL-3.0-only
//! The string catalogue: every text the interface shows, by key, in the active language.
//!
//! A fixed interface string is a `Text` variant. The name of a registry item is looked up by a
//! key derived from its id. A lookup reads the active language's table, then the English table,
//! then falls back to the key or to the English label the mod registered.

use std::collections::BTreeMap;

use seamwright_cmd::{CommandDef, CommandId, FormatDef, PanelDef, Registry, ToolDef, ToolId};
use seamwright_doc::{
    ChoiceOption, KindId, KindSchema, Message, Namespace, ParamDef, ParamGroup, ParamName,
    QualifiedName, Unit, Value,
};
use seamwright_sim::ClothSolverDef;
use serde_json::Value as Json;

use crate::DisplayUnits;
use crate::editors::list_text;
use crate::units::display_number;

#[cfg(test)]
mod tests;

/// The language code of the table every set of tables must hold.
const ENGLISH: &str = "en";

/// Declares `Text`, the list of its variants and their keys from one list of rows, so the list
/// cannot miss a variant.
macro_rules! define_texts {
    ($($(#[doc = $doc:literal])* $variant:ident => $key:literal),* $(,)?) => {
        /// One fixed string of the interface.
        ///
        /// # Examples
        ///
        /// ```
        /// use seamwright_ui::Text;
        ///
        /// assert!(Text::ALL.contains(&Text::AppTitle));
        /// ```
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Text {
            $($(#[doc = $doc])* $variant,)*
        }

        impl Text {
            /// Every variant, in declaration order.
            pub const ALL: &[Text] = &[$(Text::$variant),*];

            /// The key of the string in a table: lower-case names joined by dots.
            ///
            /// # Examples
            ///
            /// ```
            /// use seamwright_ui::Text;
            ///
            /// assert_eq!(Text::AppTitle.key(), "app.title");
            /// ```
            pub fn key(self) -> &'static str {
                match self {
                    $(Text::$variant => $key,)*
                }
            }
        }
    };
}

define_texts! {
    /// The name of the program, shown in the window title.
    AppTitle => "app.title",
    /// The title of a document that has no file.
    DocumentUntitled => "document.untitled",
    /// The title of a document with unsaved changes. Placeholder: `title`.
    DocumentModified => "document.modified",
    /// A true value.
    ValueYes => "value.yes",
    /// A false value.
    ValueNo => "value.no",
    /// A reference to no object.
    FieldNone => "field.none",
    /// A list of references, by how many it holds. Placeholder: `count`.
    FieldItems => "field.items",
    /// Embedded bytes, by how many there are. Placeholder: `count`.
    FieldBytes => "field.bytes",
    /// The name of a command that shows or hides a panel. Placeholder: `panel`.
    LabelTogglePanel => "label.toggle_panel",
    /// The title of the menu of documents and the program.
    MenuFile => "menu.file",
    /// The title of the menu of changes to the document.
    MenuEdit => "menu.edit",
    /// The title of the menu of what the window shows.
    MenuView => "menu.view",
    /// The title of the menu of tools and the commands of mods.
    MenuTools => "menu.tools",
    /// The title of the menu of the open documents.
    MenuWindow => "menu.window",
    /// The title of the menu of pieces as a whole.
    MenuPiece => "menu.piece",
    /// The title of the menu of points, curves and guides.
    MenuDraft => "menu.draft",
    /// The title of the menu of seams.
    MenuSewing => "menu.sewing",
    /// The title of the menu of the command palette and help.
    MenuHelp => "menu.help",
    /// The submenu of what the canvas shows.
    MenuShow => "menu.show",
    /// The submenu of the snapping switches and settings.
    MenuSnapping => "menu.snapping",
    /// The submenu of the commands that create a piece.
    MenuNewPiece => "menu.new_piece",
    /// The submenu of the commands that add internal shapes.
    MenuInternal => "menu.internal",
    /// The submenu of the commands that add a primitive to the scene.
    MenuAddPrimitive => "menu.add_primitive",
    /// The submenu of the commands that nudge the selection.
    MenuNudge => "menu.nudge",
    /// The submenu of the commands that walk a piece along another.
    MenuWalk => "menu.walk",
    /// The submenu of the 3D tools Select, Move, Rotate, Scale and Transform and the axes of the transform gizmo.
    MenuTransform => "menu.transform",
    /// The submenu of the guide commands.
    MenuGuides => "menu.guides",
    /// The submenu of the camera, projection and pivot commands of the 3D view.
    MenuCamera => "menu.camera",
    /// The submenu of the commands that save, update, rename and delete named views.
    MenuNamedViews => "menu.named_views",
    /// The submenu of the commands that set how the 3D view shades the scene.
    MenuDisplayMode => "menu.display_mode",
    /// The undo entry when there is a step to undo. Placeholder: `label`.
    MenuUndoNamed => "menu.undo_named",
    /// The redo entry when there is a step to redo. Placeholder: `label`.
    MenuRedoNamed => "menu.redo_named",
    /// The status line when there is nothing to report.
    StatusReady => "status.ready",
    /// The status bar text while a simulation runs and a tool with handles is active.
    StatusHandlesRunning => "status.handles_running",
    /// The status bar text while Scale is active and only pieces are selected.
    StatusHandlesScalePieces => "status.handles_scale_pieces",
    /// The tooltip of the line that says Scale has no handles for pieces.
    StatusHandlesScalePiecesTip => "tip.status.handles_scale_pieces",
    /// The status bar text while the whole selection is locked.
    StatusHandlesLocked => "status.handles_locked",
    /// The status bar text while remote control is on. Placeholder: `address`.
    StatusRemoteOn => "status.remote_on",
    /// The status bar text while remote control is on and a program called in the last 30
    /// seconds. Placeholder: `address`.
    StatusRemoteCaller => "status.remote_caller",
    /// The status line after a disabled command was asked for. Placeholder: `command`.
    StatusUnavailable => "status.unavailable",
    /// The status line after a disabled command was asked for, when the command says why it is
    /// off. Placeholders: `command`, `reason`.
    StatusUnavailableBecause => "status.unavailable_because",
    /// The status line after a command or tool failed. Placeholders: `command`, `detail`.
    StatusFailed => "status.failed",
    /// The status line when a settings file cannot be used. Placeholders: `file`, `detail`.
    StatusSettingsUnusable => "status.settings_unusable",
    /// The active document among several. Placeholders: `title`, `index`, `count`.
    StatusDocumentIndex => "status.document_index",
    /// The submenu of the commands that show or hide a panel.
    MenuPanels => "menu.panels",
    /// The submenu of the saved layouts.
    MenuLayouts => "menu.layouts",
    /// The one entry of the layouts submenu when no layout is saved.
    MenuNoLayouts => "menu.no_layouts",
    /// The status line when the saved layout was for other panels and the default is used.
    StatusLayoutDefault => "status.layout_default",
    /// The tooltip of the line that says the default layout is used.
    StatusLayoutDefaultTip => "tip.status.layout_default",
    /// The status line after a layout was saved under a name. Placeholder: `name`.
    StatusLayoutSaved => "status.layout_saved",
    /// The status line after a layout that was never saved was asked for. Placeholder: `name`.
    StatusLayoutUnknown => "status.layout_unknown",
    /// The status line after a layout for other panels was asked for. Placeholder: `name`.
    StatusLayoutMismatch => "status.layout_mismatch",
    /// A field whose value differs between the selected objects.
    FieldMixed => "field.mixed",
    /// The name of the x field of a point. Placeholder: `param`.
    FieldPointX => "field.point_x",
    /// The name of the y field of a point. Placeholder: `param`.
    FieldPointY => "field.point_y",
    /// The name of the z field of a 3D point. Placeholder: `param`.
    FieldPointZ => "field.point_z",
    /// The name of the x field of a rotation. Placeholder: `param`.
    FieldAngleX => "field.angle_x",
    /// The name of the y field of a rotation. Placeholder: `param`.
    FieldAngleY => "field.angle_y",
    /// The name of the z field of a rotation. Placeholder: `param`.
    FieldAngleZ => "field.angle_z",
    /// The hover text of a list field: how to type the items.
    FieldListHint => "field.list_hint",
    /// The property panel when no object is selected.
    PropertiesNothingSelected => "properties.nothing_selected",
    /// The heading of the property panel for several objects. Placeholder: `count`.
    PropertiesObjects => "properties.objects",
    /// The heading of the object list's pieces.
    ObjectsPieces => "objects.pieces",
    /// The heading of the object list's primitives.
    ObjectsPrimitives => "objects.primitives",
    /// The name of an object row that has no name. Placeholders: `kind`, `number`.
    ObjectsNumbered => "objects.numbered",
    /// The heading of the seams in the object list.
    ObjectsSeams => "objects.seams",
    /// The entry that sets a property back to its default value.
    PropertiesResetToDefault => "properties.reset_to_default",
    /// The entry of a property's unit list that follows the Units preference. Placeholder: `unit`,
    /// the preference's length unit.
    UnitDefault => "unit.default",
    /// The label of a rotation row: the parameter name and its angle unit. Placeholders: `name`,
    /// `unit`.
    FieldRowUnit => "field.row_unit",
    /// The accessible name of the unit list in a property heading. Placeholder: `property`.
    PropertyUnits => "field.property_units",
    /// The button of a parameter prompt that runs the command.
    PromptRun => "prompt.run",
    /// The button of a parameter prompt that closes it without running the command.
    PromptCancel => "prompt.cancel",
    /// The button that fills a file path row from the system file picker.
    PromptBrowse => "prompt.browse",
    /// The button of a parameter prompt that fills fields with the command's proposed values.
    PromptSuggest => "prompt.suggest",
    /// The toggle between the fields of a proportional pair in a parameter prompt.
    PromptKeepRatio => "prompt.keep_ratio",
    /// The line of a parameter prompt that names a required value left empty. Placeholder:
    /// `param`.
    PromptMissing => "prompt.missing",
    /// The button that gives the typed value to the running tool.
    ToolApply => "tool.apply",
    /// The button that tells the running tool its input is complete.
    ToolConfirm => "tool.confirm",
    /// The button that takes back the last step of the running tool.
    PromptBack => "prompt.back",
    /// The button that ends the running tool without running its command.
    ToolCancel => "tool.cancel",
    /// The tooltip of the button that drops what the tool has begun.
    ToolCancelTip => "tool.cancel_tip",
    /// The accessible name and hint of the command palette's query field.
    PaletteQuery => "palette.query",
    /// The palette entry that makes a saved layout the current one. Placeholder: `name`.
    PaletteLayout => "palette.layout",
    /// The accessible name of the document area.
    DocumentArea => "document.area",
    /// The accessible name of the pattern canvas.
    CanvasArea => "canvas.area",
    /// The accessible name of the 3D view.
    View3dArea => "view3d.area",
    /// The message the 3D view shows instead of drawing when no graphics adapter is available.
    View3dNoGpu => "view3d.no_gpu",
    /// The text beside the pointer during a scale drag; `{factor}` is the ratio.
    View3dReadoutFactor => "view3d.readout_factor",
    /// The accessible name of the square where the two rulers meet, which sets the ruler origin.
    CanvasRulerCorner => "canvas.ruler_corner",
    /// The context-menu entry that unlocks the piece that owns the clicked object.
    CanvasUnlockPiece => "canvas.unlock_piece",
    /// The context-menu entry that unlocks the contour that owns the clicked object.
    CanvasUnlockContour => "canvas.unlock_contour",
    /// The overlap list entry for an internal shape or hole.
    CanvasHitContour => "canvas.hit_contour",
    /// The overlap list entry for a point.
    CanvasHitPoint => "canvas.hit_point",
    /// The overlap list entry for a segment.
    CanvasHitSegment => "canvas.hit_segment",
    /// The label that names a snap: the grabbed item, then what it snaps to. Placeholders:
    /// `source`, `target`.
    SnapLabel => "canvas.snap_label",
    /// The grabbed item of a snap when it is a point.
    SnapSourcePoint => "canvas.snap_source_point",
    /// The grabbed item of a snap when it is a piece.
    SnapSourcePiece => "canvas.snap_source_piece",
    /// The grabbed item of a snap when it is the pointer itself.
    SnapSourceCursor => "canvas.snap_source_cursor",
    /// The snap target: a vertex.
    SnapVertex => "canvas.snap_vertex",
    /// The snap target: a crossing of two segments.
    SnapIntersection => "canvas.snap_intersection",
    /// The snap target: the middle of a segment.
    SnapMidpoint => "canvas.snap_midpoint",
    /// The snap target: a curve point.
    SnapCurvePoint => "canvas.snap_curve_point",
    /// The snap target: a crossing of two guides.
    SnapGuideCrossing => "canvas.snap_guide_crossing",
    /// The snap target: a guide.
    SnapGuide => "canvas.snap_guide",
    /// The snap target: a point on a segment.
    SnapOnSegment => "canvas.snap_on_segment",
    /// The snap target: a grid node.
    SnapGrid => "canvas.snap_grid",
    /// The measurement readout: the straight distance, the offsets along x and y and the angle.
    /// Placeholders: `distance`, `dx`, `dy`, `angle`, each with its unit.
    MeasureReadout => "canvas.measure_readout",
    /// The lengths along a closed contour between two measured points. Placeholders: `forward`,
    /// `backward`, each with its unit.
    MeasureAlong => "canvas.measure_along",
    /// The length along an open contour between two measured points. Placeholder: `forward`, with
    /// its unit.
    MeasureAlongOpen => "canvas.measure_along_open",
    /// The walk readout. Placeholders: `walked` and `gap`, each with its unit or the no-mark text.
    WalkReadout => "canvas.walk_readout",
    /// The gap of the walk readout when there is no next mark to compare.
    WalkNoMark => "canvas.walk_no_mark",
    /// The zoom of the canvas as a percentage of the true size. Placeholder: `percent`.
    CanvasZoomPercent => "canvas.zoom_percent",
    /// The label of the choice of which point of the selection bounds the transform fields use.
    TransformAnchor => "transform.anchor",
    /// The option of the anchor choice that picks the top left point of the bounds.
    TransformAnchorTopLeft => "transform.anchor_top_left",
    /// The option of the anchor choice that picks the top point of the bounds.
    TransformAnchorTop => "transform.anchor_top",
    /// The option of the anchor choice that picks the top right point of the bounds.
    TransformAnchorTopRight => "transform.anchor_top_right",
    /// The option of the anchor choice that picks the left point of the bounds.
    TransformAnchorLeft => "transform.anchor_left",
    /// The option of the anchor choice that picks the centre point of the bounds.
    TransformAnchorCentre => "transform.anchor_centre",
    /// The option of the anchor choice that picks the right point of the bounds.
    TransformAnchorRight => "transform.anchor_right",
    /// The option of the anchor choice that picks the bottom left point of the bounds.
    TransformAnchorBottomLeft => "transform.anchor_bottom_left",
    /// The option of the anchor choice that picks the bottom point of the bounds.
    TransformAnchorBottom => "transform.anchor_bottom",
    /// The option of the anchor choice that picks the bottom right point of the bounds.
    TransformAnchorBottomRight => "transform.anchor_bottom_right",
    /// The toggle that makes a typed width or height scale both sides by one factor.
    TransformKeepRatio => "transform.keep_ratio",
    /// The label of the field for the anchor x position in the transform panel.
    TransformX => "transform.x",
    /// The label of the field for the anchor y position in the transform panel.
    TransformY => "transform.y",
    /// The label of the field for the width of the selection bounds in the transform panel.
    TransformWidth => "transform.width",
    /// The label of the field for the height of the selection bounds in the transform panel.
    TransformHeight => "transform.height",
    /// The label of the field that rotates the selection about the anchor in the transform panel.
    TransformAngle => "transform.angle",
    /// The entry of the zoom field that fits every piece in the canvas.
    CanvasFitAll => "canvas.fit_all",
    /// The entry of the zoom field that fits the selection in the canvas.
    CanvasFitSelection => "canvas.fit_selection",
    /// The tooltip of the canvas zoom field.
    CanvasZoomTip => "tip.canvas.zoom",
    /// The pattern position under the pointer. Placeholders: `x` and `y`, with their units.
    StatusCursor => "status.cursor",
    /// The title of the preferences window.
    PrefsTitle => "prefs.title",
    /// The preferences page of the colour theme.
    PrefsAppearance => "prefs.appearance",
    /// The preferences page of the interface language.
    PrefsLanguage => "prefs.language",
    /// The preferences page of the display units.
    PrefsUnits => "prefs.units",
    /// The preferences page of the keyboard shortcuts.
    PrefsKeyboard => "prefs.keyboard",
    /// The preferences page of the navigation gestures.
    PrefsNavigation => "prefs.navigation",
    /// The choice of the colours the operating system is set to.
    PrefsThemeSystem => "prefs.theme_system",
    /// The tooltip of the theme choice that follows the computer.
    PrefsThemeSystemTip => "tip.prefs.theme_system",
    /// The choice of the light colours.
    PrefsThemeLight => "prefs.theme_light",
    /// The choice of the dark colours.
    PrefsThemeDark => "prefs.theme_dark",
    /// The name of the length unit choice.
    PrefsLength => "prefs.length",
    /// The name of the angle unit choice.
    PrefsAngle => "prefs.angle",
    /// The length unit of 1 millimetre.
    UnitMillimetres => "unit.millimetres",
    /// The length unit of 10 millimetres.
    UnitCentimetres => "unit.centimetres",
    /// The length unit of 25.4 millimetres.
    UnitInches => "unit.inches",
    /// The angle unit of 180 to a half turn.
    UnitDegrees => "unit.degrees",
    /// The angle unit of pi to a half turn.
    UnitRadians => "unit.radians",
    /// The accessible name and hint of the field that narrows the list of shortcuts.
    PrefsFilter => "prefs.filter",
    /// A default shortcut that lost its chord to an earlier one. Placeholders: `chord`, `kept`,
    /// `dropped`.
    PrefsRegistryConflict => "prefs.registry_conflict",
    /// The accessible name of the button that removes a chord. Placeholders: `chord`, `action`.
    PrefsRemoveShortcut => "prefs.remove_shortcut",
    /// The button that starts the capture of a new chord. Placeholder: `action`.
    PrefsAddShortcut => "prefs.add_shortcut",
    /// The face of the button that starts the capture of a new chord.
    PrefsAddShortcutFace => "prefs.add_shortcut_face",
    /// The line shown while the next key press is taken as the new chord.
    PrefsPressKeys => "prefs.press_keys",
    /// The line shown when Enter or Tab is pressed while a chord is captured.
    PrefsKeyReserved => "prefs.key_reserved",
    /// The line shown when the chord pressed starts another action. Placeholders: `chord`,
    /// `action`.
    PrefsAlreadyUsed => "prefs.already_used",
    /// The face of a chord button whose action acts only in one panel. Placeholders: `chord`,
    /// `panel`.
    PrefsShortcutInPanel => "prefs.shortcut_in_panel",
    /// The button that gives a chord to a new action although another one has it.
    PrefsReplace => "prefs.replace",
    /// The button that puts every shortcut back to its default.
    PrefsResetShortcuts => "prefs.reset_shortcuts",
    /// The name of the choice of the button of a navigation drag. Placeholder: `action`.
    PrefsNavButton => "prefs.nav_button",
    /// The name of the checkbox of a modifier of a navigation drag. Placeholders: `modifier`,
    /// `action`.
    PrefsNavModifier => "prefs.nav_modifier",
    /// The name of the choice of the key held during a navigation drag. Placeholder: `action`.
    PrefsNavHeldKey => "prefs.nav_held_key",
    /// The name of the choice of what the mouse wheel does.
    PrefsNavWheel => "prefs.nav_wheel",
    /// Two navigation actions mapped to the same drag. Placeholders: `first`, `second`.
    PrefsNavConflict => "prefs.nav_conflict",
    /// The checkbox that makes an orbit in a side camera hand over to the Free camera.
    PrefsOrbitSideSwitchesFree => "prefs.orbit_side_switches_free",
    /// The tooltip of the check box for leaving a side view by orbiting.
    PrefsOrbitSideSwitchesFreeTip => "tip.prefs.orbit_side_switches_free",
    /// The field of the most frames the window draws in a second.
    PrefsFrameRateCap => "prefs.frame_rate_cap",
    /// The tooltip of the frame rate limit.
    PrefsFrameRateCapTip => "tip.prefs.frame_rate_cap",
    /// The preferences page of the cloth simulation.
    PrefsSimulation => "prefs.simulation",
    /// The preferences page of autosave and crash copies.
    PrefsSaving => "prefs.saving",
    /// The name of the field of the minutes between two autosaves.
    PrefsAutosaveEvery => "prefs.autosave_every",
    /// The tooltip of the autosave interval.
    PrefsAutosaveEveryTip => "tip.prefs.autosave_every",
    /// The name of the list of what an autosave writes.
    PrefsAutosaveTo => "prefs.autosave_to",
    /// The tooltip of the list of what an autosave writes.
    PrefsAutosaveToTip => "tip.prefs.autosave_to",
    /// The entry of that list for a new numbered file each time.
    PrefsNumberedFiles => "prefs.numbered_files",
    /// The entry of that list for the project's own file.
    PrefsProjectFile => "prefs.project_file",
    /// The name of the field of how many numbered autosaves a project keeps.
    PrefsAutosaveKeep => "prefs.autosave_keep",
    /// The tooltip of that field.
    PrefsAutosaveKeepTip => "tip.prefs.autosave_keep",
    /// The name of the field of the minutes between two crash copies.
    PrefsCrashCopyEvery => "prefs.crash_copy_every",
    /// The tooltip of the crash copy interval.
    PrefsCrashCopyEveryTip => "tip.prefs.crash_copy_every",
    /// The unit after a number of minutes.
    PrefsMinutes => "prefs.minutes",
    /// The checkbox that carries a simulation run on after a 2D edit that changes a flat shape.
    PrefsResumeSimulation => "prefs.resume_simulation",
    /// The tooltip of the check box that carries a run on after a 2D edit.
    PrefsResumeSimulationTip => "tip.prefs.resume_simulation",
    /// The name of the list of cloth solvers.
    PrefsClothSolver => "prefs.cloth_solver",
    /// The entry of the cloth solver list that leaves the pick to the program.
    PrefsClothSolverAutomatic => "prefs.cloth_solver_automatic",
    /// The tooltip of the list of cloth solvers.
    PrefsClothSolverTooltip => "prefs.cloth_solver_tooltip",
    /// The status bar's naming of the solver a run steps with. Placeholder: `solver`.
    StatusClothSolver => "status.cloth_solver",
    /// The status bar's report that a run went on with another solver. Placeholders: `reason`,
    /// `solver`.
    StatusClothSolverFallback => "status.cloth_solver_fallback",
    /// The preferences page of remote control.
    PrefsRemoteControl => "prefs.remote_control",
    /// The checkbox that lets other programs drive the application.
    PrefsRemoteAllow => "prefs.remote_allow",
    /// The checkbox that starts remote control again when the application starts.
    PrefsRemoteKeepOn => "prefs.remote_keep_on",
    /// The name of the full address a program connects to, including the port and the path.
    PrefsRemoteAddress => "prefs.remote_address",
    /// The button that copies the full address.
    PrefsRemoteCopyAddress => "prefs.remote_copy_address",
    /// The name of the access key.
    PrefsRemoteKey => "prefs.remote_key",
    /// The button that copies the access key.
    PrefsRemoteCopy => "prefs.remote_copy",
    /// The button that makes a new access key.
    PrefsRemoteRenew => "prefs.remote_renew",
    /// What a program that has the access key can do.
    PrefsRemoteNote => "prefs.remote_note",
    /// Why remote control did not start: every port of the range is in use. Placeholders:
    /// `first`, `last`.
    PrefsRemoteNoPort => "prefs.remote_no_port",
    /// Why remote control did not start, for any other reason. Placeholder: `reason`.
    PrefsRemoteFailed => "prefs.remote_failed",
    /// The choice of no button, or of no held key.
    PrefsButtonNone => "prefs.button_none",
    /// The choice of the main pointer button.
    PrefsButtonPrimary => "prefs.button_primary",
    /// The choice of the middle pointer button.
    PrefsButtonMiddle => "prefs.button_middle",
    /// The choice of the second pointer button.
    PrefsButtonSecondary => "prefs.button_secondary",
    /// The navigation action that slides the view.
    NavPan => "nav.pan",
    /// The navigation action that changes the magnification.
    NavZoom => "nav.zoom",
    /// The navigation action that turns the view of a scene.
    NavOrbit => "nav.orbit",
    /// The Control key on Windows and Linux.
    ModifierCtrl => "modifier.ctrl",
    /// The Command key on macOS.
    ModifierCmd => "modifier.cmd",
    /// The Alt key on Windows and Linux.
    ModifierAlt => "modifier.alt",
    /// The Option key on macOS.
    ModifierOption => "modifier.option",
    /// The Shift key.
    ModifierShift => "modifier.shift",
    /// The status line when the recovery store cannot be used or written. Placeholder: `detail`.
    StatusRecoveryOff => "status.recovery_off",
    /// The status line when an autosave of a project fails. Placeholder: `detail`.
    StatusAutosaveFailed => "status.autosave_failed",
    /// The status line when a document of the last session cannot be opened again.
    /// Placeholder: `path`.
    StatusReopenFailed => "status.reopen_failed",
    /// The title of the dialog that offers the documents a crashed run left.
    RecoveryTitle => "recovery.title",
    /// The line above the list of documents in the recovery dialog.
    RecoveryIntro => "recovery.intro",
    /// The button that opens the documents a crashed run left.
    RecoveryRecover => "recovery.recover",
    /// The button that throws away the documents a crashed run left.
    RecoveryDiscard => "recovery.discard",
    /// The button that closes the recovery dialog and offers the documents again next time.
    RecoveryLater => "recovery.later",
    /// The tooltip of the button that offers the documents again next time.
    RecoveryLaterTip => "tip.recovery.later",
    /// The submenu of the files opened last.
    MenuOpenRecent => "menu.open_recent",
    /// One file of the recent-files submenu. Placeholders: `name`, `folder`.
    MenuRecentEntry => "menu.recent_entry",
    /// One open document of the Window menu. Placeholders: `index` (from 1), `title`.
    MenuDocumentEntry => "menu.document_entry",
    /// The tooltip of a toolbar button whose command has a shortcut. Placeholders: `command`,
    /// `shortcut`.
    ToolbarTooltip => "toolbar.tooltip",
    /// The accessible name of the pop-up menu that a hold button or a tool slot opens on a held press
    /// or a secondary click.
    /// Placeholder: `command`.
    ToolbarChoices => "toolbar.choices",
    /// The one entry of the recent-files submenu when there is no recent file.
    MenuNoRecent => "menu.no_recent",
    /// The palette entry that opens a recent file. Placeholder: `name`.
    PaletteRecent => "palette.recent",
    /// The status line after a recent file could not be opened. Placeholder: `path`.
    StatusRecentMissing => "status.recent_missing",
    /// The title of the dialog that asks what to do with unsaved documents when quitting.
    QuitTitle => "quit.title",
    /// The button that saves every modified document and then quits.
    QuitSaveAll => "quit.save_all",
    /// The button that quits and leaves unsaved changes unsaved.
    QuitDiscard => "quit.discard",
    /// The status line after a quit was stopped because a save did not happen.
    StatusQuitCancelled => "status.quit_cancelled",
    /// The status line when a file picker is requested while another one is still open.
    StatusPickerOpen => "status.picker_open",
    /// The status line when pasted clipboard text is not a pattern fragment.
    StatusClipboardNotPattern => "status.clipboard_not_pattern",
    /// The title of the dialog that asks what to do with a document before closing it.
    /// Placeholder: `title`.
    CloseTitle => "close.title",
    /// The button that saves a document and then closes it.
    CloseSave => "close.save",
    /// The button that closes a document and leaves its changes unsaved.
    CloseDiscard => "close.discard",
    /// The status line after a close was stopped because a save did not happen.
    StatusCloseCancelled => "status.close_cancelled",
    /// Why a simulated mouse call found no control of the given name. Placeholder: `name`.
    ControlNone => "control.none",
    /// Why a simulated mouse call found several controls of the given name. Placeholders:
    /// `name`, `count`.
    ControlSeveral => "control.several",
    /// Why a simulated mouse call refused a control that is switched off. Placeholder: `name`.
    ControlDisabled => "control.disabled",
    /// Why a simulated mouse call refused a control that is not in view. Placeholder: `name`.
    ControlOutside => "control.outside",
    /// Why a simulated mouse call refused a control that another window covers. Placeholder:
    /// `name`.
    ControlCovered => "control.covered",
    /// Why a simulated mouse call ended: the Escape key released the simulated button.
    ControlEscaped => "control.escaped",
    /// Why a simulated mouse or key call ended: remote control was turned off or its key renewed.
    ControlEnded => "control.ended",
    /// Why a wait for the cloth to settle was refused: no simulation is running.
    ControlNoSimulation => "control.no_simulation",
    /// Why a picture of the window was refused: the window could not be drawn into an image.
    ControlNoPicture => "control.no_picture",
    /// Why a picture of a panel was refused: the panel is not shown. Placeholder: `name`.
    ControlNoPanel => "control.no_panel",
    /// Why a call that names a project was refused: no open project has that number.
    /// Placeholder: `number`.
    ControlNoProject => "control.no_project",
    /// Why a call that needs a project was refused: no project is open.
    ControlNoOpenProject => "control.no_open_project",
    /// Why a call that names a tool was refused: the program has no such tool or tool mode.
    /// Placeholder: `name`.
    ControlNoTool => "control.no_tool",
    /// Why a call that turns a tool mode off was refused: the mode is one of a group of which one
    /// is always on, so it stays on. Placeholder: `name`.
    ControlToolStaysOn => "control.tool_stays_on",
    /// Why a call that selects objects was refused: the project has no object with these ids.
    /// Placeholder: `ids`, the missing ids joined by commas.
    ControlNoObjects => "control.no_objects",
    /// Why a call that finds a point of a piece's cloth was refused: the project has no piece with
    /// this id, or the piece has no drawn cloth. Placeholder: `id`.
    ControlNoPiece => "control.no_piece",
    /// Why a call that finds a point of a seam was refused: the project has no seam with this id,
    /// or a side of it cannot be read. Placeholder: `id`.
    ControlNoSeam => "control.no_seam",
    /// Why a call that runs the quit command was refused: a project has work that is not saved,
    /// so quitting would open the dialog that asks about it.
    ControlQuitUnsaved => "control.quit_unsaved",
}

/// Why a string table or a set of tables was refused.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{StringTable, StringsError};
///
/// assert!(matches!(StringTable::parse("{"), Err(StringsError::Json { .. })));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StringsError {
    /// The text is not JSON.
    #[error("the string table is not valid JSON: {message}")]
    Json {
        /// The parser's own error text.
        message: String,
    },
    /// The JSON does not have the layout of a string table.
    #[error("the string table lacks {expected}")]
    Shape {
        /// What the layout needs at the place it was missing.
        expected: &'static str,
    },
    /// No table has the language `en`.
    #[error("no English string table was given")]
    MissingEnglish,
    /// Two tables have the same language.
    #[error("two string tables have the language `{0}`")]
    DuplicateLanguage(String),
}

/// The strings of one language.
///
/// # Examples
///
/// ```
/// use seamwright_ui::StringTable;
///
/// let json = r#"{"language": "en", "name": "English", "strings": {"app.title": "Seamwright"}}"#;
/// let table = StringTable::parse(json).unwrap();
/// assert_eq!(table.get("app.title"), Some("Seamwright"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTable {
    /// The language code, such as `en`.
    language: String,
    /// The language's own name, for the language list.
    name: String,
    /// The text of each key.
    strings: BTreeMap<String, String>,
}

impl StringTable {
    /// Reads a table from the JSON object
    /// `{"language": <code>, "name": <name>, "strings": {<key>: <text>, ...}}`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{StringTable, StringsError};
    ///
    /// let table = StringTable::parse(r#"{"language": "en", "name": "English", "strings": {}}"#);
    /// assert_eq!(table.unwrap().language(), "en");
    /// let no_strings = StringTable::parse(r#"{"language": "en", "name": "English"}"#);
    /// assert!(matches!(no_strings, Err(StringsError::Shape { .. })));
    /// ```
    pub fn parse(json: &str) -> Result<StringTable, StringsError> {
        let json: Json = serde_json::from_str(json).map_err(|error| StringsError::Json {
            message: error.to_string(),
        })?;
        let shape = |expected| StringsError::Shape { expected };
        let object = json.as_object().ok_or(shape("a JSON object"))?;
        let text = |field, expected| {
            object
                .get(field)
                .and_then(Json::as_str)
                .ok_or(shape(expected))
        };
        let language = text("language", "a `language` text")?;
        let name = text("name", "a `name` text")?;
        let entries = object.get("strings").and_then(Json::as_object);
        let entries = entries.ok_or(shape("a `strings` object"))?;
        let mut strings = BTreeMap::new();
        for (key, value) in entries {
            let value = value.as_str().ok_or(shape("a text for each key"))?;
            strings.insert(key.clone(), value.to_owned());
        }
        Ok(StringTable {
            language: language.to_owned(),
            name: name.to_owned(),
            strings,
        })
    }

    /// The language code.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::builtin_tables;
    ///
    /// assert_eq!(builtin_tables().unwrap()[0].language(), "en");
    /// ```
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The language's own name.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::builtin_tables;
    ///
    /// assert_eq!(builtin_tables().unwrap()[0].name(), "English");
    /// ```
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The text of `key`, if the table has it.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::builtin_tables;
    ///
    /// let english = &builtin_tables().unwrap()[0];
    /// assert_eq!(english.get("app.title"), Some("Seamwright"));
    /// assert_eq!(english.get("app.absent"), None);
    /// ```
    pub fn get(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }

    /// The keys the table has a text for, in sorted order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::StringTable;
    ///
    /// let json = r#"{"language": "en", "name": "English", "strings": {"b.b": "B", "a.a": "A"}}"#;
    /// let table = StringTable::parse(json).unwrap();
    /// assert_eq!(table.keys().collect::<Vec<_>>(), ["a.a", "b.b"]);
    /// ```
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.strings.keys().map(String::as_str)
    }
}

/// The tables compiled into the program.
///
/// # Examples
///
/// ```
/// use seamwright_ui::builtin_tables;
///
/// let languages: Vec<String> =
///     builtin_tables().unwrap().iter().map(|table| table.language().to_owned()).collect();
/// assert_eq!(languages, ["en"]);
/// ```
pub fn builtin_tables() -> Result<Vec<StringTable>, StringsError> {
    Ok(vec![StringTable::parse(include_str!(
        "../strings/en.json"
    ))?])
}

/// The registry item a parameter schema belongs to. It is part of the key of each parameter
/// and choice option.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::CommandId;
/// use seamwright_ui::SchemaOwner;
///
/// let close = CommandId::parse("seamwright.close").unwrap();
/// assert!(matches!(SchemaOwner::Command(&close), SchemaOwner::Command(_)));
/// ```
#[derive(Debug, Clone, Copy)]
pub enum SchemaOwner<'a> {
    /// The parameters of an object kind.
    Kind(&'a KindId),
    /// The parameters of a command.
    Command(&'a CommandId),
    /// The options of a tool.
    Tool(&'a ToolId),
}

impl SchemaOwner<'_> {
    /// The owner's part of a parameter key: its sort, a dot, and its id.
    fn key_part(self) -> String {
        match self {
            SchemaOwner::Kind(id) => format!("kind.{id}"),
            SchemaOwner::Command(id) => format!("command.{id}"),
            SchemaOwner::Tool(id) => format!("tool.{id}"),
        }
    }
}

/// Replaces each `{name}` of `template` for which `value` gives a text, reading the template
/// once: a placeholder inside a replacement is not replaced again, and a placeholder `value`
/// has nothing for stays as written.
pub(crate) fn fill(template: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let (before, from_open) = rest.split_at(open);
        filled.push_str(before);
        let Some(close) = from_open.find('}') else {
            rest = from_open;
            break;
        };
        let (placeholder, after) = from_open.split_at(close + 1);
        match value(&placeholder[1..close]) {
            Some(text) => filled.push_str(&text),
            None => filled.push_str(placeholder),
        }
        rest = after;
    }
    filled.push_str(rest);
    filled
}

/// The tables of every language, and which one is active.
///
/// # Examples
///
/// ```
/// use seamwright_ui::{Strings, Text, builtin_tables};
///
/// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
/// assert_eq!(strings.text(Text::AppTitle), "Seamwright");
/// ```
#[derive(Debug, Clone)]
pub struct Strings {
    /// One table per language, in the order given.
    tables: Vec<StringTable>,
    /// The index of the English table in `tables`.
    english: usize,
    /// The index of the active language's table in `tables`.
    active: usize,
}

impl Strings {
    /// The catalogue over `tables` with `language` active.
    ///
    /// The tables need one table per language and an English one. A `language` no table has
    /// selects English and logs a warning.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, StringsError, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "zz").unwrap();
    /// assert_eq!(strings.language(), "en");
    /// assert_eq!(Strings::new(Vec::new(), "en").err(), Some(StringsError::MissingEnglish));
    /// ```
    pub fn new(tables: Vec<StringTable>, language: &str) -> Result<Strings, StringsError> {
        let index_of = |code: &str| tables.iter().position(|table| table.language == code);
        for (index, table) in tables.iter().enumerate() {
            if index_of(&table.language) != Some(index) {
                return Err(StringsError::DuplicateLanguage(table.language.clone()));
            }
        }
        let english = index_of(ENGLISH).ok_or(StringsError::MissingEnglish)?;
        let active = index_of(language).unwrap_or_else(|| {
            tracing::warn!(
                language,
                "no string table has the language; English is used"
            );
            english
        });
        Ok(Strings {
            tables,
            english,
            active,
        })
    }

    /// The text of `key` in the active language, else in English, else `None`.
    fn lookup(&self, key: &str) -> Option<&str> {
        let in_table = |index: usize| self.tables.get(index).and_then(|table| table.get(key));
        in_table(self.active).or_else(|| in_table(self.english))
    }

    /// The text of `key`, or `label` when no table has the key.
    fn label(&self, key: &str, label: &str) -> String {
        self.lookup(key).unwrap_or(label).to_owned()
    }

    /// The fixed string `text`. A string no table has shows as its key.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, Text, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.text(Text::DocumentUntitled), "Untitled");
    /// ```
    pub fn text(&self, text: Text) -> &str {
        self.lookup(text.key()).unwrap_or(text.key())
    }

    /// The fixed string `text` with each `{name}` placeholder replaced by the value `args`
    /// pairs with that name.
    ///
    /// The string is read once, so braces inside a value are kept as they are. A placeholder
    /// with no argument stays as written.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, Text, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let title = strings.format(Text::DocumentModified, &[("title", "Skirt")]);
    /// assert_eq!(title, "Skirt (modified)");
    /// ```
    pub fn format(&self, text: Text, args: &[(&str, &str)]) -> String {
        fill(self.text(text), |name| {
            let found = args.iter().find(|(arg, _)| *arg == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    /// The name of a command: the text of `command.<id>`, else the command's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_SAVE, builtin_registry};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = builtin_registry().unwrap();
    /// let save = registry.command(&CommandId::parse(CMD_SAVE).unwrap()).unwrap();
    /// assert_eq!(strings.command_label(save), "Save");
    /// ```
    pub fn command_label(&self, command: &CommandDef) -> String {
        self.label(&format!("command.{}", command.id), &command.label)
    }

    /// The text of the button of `command` in the properties: the text of `button.<id>`, else the
    /// command's name.
    pub(crate) fn button_label(&self, command: &CommandDef) -> String {
        self.label(
            &format!("button.{}", command.id),
            &self.command_label(command),
        )
    }

    /// The name of a top bar dropdown: the text of `bar.<name>`, else `label`.
    pub(crate) fn bar_label(&self, name: &QualifiedName, label: &str) -> String {
        self.label(&format!("bar.{name}"), label)
    }

    /// The name of a cloth solver: the text of `solver.<id>`, else the entry's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_sim::ClothSolverRegistry;
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = ClothSolverRegistry::builtin();
    /// let processor = registry.solvers().next().unwrap();
    /// assert_eq!(strings.cloth_solver_label(processor), "Processor");
    /// ```
    pub fn cloth_solver_label<'a>(&'a self, def: &'a ClothSolverDef) -> &'a str {
        self.lookup(&format!("solver.{}", def.id))
            .unwrap_or(&def.label)
    }

    /// The name of a tool: the text of `tool.<id>`, else the tool's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandId, Prompt, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep};
    /// use seamwright_cmd::{PointerInput, Preview, ToolView};
    /// use seamwright_doc::{Message, ParamSchema, ParamValues};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// struct Stamp;
    ///
    /// impl Tool for Stamp {
    ///     fn prompt(&self) -> Prompt {
    ///         Prompt { message: Message::parse("marks.pick").unwrap(), accepts: Vec::new() }
    ///     }
    ///
    ///     fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
    ///         Preview::default()
    ///     }
    ///
    ///     fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
    ///         Ok(ToolStep::Finish(ParamValues::new()))
    ///     }
    /// }
    ///
    /// let stamp = ToolDef {
    ///     id: ToolId::parse("marks.stamp").unwrap(),
    ///     label: "Stamp".into(),
    ///     default_shortcut: None,
    ///     options: ParamSchema::empty(),
    ///     values: ParamSchema::empty(),
    ///     places_at_pointer: false,
    ///     tip: String::new(),
    ///     escape_steps_back: false,
    ///     finishes_without_click: |_| false,
    ///     command: CommandId::parse("marks.add").unwrap(),
    ///     create: Arc::new(|_options| Box::new(Stamp)),
    /// };
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.tool_label(&stamp), "Stamp");
    /// ```
    pub fn tool_label(&self, tool: &ToolDef) -> String {
        self.label(&format!("tool.{}", tool.id), &tool.label)
    }

    /// What the tool does, for its tooltip: the text of `tip.tool.<id>`, else the definition's
    /// own tip. Empty when the tool has none.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::ToolDef;
    /// use seamwright_ui::Strings;
    ///
    /// fn tooltip(strings: &Strings, tool: &ToolDef) -> String {
    ///     format!("{}\n{}", strings.tool_label(tool), strings.tool_tip(tool))
    /// }
    /// ```
    pub fn tool_tip<'a>(&'a self, tool: &'a ToolDef) -> &'a str {
        self.lookup(&format!("tip.tool.{}", tool.id))
            .unwrap_or(&tool.tip)
    }

    /// The tooltip of a command: the text of `tip.command.<id>`, else the command's own tip.
    /// Empty for a command without one.
    pub(crate) fn command_tip<'a>(&'a self, def: &'a CommandDef) -> &'a str {
        self.lookup(&format!("tip.command.{}", def.id))
            .unwrap_or(&def.tip)
    }

    /// The tooltip of a panel: the text of `tip.panel.<id>`, else the panel's own tip.
    pub(crate) fn panel_tip<'a>(&'a self, def: &'a PanelDef) -> &'a str {
        self.lookup(&format!("tip.panel.{}", def.id))
            .unwrap_or(&def.tip)
    }

    /// The tooltip of a parameter of `owner`: the text of
    /// `tip.param.<owner>.<owner id>.<param>`, else the parameter's own tip.
    pub(crate) fn param_tip<'a>(&'a self, owner: SchemaOwner<'_>, param: &'a ParamDef) -> &'a str {
        let key = format!("tip.param.{}.{}", owner.key_part(), param.name.as_str());
        self.lookup(&key).unwrap_or(&param.tip)
    }

    /// The tooltip of one option of a choice parameter of `owner`: the text of
    /// `tip.choice.<owner>.<owner id>.<param>.<option id>`, else the option's own tip.
    pub(crate) fn choice_tip<'a>(
        &'a self,
        owner: SchemaOwner<'_>,
        param: &ParamDef,
        option: &'a ChoiceOption,
    ) -> &'a str {
        let (owner, param) = (owner.key_part(), param.name.as_str());
        let key = format!("tip.choice.{owner}.{param}.{}", option.id);
        self.lookup(&key).unwrap_or(&option.tip)
    }

    /// The tooltip of the tool prompt whose message has `key`: the text of
    /// `tip.message.<key>`, else empty.
    pub(crate) fn message_tip(&self, key: &QualifiedName) -> &str {
        self.lookup(&format!("tip.message.{key}"))
            .unwrap_or_default()
    }

    /// The name of a panel: the text of `panel.<id>`, else the panel's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{DockSide, PanelContent, PanelDef, PanelId};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let notes = PanelDef {
    ///     id: PanelId::parse("notes.list").unwrap(),
    ///     label: "Notes".into(),
    ///     tip: String::new(),
    ///     default_dock: DockSide::Right,
    ///     build: Arc::new(|_session| PanelContent { items: Vec::new() }),
    /// };
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.panel_label(&notes), "Notes");
    /// ```
    pub fn panel_label(&self, panel: &PanelDef) -> String {
        self.label(&format!("panel.{}", panel.id), &panel.label)
    }

    /// The name of an object kind: the text of `kind.<id>`, else the kind's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{KindId, KindSchema, ParamSchema};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let note = KindSchema {
    ///     id: KindId::parse("notes.note").unwrap(),
    ///     label: "Note".into(),
    ///     params: ParamSchema::empty(),
    /// };
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.kind_label(&note), "Note");
    /// ```
    pub fn kind_label(&self, kind: &KindSchema) -> String {
        self.label(&format!("kind.{}", kind.id), &kind.label)
    }

    /// The name of a property, a named group of parameters: the text of `property.<id>`, else the
    /// group's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamGroup, ParamName, QualifiedName};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let group = ParamGroup {
    ///     id: QualifiedName::parse("pattern.lock").unwrap(),
    ///     label: "Lock".into(),
    ///     params: vec![ParamName::new("locked").unwrap()],
    /// };
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.property_label(&group), "Lock");
    /// ```
    pub fn property_label(&self, group: &ParamGroup) -> String {
        self.label(&format!("property.{}", group.id), &group.label)
    }

    /// The name of a file format: the text of `format.<id>`, else the format's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::FormatId;
    /// use seamwright_cmd::builtin::{FORMAT_NATIVE, builtin_registry};
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = builtin_registry().unwrap();
    /// let native = registry.format(&FormatId::parse(FORMAT_NATIVE).unwrap()).unwrap();
    /// assert_eq!(strings.format_label(native), "Seamwright document");
    /// ```
    pub fn format_label(&self, format: &FormatDef) -> String {
        self.label(&format!("format.{}", format.id), &format.label)
    }

    /// The name of a parameter of `owner`: the text of `param.<owner>.<owner id>.<param>`,
    /// else the parameter's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_CLOSE, builtin_registry};
    /// use seamwright_ui::{SchemaOwner, Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = builtin_registry().unwrap();
    /// let close = registry.command(&CommandId::parse(CMD_CLOSE).unwrap()).unwrap();
    /// let discard = &close.params.defs()[0];
    /// let label = strings.param_label(SchemaOwner::Command(&close.id), discard);
    /// assert_eq!(label, "Discard changes");
    /// ```
    pub fn param_label(&self, owner: SchemaOwner<'_>, param: &ParamDef) -> String {
        let key = format!("param.{}.{}", owner.key_part(), param.name.as_str());
        self.label(&key, &param.label)
    }

    /// The name of one option of a choice parameter of `owner`: the text of
    /// `choice.<owner>.<owner id>.<param>.<option id>`, else the option's own label.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::CommandId;
    /// use seamwright_cmd::builtin::{CMD_SET_PARAM, builtin_registry};
    /// use seamwright_doc::{ParamName, ParamType};
    /// use seamwright_ui::{SchemaOwner, Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = builtin_registry().unwrap();
    /// let set = registry.command(&CommandId::parse(CMD_SET_PARAM).unwrap()).unwrap();
    /// let component = set.params.get(&ParamName::new("component").unwrap()).unwrap();
    /// let ParamType::Choice { options } = &component.ty else { unreachable!() };
    /// let label = strings.choice_label(SchemaOwner::Command(&set.id), component, &options[0]);
    /// assert_eq!(label, "Whole value");
    /// ```
    pub fn choice_label(
        &self,
        owner: SchemaOwner<'_>,
        param: &ParamDef,
        option: &ChoiceOption,
    ) -> String {
        let (owner, param) = (owner.key_part(), param.name.as_str());
        let key = format!("choice.{owner}.{param}.{}", option.id);
        self.label(&key, &option.label)
    }

    /// The name of a mod's namespace: the text of `namespace.<namespace>`, else the namespace
    /// text itself.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Namespace;
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.namespace_label(&Namespace::new("seamwright").unwrap()), "Seamwright");
    /// assert_eq!(strings.namespace_label(&Namespace::new("notes").unwrap()), "notes");
    /// ```
    pub fn namespace_label(&self, namespace: &Namespace) -> String {
        let text = namespace.as_str();
        self.label(&format!("namespace.{text}"), text)
    }

    /// The text of an engine message, with its arguments shown in `units`.
    ///
    /// When the message's key is the id of a command of `registry`, the text is that command's
    /// name. Otherwise it is the text of `message.<key>`, else the English the mod registered
    /// for the key, else the key itself.
    ///
    /// Each `{name}` placeholder that names an argument is replaced by the argument's text, and
    /// the text is read once, so braces inside an argument are kept as they are. A placeholder
    /// that names no argument stays as written.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_doc::{Message, ParamName, Value};
    /// use seamwright_ui::{DisplayUnits, Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// let registry = builtin_registry().unwrap();
    /// let refused = Message::parse("seamwright.set_param_bad_name")
    ///     .unwrap()
    ///     .with_arg(ParamName::new("name").unwrap(), Value::Text("9x".into()));
    /// let text = strings.message(&registry, &refused, &DisplayUnits::default());
    /// assert_eq!(text, "9x is not a parameter name");
    /// ```
    pub fn message(&self, registry: &Registry, message: &Message, units: &DisplayUnits) -> String {
        let key = message.key().to_string();
        let command = CommandId::parse(&key).ok();
        let command = command.and_then(|id| registry.command(&id));
        let template = match command {
            Some(command) => self.command_label(command),
            None => {
                let registered = registry.message(message.key());
                let english = registered.map_or(key.as_str(), |def| def.english.as_str());
                self.label(&format!("message.{key}"), english)
            }
        };
        fill(&template, |name| {
            let name = ParamName::new(name).ok()?;
            let value = message.args().get(&name)?;
            Some(self.argument(value, units))
        })
    }

    /// The text of one message argument. A number, a point, a 3D point and a rotation are shown in `units`, a
    /// reference as `#` and the object's id, a list of references or embedded bytes by its
    /// size, and a list of values as its items separated by semicolons.
    pub(crate) fn argument(&self, value: &Value, units: &DisplayUnits) -> String {
        match value {
            Value::Bool(true) => self.text(Text::ValueYes).to_owned(),
            Value::Bool(false) => self.text(Text::ValueNo).to_owned(),
            Value::Int(int) => int.to_string(),
            Value::Number { value, unit } => display_number(units, *unit, *value),
            Value::Text(text) | Value::Choice(text) => text.clone(),
            Value::Point(point) => {
                let x = display_number(units, Unit::Millimetre, point.x);
                let y = display_number(units, Unit::Millimetre, point.y);
                format!("{x}, {y}")
            }
            Value::Point3(point) => {
                let x = display_number(units, Unit::Millimetre, point.x);
                let y = display_number(units, Unit::Millimetre, point.y);
                let z = display_number(units, Unit::Millimetre, point.z);
                format!("{x}, {y}, {z}")
            }
            Value::Rotation(angles) => {
                let x = display_number(units, Unit::Radian, angles.x);
                let y = display_number(units, Unit::Radian, angles.y);
                let z = display_number(units, Unit::Radian, angles.z);
                format!("{x}, {y}, {z}")
            }
            Value::Ref(Some(id)) => format!("#{id}"),
            Value::Ref(None) => self.text(Text::FieldNone).to_owned(),
            Value::RefList(ids) => {
                self.format(Text::FieldItems, &[("count", &ids.len().to_string())])
            }
            Value::Path(path) => path.display().to_string(),
            Value::Blob(blob) => {
                self.format(Text::FieldBytes, &[("count", &blob.len().to_string())])
            }
            Value::List(items) => list_text(items, units, self),
        }
    }

    /// Makes `language` the active language. Returns false, and changes nothing, when no table
    /// has it. The next lookup uses the new language.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let mut strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert!(!strings.set_language("zz"));
    /// assert!(strings.set_language("en"));
    /// ```
    pub fn set_language(&mut self, language: &str) -> bool {
        let found = self
            .tables
            .iter()
            .position(|table| table.language == language);
        if let Some(index) = found {
            self.active = index;
        }
        found.is_some()
    }

    /// The code of the active language.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.language(), "en");
    /// ```
    pub fn language(&self) -> &str {
        self.tables
            .get(self.active)
            .map_or(ENGLISH, StringTable::language)
    }

    /// The code and the own name of every language, in the order the tables were given.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::{Strings, builtin_tables};
    ///
    /// let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    /// assert_eq!(strings.languages(), [("en".to_owned(), "English".to_owned())]);
    /// ```
    pub fn languages(&self) -> Vec<(String, String)> {
        let pair = |table: &StringTable| (table.language.clone(), table.name.clone());
        self.tables.iter().map(pair).collect()
    }
}
