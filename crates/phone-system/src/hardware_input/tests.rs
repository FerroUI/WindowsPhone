use super::*;
use ferroui_base::input::{Key, PhysicalKey, RawInputModifiers};
use ferroui_base::threading::{
    CancellationToken, Dispatcher, DispatcherFrame, DispatcherPriority, DispatcherTimer,
};
use ferroui_base::{ObjectType, Point, Ref};
use ferroui_controls::{Application, Button, Control, ScrollViewer, TextBox, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use ferroui_view::prelude::*;
use phone_domain::PhoneData;
use phone_host::{HostEnvironment, HostPlatform};
use phone_sdk::{AppContext, AppLifecycle, AppRegistration, AppRegistry};
use phone_state::HostServices;
use std::{
    cell::{Cell, RefCell},
    time::Duration,
};

#[derive(Default)]
struct Lifecycle(RefCell<Vec<AppLifecycle>>);

// A registered editor deliberately keeps its draft only in the native TextBox.
// Replacing the covered subtree or popping its journal would lose this value.
fn editor(_: Rc<PhoneViewModel>, _: Rc<Session>) -> Element {
    rsx! {Grid{row_definitions:"Auto,*",
        TextBox{name:"HardwareDraft",margin:20.0},
        ScrollViewer{name:"HardwareScroll",Grid.row:1,
            Border{height:1800.0,background:"#202020"}}
    }}
}

fn camera_fixture(
    vm: &Rc<PhoneViewModel>,
    ui: &Rc<Session>,
    value: serde_json::Value,
) -> Result<(), String> {
    let request = match CameraCommand::from_payload(value)? {
        CameraCommand::Start => HostRequest::StartCamera,
        CameraCommand::Capture => HostRequest::CapturePhoto,
        CameraCommand::Stop => HostRequest::StopCamera,
    };
    AppContext {
        vm: vm.clone(),
        session: ui.clone(),
        id: "phone.camera",
    }
    .request(request)
}

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn run(test: impl FnOnce() + Send + 'static) {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-system.hardware-input",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
        .dispatch(
            move || {
                phone_controls::install_theme(&Application::current().unwrap());
                test();
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("native hardware scenario completes");
}

struct Fixture {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    calls: Rc<RefCell<Vec<HostRequest>>>,
    root: Ref<Control>,
    window: Ref<Window>,
}

impl Fixture {
    fn new() -> Self {
        let mut data = PhoneData::default();
        data.settings.lock_timeout = 0;
        data.settings.reduced_motion = true;
        data.settings.live_tiles = false;
        data.alarms.clear();
        data.events.clear();
        for app in [AppId::Camera, AppId::Office, AppId::Photos, AppId::Settings] {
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
        let calls = Rc::new(RefCell::new(Vec::new()));
        let recorded = calls.clone();
        vm.set_services(HostServices {
            request: Rc::new(move |request| recorded.borrow_mut().push(request)),
        });
        vm.navigate(Route::App(AppId::Office));
        let registry = Rc::new(
            AppRegistry::new(vec![
                AppRegistration::builtin(AppId::Office, editor).with_lifecycle(|context, event| {
                    context
                        .session
                        .state::<Lifecycle>()
                        .0
                        .borrow_mut()
                        .push(event);
                }),
                AppRegistration::builtin(AppId::Camera, |_, _| rsx! {Border{name:"CameraFixture"}})
                    .with_activation(camera_fixture),
                AppRegistration::builtin(AppId::Photos, |_, _| Element::Empty),
                AppRegistration::builtin(AppId::Settings, |_, _| Element::Empty),
            ])
            .unwrap(),
        );
        let root = crate::create_view(vm.clone(), registry);
        let window = Window::new();
        window.set_width(1280.0);
        window.set_height(936.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        let ui = crate::SESSION.with(|slot| slot.borrow().upgrade().unwrap());
        ui.state::<Lifecycle>().0.borrow_mut().clear();
        calls.borrow_mut().clear();
        Self {
            vm,
            ui,
            calls,
            root,
            window,
        }
    }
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
    fn center(&self, name: &str) -> Point {
        let control = self.named::<Control>(name);
        control
            .translate_point(
                Point::new(control.bounds().width / 2.0, control.bounds().height / 2.0),
                &self.window,
            )
            .unwrap()
    }
    fn key(&self, button: &Button) {
        assert!(button.focus());
        self.window.key_press(
            Key::Space,
            RawInputModifiers::NONE,
            PhysicalKey::Space,
            None,
        );
        self.window.key_release(
            Key::Space,
            RawInputModifiers::NONE,
            PhysicalKey::Space,
            None,
        );
        frame();
    }
    fn count(&self, predicate: impl Fn(&HostRequest) -> bool) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|request| predicate(request))
            .count()
    }
    fn wait_hold(&self) {
        // Pump the real platform timer; run_jobs() alone drains an idle queue
        // without advancing DispatcherTimer's event-loop delivery.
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
    }
    fn assert_covered_draft(&self, editor: &Ref<TextBox>, text: &str) {
        assert_eq!(self.vm.route(), Route::App(AppId::Office));
        let retained = self.named::<TextBox>("HardwareDraft");
        assert!(
            editor.ptr_eq(&retained),
            "hardware coverage retains the native editor instance"
        );
        assert_eq!(retained.text().as_deref(), Some(text));
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        crate::host_closing(&self.vm);
        self.window.close();
        self.window.set_content(None);
        frame();
    }
}

#[test]
fn power_wakes_to_lock_and_never_discards_or_navigates_the_covered_draft() {
    run(|| {
        let f = Fixture::new();
        let draft = f.named::<TextBox>("HardwareDraft");
        assert!(draft.focus());
        f.window.key_text_input("unsaved native draft");
        frame();
        let recent = f.vm.recent_entries();
        for _ in 0..2 {
            crate::hardware_key(&f.vm, "power");
            frame();
            assert!(f.ui.screen_off.get_untracked() && f.ui.locked.get_untracked());
            assert!(f.has("PhoneScreenOff"));
            crate::home(&f.vm);
            crate::search(&f.vm);
            crate::launch_app(&f.vm, "phone.photos", "");
            crate::hardware_key(&f.vm, "camera");
            crate::back(&f.vm);
            unlock(&f.vm, &f.ui);
            frame();
            assert!(f.ui.screen_off.get_untracked() && f.ui.locked.get_untracked());
            f.assert_covered_draft(&draft, "unsaved native draft");
            crate::hardware_key(&f.vm, "power");
            frame();
            assert!(!f.ui.screen_off.get_untracked() && f.ui.locked.get_untracked());
            assert!(!f.has("PhoneScreenOff"));
            crate::home(&f.vm);
            crate::search(&f.vm);
            crate::launch_app(&f.vm, "phone.photos", "");
            frame();
            f.assert_covered_draft(&draft, "unsaved native draft");
        }
        assert_eq!(f.vm.recent_entries(), recent);
        assert!(
            f.ui.state::<Lifecycle>().0.borrow().is_empty(),
            "covering does not deactivate the draft"
        );
        assert_eq!(
            f.count(|request| matches!(
                request,
                HostRequest::StartCamera | HostRequest::CapturePhoto
            )),
            0
        );
        assert_eq!(
            f.count(|request| matches!(
                request,
                HostRequest::MediaControl { .. } | HostRequest::PlayMedia { .. }
            )),
            0
        );
        unlock(&f.vm, &f.ui);
        frame();
        assert!(f.ui.can_navigate(&f.vm));
        f.assert_covered_draft(&draft, "unsaved native draft");
        crate::home(&f.vm);
        frame();
        assert_eq!(f.vm.route(), Route::Start);
    });
}

#[test]
fn restricted_capture_uses_the_registered_provider_without_journal_or_gallery_escape() {
    run(|| {
        let f = Fixture::new();
        let draft = f.named::<TextBox>("HardwareDraft");
        draft.set_text(Some("private draft".into()));
        let recent = f.vm.recent_entries();
        power(&f.vm, &f.ui);
        frame();
        camera(&f.vm, &f.ui, false);
        frame();
        assert!(!f.ui.restricted_camera.get_untracked());
        camera(&f.vm, &f.ui, true);
        frame();
        assert!(f.ui.locked.get_untracked() && !f.ui.screen_off.get_untracked());
        assert!(f.has("RestrictedCamera") && f.has("CameraFixture"));
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            1
        );
        let foreign = AppContext {
            vm: f.vm.clone(),
            session: f.ui.clone(),
            id: "phone.photos",
        };
        assert_eq!(foreign.try_navigate("").unwrap(), false);
        assert!(foreign.request(HostRequest::StartCamera).is_err());
        crate::home(&f.vm);
        crate::search(&f.vm);
        crate::launch_app(&f.vm, "phone.photos", "");
        f.ui.open_app(&f.vm, AppId::Settings);
        frame();
        assert!(f.ui.restricted_camera.get_untracked());
        crate::hardware_key(&f.vm, "camera");
        frame();
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::CapturePhoto)),
            1
        );
        assert_eq!(f.vm.recent_entries(), recent);
        f.assert_covered_draft(&draft, "private draft");
        assert!(f.ui.state::<Lifecycle>().0.borrow().is_empty());
        crate::back(&f.vm);
        frame();
        assert!(f.ui.locked.get_untracked() && !f.ui.restricted_camera.get_untracked());
        assert!(!f.has("RestrictedCamera"));
        f.assert_covered_draft(&draft, "private draft");
        unlock(&f.vm, &f.ui);
        frame();
        f.assert_covered_draft(&draft, "private draft");
        crate::back(&f.vm);
        frame();
        assert_eq!(
            f.vm.route(),
            Route::Start,
            "restricted camera creates no Back entry"
        );
    });
}

#[test]
fn active_camera_press_is_one_shutter_and_back_returns_directly_to_the_source_app() {
    run(|| {
        let f = Fixture::new();
        crate::hardware_key(&f.vm, "camera");
        frame();
        assert_eq!(f.vm.route(), Route::App(AppId::Camera));
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            1
        );
        let recent = f.vm.recent_entries();
        crate::hardware_key(&f.vm, "camera");
        frame();
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::CapturePhoto)),
            1
        );
        assert_eq!(f.vm.recent_entries(), recent);
        crate::back(&f.vm);
        frame();
        assert_eq!(f.vm.route(), Route::App(AppId::Office));
    });
}

#[test]
fn restricted_camera_cannot_revive_after_document_provider_host_or_power_retirement() {
    run(|| {
        let f = Fixture::new();
        lock(&f.vm, &f.ui);
        camera(&f.vm, &f.ui, true);
        frame();
        assert!(f.ui.restricted_camera.get_untracked());
        f.vm.uninstall(AppId::Camera);
        frame();
        assert!(!f.ui.restricted_camera.get_untracked() && f.ui.locked.get_untracked());
        let starts = f.count(|request| matches!(request, HostRequest::StartCamera));
        f.vm.install(AppId::Camera);
        frame();
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            starts
        );
        camera(&f.vm, &f.ui, true);
        frame();
        crate::host_visibility(false);
        frame();
        assert!(!f.ui.restricted_camera.get_untracked());
        let starts = f.count(|request| matches!(request, HostRequest::StartCamera));
        crate::host_visibility(true);
        frame();
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            starts
        );
        camera(&f.vm, &f.ui, true);
        frame();
        power(&f.vm, &f.ui);
        frame();
        assert!(!f.ui.restricted_camera.get_untracked() && f.ui.screen_off.get_untracked());
        power(&f.vm, &f.ui);
        camera(&f.vm, &f.ui, true);
        frame();
        let replacement = f.vm.data().clone();
        f.vm.replace_data(replacement).unwrap();
        frame();
        assert!(!f.ui.restricted_camera.get_untracked());
        assert_eq!(f.vm.route(), Route::Start);
        assert!(f.ui.take_activation("phone.camera").is_none());
    });
}

#[test]
fn a_reentrant_stop_callback_cannot_admit_a_stale_camera_into_a_replacement_document() {
    run(|| {
        let f = Fixture::new();
        lock(&f.vm, &f.ui);
        frame();
        let once = Rc::new(Cell::new(true));
        let fired = once.clone();
        let weak = Rc::downgrade(&f.vm);
        let calls = f.calls.clone();
        f.vm.set_services(HostServices {
            request: Rc::new(move |request| {
                let replace = matches!(request, HostRequest::StopCamera) && fired.replace(false);
                calls.borrow_mut().push(request);
                if replace {
                    let vm = weak.upgrade().unwrap();
                    let data = vm.data().clone();
                    vm.replace_data(data).unwrap();
                }
            }),
        });
        camera(&f.vm, &f.ui, true);
        frame();
        assert!(!once.get());
        assert_eq!(f.vm.route(), Route::Start);
        assert!(!f.ui.restricted_camera.get_untracked());
        assert!(!f.has("RestrictedCamera"));
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            0
        );
    });
}

#[test]
fn host_hide_clears_queued_normal_camera_start_and_resume_does_not_replay_it() {
    run(|| {
        let f = Fixture::new();
        batch(|| {
            camera(&f.vm, &f.ui, false);
            crate::host_visibility(false);
        });
        frame();
        assert_eq!(f.vm.route(), Route::App(AppId::Camera));
        assert!(!f.ui.host_visible.get_untracked());
        assert!(f.ui.foreground_route(&f.vm).is_none());
        camera(&f.vm, &f.ui, true);
        assert_eq!(
            f.count(|request| matches!(
                request,
                HostRequest::StartCamera | HostRequest::CapturePhoto
            )),
            0
        );
        assert!(f.ui.take_activation("phone.camera").is_none());
        crate::host_visibility(true);
        frame();
        assert_eq!(
            f.count(|request| matches!(
                request,
                HostRequest::StartCamera | HostRequest::CapturePhoto
            )),
            0
        );
    });
}

#[test]
fn native_scroll_then_held_camera_has_one_launch_and_no_release_shutter() {
    run(|| {
        let f = Fixture::new();
        let scroll = f.named::<ScrollViewer>("HardwareScroll");
        let start = f.center("HardwareScroll");
        let pointer = f.window.touch_begin(start, RawInputModifiers::NONE);
        for dy in [24.0, 70.0, 140.0] {
            f.window.touch_move(
                &*pointer,
                Point::new(start.x, start.y - dy),
                RawInputModifiers::NONE,
            );
        }
        f.window.touch_end(
            &*pointer,
            Point::new(start.x, start.y - 140.0),
            RawInputModifiers::NONE,
        );
        frame();
        assert!(
            scroll.offset().y > 0.0,
            "real native scroller consumes its own drag"
        );
        lock(&f.vm, &f.ui);
        frame();
        let start = f.center("HardwareCamera");
        let pointer = f.window.touch_begin(start, RawInputModifiers::NONE);
        f.wait_hold();
        assert!(f.ui.restricted_camera.get_untracked());
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::StartCamera)),
            1
        );
        f.window
            .touch_end(&*pointer, start, RawInputModifiers::NONE);
        frame();
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::CapturePhoto)),
            0,
            "held launch consumes the release click"
        );
        f.key(&f.named::<Button>("HardwareCamera"));
        assert_eq!(
            f.count(|request| matches!(request, HostRequest::CapturePhoto)),
            1,
            "later independent keyboard activation remains usable"
        );
    });
}

#[test]
fn camera_hold_is_canceled_by_move_capture_loss_second_contact_and_host_hide() {
    run(|| {
        let f = Fixture::new();
        lock(&f.vm, &f.ui);
        frame();
        let start = f.center("HardwareCamera");
        for reason in ["move", "capture", "second", "hide"] {
            let pointer = f.window.touch_begin(start, RawInputModifiers::NONE);
            let mut second = None;
            match reason {
                "move" => f.window.touch_move(
                    &*pointer,
                    Point::new(start.x - 30.0, start.y),
                    RawInputModifiers::NONE,
                ),
                "capture" => pointer.dispose(),
                "second" => {
                    second =
                        Some(f.window.touch_begin(
                            Point::new(start.x - 90.0, start.y),
                            RawInputModifiers::NONE,
                        ))
                }
                "hide" => crate::host_visibility(false),
                _ => unreachable!(),
            }
            f.wait_hold();
            assert!(
                !f.ui.restricted_camera.get_untracked(),
                "{reason} retires the pending hold"
            );
            if reason != "capture" {
                f.window
                    .touch_end(&*pointer, start, RawInputModifiers::NONE);
            }
            if let Some(second) = second {
                f.window.touch_end(
                    &*second,
                    Point::new(start.x - 90.0, start.y),
                    RawInputModifiers::NONE,
                );
            }
            if reason == "hide" {
                crate::host_visibility(true);
            }
            frame();
            assert_eq!(
                f.count(|request| matches!(
                    request,
                    HostRequest::StartCamera | HostRequest::CapturePhoto
                )),
                0,
                "{reason} must not leave a trailing action"
            );
        }
    });
}
