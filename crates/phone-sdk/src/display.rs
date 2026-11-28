//! Route orientation and a single phone-surface geometry policy.
//!
//! An orientation observation describes where the portrait steering edge is
//! physically located. Width/height alone never selects a left or right edge.
//! Portrait-only pages keep their native portrait coordinate system through a
//! layout transform; eligible pages consume the host's landscape dimensions.
use crate::session::Session;
use phone_controls::ApplicationBarPlacement;
use phone_host::{platform::HostMode, DisplayOrientation, HostPlatform};
use phone_state::PhoneViewModel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageOrientations {
    /// Start, app lists, Panorama and ordinary SDK pages use portrait by default.
    #[default]
    Portrait,
    /// Opt in only after the page's content and commands support both axes.
    PortraitOrLandscape,
}

/// Screen coordinates are native UI coordinates, before `rotation_degrees`.
/// The shell applies the transform to chrome, pages and input as one subtree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhoneLayout {
    pub width: f64,
    pub height: f64,
    pub desktop_frame: bool,
    pub rotation_degrees: f64,
    pub application_bar: ApplicationBarPlacement,
}

impl PhoneLayout {
    pub fn is_landscape(self) -> bool {
        self.application_bar != ApplicationBarPlacement::Bottom
    }

    pub fn page_width(self) -> f64 {
        self.width - if self.is_landscape() { 54.0 } else { 0.0 }
    }

    pub fn page_height(self) -> f64 {
        self.height - 26.0 - if self.is_landscape() { 0.0 } else { 54.0 }
    }
}

/// Resolve a route using the same registry policy the shell uses. Dialogs and
/// lock overlays keep the orientation of their route unless the shell supplies
/// an explicit portrait takeover; this function has no rendering side effects.
pub fn route_layout(vm: &PhoneViewModel, ui: &Session) -> PhoneLayout {
    let orientations = if ui.locked.get() {
        PageOrientations::Portrait
    } else {
        ui.registry().orientations(&vm.route(), ui)
    };
    resolve_layout(vm, orientations)
}

pub fn resolve_layout(vm: &PhoneViewModel, orientations: PageOrientations) -> PhoneLayout {
    let (width, height) = vm.viewport();
    let host = vm.platform_state();
    let environment = vm.environment();
    let handheld = matches!(host.platform, HostPlatform::Android | HostPlatform::Ios)
        || environment.display_is_handheld == Some(true);
    let desktop = width > 600.0 && host.mode == HostMode::App && !handheld;
    if desktop {
        return PhoneLayout {
            width: 400.0,
            height: (height - 86.0).clamp(540.0, 820.0),
            desktop_frame: true,
            rotation_degrees: 0.0,
            application_bar: ApplicationBarPlacement::Bottom,
        };
    }
    let mut layout = PhoneLayout {
        width: width.max(280.0),
        height: height.max(280.0),
        desktop_frame: false,
        rotation_degrees: 0.0,
        application_bar: ApplicationBarPlacement::Bottom,
    };
    // Resize and orientation callbacks may arrive separately. Ignore an
    // observation from the previous axis until its viewport catches up.
    let orientation = environment.display_orientation.filter(|orientation| {
        matches!(
            orientation,
            DisplayOrientation::LandscapeLeft | DisplayOrientation::LandscapeRight
        ) == (width > height)
    });
    match orientation {
        Some(DisplayOrientation::LandscapeLeft | DisplayOrientation::LandscapeRight) => {
            let left = orientation == Some(DisplayOrientation::LandscapeLeft);
            if orientations == PageOrientations::PortraitOrLandscape {
                layout.application_bar = if left {
                    ApplicationBarPlacement::Left
                } else {
                    ApplicationBarPlacement::Right
                };
            } else {
                std::mem::swap(&mut layout.width, &mut layout.height);
                layout.rotation_degrees = if left { 90.0 } else { -90.0 };
            }
        }
        Some(DisplayOrientation::PortraitFlipped) => layout.rotation_degrees = 180.0,
        _ => {}
    }
    layout
}

/// Shared geometry for SDK components, previews and shell gesture thresholds.
pub fn phone_size(vm: &PhoneViewModel) -> (f64, f64, bool) {
    let layout = crate::current_session().map_or_else(
        || resolve_layout(vm, PageOrientations::Portrait),
        |ui| route_layout(vm, &ui),
    );
    (layout.width, layout.height, layout.desktop_frame)
}

#[cfg(test)]
mod tests;
