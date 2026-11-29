//! Core system shell shared by native and browser hosts.
use crate::session::SystemSessionExt;
use phone_alarm_service as alarm;
#[cfg(test)]
mod activation_tests;
mod app_list;
mod device_notifications;
mod quick_settings;

use phone_sdk::common;
mod dialogs;
mod gestures;
mod hardware;
mod hardware_input;
use phone_sdk::images;
#[cfg(test)]
mod lifecycle_tests;
mod lockscreen;
mod navigation;
mod notifications;
mod page_motion;
mod previews;
pub(crate) mod session;
mod shell;
mod start;

use ferroui_base::Ref;
use ferroui_controls::Control;
use ferroui_reactive::ObservableExt;
use ferroui_reactiveui::IReactiveNotifyPropertyChanged;
use ferroui_view::prelude::*;
use phone_state::PhoneViewModel;
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

ferroui_base::ferro_thread_local! {
    static MODEL: RefCell<Weak<PhoneViewModel>> = const { RefCell::new(Weak::new()) };
    static SESSION: RefCell<Weak<session::Session>> = const { RefCell::new(Weak::new()) };
}

pub fn create_view(vm: Rc<PhoneViewModel>, registry: Rc<phone_sdk::AppRegistry>) -> Ref<Control> {
    registry.bind(&vm);
    ComponentHost::with_view(move || {
        let revision = signal(vm.revision());
        let ui = Rc::new(session::Session::new(vm.now(), registry.clone()));
        SESSION.with(|slot| *slot.borrow_mut() = Rc::downgrade(&ui));
        phone_sdk::set_current_session(&ui);
        MODEL.with(|slot| *slot.borrow_mut() = Rc::downgrade(&vm));
        let volume_ui = Rc::downgrade(&ui);
        phone_sdk::set_volume_handler(Rc::new(move |vm| {
            if let Some(ui) = volume_ui.upgrade() {
                ui.state::<hardware::HardwareState>().show(vm.now(), false);
            }
        }));
        images::initialize();
        let observed = vm.clone();
        let subscription = vm
            .changed()
            .subscribe_next(move |_| revision.set(observed.revision()));
        on_cleanup(move || subscription.dispose());
        let vm = vm.clone();
        rerender(move || {
            revision.get();
            shell::view(vm.clone(), ui.clone())
        })
    })
    .upcast()
}

/// Opt a real rendering host into native page previews. Disabled by default so
/// headless/stub hosts never enter bitmap rendering. May be set before create_view.
pub fn set_preview_capture_enabled(enabled: bool) {
    previews::set_enabled(enabled);
    if !enabled {
        SESSION.with(|slot| {
            if let Some(ui) = slot.borrow().upgrade() {
                ui.state::<crate::previews::PreviewCache>().clear();
                ui.state::<crate::page_motion::NavigationMotion>().cancel();
            }
        });
    }
}

pub fn back(vm: &Rc<PhoneViewModel>) {
    if SESSION.with(|slot| {
        slot.borrow().upgrade().is_some_and(|ui| {
            ui.screen_off.get_untracked() || hardware_input::close_restricted(vm, &ui)
        })
    }) {
        return;
    }
    if phone_controls::dismiss_phone_picker() {
        return;
    }
    let ui = SESSION.with(|slot| slot.borrow().upgrade());
    let from = vm.route();
    let motion = ui
        .as_ref()
        .map(|ui| ui.state::<page_motion::NavigationMotion>());
    if let Some(motion) = &motion {
        motion.begin_back(&from);
    }
    if !ui.is_some_and(|ui| {
        if ui.state::<phone_alarm_service::AlarmState>().back(vm) {
            return true;
        }
        if ui.locked.get_untracked()
            && !ui.state::<crate::hardware::HardwareState>().is_open()
            && !ui.notification_open.get_untracked()
        {
            return true;
        }
        ui.dismiss(vm)
    }) {
        vm.back();
    }
    if let Some(motion) = motion {
        motion.finish_back(&from, &vm.route());
    }
}

pub fn register_image(key: String, bytes: Vec<u8>) -> Result<(), String> {
    images::register(key, bytes)
}

/// Supply an asynchronous source loader; completions use register_image or image_failed.
pub fn set_image_loader(loader: Rc<dyn Fn(String)>) {
    images::set_loader(loader);
}

pub fn image_failed(key: String) {
    images::failed(key);
}

pub fn clear_images() {
    images::clear();
}

pub fn host_cancel_input() {
    gestures::cancel();
}

pub fn show_media(title: String, source: String, playing: bool) {
    let ui = SESSION.with(|slot| slot.borrow().upgrade());
    let vm = MODEL.with(|slot| slot.borrow().upgrade());
    if let (Some(ui), Some(vm)) = (ui, vm) {
        phone_sdk::media::publish_state(&vm, &ui, title, source, playing);
    }
}
pub fn set_weather(place: String, temperature: f64, condition: String) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            ui.registry()
                .host_weather(&ui, place, temperature, condition);
        }
    });
}
pub fn lock() {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            MODEL.with(|model| {
                if let Some(vm) = model.borrow().upgrade() {
                    hardware_input::lock(&vm, &ui);
                }
            });
        }
    });
}
pub fn browser_navigated(vm: &PhoneViewModel, url: String) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            ui.registry().host_navigation(vm, &ui, &url);
        }
    });
}
pub fn home(vm: &Rc<PhoneViewModel>) {
    if SESSION.with(|slot| {
        slot.borrow().upgrade().is_some_and(|ui| {
            ui.state::<phone_alarm_service::AlarmState>()
                .active
                .get_untracked()
                .is_some()
        })
    }) {
        return;
    }
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            if !hardware_input::can_navigate(vm, &ui) {
                return;
            }
            ui.clear_overlays();
            if hardware_input::can_navigate(vm, &ui) {
                vm.home();
            }
        }
    });
}

pub fn search(vm: &Rc<PhoneViewModel>) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            if hardware_input::can_navigate(vm, &ui) {
                ui.clear_overlays();
                hardware_input::navigate(vm, &ui, phone_domain::Route::Search);
            }
        }
    });
}
pub fn has_overlay() -> bool {
    if phone_controls::has_open_phone_picker() {
        return true;
    }
    SESSION.with(|slot| {
        slot.borrow().upgrade().is_some_and(|ui| {
            ui.state::<phone_alarm_service::AlarmState>()
                .active
                .get_untracked()
                .is_some()
                || ui
                    .state::<phone_alarm_service::AlarmState>()
                    .editor
                    .draft
                    .get_untracked()
                    .is_some()
                || ui.state::<crate::hardware::HardwareState>().is_open()
                || ui.locked.get_untracked()
                || ui.notification_open.get_untracked()
                || ui.switcher_open.get_untracked()
                || ui.alphabet.get_untracked()
                || ui.menu.get_untracked()
                || ui.dialog.get_untracked().is_some()
                || ui.edit_tile.get_untracked().is_some()
                || ui.folder.get_untracked().is_some()
        })
    })
}

/// A host clock tick updates visible transient panels and live tiles without serializing data.
pub fn host_tick(now: i64) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            ui.state::<crate::hardware::HardwareState>().tick(now);
            ui.tick_live_tiles(now);
            MODEL.with(|model| {
                if let Some(vm) = model.borrow().upgrade() {
                    if !ui.locked.get_untracked() {
                        ui.registry().tick(&vm, &ui, now);
                    }
                }
            });
        }
    });
}

/// Foreground services use the same validated Rust models on both hosts.
pub fn alarm_tick(vm: &Rc<PhoneViewModel>) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            ui.reconcile_document(&vm);
            ui.state::<phone_alarm_service::AlarmState>()
                .tick_with_registry(vm, &ui.registry());
        }
    });
}
pub fn fire_alarm(vm: &Rc<PhoneViewModel>, id: phone_domain::Id) {
    SESSION.with(|slot| {
        if let Some(ui) = slot.borrow().upgrade() {
            ui.state::<phone_alarm_service::AlarmState>()
                .fire_alarm(vm, id);
        }
    });
}

/// Shared hardware-key contract for a desktop frame and browser-delivered keys.
pub fn hardware_key(vm: &Rc<PhoneViewModel>, key: &str) {
    use phone_domain::AppId;
    SESSION.with(|slot| {
        let Some(ui) = slot.borrow().upgrade() else {
            return;
        };
        let media = ui
            .state::<phone_alarm_service::AlarmState>()
            .active
            .get_untracked()
            .is_none()
            && (ui.media_playing.get_untracked()
                || matches!(vm.route().app(), Some(AppId::Music | AppId::Video)));
        match key {
            "volumeUp" => {
                hardware::adjust(vm, &ui.state::<crate::hardware::HardwareState>(), 1, media)
            }
            "volumeDown" => {
                hardware::adjust(vm, &ui.state::<crate::hardware::HardwareState>(), -1, media)
            }
            "volume" => ui
                .state::<crate::hardware::HardwareState>()
                .show(vm.now(), media),
            "volumeMute" => {
                hardware::mute(vm, &ui.state::<crate::hardware::HardwareState>(), media);
            }
            "power" => hardware_input::power(vm, &ui),
            "camera" => hardware_input::camera(vm, &ui, false),
            _ => {}
        }
    });
}

/// The root component must be mounted before an external app activation runs.
pub fn host_ready(vm: &Rc<PhoneViewModel>) -> bool {
    MODEL.with(|slot| {
        slot.borrow()
            .upgrade()
            .is_some_and(|current| Rc::ptr_eq(&current, vm))
    }) && SESSION.with(|slot| slot.borrow().upgrade().is_some())
}
/// Release the mounted shell's transient resources before its service broker closes.
pub fn host_closing(vm: &Rc<PhoneViewModel>) {
    if !host_ready(vm) {
        return;
    }
    if let Some(ui) = SESSION.with(|slot| slot.borrow().upgrade()) {
        ui.host_visible.set(false);
        ui.clear_activation();
        phone_controls::close_phone_pickers();
        phone_controls::cancel_application_bar_gestures();
        hardware_input::cancel_pending_input(&ui);
        hardware_input::close_restricted(vm, &ui);
        ui.state::<page_motion::NavigationMotion>().cancel();
        ui.state::<phone_alarm_service::AlarmState>()
            .host_closing(vm);
        phone_sdk::media::flush(vm, &ui);
        ui.registry().shutdown(vm, &ui);
        vm.request(phone_state::HostRequest::StopCamera);
        ui.state::<previews::PreviewCache>().clear();
    }
    SESSION.with(|slot| *slot.borrow_mut() = Weak::new());
    MODEL.with(|slot| *slot.borrow_mut() = Weak::new());
}

/// Registered app lifecycle notification from host focus/visibility changes.
pub fn host_visibility(visible: bool) {
    let ui = SESSION.with(|slot| slot.borrow().upgrade());
    let vm = MODEL.with(|slot| slot.borrow().upgrade());
    if let (Some(ui), Some(vm)) = (ui, vm) {
        ui.host_visible.set(visible);
        ui.state::<phone_alarm_service::AlarmState>()
            .host_visibility(&vm, visible);
        if !visible {
            ui.clear_activation();
            phone_controls::close_phone_pickers();
            phone_controls::cancel_application_bar_gestures();
            hardware_input::cancel_pending_input(&ui);
            hardware_input::close_restricted(&vm, &ui);
            ui.state::<page_motion::NavigationMotion>().cancel();
            phone_sdk::media::flush(&vm, &ui);
        }
        ui.registry().lifecycle(
            &vm,
            &ui,
            if visible {
                phone_sdk::AppLifecycle::Resumed
            } else {
                phone_sdk::AppLifecycle::Suspended
            },
        );
        if !visible {
            vm.request(phone_state::HostRequest::StopCamera);
        }
    }
}
pub use phone_sdk::{HostSurface, set_host_surface_factory};

/// Resolve secondary app tiles through the registry, including builtin apps
/// with typed launch payloads. The state layer still owns structural targets.
pub fn open_tile(vm: &Rc<PhoneViewModel>, id: phone_domain::Id) {
    if SESSION.with(|slot| {
        slot.borrow()
            .upgrade()
            .is_none_or(|ui| !hardware_input::can_navigate(vm, &ui))
    }) {
        return;
    }
    let link = {
        let data = vm.data();
        data.tile(id).and_then(|tile| match tile.target {
            Some(phone_domain::TileTarget::AppLink(link_id)) => data
                .app_links
                .iter()
                .find(|link| link.id == link_id)
                .cloned(),
            _ => None,
        })
    };
    if let Some(link) = link {
        if !launch_app(vm, &link.app, &link.path) {
            vm.set_status("This application or its pinned destination is unavailable.".into());
        }
    } else {
        vm.open_tile(id);
    }
}

/// Resolve a builtin through the mounted registry and the same admission path
/// used by registered extension and secondary-tile launches.
pub fn launch_builtin(vm: &Rc<PhoneViewModel>, app: phone_domain::AppId) -> bool {
    let id = SESSION.with(|slot| {
        slot.borrow().upgrade().and_then(|ui| {
            ui.registry()
                .for_route(&phone_domain::Route::App(app))
                .map(|entry| entry.manifest.id)
        })
    });
    id.is_some_and(|id| launch_app(vm, id, ""))
}

/// Launch a registered app by stable SDK identity, preserving normal Back behavior.
/// Typed activation may synchronously redirect within that app. Acceptance remains
/// scoped to the mounted shell and document that received the launch.
pub fn launch_app(vm: &Rc<PhoneViewModel>, id: &str, path: &str) -> bool {
    if path.len() > 2048 || path.chars().any(char::is_control) || !host_ready(vm) {
        return false;
    }
    SESSION.with(|slot| {
        let Some(ui) = slot.borrow().upgrade() else {
            return false;
        };
        if !hardware_input::can_navigate(vm, &ui) {
            return false;
        }
        let epoch = vm.document_epoch();
        let registry = ui.registry();
        let Some(app) = registry.by_id(id) else {
            return false;
        };
        let current = || {
            vm.document_epoch() == epoch
                && hardware_input::can_navigate(vm, &ui)
                && host_ready(vm)
                && slot
                    .borrow()
                    .upgrade()
                    .is_some_and(|mounted| Rc::ptr_eq(&mounted, &ui))
                && app.manifest.builtin.map_or_else(
                    || vm.extension_enabled(id),
                    |app| vm.data().installed.contains(&app),
                )
        };
        let payload = match app.launch_payload(path) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if !current() {
            return false;
        }
        let route = app.manifest.route(path);
        // Queue writes can rerender an already active app immediately. Commit
        // its base route in the same FerroUI transaction, then let normal shell
        // lifecycle/activation deliver the payload without overwriting its redirect.
        let admitted = batch(|| {
            ui.clear_overlays();
            if !current() {
                return false;
            }
            if let Some(payload) = payload {
                if ui.queue_activation(id, payload).is_err() {
                    return false;
                }
            }
            if !current() {
                return false;
            }
            vm.navigate(route);
            true
        });
        admitted
            && current()
            && registry
                .for_route(&vm.route())
                .is_some_and(|active| active.manifest.id == id)
    })
}

pub use phone_sdk::tasks::{complete_http, is_http_task_pending};
pub use phone_sdk::{PickedFile, complete_file, is_file_task_pending};

/// A single transport queue is shared by app buttons, browser sessions and native keys.
pub fn media_command(action: &str) -> bool {
    let ui = SESSION.with(|slot| slot.borrow().upgrade());
    let vm = MODEL.with(|slot| slot.borrow().upgrade());
    match (ui, vm) {
        (Some(ui), Some(vm)) => phone_sdk::media::control(&vm, &ui, action),
        _ => false,
    }
}
pub fn media_progress(position: f64, duration: f64) {
    let ui = SESSION.with(|slot| slot.borrow().upgrade());
    let vm = MODEL.with(|slot| slot.borrow().upgrade());
    if let (Some(ui), Some(vm)) = (ui, vm) {
        phone_sdk::media::publish_progress(&vm, &ui, position, duration);
    }
}
pub fn media_capabilities() -> (bool, bool) {
    SESSION.with(|slot| {
        slot.borrow().upgrade().map_or((false, false), |ui| {
            MODEL.with(|model| {
                model.borrow().upgrade().map_or((false, false), |vm| {
                    phone_sdk::media::capabilities(&vm, &ui)
                })
            })
        })
    })
}
