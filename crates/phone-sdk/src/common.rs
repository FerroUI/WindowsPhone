use ferroui_base::layout::HorizontalAlignment as H;
use ferroui_base::media::{FontWeight, TextWrapping};
use ferroui_controls::primitives::ScrollBarVisibility;
use ferroui_view::prelude::*;
use phone_controls::{icon, Icon};
use phone_domain::AppId;
use phone_state::PhoneViewModel;

pub fn fg(vm: &PhoneViewModel) -> String {
    vm.data().settings.foreground().into()
}
pub fn bg(vm: &PhoneViewModel) -> String {
    vm.data().settings.background().into()
}
pub fn accent(vm: &PhoneViewModel) -> String {
    vm.data().settings.accent.clone()
}

pub fn text(value: &str, size: f64) -> Element {
    let size = size * phone_controls::text_scale();
    rsx! { TextBlock { text:value.to_owned(), font_size:size, font_weight:FontWeight::Light,text_wrapping:TextWrapping::Wrap } }
}
pub fn muted(value: &str, size: f64) -> Element {
    let size = size * phone_controls::text_scale();
    rsx! { TextBlock { text:value.to_owned(), font_size:size, foreground:phone_controls::secondary_color(),text_wrapping:TextWrapping::Wrap } }
}
pub fn scroll(content: Element) -> Element {
    rsx! { ScrollViewer { horizontal_scroll_bar_visibility:ScrollBarVisibility::Disabled,
    vertical_scroll_bar_visibility:ScrollBarVisibility::Hidden, {content} } }
}
/// A titled application page with an opaque command bar on the shell-resolved
/// steering edge. Expansion overlays the retained content instead of changing
/// its measure constraint or independent list scroll positions.
pub fn page(title: &str, body: Element, bar: Element) -> Element {
    content_page(titled_content(title, body), bar)
}

/// A titled page whose application bar carries its own mode/background policy.
/// Translucent or transparent bars overlay the complete content area; opaque
/// bars reserve their collapsed extent. Expanding a menu never changes either
/// page's measure constraint or scroll position.
pub fn page_with_app_bar(
    title: &str,
    body: Element,
    bar: phone_controls::ApplicationBar,
) -> Element {
    content_page_with_app_bar(titled_content(title, body), bar)
}

fn titled_content(title: &str, body: Element) -> Element {
    rsx! {Grid {row_definitions:"Auto,*",clip_to_bounds:true,
        TextBlock {text:title.to_uppercase(),font_size:phone_controls::FONT_NORMAL*phone_controls::text_scale(),
            font_weight:FontWeight::Normal,margin:(20.0,8.0,16.0,9.0)}
        Border {Grid.row:1,{body}}
    }}
}

/// Untitled application chrome, suitable for image/document viewers that own
/// the complete content area. Uses the same layout and dismissal contract as
/// `page`; a viewer must not manually assume that commands are always below it.
pub fn content_page(body: Element, bar: Element) -> Element {
    command_page(
        body,
        bar,
        false,
        phone_controls::ApplicationBarPresentation::default(),
    )
}

/// Untitled chrome with a typed application-bar presentation contract. Useful
/// for viewers or Panorama content that deliberately paints behind its bar.
/// Transparent paint does not make command targets click through to the page.
pub fn content_page_with_app_bar(body: Element, bar: phone_controls::ApplicationBar) -> Element {
    let presentation = bar.presentation();
    command_page(body, bar.into_element(), false, presentation)
}

/// Panorama supplies its own title. Its shell route normally requests portrait;
/// the control still honors an explicit side placement using Default rail size.
pub fn panorama_page(body: Element, bar: Element) -> Element {
    command_page(
        body,
        bar,
        true,
        phone_controls::ApplicationBarPresentation::default()
            .with_mode(phone_controls::ApplicationBarMode::Minimized),
    )
}

fn command_page(
    body: Element,
    bar: Element,
    panorama: bool,
    presentation: phone_controls::ApplicationBarPresentation,
) -> Element {
    use ferroui_base::layout::VerticalAlignment as V;
    use phone_controls::ApplicationBarPlacement;
    let placement = phone_controls::application_bar_placement();
    let extent = if matches!(bar, Element::Empty) {
        0.0
    } else {
        presentation.content_extent(placement)
    };
    let inset = match placement {
        ApplicationBarPlacement::Bottom => (0.0, 0.0, 0.0, extent),
        ApplicationBarPlacement::Left => (extent, 0.0, 0.0, 0.0),
        ApplicationBarPlacement::Right => (0.0, 0.0, extent, 0.0),
    };
    let dismiss = crate::current_session()
        .filter(|ui| ui.menu.get())
        .map(|ui| ui.menu);
    rsx! {Grid {name:if panorama {"PhonePanoramaPage"}else{"PhoneContentPage"},clip_to_bounds:true,
        Border {name:if panorama {"PhonePanoramaContent"}else{"PhonePageContent"},margin:inset,{body}}
        if let Some(menu)=dismiss {Button {key:"app-bar-dismiss",name:"AppBarDismiss",class:"phone-flat",
            horizontal_alignment:H::Stretch,vertical_alignment:V::Stretch,
            automation_properties_name:"Close application bar",background:"Transparent",
            on_click:move |event|{event.set_handled(true);menu.set(false);}}}
        Border {key:"app-bar-host",name:"PhoneAppBarHost",
            horizontal_alignment:match placement {
                ApplicationBarPlacement::Bottom=>H::Stretch,
                ApplicationBarPlacement::Left=>H::Left,
                ApplicationBarPlacement::Right=>H::Right,
            },
            vertical_alignment:if placement.is_landscape(){V::Stretch}else{V::Bottom},
            {bar}}
    }}
}

#[cfg(test)]
#[path = "common/layout_tests.rs"]
mod layout_tests;

#[cfg(test)]
#[path = "common/opacity_tests.rs"]
mod opacity_tests;

pub fn row(title: &str, subtitle: &str, on_click: impl Fn() + 'static) -> Element {
    rsx! { Button { class:"phone-flat", horizontal_alignment:H::Stretch, horizontal_content_alignment:H::Stretch,
        automation_properties_name:title, automation_properties_help_text:subtitle,
        padding:(20.0,12.0), min_height:66.0, on_click:move |_|on_click(),
        StackPanel {spacing:3.0,{text(title,26.0)} if !subtitle.is_empty() {{muted(subtitle,15.0)}}}
    } }
}
pub fn empty(title: &str, subtitle: &str) -> Element {
    rsx! { StackPanel {margin:(20.0,30.0),spacing:16.0,{text(title,30.0)}{muted(subtitle,18.0)}} }
}
pub fn title(value: &str) -> Element {
    rsx! {TextBlock{text:value.to_owned(),font_size:phone_controls::FONT_PAGE_TITLE*phone_controls::text_scale(),font_weight:FontWeight::SemiLight,margin:(18.0,0.0,0.0,18.0)}}
}

pub fn app_icon(app: AppId) -> Icon {
    match app {
        AppId::Phone => Icon::Phone,
        AppId::Messaging => Icon::Message,
        AppId::People => Icon::People,
        AppId::Outlook => Icon::Mail,
        AppId::Calendar => Icon::Calendar,
        AppId::Photos => Icon::Photos,
        AppId::Camera => Icon::Camera,
        AppId::InternetExplorer => Icon::Explorer,
        AppId::Music => Icon::Music,
        AppId::Video => Icon::Video,
        AppId::Games => Icon::Games,
        AppId::Store => Icon::Store,
        AppId::Settings => Icon::Settings,
        AppId::Alarms => Icon::Alarm,
        AppId::Calculator => Icon::Calculator,
        AppId::OneNote => Icon::Note,
        AppId::Maps => Icon::Maps,
        AppId::Cortana => Icon::Cortana,
        AppId::Weather => Icon::Weather,
        AppId::Files => Icon::Folder,
        AppId::Office => Icon::Office,
        AppId::BatterySaver => Icon::Battery,
        AppId::DataSense => Icon::Signal,
    }
}
pub fn app_square(app: AppId, size: f64, accent: &str) -> Element {
    let color = match app {
        AppId::Games | AppId::Office | AppId::OneNote | AppId::Music | AppId::Video => app.color(),
        _ => accent,
    };
    rsx! {Border{width:size,height:size,background:color,{icon(app_icon(app),size*0.56,"White")}}}
}
pub fn clock(vm: &PhoneViewModel) -> String {
    use chrono::{DateTime, Timelike};
    let date = DateTime::from_timestamp(vm.local_now(), 0).unwrap_or_default();
    if vm.data().settings.time_24h {
        format!("{:02}:{:02}", date.hour(), date.minute())
    } else {
        format!(
            "{}:{:02}",
            if date.hour() % 12 == 0 {
                12
            } else {
                date.hour() % 12
            },
            date.minute()
        )
    }
}

/// Phone content viewport, shared by application layout and the system shell.
pub fn phone_size(vm: &PhoneViewModel) -> (f64, f64, bool) {
    crate::display::phone_size(vm)
}
