//! Text-only secondary commands have an explicit presentation contract. The
//! WP7 design guide, printed pp.194–195 (PDF spread98), uses lowercase command
//! text; the later WP8 Application Bar docs specify automatic lowercase:
//! <https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff431813(v=vs.105)>.
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_base::media::TextWrapping;
use ferroui_view::prelude::*;
use std::rc::Rc;

/// A native application-bar text command. The label is rendered in lowercase;
/// arbitrary Elements passed to the compatibility API are left untouched.
#[derive(Clone)]
pub struct ApplicationBarMenuItem {
    label: String,
    id: Option<String>,
    enabled: bool,
    invoke: Rc<dyn Fn()>,
}

impl ApplicationBarMenuItem {
    pub fn new(label: impl Into<String>, invoke: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            id: None,
            enabled: true,
            invoke: Rc::new(invoke),
        }
    }

    /// Keep a command's native identity when its label or surrounding menu
    /// changes. The ID is also exposed as its control name for diagnostics.
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn into_element(self) -> Element {
        let label = self.label.to_lowercase();
        let invoke = self.invoke;
        let mut command = button()
            .class("phone-flat")
            .class("phone-app-bar-menu-item")
            .min_height(crate::MIN_TOUCH_TARGET)
            .is_enabled(self.enabled)
            .horizontal_content_alignment(H::Left)
            .vertical_content_alignment(V::Center)
            .automation_properties_name(label.clone())
            .with(|button| crate::attach_press_tilt(button, || true))
            .on_click(move |event| {
                event.set_handled(true);
                invoke();
            })
            .child(rsx! {TextBlock {
                text:label,font_size:22.0*crate::text_scale(),text_wrapping:TextWrapping::Wrap
            }});
        if let Some(id) = self.id {
            command = command.key(id.clone()).name(id);
        }
        command.into()
    }
}

impl From<ApplicationBarMenuItem> for Element {
    fn from(item: ApplicationBarMenuItem) -> Self {
        item.into_element()
    }
}

/// Convenient text-menu path for callers that do not need an explicit ID or
/// enabled policy. The Button still owns keyboard, pointer and automation input.
pub fn app_bar_menu_item(label: impl Into<String>, invoke: impl Fn() + 'static) -> Element {
    ApplicationBarMenuItem::new(label, invoke).into_element()
}
