# The executable

Directory `src/seamwright/`: the `seamwright` binary. It wires the platform pieces the library crates must not own into `seamwright_ui::run`. Files: `main.rs`, `dialogs.rs`, `logging.rs` (tests in `logging/tests.rs`).

## Seams

- **Start-up** (`main`): `AppDirs::resolve`, then `logging::init` with the data folder when the folders resolved, then `ShellConfig::new(dirs).with_file_dialogs(Box::new(NativeFileDialogs))`, then `seamwright_ui::run`. An error from either step is logged with `tracing::error!` and the process exits with `ExitCode::FAILURE`.
- **Dependencies.** `rfd` and `tracing-subscriber` (features `fmt`, `std`, `tracing-log`) are dependencies of this crate only; no other manifest in the workspace lists them. The crate-deps gate does not enforce that: its list of toolkit crates (`TOOLKIT_CRATES` in `scripts/check-crate-deps.mjs`) names neither. `log` is a dev-dependency, used by the logging test that sends a `log` record. A new platform dependency belongs here, not in `seamwright-ui`, and needs the owner's consent.
- **File pickers.** `NativeFileDialogs` implements `FileDialogs` with `rfd::FileDialog`: one filter named with the extensions joined by `, `, and no filter when the extension list is empty. `pick_save` passes `suggested_name` to `set_file_name`.
- **Log file.** `logging::open_log(data)` creates `data`, renames an existing `seamwright.log` over `seamwright.previous.log` (so the log of the run before a crash survives one restart), and creates a fresh `seamwright.log`. A rename that fails does not stop the run: `open_log` still returns the new file and the rename error beside it, and `logging::init` writes that error into the new log as a warning. It returns an error only when the folder or the log file cannot be made.
- **`logging::init(data)`.** Installs one global `tracing` subscriber at level INFO and above, with no ANSI colours. `tracing-subscriber`'s `tracing-log` feature forwards `log` crate records, which the windowing and graphics toolkits write, into the same file. With a folder and a log file it also installs a panic hook that logs the panic message and location through `tracing::error!` and then calls the hook that was installed before. With no folder, or when the log file cannot be opened, output goes to standard error and the hook is not installed. A subscriber that is already installed stays in place.

## Gotchas

- **A release build on Windows has no console** (`windows_subsystem = "windows"` under `cfg(not(debug_assertions))`; debug builds, macOS and Linux are unaffected). The log file is the only place a start-up error or a panic is visible. Inferred, not run: when the data folder cannot be resolved or the log file cannot be opened, the output goes to standard error, which a release build on Windows does not show, so that start-up error is invisible.
- **The picker blocks the event loop.** `pick_open` and `pick_save` return only when the user answers. `dialog` sets no parent window, so the picker is not modal to the application window. Not verified by a run on any platform, and the behaviour on Linux and macOS is unverified.
- **Linux CI may need extra system packages for `rfd`.** Unverified; no file under `.github` names one.
- **The logging tests share process-global state** (the tracing subscriber and the panic hook). The test that calls `init` restores the previous panic hook itself and calls `init` a second time with no folder to show the log still reaches the first file.
- **`scratch_dir`** in `logging/tests.rs` is its own copy: it names folders `seamwright-<pid>-<start time>-<n>` under the workspace `temp/`.
