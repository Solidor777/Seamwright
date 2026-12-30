// SPDX-License-Identifier: GPL-3.0-only
//! The conjugate gradient solve on a graphics card, in 32-bit numbers, with the residual and the
//! correction of each piece in 64-bit on the processor.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use seamwright_doc::{Message, ParamName, Value};

use crate::cloth_solver::MachineTest;
use crate::sim_mod::qn;
use device::{CardDevice, CardError};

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

/// The message of a card that failed with the device's text `detail`, which is also logged.
fn card_failed(detail: String) -> Message {
    tracing::warn!(%detail, "the graphics card failed");
    let name = ParamName::new("detail").expect("detail is a parameter name");
    Message::new(qn(MSG_CARD_FAILED)).with_arg(name, Value::Text(detail))
}

/// The graphics card of the machine, with the one device every run shares.
///
/// The card creates no instance and asks for no adapter of its own: creating and releasing those
/// on one thread while another does the same can fault inside a graphics driver, so it solves on
/// the adapters it is offered.
pub(crate) struct GraphicsCard {
    /// The adapters offered, in the order offered.
    adapters: OnceLock<Vec<wgpu::Adapter>>,
    /// The device, once opened.
    device: Mutex<Option<Arc<CardDevice>>>,
}

impl GraphicsCard {
    /// The machine's card, with no adapter offered and no device opened yet.
    pub(crate) fn new() -> GraphicsCard {
        GraphicsCard {
            adapters: OnceLock::new(),
            device: Mutex::new(None),
        }
    }

    /// Takes the adapters the card may solve on. The first offer is kept.
    pub(crate) fn offer(&self, adapters: &[wgpu::Adapter]) {
        self.adapters.get_or_init(|| adapters.to_vec());
    }

    /// The first discrete adapter offered, else the first other hardware adapter. A software
    /// adapter runs the kernels on the processor, slower than the processor's own solve, and the
    /// GL backend is not taken.
    fn adapter(&self) -> Option<&wgpu::Adapter> {
        let hardware = || {
            self.adapters.get().into_iter().flatten().filter(|adapter| {
                let info = adapter.get_info();
                info.device_type != wgpu::DeviceType::Cpu && info.backend != wgpu::Backend::Gl
            })
        };
        hardware()
            .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu)
            .or_else(|| hardware().next())
    }

    /// What the card's adapter allows, asked without opening a device. A discrete card suits the
    /// solve; with no hardware adapter offered it cannot run.
    pub(crate) fn machine_test(&self) -> MachineTest {
        match self.adapter().map(|adapter| adapter.get_info().device_type) {
            Some(wgpu::DeviceType::DiscreteGpu) => MachineTest::Suited,
            None => MachineTest::Unusable(Message::new(qn(MSG_NO_CARD))),
            Some(_) => MachineTest::Usable,
        }
    }

    /// A card whose device is `device`.
    #[cfg(test)]
    pub(crate) fn of(device: Arc<CardDevice>) -> GraphicsCard {
        GraphicsCard {
            adapters: OnceLock::new(),
            device: Mutex::new(Some(device)),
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
        let adapter = self
            .adapter()
            .ok_or_else(|| Message::new(qn(MSG_NO_CARD)))?;
        let device = Arc::new(CardDevice::open(adapter).map_err(card_failed)?);
        *shared = Some(Arc::clone(&device));
        Ok(device)
    }

    /// Drops the shared device, so that the next call of `device` opens a new one.
    fn forget(&self) {
        *self.device.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// The graphics card as one run uses it.
///
/// Every user of the card in a run shares one of these, so that after a failure none of them asks
/// the card again in that run and the run has one reason to report.
pub(crate) struct CardRun {
    /// The card.
    card: Arc<GraphicsCard>,
    /// Why the card is not used any more, once it has failed.
    failure: OnceLock<Message>,
}

impl CardRun {
    /// The use of `card` by a run that has met no failure.
    pub(crate) fn new(card: Arc<GraphicsCard>) -> CardRun {
        CardRun {
            card,
            failure: OnceLock::new(),
        }
    }

    /// The shared device. A device that cannot be opened is a failure of the run. After any
    /// failure this gives `CardError::Failed` without asking the card.
    pub(crate) fn device(&self) -> Result<Arc<CardDevice>, CardError> {
        // The reason is in `failure`, so the error carries no text.
        let failed = || CardError::Failed(String::new());
        if self.failure.get().is_some() {
            return Err(failed());
        }
        self.card.device().map_err(|message| {
            self.failure.get_or_init(|| message);
            failed()
        })
    }

    /// Records that the card failed with the device's text `detail`. The first failure of the
    /// run is kept and drops the shared device; a later one changes nothing.
    pub(crate) fn fail(&self, detail: String) {
        if self.failure.set(card_failed(detail)).is_ok() {
            self.card.forget();
        }
    }

    /// Why the card is not used any more, once it has failed.
    pub(crate) fn failure(&self) -> Option<&Message> {
        self.failure.get()
    }
}
