//! A single presentation contract for command paint and page reservation.
use super::APP_BAR_MINIMIZED_HEIGHT;
use crate::{APP_BAR_HEIGHT, ApplicationBarPlacement};
use ferroui_view::prelude::Element;

/// The extent to which an application bar returns after its menu closes.
/// Landscape always uses the default rail, as in the original phone API.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ApplicationBarMode {
    #[default]
    Default,
    Minimized,
}

/// Application-bar background and layout policy. This is deliberately separate
/// from Visual.Opacity: command ink and touch targets always remain opaque.
///
/// Microsoft's ApplicationBar.Opacity contract reserves the collapsed extent
/// at 1.0 and overlays the page for every value below 1.0:
/// <https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff403086(v=vs.105)>.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ApplicationBarPresentation {
    mode: ApplicationBarMode,
    background_opacity: f64,
}

impl Default for ApplicationBarPresentation {
    fn default() -> Self {
        Self {
            mode: ApplicationBarMode::Default,
            background_opacity: 1.0,
        }
    }
}

impl ApplicationBarPresentation {
    pub fn with_mode(mut self, mode: ApplicationBarMode) -> Self {
        self.mode = mode;
        self
    }

    /// Finite values are clamped to [0, 1]. Nonfinite input falls back to the
    /// ordinary opaque bar, never an invalid brush or an unusable layout.
    pub fn with_background_opacity(mut self, opacity: f64) -> Self {
        self.background_opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    pub fn mode(self) -> ApplicationBarMode {
        self.mode
    }

    pub fn background_opacity(self) -> f64 {
        self.background_opacity
    }

    /// The collapsed portrait extent, or the default extent at either side.
    pub fn collapsed_extent(self, placement: ApplicationBarPlacement) -> f64 {
        if self.mode == ApplicationBarMode::Minimized && !placement.is_landscape() {
            APP_BAR_MINIMIZED_HEIGHT
        } else {
            APP_BAR_HEIGHT
        }
    }

    /// Layout reservation never depends on menu expansion. High contrast uses
    /// an opaque surface and its corresponding inset as an accessibility
    /// adaptation; disabling high contrast restores the requested policy.
    pub fn content_extent(self, placement: ApplicationBarPlacement) -> f64 {
        if self.background_opacity == 1.0 || crate::palette().high_contrast {
            self.collapsed_extent(placement)
        } else {
            0.0
        }
    }

    pub(super) fn surface_opacity(self, expanded: bool, high_contrast: bool) -> f64 {
        // Keep expanded captions/menu commands legible over arbitrary page
        // content. This changes paint only: content_extent still describes the
        // collapsed policy. Exact original expanded brushes remain unverified.
        if expanded || high_contrast {
            1.0
        } else {
            self.background_opacity
        }
    }
}

/// A declarative application bar with its layout policy attached. SDK page
/// helpers consume this descriptor once, so the painted surface and reserved
/// page extent cannot accidentally use different opacity or mode values.
#[derive(Clone)]
pub struct ApplicationBar {
    actions: Vec<Element>,
    expanded: bool,
    secondary: Vec<Element>,
    presentation: ApplicationBarPresentation,
}

impl ApplicationBar {
    pub fn new(actions: Vec<Element>, expanded: bool, secondary: Vec<Element>) -> Self {
        Self {
            actions,
            expanded,
            secondary,
            presentation: ApplicationBarPresentation::default(),
        }
    }

    pub fn with_presentation(mut self, presentation: ApplicationBarPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    pub fn with_mode(mut self, mode: ApplicationBarMode) -> Self {
        self.presentation = self.presentation.with_mode(mode);
        self
    }

    pub fn with_background_opacity(mut self, opacity: f64) -> Self {
        self.presentation = self.presentation.with_background_opacity(opacity);
        self
    }

    /// Append native text commands with the original lowercase presentation.
    /// Existing arbitrary secondary Elements retain their own content policy.
    pub fn with_menu_items(
        mut self,
        items: impl IntoIterator<Item = super::ApplicationBarMenuItem>,
    ) -> Self {
        self.secondary.extend(items.into_iter().map(Element::from));
        self
    }

    pub fn presentation(&self) -> ApplicationBarPresentation {
        self.presentation
    }

    /// Render a standalone bar. When hosted on a phone page, pass the
    /// descriptor to the SDK's page helpers instead to retain its layout policy.
    pub fn into_element(self) -> Element {
        super::app_bar_with_presentation(
            self.actions,
            self.expanded,
            self.secondary,
            self.presentation,
        )
    }
}

impl From<ApplicationBar> for Element {
    fn from(bar: ApplicationBar) -> Self {
        bar.into_element()
    }
}
