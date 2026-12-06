// SPDX-License-Identifier: GPL-3.0-only
//! The saved view of a document: which of the seven cameras is active, every camera's pose and the
//! display mode.
//!
//! The types hold plain numbers so a headless reader can use them. [`ViewState::from_parts`] is the
//! checked path for data read from a file; the setters trust poses built from camera maths.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_4, PI};

use glam::DVec3;

#[cfg(test)]
mod tests;

/// The relative cross-product length at or below which an up direction counts as parallel to the
/// view direction.
const PARALLEL_TOLERANCE: f64 = 1e-9;

/// One of the seven cameras of a view.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::ViewCamera;;
///
/// assert_eq!(ViewCamera::ALL.len(), 7);
/// assert!(ViewCamera::Free.id() == "free");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViewCamera {
    /// The free camera; perspective or orthographic.
    Free,
    /// The camera looking down.
    Top,
    /// The camera looking up.
    Bottom,
    /// The camera looking at the front.
    Front,
    /// The camera looking at the back.
    Back,
    /// The camera looking at the left side.
    Left,
    /// The camera looking at the right side.
    Right,
}

impl ViewCamera {
    /// Every camera, in declaration order.
    pub const ALL: [ViewCamera; 7] = [
        ViewCamera::Free,
        ViewCamera::Top,
        ViewCamera::Bottom,
        ViewCamera::Front,
        ViewCamera::Back,
        ViewCamera::Left,
        ViewCamera::Right,
    ];

    /// The id stored in files.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::ViewCamera;
    ///
    /// assert_eq!(ViewCamera::Top.id(), "top");
    /// ```
    pub fn id(self) -> &'static str {
        match self {
            ViewCamera::Free => "free",
            ViewCamera::Top => "top",
            ViewCamera::Bottom => "bottom",
            ViewCamera::Front => "front",
            ViewCamera::Back => "back",
            ViewCamera::Left => "left",
            ViewCamera::Right => "right",
        }
    }

    /// The camera with the given file id, or `None` for an unknown id.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::ViewCamera;
    ///
    /// assert_eq!(ViewCamera::from_id("left"), Some(ViewCamera::Left));
    /// assert_eq!(ViewCamera::from_id("side"), None);
    /// ```
    pub fn from_id(id: &str) -> Option<ViewCamera> {
        ViewCamera::ALL.into_iter().find(|camera| camera.id() == id)
    }

    /// Whether this is one of the six side cameras, which are always orthographic.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::ViewCamera;
    ///
    /// assert!(ViewCamera::Back.is_side());
    /// assert!(!ViewCamera::Free.is_side());
    /// ```
    pub fn is_side(self) -> bool {
        self != ViewCamera::Free
    }
}

/// How a camera projects the scene.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::Projection;;
///
/// let projection = Projection::Orthographic { height: 2000.0 };
/// assert!(matches!(projection, Projection::Orthographic { .. }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Perspective projection.
    Perspective {
        /// The vertical field of view, in radians.
        fov_y: f64,
    },
    /// Orthographic projection.
    Orthographic {
        /// The height of the view volume, in millimetres.
        height: f64,
    },
}

/// Why a camera pose is not usable.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::{CameraPose, PoseFault};;
///
/// let mut pose = CameraPose::free_default();
/// pose.up = glam::DVec3::ZERO;
/// assert_eq!(pose.check(), Err(PoseFault::BadUp));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PoseFault {
    /// A coordinate or the projection value is not finite.
    #[error("a camera value is not a finite number")]
    NotFinite,
    /// The eye and the target are the same point.
    #[error("the camera eye is at its target")]
    EyeAtTarget,
    /// The up direction has no length or is parallel to the view direction.
    #[error("the camera up direction is zero or parallel to the view direction")]
    BadUp,
    /// The vertical field of view is not between 0 and pi radians, exclusive.
    #[error("the vertical field of view is not between 0 and pi radians")]
    BadFieldOfView,
    /// The orthographic height is not above zero.
    #[error("the orthographic height is not above zero")]
    BadHeight,
}

/// Where a camera stands and how it projects.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::CameraPose;;
///
/// let pose = CameraPose::free_default();
/// assert_eq!(pose.eye, glam::DVec3::new(0.0, 1000.0, 2000.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// The eye position, in millimetres.
    pub eye: DVec3,
    /// The point looked at, in millimetres.
    pub target: DVec3,
    /// The up direction; any length above zero.
    pub up: DVec3,
    /// The point the camera orbits, in millimetres.
    pub pivot: DVec3,
    /// The projection.
    pub projection: Projection,
}

impl CameraPose {
    /// The pose of a new free camera: eye (0, 1000, 2000) mm, target at the origin, up +Y, pivot at
    /// the origin, a 45 degree vertical field of view.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::CameraPose;
    ///
    /// assert_eq!(CameraPose::free_default().target, glam::DVec3::ZERO);
    /// ```
    pub fn free_default() -> CameraPose {
        CameraPose {
            eye: DVec3::new(0.0, 1000.0, 2000.0),
            target: DVec3::ZERO,
            up: DVec3::Y,
            pivot: DVec3::ZERO,
            projection: Projection::Perspective { fov_y: FRAC_PI_4 },
        }
    }

    /// Checks that the pose can drive a camera.
    ///
    /// # Errors
    ///
    /// Returns the first fault found, in the order of [`PoseFault`]'s variants.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{CameraPose, PoseFault};
    ///
    /// assert_eq!(CameraPose::free_default().check(), Ok(()));
    /// let mut pose = CameraPose::free_default();
    /// pose.eye = pose.target;
    /// assert_eq!(pose.check(), Err(PoseFault::EyeAtTarget));
    /// ```
    pub fn check(&self) -> Result<(), PoseFault> {
        let projection_value = match self.projection {
            Projection::Perspective { fov_y } => fov_y,
            Projection::Orthographic { height } => height,
        };
        let points_finite = [self.eye, self.target, self.up, self.pivot]
            .iter()
            .all(|point| point.is_finite());
        if !points_finite || !projection_value.is_finite() {
            return Err(PoseFault::NotFinite);
        }
        if self.eye == self.target {
            return Err(PoseFault::EyeAtTarget);
        }
        let view = self.target - self.eye;
        let up_length = self.up.length();
        if up_length == 0.0
            || self.up.cross(view).length() <= PARALLEL_TOLERANCE * up_length * view.length()
        {
            return Err(PoseFault::BadUp);
        }
        match self.projection {
            Projection::Perspective { fov_y } if !(fov_y > 0.0 && fov_y < PI) => {
                Err(PoseFault::BadFieldOfView)
            }
            Projection::Orthographic { height } if height <= 0.0 => Err(PoseFault::BadHeight),
            _ => Ok(()),
        }
    }
}

/// How the scene is shaded.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::DisplayMode;;
///
/// assert_eq!(DisplayMode::ALL.len(), 3);
/// assert_eq!(DisplayMode::Wireframe.id(), "wireframe");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayMode {
    /// Edges only.
    Wireframe,
    /// Plain colours with no light.
    Shaded,
    /// Diffuse shading from a light at the camera.
    Lit,
}

impl DisplayMode {
    /// Every mode, in declaration order.
    pub const ALL: [DisplayMode; 3] = [
        DisplayMode::Wireframe,
        DisplayMode::Shaded,
        DisplayMode::Lit,
    ];

    /// The id stored in files.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::DisplayMode;
    ///
    /// assert_eq!(DisplayMode::Lit.id(), "lit");
    /// ```
    pub fn id(self) -> &'static str {
        match self {
            DisplayMode::Wireframe => "wireframe",
            DisplayMode::Shaded => "shaded",
            DisplayMode::Lit => "lit",
        }
    }

    /// The mode with the given file id, or `None` for an unknown id.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::DisplayMode;
    ///
    /// assert_eq!(DisplayMode::from_id("shaded"), Some(DisplayMode::Shaded));
    /// assert_eq!(DisplayMode::from_id("flat"), None);
    /// ```
    pub fn from_id(id: &str) -> Option<DisplayMode> {
        DisplayMode::ALL.into_iter().find(|mode| mode.id() == id)
    }
}

/// Why a set of parts is not a view state.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::{DisplayMode, ViewCamera, ViewState, ViewStateError};;
///
/// let cameras = std::collections::BTreeMap::new();
/// let result = ViewState::from_parts(ViewCamera::Free, cameras, DisplayMode::Lit);
/// assert_eq!(result, Err(ViewStateError::MissingCamera(ViewCamera::Free)));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ViewStateError {
    /// The free camera, or the active camera, has no pose.
    #[error("the {} camera has no pose", .0.id())]
    MissingCamera(ViewCamera),
    /// A side camera has a perspective projection.
    #[error("the {} camera is a side camera and must be orthographic", .0.id())]
    SideNotOrthographic(ViewCamera),
    /// A camera's pose fails its check.
    #[error("the {} camera pose is unusable: {fault}", camera.id())]
    Pose {
        /// The camera whose pose failed.
        camera: ViewCamera,
        /// What is wrong with the pose.
        fault: PoseFault,
    },
}

/// The saved view of a document. It always holds a pose for the free camera and for the active
/// camera.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::ViewState;;
///
/// let state = ViewState::new();
/// assert!(state.pose(state.active()).is_some());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
    /// The active camera.
    active: ViewCamera,
    /// The pose of every camera used so far, always including `Free` and `active`.
    cameras: BTreeMap<ViewCamera, CameraPose>,
    /// The display mode.
    display: DisplayMode,
}

impl Default for ViewState {
    /// Same as [`ViewState::new`].
    fn default() -> ViewState {
        ViewState::new()
    }
}

impl ViewState {
    /// A new state: the free camera at its default pose, lit.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{DisplayMode, ViewCamera, ViewState};
    ///
    /// let state = ViewState::new();
    /// assert_eq!(state.active(), ViewCamera::Free);
    /// assert_eq!(state.display(), DisplayMode::Lit);
    /// ```
    pub fn new() -> ViewState {
        let mut cameras = BTreeMap::new();
        cameras.insert(ViewCamera::Free, CameraPose::free_default());
        ViewState {
            active: ViewCamera::Free,
            cameras,
            display: DisplayMode::Lit,
        }
    }

    /// Builds a state from parts read from a file.
    ///
    /// # Errors
    ///
    /// Fails with [`ViewStateError::MissingCamera`] when the free or the active camera has no
    /// pose, with [`ViewStateError::SideNotOrthographic`] for a side camera with a perspective
    /// projection, and with [`ViewStateError::Pose`] for the first camera, in `ViewCamera` order,
    /// whose pose fails its check.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use seamwright_doc::view::{CameraPose, DisplayMode, ViewCamera, ViewState};
    ///
    /// let mut cameras = BTreeMap::new();
    /// cameras.insert(ViewCamera::Free, CameraPose::free_default());
    /// let state = ViewState::from_parts(ViewCamera::Free, cameras, DisplayMode::Shaded).unwrap();
    /// assert_eq!(state.display(), DisplayMode::Shaded);
    /// ```
    pub fn from_parts(
        active: ViewCamera,
        cameras: BTreeMap<ViewCamera, CameraPose>,
        display: DisplayMode,
    ) -> Result<ViewState, ViewStateError> {
        for required in [ViewCamera::Free, active] {
            if !cameras.contains_key(&required) {
                return Err(ViewStateError::MissingCamera(required));
            }
        }
        for (&camera, pose) in &cameras {
            if camera.is_side() && matches!(pose.projection, Projection::Perspective { .. }) {
                return Err(ViewStateError::SideNotOrthographic(camera));
            }
        }
        for (&camera, pose) in &cameras {
            pose.check()
                .map_err(|fault| ViewStateError::Pose { camera, fault })?;
        }
        Ok(ViewState {
            active,
            cameras,
            display,
        })
    }

    /// The active camera.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{ViewCamera, ViewState};
    ///
    /// assert_eq!(ViewState::new().active(), ViewCamera::Free);
    /// ```
    pub fn active(&self) -> ViewCamera {
        self.active
    }

    /// The pose of the active camera.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{CameraPose, ViewState};
    ///
    /// assert_eq!(*ViewState::new().active_pose(), CameraPose::free_default());
    /// ```
    pub fn active_pose(&self) -> &CameraPose {
        &self.cameras[&self.active]
    }

    /// The pose of a camera, or `None` for a side camera never used.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{ViewCamera, ViewState};
    ///
    /// assert!(ViewState::new().pose(ViewCamera::Top).is_none());
    /// ```
    pub fn pose(&self, camera: ViewCamera) -> Option<&CameraPose> {
        self.cameras.get(&camera)
    }

    /// Every camera that has a pose, in `ViewCamera` order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::ViewState;
    ///
    /// assert_eq!(ViewState::new().cameras().count(), 1);
    /// ```
    pub fn cameras(&self) -> impl Iterator<Item = (ViewCamera, &CameraPose)> {
        self.cameras.iter().map(|(camera, pose)| (*camera, pose))
    }

    /// Makes a camera active and stores its pose. The pose is not checked.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{CameraPose, Projection, ViewCamera, ViewState};
    ///
    /// let mut state = ViewState::new();
    /// let mut pose = CameraPose::free_default();
    /// pose.projection = Projection::Orthographic { height: 2000.0 };
    /// state.set_active(ViewCamera::Front, pose);
    /// assert_eq!(state.active(), ViewCamera::Front);
    /// ```
    pub fn set_active(&mut self, camera: ViewCamera, pose: CameraPose) {
        self.cameras.insert(camera, pose);
        self.active = camera;
    }

    /// Stores a camera's pose without changing the active camera. The pose is not checked.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{CameraPose, ViewCamera, ViewState};
    ///
    /// let mut state = ViewState::new();
    /// let mut pose = CameraPose::free_default();
    /// pose.pivot = glam::DVec3::X;
    /// state.set_pose(ViewCamera::Free, pose);
    /// assert_eq!(state.pose(ViewCamera::Free), Some(&pose));
    /// ```
    pub fn set_pose(&mut self, camera: ViewCamera, pose: CameraPose) {
        self.cameras.insert(camera, pose);
    }

    /// The display mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{DisplayMode, ViewState};
    ///
    /// assert_eq!(ViewState::new().display(), DisplayMode::Lit);
    /// ```
    pub fn display(&self) -> DisplayMode {
        self.display
    }

    /// Sets the display mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::view::{DisplayMode, ViewState};
    ///
    /// let mut state = ViewState::new();
    /// state.set_display(DisplayMode::Wireframe);
    /// assert_eq!(state.display(), DisplayMode::Wireframe);
    /// ```
    pub fn set_display(&mut self, mode: DisplayMode) {
        self.display = mode;
    }
}
