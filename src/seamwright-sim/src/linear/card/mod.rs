// SPDX-License-Identifier: GPL-3.0-only
//! The conjugate gradient solve on a graphics card, in 32-bit numbers, with the residual and the
//! correction of each piece in 64-bit on the processor.

use std::sync::{Arc, Mutex, PoisonError};

use seamwright_doc::{Message, ParamName, Value};

use crate::cloth_solver::MachineTest;
use crate::sim_mod::qn;
use device::{CardDevice, block_on};

pub(crate) mod device;
mod refine;
mod rows;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use refine::CardCg;
#[cfg(test)]
pub(crate) use refine::card_tolerance;

/// The message key for a machine with no graphics card to solve on.
pub(crate) const MSG_NO_CARD: &str = "sim.no_graphics_card";

/// The message key for a graphics card that failed; its argument `detail` is the device's text.
pub(crate) const MSG_CARD_FAILED: &str = "sim.graphics_card_failed";

/// The message of a card that failed with the device's text `detail`.
fn card_failed(detail: String) -> Message {
    let name = ParamName::new("detail").expect("detail is a parameter name");
    Message::new(qn(MSG_CARD_FAILED)).with_arg(name, Value::Text(detail))
}

/// The fastest adapter of the machine's primary graphics interfaces, if it has one.
fn best_adapter() -> Option<wgpu::Adapter> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..wgpu::RequestAdapterOptions::default()
    };
    block_on(instance.request_adapter(&options)).ok()
}

/// A device on the adapter of `best_adapter`.
fn open_best() -> Result<CardDevice, Message> {
    match best_adapter() {
        // A software adapter runs the kernels on the processor, slower than the processor's own
        // solve.
        Some(adapter) if adapter.get_info().device_type != wgpu::DeviceType::Cpu => {
            CardDevice::open(&adapter).map_err(card_failed)
        }
        _ => Err(Message::new(qn(MSG_NO_CARD))),
    }
}

/// The graphics card of the machine, with the one device every run shares.
pub(crate) struct GraphicsCard {
    /// The device, once opened.
    device: Mutex<Option<Arc<CardDevice>>>,
}

impl GraphicsCard {
    /// The machine's card, with no device opened yet.
    pub(crate) fn new() -> GraphicsCard {
        GraphicsCard {
            device: Mutex::new(None),
        }
    }

    /// What the machine's adapter allows, asked without opening a device. A discrete card suits
    /// the solve; a software adapter and a machine with no adapter cannot run it.
    pub(crate) fn machine_test(&self) -> MachineTest {
        match best_adapter().map(|adapter| adapter.get_info().device_type) {
            Some(wgpu::DeviceType::DiscreteGpu) => MachineTest::Suited,
            None | Some(wgpu::DeviceType::Cpu) => {
                MachineTest::Unusable(Message::new(qn(MSG_NO_CARD)))
            }
            Some(_) => MachineTest::Usable,
        }
    }

    /// A card whose device is `device`.
    #[cfg(test)]
    pub(crate) fn of(device: CardDevice) -> GraphicsCard {
        GraphicsCard {
            device: Mutex::new(Some(Arc::new(device))),
        }
    }

    /// Destroys the shared device, if one is open.
    #[cfg(test)]
    pub(crate) fn lose_device(&self) {
        let shared = self.device.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(device) = shared.as_ref() {
            device.destroy();
        }
    }

    /// The shared device, opened at the first call.
    fn device(&self) -> Result<Arc<CardDevice>, Message> {
        let mut shared = self.device.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(device) = shared.as_ref() {
            return Ok(Arc::clone(device));
        }
        let device = Arc::new(open_best()?);
        *shared = Some(Arc::clone(&device));
        Ok(device)
    }

    /// Drops the shared device, so that the next call of `device` opens a new one.
    fn forget(&self) {
        *self.device.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}
