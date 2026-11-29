use super::*;
use phone_domain::PhoneData;
use phone_sdk::{AppLifecycle, AppRegistration, AppRegistry};
use phone_state::HostServices;
use std::cell::RefCell;

mod native;

struct Fixture {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    calls: Rc<RefCell<Vec<HostRequest>>>,
}

impl Fixture {
    fn new() -> Self {
        let registry = Rc::new(
            AppRegistry::new(vec![
                registration(),
                AppRegistration::builtin(AppId::Office, |_, _| Element::Empty),
            ])
            .unwrap(),
        );
        let mut data = PhoneData::default();
        for app in [AppId::Camera, AppId::Office] {
            if !data.installed.contains(&app) {
                data.installed.push(app);
            }
        }
        let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
        registry.bind(&vm);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let saved = calls.clone();
        vm.set_services(HostServices {
            request: Rc::new(move |request| saved.borrow_mut().push(request)),
        });
        let ui = Rc::new(Session::new(0, registry));
        Self { vm, ui, calls }
    }
    fn command(&self, command: CameraCommand) -> Result<(), String> {
        self.ui
            .registry()
            .activate(&self.vm, &self.ui, "phone.camera", command.payload())
    }
}

#[test]
fn typed_camera_activation_requires_the_available_foreground_provider() {
    let f = Fixture::new();
    f.vm.navigate(Route::App(AppId::Office));
    assert!(f.command(CameraCommand::Start).is_err());
    f.vm.navigate(Route::App(AppId::Camera));
    f.command(CameraCommand::Start).unwrap();
    f.command(CameraCommand::Capture).unwrap();
    assert!(matches!(
        f.calls.borrow().as_slice(),
        [HostRequest::StartCamera, HostRequest::CapturePhoto]
    ));
    for value in [
        serde_json::json!({"camera":"capture","unvalidated":true}),
        serde_json::json!({"camera":"launch"}),
        serde_json::json!("capture"),
    ] {
        assert!(
            f.ui.registry()
                .activate(&f.vm, &f.ui, "phone.camera", value)
                .is_err()
        );
    }
    assert_eq!(f.calls.borrow().len(), 2);
    f.ui.locked.set(true);
    assert!(f.command(CameraCommand::Capture).is_err());
    f.ui.locked.set(false);
    f.vm.uninstall(AppId::Camera);
    assert!(f.command(CameraCommand::Start).is_err());
    assert_eq!(f.calls.borrow().len(), 2);
}

#[test]
fn restricted_provider_captures_and_closes_without_unlocking_or_replacing_the_covered_app() {
    let f = Fixture::new();
    f.vm.navigate(Route::App(AppId::Office));
    let recent = f.vm.recent_entries();
    f.ui.locked.set(true);
    f.ui.menu.set(true);
    f.ui.begin_restricted_camera(&f.vm);
    assert!(
        !f.ui.menu.get_untracked(),
        "Camera begins with its own collapsed commands"
    );
    f.command(CameraCommand::Start).unwrap();
    f.command(CameraCommand::Capture).unwrap();
    assert_eq!(f.vm.route(), Route::App(AppId::Office));
    assert_eq!(f.vm.recent_entries(), recent);
    assert!(f.ui.locked.get_untracked() && f.ui.restricted_camera.get_untracked());
    assert!(!f.ui.can_navigate(&f.vm));
    f.command(CameraCommand::Stop).unwrap();
    assert!(
        f.ui.menu.get_untracked(),
        "return restores the covered application's command state"
    );
    assert!(!f.ui.restricted_camera.get_untracked() && f.ui.locked.get_untracked());
    assert_eq!(f.vm.route(), Route::App(AppId::Office));
    assert!(f.command(CameraCommand::Capture).is_err());
    assert!(matches!(
        f.calls.borrow().as_slice(),
        [
            HostRequest::StartCamera,
            HostRequest::CapturePhoto,
            HostRequest::StopCamera
        ]
    ));
}

#[test]
fn camera_command_expansion_does_not_escape_to_the_covered_or_replacement_document() {
    let f = Fixture::new();
    f.vm.navigate(Route::App(AppId::Office));
    f.ui.locked.set(true);
    f.ui.begin_restricted_camera(&f.vm);
    f.ui.menu.set(true);
    f.command(CameraCommand::Stop).unwrap();
    assert!(
        !f.ui.menu.get_untracked(),
        "Camera expansion is local to its overlay visit"
    );
    f.ui.menu.set(true);
    f.ui.begin_restricted_camera(&f.vm);
    let replacement = f.vm.data().clone();
    f.vm.replace_data(replacement).unwrap();
    f.ui.end_restricted_camera(&f.vm);
    assert!(
        !f.ui.menu.get_untracked(),
        "old app commands never reopen on a replacement document"
    );
}

#[test]
fn retired_view_commands_do_not_cross_documents_and_lifecycle_stops_capture() {
    let f = Fixture::new();
    f.vm.navigate(Route::App(AppId::Camera));
    let epoch = f.vm.document_epoch();
    f.command(CameraCommand::Start).unwrap();
    for event in [
        AppLifecycle::Suspended,
        AppLifecycle::Deactivated,
        AppLifecycle::Closing,
        AppLifecycle::Reset,
    ] {
        f.ui.registry().lifecycle(&f.vm, &f.ui, event);
    }
    f.ui.host_visible.set(false);
    assert!(f.command(CameraCommand::Start).is_err());
    assert!(f.command(CameraCommand::Capture).is_err());
    f.ui.host_visible.set(true);
    assert_eq!(
        f.calls
            .borrow()
            .iter()
            .filter(|request| matches!(request, HostRequest::StopCamera))
            .count(),
        4
    );
    let data = f.vm.data().clone();
    f.vm.replace_data(data).unwrap();
    f.vm.navigate(Route::App(AppId::Camera));
    dispatch(&f.vm, &f.ui, epoch, CameraCommand::Capture);
    assert_eq!(
        f.calls
            .borrow()
            .iter()
            .filter(|request| matches!(request, HostRequest::CapturePhoto))
            .count(),
        0
    );
    assert_eq!(f.vm.status(), "");
}
