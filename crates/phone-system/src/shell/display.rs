//! Whole-surface orientation keeps native hit testing and visual layout aligned.
use super::*;
use phone_sdk::display::PhoneLayout;
use std::cell::Cell;

#[derive(Default)]
struct DisplayState {
    layout: Cell<Option<PhoneLayout>>,
}

pub(super) fn reconcile(ui: &Session, layout: PhoneLayout) {
    let previous = ui.state::<DisplayState>().layout.replace(Some(layout));
    let Some(previous) = previous.filter(|previous| *previous != layout) else {
        return;
    };
    // No pan, held tile, cached neighbor or outgoing capture owns coordinates
    // from the preceding viewport. Ordinary app controls retain their identity.
    gestures::cancel_for_display_change();
    ui.state::<crate::page_motion::NavigationMotion>().cancel();
    ui.state::<crate::previews::PreviewCache>().clear();
    if previous.rotation_degrees != layout.rotation_degrees
        || previous.application_bar != layout.application_bar
    {
        // Full-page native pickers belong to one orientation transaction.
        // Closing cancels their staged value, as Back would; expansion state
        // and application data are deliberately retained across orientation.
        phone_controls::close_phone_pickers();
    }
}

pub(super) fn orient(screen: Element, layout: PhoneLayout) -> Element {
    let transform: Rc<dyn ferroui_base::media::ITransform> =
        ferroui_base::media::RotateTransform::with_angle(layout.rotation_degrees).into();
    rsx! {LayoutTransformControl {
        name:"PhoneOrientationHost",layout_transform:Some(transform),
        horizontal_alignment:H::Center,vertical_alignment:V::Center,
        {screen}
    }}
}

#[cfg(test)]
mod tests;
