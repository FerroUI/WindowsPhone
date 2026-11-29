use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_view::prelude::*;
use phone_controls::{Icon, action, app_bar, icon};
use phone_domain::{AppId, Route};
use phone_sdk::{
    AppContext,
    common::*,
    session::{Session, camera::CameraCommand},
};
use phone_state::{HostRequest, PhoneViewModel};
use std::rc::Rc;

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let start = vm.clone();
    let start_ui = ui.clone();
    let capture = vm.clone();
    let capture_ui = ui.clone();
    let stop = vm.clone();
    let stop_ui = ui.clone();
    let photos = vm.clone();
    let photos_ui = ui.clone();
    let epoch = vm.document_epoch();
    let restricted = ui.restricted_camera.get();
    let status = vm.status();
    let body = rsx! {Grid{background:"#090909",row_definitions:"*,Auto",
        Border{name:"CameraViewport",background:"#090909",margin:(0.0,0.0,0.0,0.0),
            Grid{StackPanel{spacing:22.0,horizontal_alignment:H::Center,vertical_alignment:V::Center,
                {icon(Icon::Camera,66.0,"#666666")}
                {phone_controls::command("turn on camera",move||dispatch(&start,&start_ui,epoch,CameraCommand::Start))}
            } {phone_sdk::host_surface(phone_sdk::HostSurface::Camera)}}
        }
        Border{Grid.row:1,padding:(20.0,12.0),StackPanel{spacing:4.0,
            {muted(if restricted{"unlock to view camera roll"}else{"Keep your moments."},16.0)}
            if !restricted && !status.is_empty(){TextBlock{name:"CameraStatus",text:status,font_size:14.0,text_wrapping:ferroui_base::media::TextWrapping::Wrap}}
        }}
    }};
    let content = page(
        "camera",
        body,
        app_bar(
            vec![
                rsx! {Border{is_enabled:!restricted,{action(Icon::Photos, "camera roll", move || {
                    if photos.document_epoch()==epoch && photos_ui.can_navigate(&photos)
                        && photos.route()==Route::App(AppId::Camera) {
                        photos.navigate(Route::App(AppId::Photos));
                    }
                })}}},
                action(Icon::Camera, "take photo", move || {
                    dispatch(&capture, &capture_ui, epoch, CameraCommand::Capture)
                }),
                action(Icon::Close, "close camera", move || {
                    dispatch(&stop, &stop_ui, epoch, CameraCommand::Stop)
                }),
            ],
            false,
            vec![],
        ),
    );
    rsx! {Border{name:"CameraPage",on_unloaded:move |_|vm.request(HostRequest::StopCamera),{content}}}
}

fn dispatch(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, epoch: u64, command: CameraCommand) {
    if vm.document_epoch() != epoch {
        return;
    }
    let registry = ui.registry();
    let Some(app) = registry.for_route(&Route::App(AppId::Camera)) else {
        return;
    };
    if let Err(error) = registry.activate(vm, ui, app.manifest.id, command.payload()) {
        vm.set_status(error);
    }
}

fn activate(
    vm: &Rc<PhoneViewModel>,
    ui: &Rc<Session>,
    value: serde_json::Value,
) -> Result<(), String> {
    let command = CameraCommand::from_payload(value)?;
    if ui.foreground_route(vm) != Some(Route::App(AppId::Camera)) {
        return Err("Camera is not active.".into());
    }
    let registry = ui.registry();
    let id = registry
        .for_route(&Route::App(AppId::Camera))
        .ok_or("Camera is unavailable.")?
        .manifest
        .id;
    let context = AppContext {
        vm: vm.clone(),
        session: ui.clone(),
        id,
    };
    context.request(match command {
        CameraCommand::Start => HostRequest::StartCamera,
        CameraCommand::Capture => HostRequest::CapturePhoto,
        CameraCommand::Stop => HostRequest::StopCamera,
    })?;
    if command == CameraCommand::Stop && ui.restricted_camera.get_untracked() {
        ui.end_restricted_camera(vm);
    }
    Ok(())
}

mod registration;
pub use registration::registration;

#[cfg(test)]
mod tests;
