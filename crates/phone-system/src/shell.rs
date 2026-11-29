use crate::session::SystemSessionExt;
use crate::{
    app_list, common, dialogs, gestures, navigation, notifications, session::Session, start,
};
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_controls::{Application, Control};
use ferroui_view::prelude::*;
use phone_domain::Route;
use phone_state::PhoneViewModel;
use std::rc::Rc;

mod display;

pub fn phone_size(vm: &PhoneViewModel) -> (f64, f64, bool) {
    phone_sdk::display::phone_size(vm)
}

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    ui.reconcile_document(&vm);
    crate::hardware_input::reconcile(&vm, &ui);
    let route = vm.route();
    let locked = ui.locked.get() || route == Route::Lock;
    let screen_off = ui.screen_off.get();
    let restricted_camera = ui.restricted_camera.get() && ui.restricted_camera_is_current(&vm);
    let privacy = ui.state::<PrivacyState>();
    if privacy.locked.replace(locked) != locked && locked {
        vm.request(phone_state::HostRequest::StopCamera);
    }
    let alert = ui
        .state::<phone_alarm_service::AlarmState>()
        .active
        .get()
        .is_some();
    // Retire the covered app's contacts only when coverage changes. Repeating
    // this on every frame would cancel the newly visible volume/menu controls.
    let covers = u16::from(locked)
        | (u16::from(screen_off) << 1)
        | (u16::from(restricted_camera) << 2)
        | (u16::from(alert) << 3)
        | (u16::from(ui.state::<crate::hardware::HardwareState>().is_open()) << 4)
        | (u16::from(ui.notification_open.get()) << 5)
        | (u16::from(ui.switcher_open.get()) << 6)
        | (u16::from(ui.menu.get()) << 7)
        | (u16::from(ui.dialog.get().is_some()) << 8)
        | (u16::from(!vm.status().is_empty()) << 9);
    if privacy.covers.replace(covers) != covers {
        crate::gestures::cancel();
        phone_controls::cancel_application_bar_gestures();
    }
    let layout = phone_sdk::display::route_layout(&vm, &ui);
    let (width, height, desktop) = (layout.width, layout.height, layout.desktop_frame);
    let page_motion = ui.state::<crate::page_motion::NavigationMotion>();
    display::reconcile(&ui, layout);
    page_motion.reconcile_neighbor();
    let picker_open = phone_controls::has_open_phone_picker();
    let obscured = locked || alert || ui.preview_obscured(&route) || !vm.status().is_empty();
    // An app-local editor is excluded from previews, but it may own this
    // picker. Ordinary redraws must not dismiss the editor's staged selection.
    // Only leaving its route or an actual shell/privacy takeover does that.
    if page_motion.route_departing(&route) || ui.shell_obscured(&route) || !vm.status().is_empty() {
        phone_controls::close_phone_pickers();
        if !restricted_camera || screen_off || alert {
            phone_controls::cancel_application_bar_gestures();
        }
    }
    // Capture the old settled page before route cleanup changes any of its
    // native bindings. Covered pages never become a retiring image.
    let visit = page_motion.prepare(
        &route,
        width,
        height,
        vm.motion_enabled() && !obscured && !picker_open,
    );
    ui.state::<crate::previews::PreviewCache>().before_render(
        &route,
        ui.switcher_open.get_untracked() || route == Route::Switcher,
        &vm.recent_entries(),
    );
    ui.route_changed(&vm, &route);
    let registry = ui.registry();
    if let Some(app) = ui
        .foreground_route(&vm)
        .as_ref()
        .and_then(|route| registry.for_route(route))
    {
        if let Some(payload) = ui.take_activation(app.manifest.id) {
            if let Err(error) = registry.activate(&vm, &ui, app.manifest.id, payload) {
                vm.set_status(error);
            }
        }
    }
    phone_controls::set_phone_viewport(width, height);
    phone_controls::set_application_bar_placement(layout.application_bar);
    let data = vm.data();
    let accent = data.settings.accent.clone();
    let dark = data.settings.dark || data.settings.high_contrast;
    phone_controls::set_high_contrast(data.settings.high_contrast);
    phone_controls::set_motion_enabled(vm.motion_enabled());
    ui.live_clock_enabled.set(vm.live_tiles_enabled());
    let text_scale = data.settings.text_scale;
    drop(data);
    phone_controls::set_text_scale(text_scale);
    if let Some(app) = Application::current() {
        phone_controls::set_palette(&app, &accent, !dark);
    }
    let background = common::bg(&vm);
    let attach_vm = vm.clone();
    let attach_ui = ui.clone();
    let dismiss_status = vm.clone();
    let outgoing_motion = page_motion.clone();
    let neighbor_motion = page_motion.clone();
    let neighbor_stage_motion = page_motion.clone();
    let neighbor_unload_motion = page_motion.clone();
    // Restoration resets navigation's loaded-page visit even when the route
    // stays on Start. Remount that document's page so Loaded registers its new
    // capture source; ordinary revisions keep their native controls and state.
    let page_key = format!("page-{}-{route:?}", vm.document_epoch());
    let side = layout.is_landscape();
    let nav_column = match layout.application_bar {
        phone_controls::ApplicationBarPlacement::Left => 0,
        phone_controls::ApplicationBarPlacement::Right => 2,
        phone_controls::ApplicationBarPlacement::Bottom => 1,
    };
    let columns = match layout.application_bar {
        phone_controls::ApplicationBarPlacement::Left => "54,*,0",
        phone_controls::ApplicationBarPlacement::Right => "0,*,54",
        phone_controls::ApplicationBarPlacement::Bottom => "0,*,0",
    };
    let screen = rsx! {Grid{name:"PhoneScreen",width:width,height:height,
        column_definitions:columns,row_definitions:if side {"26,*,0"} else {"26,*,54"},background:background.as_str(),clip_to_bounds:true,
        with:move |root| {
            attach_ui.state::<crate::previews::PreviewCache>().attach(root);
            gestures::attach(root,attach_vm.clone(),attach_ui.clone());
        },
        Border{Grid.column:1,is_enabled:!alert && !restricted_camera && !screen_off,{navigation::status(vm.clone(),ui.clone())}}
        Border{Grid.row:1,Grid.column:1,name:"PhonePage",key:page_key,clip_to_bounds:true,
            is_visible:!ui.locked.get(),is_enabled:!ui.locked.get() && !alert,
            on_loaded:move |event|if let Some(control)=event.source().and_then(|source|source.cast::<Control>()){
                page_motion.loaded(&control,visit);
            },
            {match &route {
                Route::Start|Route::Folder(_)=>start::view(vm.clone(),ui.clone()),
                Route::Apps=>app_list::view(vm.clone(),ui.clone()),
                Route::Search=>ui.registry().view(vm.clone(),ui.clone()),
                Route::Lock=>navigation::lock(vm.clone(),ui.clone()),
                Route::Notifications=>notifications::view(vm.clone(),ui.clone()),
                Route::Switcher=>navigation::switcher(vm.clone(),ui.clone(),false),
                _=>ui.registry().view(vm.clone(),ui.clone()),
            }}
        }
        Border{Grid.row:1,Grid.column:1,name:"PhoneNeighborStage",clip_to_bounds:true,
            opacity:0.0,is_hit_test_visible:false,is_enabled:false,
            with:move |root|neighbor_stage_motion.attach_neighbor_stage(root),
            on_unloaded:move |_|neighbor_unload_motion.cancel()
        }
        Border{Grid.row:1,Grid.column:1,name:"PhoneNeighborPage",clip_to_bounds:true,
            opacity:0.0,is_hit_test_visible:false,is_enabled:false,
            with:move |root|neighbor_motion.attach_neighbor(root),
            Image{name:"PhoneNeighborImage",stretch:ferroui_base::media::Stretch::Fill,
                is_hit_test_visible:false}
        }
        Border{Grid.row:1,Grid.column:1,name:"PhoneOutgoingPage",clip_to_bounds:true,
            opacity:0.0,is_hit_test_visible:false,is_enabled:false,
            with:move |root|outgoing_motion.attach_outgoing(root),
            Image{name:"PhoneOutgoingImage",stretch:ferroui_base::media::Stretch::Fill,
                is_hit_test_visible:false}
        }
        Border{Grid.row:if side {0} else {2},Grid.column:nav_column,Grid.row_span:if side {3} else {1},
            {navigation::bar(vm.clone(),ui.clone())}}
        if !locked && ui.switcher_open.get(){Border{Grid.column:1,Grid.row_span:2,background:background.as_str(),{navigation::switcher(vm.clone(),ui.clone(),true)}}}
        if ui.locked.get() && !restricted_camera {Border{Grid.column_span:3,Grid.row_span:3,{navigation::lock(vm.clone(),ui.clone())}}}
        if restricted_camera {Border{Grid.row:1,Grid.column:1,name:"RestrictedCamera",background:"Black",clip_to_bounds:true,
            if let Some(camera)=registry.foreground_overlay_view(vm.clone(),ui.clone()){{camera}}
        }}
        if ui.notification_open.get(){Border{Grid.column:1,Grid.row_span:2,vertical_alignment:if ui.notification_peek.get(){V::Top}else{V::Stretch},
            height:if ui.notification_peek.get(){190.0}else{f64::NAN},background:"#1F1F1F",
            on_loaded:move |event|if let Some(control)=event.source().and_then(|source|source.cast::<Control>()){phone_controls::reveal(&control);},
            {notifications::view(vm.clone(),ui.clone())}
        }}
        if !locked && !alert && ui.dialog.get().is_some(){Border{Grid.column:1,Grid.row_span:2,background:background.as_str(),{dialogs::view(vm.clone(),ui.clone())}}}
        if !locked && !vm.status().is_empty(){Border{Grid.column:1,Grid.row:1,vertical_alignment:V::Top,background:accent.as_str(),padding:(16.0,12.0),
            Grid{column_definitions:"*,36",column_spacing:8.0,
                TextBlock{text:vm.status(),foreground:"White",font_size:15.0,text_wrapping:ferroui_base::media::TextWrapping::Wrap},
                Border{Grid.column:1,{phone_controls::flat("×",move||dismiss_status.clear_status())}}
            }
        }}
        if alert {Border{Grid.column:1,Grid.row_span:2,{crate::alarm::view(vm.clone(),ui.clone())}}}
        if ui.state::<crate::hardware::HardwareState>().open.get(){Border{Grid.column_span:3,Grid.row_span:3,vertical_alignment:V::Top,
            on_loaded:move |event|if let Some(control)=event.source().and_then(|source|source.cast::<Control>()){phone_controls::reveal(&control);},
            {crate::hardware::view(vm.clone(),ui.clone())}
        }}
        if screen_off {Border{Grid.column_span:3,Grid.row_span:3,name:"PhoneScreenOff",background:"Black",focusable:true,
            on_loaded:move |event|if let Some(control)=event.source().and_then(|source|source.cast::<Control>()){control.focus();}
        }}
    }};
    let screen = display::orient(screen, layout);
    ui.state::<crate::previews::PreviewCache>().presented(
        &route,
        ui.preview_obscured(&route) || !vm.status().is_empty(),
        ui.switcher_open.get_untracked() || route == Route::Switcher,
    );
    if desktop {
        let up = vm.clone();
        let down = vm.clone();
        let power = vm.clone();
        let camera = vm.clone();
        let camera_ui = ui.clone();
        let frame_vm = vm.clone();
        let frame_ui = ui.clone();
        rsx! {Grid{name:"WindowsPhoneApp",background:"#151619",focusable:true,
            with:move |root|crate::hardware_input::attach_frame(root,frame_vm.clone(),frame_ui.clone()),
            Border{width:width+24.0,height:height+58.0,background:"#080809",border_brush:"#393B3F",border_thickness:1.0,corner_radius:26.0,horizontal_alignment:H::Center,vertical_alignment:V::Center,
                Grid{row_definitions:"31,*,25",
                    Border{width:52.0,height:4.0,corner_radius:2.0,background:"#3A3A3C",horizontal_alignment:H::Center,vertical_alignment:V::Center},
                    Border{Grid.row:1,horizontal_alignment:H::Center,{screen}},
                    Border{Grid.row:2,width:24.0,height:3.0,background:"#202022",horizontal_alignment:H::Center,vertical_alignment:V::Center}
                }
            }
            Grid{width:width+42.0,height:height+58.0,horizontal_alignment:H::Center,vertical_alignment:V::Center,is_hit_test_visible:true,
                StackPanel{horizontal_alignment:H::Right,vertical_alignment:V::Top,margin:(0.0,115.0,0.0,0.0),spacing:3.0,
                    Button{class:"phone-flat",width:12.0,height:44.0,min_width:0.0,min_height:0.0,padding:0.0,background:"#3A3A3C",automation_properties_name:"Volume up",on_click:move |_|crate::hardware_key(&up,"volumeUp")},
                    Button{class:"phone-flat",width:12.0,height:44.0,min_width:0.0,min_height:0.0,padding:0.0,background:"#3A3A3C",automation_properties_name:"Volume down",on_click:move |_|crate::hardware_key(&down,"volumeDown")},
                    Button{class:"phone-flat",width:12.0,height:38.0,min_width:0.0,min_height:0.0,padding:0.0,margin:(0.0,40.0,0.0,0.0),background:"#3A3A3C",automation_properties_name:"Power and lock",on_click:move |_|crate::hardware_key(&power,"power")},
                    Button{name:"HardwareCamera",class:"phone-flat",width:12.0,height:44.0,min_width:0.0,min_height:0.0,padding:0.0,margin:(0.0,85.0,0.0,0.0),background:"#3A3A3C",automation_properties_name:"Camera button",
                        with:move |button|crate::hardware_input::attach_camera_button(button,camera.clone(),camera_ui.clone())}
                }
            }
        }}
    } else {
        rsx! {Grid{name:"WindowsPhoneApp",background:background.as_str(),{screen}}}
    }
}

#[cfg(test)]
mod tests;

#[derive(Default)]
struct PrivacyState {
    locked: std::cell::Cell<bool>,
    covers: std::cell::Cell<u16>,
}
