//! Shared admission for simulated hardware and protected shell navigation.
//! Screen-off is presentation state, never host power or authentication.
use crate::{
    hardware::HardwareState,
    session::{Session, SystemSessionExt},
};
use ferroui_view::prelude::batch;
use phone_domain::{AppId, Route};
use phone_sdk::session::camera::CameraCommand;
use phone_state::{HostRequest, PhoneViewModel};
use std::rc::Rc;

mod camera_button;
pub(crate) use camera_button::attach_camera_button;
pub(crate) use camera_button::attach_frame;

pub(crate) fn cancel_pending_input(ui: &Session) {
    camera_button::cancel(ui);
}

#[cfg(test)]
mod tests;

fn alert(ui: &Session) -> bool {
    ui.state::<phone_alarm_service::AlarmState>()
        .active
        .get_untracked()
        .is_some()
}

pub(crate) fn can_navigate(vm: &PhoneViewModel, ui: &Session) -> bool {
    ui.can_navigate(vm) && !alert(ui)
}

pub(crate) fn can_use_quick_action(vm: &PhoneViewModel, ui: &Session, opens_page: bool) -> bool {
    ui.host_visible.get_untracked()
        && !ui.screen_off.get_untracked()
        && !ui.restricted_camera.get_untracked()
        && !alert(ui)
        && (!opens_page || ui.can_navigate(vm))
}

pub(crate) fn navigate(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, route: Route) -> bool {
    if !can_navigate(vm, ui) {
        return false;
    }
    vm.navigate(route);
    true
}

/// Retire input and private outgoing images without destroying a covered form.
fn obscure(vm: &PhoneViewModel, ui: &Session) {
    camera_button::cancel(ui);
    crate::gestures::cancel();
    phone_controls::close_phone_pickers();
    phone_controls::cancel_application_bar_gestures();
    ui.state::<crate::page_motion::NavigationMotion>().cancel();
    ui.state::<HardwareState>().close();
    ui.notification_open.set(false);
    ui.notification_peek.set(false);
    ui.switcher_open.set(false);
    ui.clear_activation();
    vm.request(HostRequest::StopCamera);
}

pub(crate) fn lock(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) {
    batch(|| {
        ui.end_restricted_camera(vm);
        ui.locked.set(true);
        obscure(vm, ui);
    });
}

pub(crate) fn power(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) {
    let wake = ui.screen_off.get_untracked();
    batch(|| {
        ui.end_restricted_camera(vm);
        ui.locked.set(true);
        ui.screen_off.set(!wake);
        obscure(vm, ui);
    });
}

pub(crate) fn unlock(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) {
    if !ui.host_visible.get_untracked() || ui.screen_off.get_untracked() || alert(ui) {
        return;
    }
    let epoch = vm.document_epoch();
    let route = vm.route();
    batch(|| {
        obscure(vm, ui);
        if vm.document_epoch() != epoch
            || vm.route() != route
            || !ui.host_visible.get_untracked()
            || ui.screen_off.get_untracked()
            || alert(ui)
        {
            return;
        }
        ui.end_restricted_camera(vm);
        ui.locked.set(false);
        if vm.route() == Route::Lock {
            vm.back();
        }
    });
}

/// Back from restricted capture reveals the original lock screen. It never
/// pops the covered application's journal or clears its uncommitted editor.
pub(crate) fn close_restricted(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) -> bool {
    if !ui.restricted_camera.get_untracked() {
        return false;
    }
    batch(|| {
        ui.end_restricted_camera(vm);
        ui.locked.set(true);
        obscure(vm, ui);
    });
    true
}

pub(crate) fn reconcile(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) {
    if ui.restricted_camera.get_untracked() && (!ui.restricted_camera_is_current(vm) || alert(ui)) {
        close_restricted(vm, ui);
    }
}

fn camera_id(vm: &PhoneViewModel, ui: &Session) -> Option<&'static str> {
    if !vm.data().installed.contains(&AppId::Camera) {
        return None;
    }
    ui.registry()
        .for_route(&Route::App(AppId::Camera))
        .map(|app| app.manifest.id)
}

fn command(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, value: CameraCommand) {
    let Some(id) = camera_id(vm, ui) else {
        return;
    };
    if let Err(error) = ui.registry().activate(vm, ui, id, value.payload()) {
        vm.set_status(error);
    }
}

/// `held` is admitted only by a completed >1s physical press transaction.
/// A regular Camera press already inside the foreground camera is a shutter.
pub(crate) fn camera(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, held: bool) {
    if !ui.host_visible.get_untracked() || alert(ui) {
        return;
    }
    let Some(id) = camera_id(vm, ui) else {
        return;
    };
    if ui.foreground_route(vm) == Some(Route::App(AppId::Camera)) {
        command(vm, ui, CameraCommand::Capture);
        return;
    }
    let locked = !ui.can_navigate(vm);
    if locked && !held {
        return;
    }
    let epoch = vm.document_epoch();
    let route = vm.route();
    let was_locked = ui.locked.get_untracked();
    let was_off = ui.screen_off.get_untracked();
    batch(|| {
        if locked {
            obscure(vm, ui);
            // StopCamera is host code and can replace the document or change
            // privacy state synchronously. Never apply the retired press to
            // that replacement, even if the Camera provider still exists.
            if vm.document_epoch() != epoch
                || vm.route() != route
                || ui.locked.get_untracked() != was_locked
                || ui.screen_off.get_untracked() != was_off
                || !ui.host_visible.get_untracked()
                || alert(ui)
                || camera_id(vm, ui) != Some(id)
            {
                return;
            }
            ui.locked.set(true);
            ui.screen_off.set(false);
            ui.begin_restricted_camera(vm);
        } else {
            ui.clear_overlays();
            if vm.document_epoch() != epoch || !can_navigate(vm, ui) {
                return;
            }
        }
        vm.clear_status();
        if vm.document_epoch() != epoch || camera_id(vm, ui) != Some(id) {
            return;
        }
        if ui
            .queue_activation(id, CameraCommand::Start.payload())
            .is_err()
        {
            ui.end_restricted_camera(vm);
            return;
        }
        if !locked {
            vm.navigate(Route::App(AppId::Camera));
        }
    });
}
