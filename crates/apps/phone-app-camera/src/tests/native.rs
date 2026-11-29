//! Exercise the actual registered Camera view in the mounted shell. The shell's
//! dummy provider proves dispatch admission; this regression additionally owns
//! CameraPage's real unload hook and the native held-button release transaction.
use super::*;
use ferroui_base::input::RawInputModifiers;
use ferroui_base::threading::{
    CancellationToken, Dispatcher, DispatcherFrame, DispatcherPriority, DispatcherTimer,
};
use ferroui_base::{ObjectType, Point, Ref};
use ferroui_controls::{Application, Control, TextBox, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use phone_state::{HostEnvironment, HostPlatform};
use std::time::Duration;

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

struct Mounted {
    vm: Rc<PhoneViewModel>,
    root: Ref<Control>,
    window: Ref<Window>,
}

impl Mounted {
    fn named<T: ObjectType>(&self, name: &str) -> Ref<T> {
        self.root
            .get_visual_descendants()
            .find(|part| part.has_name(name))
            .and_then(|part| part.cast::<T>())
            .unwrap_or_else(|| panic!("missing native control {name}"))
    }

    fn has(&self, name: &str) -> bool {
        self.root
            .get_visual_descendants()
            .any(|part| part.has_name(name))
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        phone_system::host_closing(&self.vm);
        self.window.close();
        self.window.set_content(None);
        frame();
    }
}

#[test]
fn restricted_camera_page_survives_hold_release_and_reconciliation() {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-app-camera.native-lifetime",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
        .dispatch(
            || {
                phone_controls::install_theme(&Application::current().unwrap());
                let mut data = PhoneData::default();
                data.settings.lock_timeout = 0;
                data.settings.reduced_motion = true;
                data.settings.live_tiles = false;
                data.alarms.clear();
                data.events.clear();
                for app in [AppId::Camera, AppId::Office] {
                    if !data.installed.contains(&app) {
                        data.installed.push(app);
                    }
                }
                let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
                vm.set_viewport(1280.0, 936.0);
                vm.set_environment(HostEnvironment {
                    platform: HostPlatform::Browser,
                    display_is_handheld: Some(false),
                    ..Default::default()
                });
                let requests = Rc::new(RefCell::new(Vec::new()));
                let recorded = requests.clone();
                vm.set_services(HostServices {
                    request: Rc::new(move |request| {
                        let command = match request {
                            HostRequest::StartCamera => "start",
                            HostRequest::CapturePhoto => "capture",
                            HostRequest::StopCamera => "stop",
                            _ => return,
                        };
                        recorded.borrow_mut().push(command);
                    }),
                });
                vm.navigate(Route::App(AppId::Office));
                let registry = Rc::new(
                    AppRegistry::new(vec![
                        registration(),
                        AppRegistration::builtin(AppId::Office, |_, _| {
                            rsx! {TextBox{name:"CoveredCameraDraft",margin:20.0}}
                        }),
                    ])
                    .unwrap(),
                );
                let root = phone_system::create_view(vm.clone(), registry);
                let window = Window::new();
                window.set_width(1280.0);
                window.set_height(936.0);
                window.set_content(Some(Control::boxed(root.clone())));
                let mounted = Mounted { vm, root, window };
                mounted.window.show();
                frame();
                let ui = phone_sdk::current_session().unwrap();
                let draft = mounted.named::<TextBox>("CoveredCameraDraft");
                draft.set_text(Some("retained private draft".into()));
                let recent = mounted.vm.recent_entries();

                phone_system::hardware_key(&mounted.vm, "power");
                frame();
                assert!(mounted.has("PhoneScreenOff"));
                requests.borrow_mut().clear();
                let button = mounted.named::<Control>("HardwareCamera");
                let point = button
                    .translate_point(
                        Point::new(button.bounds().width / 2.0, button.bounds().height / 2.0),
                        &mounted.window,
                    )
                    .unwrap();
                let pointer = mounted.window.touch_begin(point, RawInputModifiers::NONE);

                // A real DispatcherFrame delivers the >1s timer even when no
                // other input is queued; sleeping/run_jobs does not pump it.
                let nested = DispatcherFrame::new();
                let finish = nested.clone();
                let deadline = DispatcherTimer::run_once(
                    move || finish.set_continue(false),
                    Duration::from_millis(1060),
                    DispatcherPriority::NORMAL,
                );
                Dispatcher::ui_thread().push_frame(&nested);
                deadline.dispose();
                frame();

                assert!(ui.restricted_camera_is_current(&mounted.vm));
                assert!(!mounted.has("PhoneScreenOff"));
                let camera = mounted.named::<Control>("CameraPage");
                let viewport = mounted.named::<Control>("CameraViewport");
                assert!(viewport.bounds().width > 0.0 && viewport.bounds().height > 0.0);
                let started = requests
                    .borrow()
                    .iter()
                    .position(|request| *request == "start")
                    .expect("the real registered Camera receives the held Start");
                let assert_running = || {
                    assert_eq!(
                        &requests.borrow()[started..],
                        &["start"],
                        "the admitted Start must survive reconciliation without Stop or release Capture"
                    );
                    assert!(camera.ptr_eq(&mounted.named::<Control>("CameraPage")));
                    assert!(viewport.ptr_eq(&mounted.named::<Control>("CameraViewport")));
                    assert!(draft.ptr_eq(&mounted.named::<TextBox>("CoveredCameraDraft")));
                    assert_eq!(draft.text().as_deref(), Some("retained private draft"));
                    assert_eq!(mounted.vm.route(), Route::App(AppId::Office));
                    assert_eq!(mounted.vm.recent_entries(), recent);
                };
                assert_running();
                mounted.window.touch_end(&*pointer, point, RawInputModifiers::NONE);
                frame();
                assert_running();

                // Both model notifications and session-only updates reconcile
                // the actual overlay while its underlying route stays Office.
                mounted.vm.set_clock(mounted.vm.now() + 1);
                frame();
                assert_running();
                mounted.vm.set_status("covered application status".into());
                frame();
                assert_running();
                assert!(!mounted.has("CameraStatus"));
                ui.menu.set(true);
                frame();
                assert_running();
                ui.menu.set(false);
                mounted.vm.clear_status();
                frame();
                assert_running();

                phone_system::back(&mounted.vm);
                frame();
                assert!(!mounted.has("CameraPage") && !mounted.has("RestrictedCamera"));
                assert!(ui.locked.get_untracked());
                assert_eq!(requests.borrow().last(), Some(&"stop"));
                assert_eq!(requests.borrow().iter().filter(|value| **value == "start").count(), 1);
                assert!(!requests.borrow().contains(&"capture"));
                assert!(draft.ptr_eq(&mounted.named::<TextBox>("CoveredCameraDraft")));
                assert_eq!(draft.text().as_deref(), Some("retained private draft"));
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("actual Camera lifetime scenario completes");
}
