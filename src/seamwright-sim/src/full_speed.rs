// SPDX-License-Identifier: GPL-3.0-only
//! The operating-system call that keeps the process at full speed while a simulation run is on.
//!
//! Windows may run a process whose window is not focused slower, to save power. While any
//! [`FullSpeed`] lives, the process tells Windows not to do that to its execution speed; when the
//! last one is dropped, the choice goes back to the system. macOS and Linux have no such call here:
//! on them this module does nothing.
//!
//! This module is the foreign-function boundary to the operating system's process power
//! settings. The call is `SetProcessInformation` with `ProcessPowerThrottling`, as the Windows
//! API documentation gives it.

use std::sync::Mutex;

/// The holds alive in this process. The lock stays taken while the choice is sent, so the choices
/// reach the system in the order of the counts.
static HOLDS: Mutex<usize> = Mutex::new(0);

/// Holds the process at full speed while it lives.
pub(crate) struct FullSpeed(());

impl FullSpeed {
    /// Takes a hold for one run.
    pub(crate) fn hold() -> FullSpeed {
        let mut holds = HOLDS.lock().expect("the hold count lock is not poisoned");
        if *holds == 0 {
            ask_for_full_speed(true);
        }
        *holds += 1;
        FullSpeed(())
    }
}

impl Drop for FullSpeed {
    fn drop(&mut self) {
        let mut holds = HOLDS.lock().expect("the hold count lock is not poisoned");
        *holds -= 1;
        if *holds == 0 {
            ask_for_full_speed(false);
        }
    }
}

/// Opts the process out of execution speed throttling when `on`, else leaves the choice to the
/// system. A refusal is logged and changes nothing else.
#[cfg(windows)]
fn ask_for_full_speed(on: bool) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetProcessInformation,
    };
    // A bit in the control mask takes the choice from the system, and the same bit clear in the
    // state mask turns throttling off. Both masks clear give the choice back.
    let choice = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: 0,
    };
    // SAFETY: the handle is the current process's pseudo handle, and the pointer and the size
    // are those of the structure this information class reads, which outlives the call.
    let set = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const choice).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if set == 0 {
        tracing::warn!(
            error = %std::io::Error::last_os_error(),
            full_speed = on,
            "the system refused the process's execution speed choice"
        );
    }
}

/// Does nothing: only Windows is asked.
#[cfg(not(windows))]
fn ask_for_full_speed(_on: bool) {}

/// The execution-speed bit of the control mask and of the state mask the system reports for this
/// process.
#[cfg(all(test, windows))]
pub(crate) fn throttling_choice() -> (u32, u32) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling,
    };
    let mut choice = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    // SAFETY: the handle is the current process's pseudo handle, and the pointer and the size
    // are those of the structure this information class fills, which outlives the call.
    let read = unsafe {
        GetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw mut choice).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    assert_ne!(read, 0, "{}", std::io::Error::last_os_error());
    (
        choice.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        choice.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    )
}
